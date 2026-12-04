//! S10 (JEF-221): NP zone service NPCs (design §7.8).
//!
//! Mostly static per-zone data served on demand: `.wnl np` (asked
//! with `qz` on every zone change) is answered with one
//! `NP zoneId;entry,x,y,flags,name[,subname]…` body through the
//! gated [`World::wnl_send`] (greeted + answered sessions only), so
//! silent clients stay byte-identical and keep their built-in list
//! (capitals + starting zones) as the fallback.
//!
//! Resolution reuses the S3 static spawn index and zone conversion
//! ([`super::wnl_quests`]); this slice only adds the formatter plus
//! role derivation. Role flags come from `creature_template`
//! npcflags plus vendor/trainer table presence; only NPCs
//! friendly/neutral-usable by the asking player's faction are
//! included; positions are spawn positions (wandering NPCs drift
//! from their pin — accepted client-side behaviour). Answers are
//! cached per (zone, asker faction template): the underlying data
//! is static within a boot. No storage, no DDL in this slice.

#[allow(clippy::wildcard_imports)]
use super::*;

use std::collections::HashSet;

use mangos_protocol::wnl as codec;

use super::wnl_quests::{WnlSpawnIndex, asker_zone_id, creature_giver_usable, zone_positions};

/// npcflags bits that can produce an NP role; anything else
/// (gossip, quest giver, auctioneer, …) skips table lookups early.
const NP_SERVICE_MASK: u32 = codec::NPC_FLAG_REPAIR
    | codec::NPC_FLAG_VENDOR
    | codec::NPC_FLAG_FLIGHTMASTER
    | codec::NPC_FLAG_INNKEEPER
    | codec::NPC_FLAG_TRAINER
    | codec::NPC_FLAG_BANKER;

/// Quantization for "positions differ meaningfully" (design §7.8):
/// spawns whose zone fractions agree to 4 decimals (the wire
/// precision) collapse to one record.
fn quantize(value: f32) -> i32 {
    (value * 10_000.0).round() as i32
}

/// Whether the entry has vendor rows behind it (per-entry or via
/// its vendor template id): a vendor flag alone sells nothing.
fn has_vendor_items(stores: &mangos_map::WorldStores, entry: u32, vendor_id: u32) -> bool {
    if stores
        .vendor_items
        .creature_items(entry)
        .is_some_and(|items| !items.is_empty())
    {
        return true;
    }
    vendor_id != 0
        && stores
            .vendor_items
            .template_items(vendor_id)
            .is_some_and(|items| !items.is_empty())
}

/// Whether the entry has trainer rows behind it (per-entry or via
/// its trainer template id): a trainer flag alone trains nothing.
fn has_trainer_spells(stores: &mangos_map::WorldStores, entry: u32, trainer_id: u32) -> bool {
    if stores
        .trainer_spells
        .creature_spells(entry)
        .is_some_and(|data| !data.spells.is_empty())
    {
        return true;
    }
    trainer_id != 0
        && stores
            .trainer_spells
            .template_spells(trainer_id)
            .is_some_and(|data| !data.spells.is_empty())
}

/// Service-NPC records for the zone (design §7.8): one record per
/// (entry, meaningfully distinct position) with a non-empty role
/// subset, faction-gated to the asker, sorted by (entry, position)
/// for stable log diffing.
fn np_records_for(
    player_faction_tpl: u32,
    stores: &mangos_map::WorldStores,
    index: &WnlSpawnIndex,
    zone_id: u32,
) -> Vec<codec::NpRecord> {
    let mut seen: HashSet<(u32, i32, i32)> = HashSet::new();
    let mut records = Vec::new();
    for (entry, info) in stores.creature_templates.iter() {
        if info.npc_flags & NP_SERVICE_MASK == 0 {
            continue;
        }
        let flags = codec::np_role_flags(
            info.npc_flags,
            has_vendor_items(stores, *entry, info.vendor_id),
            has_trainer_spells(stores, *entry, info.trainer_id),
        );
        if flags.is_empty() || info.name.is_empty() {
            continue;
        }
        if !creature_giver_usable(stores, info.faction, player_faction_tpl) {
            continue;
        }
        let sub = if info.subname.is_empty() {
            None
        } else {
            Some(info.subname.clone())
        };
        for (x, y) in zone_positions(index, &stores.world_map_areas, *entry, false, zone_id) {
            if !seen.insert((*entry, quantize(x), quantize(y))) {
                continue;
            }
            records.push(codec::NpRecord {
                entry: *entry,
                x,
                y,
                flags: flags.clone(),
                name: info.name.clone(),
                sub: sub.clone(),
            });
        }
    }
    records.sort_by(|a, b| {
        (a.entry, quantize(a.x), quantize(a.y)).cmp(&(b.entry, quantize(b.x), quantize(b.y)))
    });
    records
}

impl World {
    /// Family gate: NP rides the quests toggle (asked with `qz`;
    /// design §11 builds its index inside the CP slice, so there is
    /// no separate per-family switch for it).
    fn wnl_npcs_enabled(&self) -> bool {
        self.wnl_enabled() && self.config.openvanilla_quests_enable
    }

    /// `.wnl np`: answers with the NP body for the asking player's
    /// live zone, always (even the bare zone head) so the client's
    /// `serverNpcs[zone]` settles instead of keeping a stale zone.
    /// Instances and unmapped zones have no head to send and stay
    /// silent. Delivery is gated on WNL sessions inside
    /// [`Self::wnl_send`].
    pub(super) fn on_wnl_np(&mut self, id: SessionId, actor_low: u32) {
        if !self.wnl_npcs_enabled() {
            return;
        }
        let Some(body) = self.wnl_np_body(actor_low) else {
            return;
        };
        self.wnl_send(id, "NP", &body);
    }

    /// The NP body for the asking player's zone, cached per (zone,
    /// asker faction template): spawn/template data is static
    /// within a boot, so the formatted answer never changes.
    fn wnl_np_body(&mut self, actor_low: u32) -> Option<String> {
        self.ensure_wnl_spawn_index();
        let map_key = *self.player_map.get(&actor_low)?;
        let guid = player_guid(actor_low);
        let map = self.maps.get(&map_key)?;
        let player = map.player(guid)?;
        let pos = player.unit.world.position();
        let zone_id = asker_zone_id(
            map,
            guid,
            map_key.map_id,
            pos,
            &self.deps.world_stores.world_map_areas,
        )?;
        let faction_tpl = player.unit.faction_template();
        if let Some(hit) = self.wnl_np_cache.get(&(zone_id, faction_tpl)) {
            return Some(hit.clone());
        }
        let stores = &self.deps.world_stores;
        let index = self.wnl_spawn_index.as_ref()?;
        let body = codec::format_np(
            zone_id,
            &np_records_for(faction_tpl, stores, index, zone_id),
        );
        self.wnl_np_cache
            .insert((zone_id, faction_tpl), body.clone());
        Some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::reputations::{FactionStore, FactionTemplateEntry};
    use mangos_world_data::spawns::{CreatureSpawn, SpawnData, WorldLocation};
    use mangos_world_data::trainer_spells::{TrainerSpell, TrainerSpellData, TrainerStores};
    use mangos_world_data::vendor_items::{VendorItem, VendorItemStores};
    use mangos_world_data::world_map_area::WorldMapAreas;

    const ZONE: u32 = 12;
    const OTHER_ZONE: u32 = 14;
    const PLAYER_TPL: u32 = 1;
    const ALLY_TPL: u32 = 10;
    const HORDE_TPL: u32 = 30;
    const NEUTRAL_TPL: u32 = 35;

    fn areas() -> WorldMapAreas {
        // Zone 12: x in [-10000,-6000], y in [-2000,2000] (map 0).
        // Zone 14: x in [-6000,-2000], same y band (map 0).
        WorldMapAreas::from_entries_for_tests([
            (ZONE, 0, -2000.0, 2000.0, -10000.0, -6000.0),
            (OTHER_ZONE, 0, -2000.0, 2000.0, -6000.0, -2000.0),
        ])
    }

    fn spawn_at(x: f32, y: f32) -> WorldLocation {
        WorldLocation {
            map_id: 0,
            x,
            y,
            z: 0.0,
            o: 0.0,
        }
    }

    fn npc(entry: u32, name: &str, sub: &str, faction: u32, flags: u32) -> CreatureInfo {
        CreatureInfo {
            entry,
            name: name.to_string(),
            subname: sub.to_string(),
            faction,
            npc_flags: flags,
            ..Default::default()
        }
    }

    fn tpl(id: u32, our_mask: u32, hostile_mask: u32) -> FactionTemplateEntry {
        FactionTemplateEntry {
            id,
            faction: id,
            faction_flags: 0,
            our_mask,
            friendly_mask: 0,
            hostile_mask,
            enemy_factions: [0; 4],
            friend_factions: [0; 4],
        }
    }

    /// Faction web: the player (mask 1) is hostile to the Horde
    /// template (hostile mask 1) and to nothing else; the Horde
    /// template mirrors it. Unknown ids include (S3 rule).
    fn factions() -> FactionStore {
        let mut store = FactionStore::default();
        store.set_templates([
            tpl(PLAYER_TPL, 0x1, 0),
            tpl(ALLY_TPL, 0x2, 0),
            tpl(HORDE_TPL, 0x4, 0x1),
            tpl(NEUTRAL_TPL, 0x8, 0),
        ]);
        store
    }

    #[allow(clippy::too_many_lines)]
    fn stores() -> mangos_map::WorldStores {
        use std::collections::HashMap;
        // One NPC per role, plus the edge cases: a combined RV
        // repairer-vendor, a flag-only vendor (no rows: no `V`), a
        // flag-only trainer (no spells: no `T`), a Horde-only
        // vendor (faction-gated), a spawn-less banker (no pin), and
        // a gossip box (no role at all).
        let mut templates = vec![
            npc(101, "Repairbot", "", ALLY_TPL, codec::NPC_FLAG_REPAIR),
            npc(
                102,
                "Bread Vendor",
                "Food & Drink",
                ALLY_TPL,
                codec::NPC_FLAG_VENDOR,
            ),
            npc(
                103,
                "Gryphon Master",
                "",
                ALLY_TPL,
                codec::NPC_FLAG_FLIGHTMASTER,
            ),
            npc(104, "Innkeeper", "", NEUTRAL_TPL, codec::NPC_FLAG_INNKEEPER),
            npc(105, "Class Trainer", "", ALLY_TPL, codec::NPC_FLAG_TRAINER),
            npc(106, "Banker", "", ALLY_TPL, codec::NPC_FLAG_BANKER),
            npc(
                107,
                "Smith Vendor",
                "Weaponsmith",
                ALLY_TPL,
                codec::NPC_FLAG_REPAIR | codec::NPC_FLAG_VENDOR,
            ),
            npc(108, "Empty Shelves", "", ALLY_TPL, codec::NPC_FLAG_VENDOR),
            npc(109, "Mute Trainer", "", ALLY_TPL, codec::NPC_FLAG_TRAINER),
            npc(
                110,
                "Horde Trader",
                "Trade Supplies",
                HORDE_TPL,
                codec::NPC_FLAG_VENDOR,
            ),
            npc(111, "Nowhere Banker", "", ALLY_TPL, codec::NPC_FLAG_BANKER),
            npc(112, "Talker", "", ALLY_TPL, 0x0001),
        ];
        // Template-table presence (not creature rows): entry 105
        // trains via `trainer_id` 5, entry 107 sells via
        // `vendor_id` 7.
        templates
            .iter_mut()
            .find(|info| info.entry == 105)
            .expect("trainer")
            .trainer_id = 5;
        templates
            .iter_mut()
            .find(|info| info.entry == 107)
            .expect("smith")
            .vendor_id = 7;
        let mut spawns = Vec::new();
        let mut add = |guid: u32, entry: u32, x: f32, y: f32| {
            let mut spawn = CreatureSpawn::default();
            spawn.creature_id[0] = entry;
            spawn.position = spawn_at(x, y);
            spawns.push((guid, spawn));
        };
        add(7001, 101, -8940.0, -120.0);
        add(7002, 102, -8948.0, -131.0);
        add(7003, 103, -8945.0, -130.0);
        add(7004, 104, -8955.0, -140.0);
        add(7005, 105, -8942.0, -125.0);
        add(7006, 106, -8944.0, -128.0);
        add(7007, 107, -8950.0, -135.0);
        // Same entry twice at one spot: one record. Same entry at
        // a second spot: a second record.
        add(7008, 107, -8950.0, -135.0);
        add(7009, 107, -8960.0, -150.0);
        add(7010, 108, -8941.0, -121.0);
        add(7011, 109, -8943.0, -122.0);
        add(7012, 110, -8946.0, -129.0);
        add(7013, 112, -8947.0, -126.0);
        // Zone 14 holds one banker: multi-zone answers differ.
        add(7014, 106, -4000.0, -100.0);
        let mut stores = mangos_map::WorldStores::empty();
        stores.creature_templates = CreatureTemplates::from_entries_for_tests(templates);
        stores.spawns = SpawnData::from_creatures_for_tests(spawns);
        stores.world_map_areas = areas();
        stores.factions = factions();
        stores.vendor_items = VendorItemStores::from_maps_for_tests(
            HashMap::from([
                (
                    102,
                    vec![VendorItem {
                        item_id: 2589,
                        max_count: 5,
                        incr_time: 3600,
                        item_flags: 0,
                        condition_id: 0,
                    }],
                ),
                (
                    110,
                    vec![VendorItem {
                        item_id: 2590,
                        max_count: 1,
                        incr_time: 3600,
                        item_flags: 0,
                        condition_id: 0,
                    }],
                ),
            ]),
            HashMap::from([(
                7,
                vec![VendorItem {
                    item_id: 1273,
                    max_count: 1,
                    incr_time: 0,
                    item_flags: 0,
                    condition_id: 0,
                }],
            )]),
        );
        stores.trainer_spells = TrainerStores::from_maps_for_tests(
            HashMap::new(),
            HashMap::from([(
                5,
                TrainerSpellData {
                    spells: vec![TrainerSpell {
                        spell: 348,
                        spell_cost: 10,
                        req_skill: 0,
                        req_skill_value: 0,
                        req_level: 1,
                    }],
                    trainer_type: 0,
                },
            )]),
            HashMap::new(),
        );
        stores
    }

    fn index_of(stores: &mangos_map::WorldStores) -> WnlSpawnIndex {
        WnlSpawnIndex::build(&stores.spawns)
    }

    fn flags_by_entry(records: &[codec::NpRecord]) -> Vec<(u32, String)> {
        let mut out: Vec<(u32, String)> = records
            .iter()
            .map(|record| (record.entry, record.flags.clone()))
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn each_role_resolves_in_zone() {
        let stores = stores();
        let index = index_of(&stores);
        let records = np_records_for(PLAYER_TPL, &stores, &index, ZONE);
        assert_eq!(
            flags_by_entry(&records),
            vec![
                (101, "R".to_string()),
                (102, "V".to_string()),
                (103, "F".to_string()),
                (104, "I".to_string()),
                (105, "T".to_string()),
                (106, "B".to_string()),
                (107, "RV".to_string()),
                (107, "RV".to_string()),
            ]
        );
        // Sub field: present when the template has one, omitted
        // otherwise (the client falls back to its built-in table).
        let vendor = records.iter().find(|r| r.entry == 102).expect("vendor");
        assert_eq!(vendor.sub.as_deref(), Some("Food & Drink"));
        let flight = records.iter().find(|r| r.entry == 103).expect("flight");
        assert_eq!(flight.sub, None);
        // Coordinates track the spawn through the zone conversion.
        let (ex, ey) = areas().world_to_zone(ZONE, -8940.0, -120.0).expect("zone");
        let repair = records.iter().find(|r| r.entry == 101).expect("repair");
        assert!((repair.x - ex).abs() < 1e-4 && (repair.y - ey).abs() < 1e-4);
    }

    #[test]
    fn faction_gating_hides_hostile_roles() {
        let stores = stores();
        let index = index_of(&stores);
        // The Horde-only vendor (110) is hostile to the Alliance
        // asker: hidden. The neutral innkeeper (104) stays.
        let records = np_records_for(PLAYER_TPL, &stores, &index, ZONE);
        assert!(records.iter().all(|r| r.entry != 110));
        assert!(records.iter().any(|r| r.entry == 104));
        // A Horde asker sees the Horde vendor but not the
        // Alliance-flagged repairer… except faction templates, not
        // team ids, decide: entry 101's template is not hostile to
        // the Horde template either, so it stays. The gate is
        // hostility, not team — assert exactly that.
        let horde = np_records_for(HORDE_TPL, &stores, &index, ZONE);
        assert!(horde.iter().any(|r| r.entry == 110));
        assert!(horde.iter().any(|r| r.entry == 101));
        // Unknown asker faction includes rather than excludes.
        let unknown = np_records_for(999, &stores, &index, ZONE);
        assert!(unknown.iter().any(|r| r.entry == 110));
    }

    #[test]
    fn flag_only_tables_and_missing_spawns_pin_nothing() {
        let stores = stores();
        let index = index_of(&stores);
        let records = np_records_for(PLAYER_TPL, &stores, &index, ZONE);
        // Vendor flag without rows, trainer flag without spells:
        // no role, no record.
        assert!(records.iter().all(|r| r.entry != 108 && r.entry != 109));
        // Banker without a spawn in zone: no record.
        assert!(records.iter().all(|r| r.entry != 111));
        // Gossip-only NPC: no role, no record.
        assert!(records.iter().all(|r| r.entry != 112));
    }

    #[test]
    fn duplicate_spawn_collapses_and_zones_differ() {
        let stores = stores();
        let index = index_of(&stores);
        let records = np_records_for(PLAYER_TPL, &stores, &index, ZONE);
        // Entry 107 spawns twice at one spot (one record) and once
        // elsewhere (a second record at distinct coords).
        let smith: Vec<&codec::NpRecord> = records.iter().filter(|r| r.entry == 107).collect();
        assert_eq!(smith.len(), 2);
        assert!((smith[0].x - smith[1].x).abs() > 1e-4);
        // Zone 14 holds only the banker: per-zone answers differ.
        let other = np_records_for(PLAYER_TPL, &stores, &index, OTHER_ZONE);
        assert_eq!(flags_by_entry(&other), vec![(106, "B".to_string())]);
        // A zone with no service spawns formats to the bare head.
        let body = codec::format_np(999, &np_records_for(ALLY_TPL, &stores, &index, 999));
        assert_eq!(body, "999");
    }
}
