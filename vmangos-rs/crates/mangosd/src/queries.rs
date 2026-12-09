//! Static cache query replies at build 5875: name, creature, gameobject,
//! and single-item queries.
//!
//! Creature, gameobject, and item names honor the session locale via the
//! `locales_*` sidecar maps (`mangos_world_data::locales`, loaded
//! best-effort at boot): locale 0 or a missing/empty slot falls back to
//! the template base text, matching the oracle's empty-cell fallback
//! (`ItemHandler.cpp` `GetItemLocale` branch). NPC texts use the enUS
//! broadcast store: the 1.12.1 data has no per-locale broadcast variant,
//! and the oracle selects by gender only, so no locale applies there;
//! name and corpse replies carry no localizable text.

use mangos_db::characters::NameQueryRow;
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_protocol::buffer::PacketWriter;
use mangos_protocol::opcode_table::opcode_id;
use mangos_protocol::world::WorldPacket;
use mangos_scripts_engine::{BroadcastTextMap, NpcText};
use mangos_spells::SpellEntry;
use mangos_world_data::creature_template::CreatureInfo;
use mangos_world_data::gameobject_template::GameObjectInfo;
use mangos_world_data::item_prototype::ItemPrototype;
use mangos_world_data::locales::{CreatureLocale, GameObjectLocale, ItemLocale, localized_name};
use std::collections::HashMap;
use std::hash::BuildHasher;

/// Consumable item class.
const ITEM_CLASS_CONSUMABLE: u32 = 0;

/// Entry high bit marking a template cache miss.
const QUERY_ENTRY_NOT_FOUND: u32 = 0x8000_0000;

fn finish(opcode: u16, writer: PacketWriter) -> WorldPacket {
    let mut packet = WorldPacket::new(opcode);
    packet.take_writer(writer);
    packet
}

fn entry_not_found(opcode: u16, entry: u32) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(entry | QUERY_ENTRY_NOT_FOUND);
    finish(opcode, writer)
}

/// Name-query-response packet at build 5875: player GUID, name, the
/// empty cross-realm placeholder, then race, gender, and class.
#[must_use]
pub fn build_name_query_response(guid_low: u32, row: &NameQueryRow) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u64_le(ObjectGuid::new(HighGuid::PLAYER, guid_low).raw());
    writer.write_cstring(&row.name);
    writer.write_u8(0); // realm name, always empty here
    writer.write_u32_le(u32::from(row.race));
    writer.write_u32_le(u32::from(row.gender));
    writer.write_u32_le(u32::from(row.class));
    finish(opcode_id::SMSG_NAME_QUERY_RESPONSE, writer)
}

/// Creature-query-response packet at build 5875. A missing template
/// sends only the entry with the not-found high bit. `locale` is the
/// session locale (0 = default); `localized` is the `locales_creature`
/// row when one loaded, and missing/empty slots fall back to base text.
#[must_use]
pub fn build_creature_query_response(
    entry: u32,
    info: Option<&CreatureInfo>,
    locale: u8,
    localized: Option<&CreatureLocale>,
) -> WorldPacket {
    let Some(info) = info else {
        return entry_not_found(opcode_id::SMSG_CREATURE_QUERY_RESPONSE, entry);
    };

    let name = localized.map_or(info.name.as_str(), |loc| {
        localized_name(locale, &loc.names, &info.name)
    });
    let subname = localized.map_or(info.subname.as_str(), |loc| {
        localized_name(locale, &loc.subnames, &info.subname)
    });
    let mut writer = PacketWriter::new();
    writer.write_u32_le(entry);
    writer.write_cstring(name);
    writer.write_u8(0); // name2
    writer.write_u8(0); // name3
    writer.write_u8(0); // name4
    writer.write_cstring(subname);
    writer.write_u32_le(info.type_flags());
    writer.write_u32_le(info.creature_type);
    writer.write_u32_le(info.pet_family);
    writer.write_u32_le(info.rank);
    writer.write_u32_le(0);
    writer.write_u32_le(info.pet_spell_list_id);
    writer.write_u32_le(info.display_id[0]);
    writer.write_u8(u8::from(info.civilian));
    writer.write_u8(u8::from(info.racial_leader));
    finish(opcode_id::SMSG_CREATURE_QUERY_RESPONSE, writer)
}

/// Gameobject-query-response packet at build 5875. A missing template
/// sends only the entry with the not-found high bit. `locale` is the
/// session locale (0 = default); `localized` is the `locales_gameobject`
/// row when one loaded, and missing/empty slots fall back to base text.
#[must_use]
pub fn build_gameobject_query_response(
    entry: u32,
    info: Option<&GameObjectInfo>,
    locale: u8,
    localized: Option<&GameObjectLocale>,
) -> WorldPacket {
    let Some(info) = info else {
        return entry_not_found(opcode_id::SMSG_GAMEOBJECT_QUERY_RESPONSE, entry);
    };

    let name = localized.map_or(info.name.as_str(), |loc| {
        localized_name(locale, &loc.names, &info.name)
    });
    let mut writer = PacketWriter::new();
    writer.write_u32_le(entry);
    writer.write_u32_le(info.go_type);
    writer.write_u32_le(info.display_id);
    writer.write_cstring(name);
    writer.write_u8(0); // name2
    writer.write_u8(0); // name3
    writer.write_u8(0); // name4
    writer.write_cstring(&info.icon); // name5 at 1.12.1
    for index in 0..info.data.len() {
        writer.write_u32_le(info.data_u32(index));
    }
    finish(opcode_id::SMSG_GAMEOBJECT_QUERY_RESPONSE, writer)
}

/// Locale-or-base item texts: the `locales_item` row when one loaded,
/// missing/empty slots fall back to the template base text (the oracle's
/// `GetItemLocale` fallback).
fn localized_item_texts<'a>(
    proto: &'a ItemPrototype,
    locale: u8,
    localized: Option<&'a ItemLocale>,
) -> (&'a str, &'a str) {
    let name = localized.map_or(proto.name.as_str(), |loc| {
        localized_name(locale, &loc.names, &proto.name)
    });
    let description = localized.map_or(proto.description.as_str(), |loc| {
        localized_name(locale, &loc.descriptions, &proto.description)
    });
    (name, description)
}

/// Item-query-response packet at build 5875. A missing or undiscovered
/// prototype sends only the entry with the not-found high bit;
/// `allow_datamined` is the caller's above-player-security test.
/// `locale` is the session locale (0 = default); see
/// `localized_item_texts` for the name fallback.
#[must_use]
pub fn build_item_query_response<S: BuildHasher>(
    entry: u32,
    proto: Option<&ItemPrototype>,
    allow_datamined: bool,
    spells: &HashMap<u32, SpellEntry, S>,
    locale: u8,
    localized: Option<&ItemLocale>,
) -> WorldPacket {
    let Some(proto) = proto.filter(|proto| proto.discovered || allow_datamined) else {
        return entry_not_found(opcode_id::SMSG_ITEM_QUERY_SINGLE_RESPONSE, entry);
    };

    let (name, description) = localized_item_texts(proto, locale, localized);
    let mut writer = PacketWriter::new();
    writer.write_u32_le(proto.item_id);
    writer.write_u32_le(proto.class);
    writer.write_u32_le(if proto.class == ITEM_CLASS_CONSUMABLE {
        0
    } else {
        proto.subclass
    });
    writer.write_cstring(name);
    writer.write_u8(0); // name2
    writer.write_u8(0); // name3
    writer.write_u8(0); // name4
    writer.write_u32_le(proto.display_id);
    writer.write_u32_le(proto.quality);
    writer.write_u32_le(proto.flags);
    writer.write_u32_le(proto.buy_price);
    writer.write_u32_le(proto.sell_price);
    writer.write_u32_le(proto.inventory_type);
    writer.write_u32_le(proto.allowable_class);
    writer.write_u32_le(proto.allowable_race);
    writer.write_u32_le(proto.item_level);
    writer.write_u32_le(proto.required_level);
    writer.write_u32_le(proto.required_skill);
    writer.write_u32_le(proto.required_skill_rank);
    writer.write_u32_le(proto.required_spell);
    writer.write_u32_le(proto.required_honor_rank);
    writer.write_u32_le(proto.required_city_rank);
    writer.write_u32_le(proto.required_reputation_faction);
    writer.write_u32_le(if proto.required_reputation_faction > 0 {
        proto.required_reputation_rank
    } else {
        0
    });
    writer.write_u32_le(proto.max_count);
    writer.write_u32_le(proto.stackable);
    writer.write_u32_le(proto.container_slots);
    for stat in &proto.stats {
        writer.write_u32_le(stat.stat_type);
        writer.write_u32_le(stat.value as u32);
    }
    for damage in &proto.damages {
        writer.write_f32_le(damage.min);
        writer.write_f32_le(damage.max);
        writer.write_u32_le(damage.damage_type);
    }
    writer.write_u32_le(proto.armor as u32);
    writer.write_u32_le(proto.holy_res as u32);
    writer.write_u32_le(proto.fire_res as u32);
    writer.write_u32_le(proto.nature_res as u32);
    writer.write_u32_le(proto.frost_res as u32);
    writer.write_u32_le(proto.shadow_res as u32);
    writer.write_u32_le(proto.arcane_res as u32);
    writer.write_u32_le(proto.delay);
    writer.write_u32_le(proto.ammo_type);
    writer.write_f32_le(proto.ranged_mod_range);

    for item_spell in &proto.spells {
        if let Some(spell) = spells.get(&item_spell.spell_id) {
            writer.write_u32_le(item_spell.spell_id);
            writer.write_u32_le(item_spell.trigger);
            writer.write_u32_le(item_spell.charges as u32);
            if item_spell.cooldown >= 0 || item_spell.category_cooldown >= 0 {
                writer.write_u32_le(item_spell.cooldown as u32);
                writer.write_u32_le(item_spell.category);
                writer.write_u32_le(item_spell.category_cooldown as u32);
            } else {
                writer.write_u32_le(spell.recovery_time);
                writer.write_u32_le(spell.category);
                writer.write_u32_le(spell.category_recovery_time);
            }
        } else {
            writer.write_u32_le(0);
            writer.write_u32_le(0);
            writer.write_u32_le(0);
            writer.write_u32_le(u32::MAX);
            writer.write_u32_le(0);
            writer.write_u32_le(u32::MAX);
        }
    }

    writer.write_u32_le(proto.bonding);
    writer.write_cstring(description);
    writer.write_u32_le(proto.page_text);
    writer.write_u32_le(proto.language_id);
    writer.write_u32_le(proto.page_material);
    writer.write_u32_le(proto.start_quest);
    writer.write_u32_le(proto.lock_id);
    writer.write_u32_le(proto.material as u32);
    writer.write_u32_le(proto.sheath);
    writer.write_u32_le(proto.random_property);
    writer.write_u32_le(proto.block);
    writer.write_u32_le(proto.item_set);
    writer.write_u32_le(proto.max_durability);
    writer.write_u32_le(proto.area);
    writer.write_u32_le(proto.map as u32);
    writer.write_u32_le(proto.bag_family as u32);
    finish(opcode_id::SMSG_ITEM_QUERY_SINGLE_RESPONSE, writer)
}

/// NPC-text-update packet at build 5875. The client caches npc texts and
/// withholds the gossip-show update until this reply arrives, so every
/// query is answered: an unknown text id (or an option whose broadcast
/// text is missing) sends the default block. Texts use the enUS
/// broadcast store with the oracle's gender fallback; no session locale
/// applies (the 1.12.1 data has no per-locale broadcast variant).
#[must_use]
pub fn build_npc_text_update(
    text_id: u32,
    npc_text: Option<&NpcText>,
    broadcast_texts: &BroadcastTextMap,
) -> WorldPacket {
    fn write_default(writer: &mut PacketWriter) {
        writer.write_f32_le(0.0);
        writer.write_cstring("Greetings $N");
        writer.write_cstring("Greetings $N");
        for _ in 0..7 {
            writer.write_u32_le(0);
        }
    }

    let mut writer = PacketWriter::new();
    writer.write_u32_le(text_id);
    let Some(npc_text) = npc_text else {
        for _ in 0..8 {
            write_default(&mut writer);
        }
        return finish(opcode_id::SMSG_NPC_TEXT_UPDATE, writer);
    };
    for option in &npc_text.options {
        let Some(bct) = broadcast_texts.get(&option.broadcast_text_id) else {
            write_default(&mut writer);
            continue;
        };
        writer.write_f32_le(option.probability);
        let male = if bct.male_text.is_empty() {
            &bct.female_text
        } else {
            &bct.male_text
        };
        let female = if bct.female_text.is_empty() {
            &bct.male_text
        } else {
            &bct.female_text
        };
        writer.write_cstring(male);
        writer.write_cstring(female);
        writer.write_u32_le(bct.language_id);
        for i in 0..3 {
            writer.write_u32_le(bct.emote_delays[i]);
            writer.write_u32_le(bct.emote_ids[i]);
        }
    }
    finish(opcode_id::SMSG_NPC_TEXT_UPDATE, writer)
}

/// Query-time reply at build 5875: the server unix time
/// (`QueryHandler.cpp` `SendQueryTimeResponse`). Every query is answered.
#[must_use]
pub fn build_query_time_response(now: u32) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(now);
    finish(opcode_id::SMSG_QUERY_TIME_RESPONSE, writer)
}

/// Page-text reply at build 5875: one packet per chain page. There is no
/// page-text store in this tree yet, so every page misses exactly like the
/// oracle's missing-`PageText` arm (`"Item page missing."` + next 0,
/// `QueryHandler.cpp` `HandlePageTextQueryOpcode`). Loading the page-text
/// content (plus its `locales_page_text` row) is a data-lane follow-up.
#[must_use]
pub fn build_page_text_missing(page_id: u32) -> WorldPacket {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(page_id);
    writer.write_cstring("Item page missing.");
    writer.write_u32_le(0);
    finish(opcode_id::SMSG_PAGE_TEXT_QUERY_RESPONSE, writer)
}

/// Item-name reply at build 5875: the entry plus the locale-or-base name
/// (`ItemHandler.cpp` `HandleItemNameQueryOpcode`: silent when the
/// prototype is missing, `InventoryType` stays `[-ZERO]`-omitted).
#[must_use]
pub fn build_item_name_response(
    proto: Option<&ItemPrototype>,
    locale: u8,
    localized: Option<&ItemLocale>,
) -> Option<WorldPacket> {
    let proto = proto?;
    let name = localized.map_or(proto.name.as_str(), |loc| {
        localized_name(locale, &loc.names, &proto.name)
    });
    let mut writer = PacketWriter::new();
    writer.write_u32_le(proto.item_id);
    writer.write_cstring(name);
    Some(finish(opcode_id::SMSG_ITEM_NAME_QUERY_RESPONSE, writer))
}

/// Corpse-query reply at build 5875: `0` when the player has no
/// resurrectable corpse, else `1`, the display map (the dungeon
/// ghost-entrance map for a cross-map corpse), the display position, and
/// the corpse's own map. The ghost client polls this to place the corpse
/// marker and to offer reclaim near the body, so every query is answered.
#[must_use]
pub fn build_corpse_query_response(hit: Option<(i32, f32, f32, f32, u32)>) -> WorldPacket {
    let mut writer = PacketWriter::new();
    match hit {
        None => {
            writer.write_u8(0);
        }
        Some((display_map, x, y, z, corpse_map)) => {
            writer.write_u8(1);
            #[allow(clippy::cast_sign_loss)] // wire i32, bit-identical
            writer.write_u32_le(display_map as u32);
            writer.write_f32_le(x);
            writer.write_f32_le(y);
            writer.write_f32_le(z);
            writer.write_u32_le(corpse_map);
        }
    }
    finish(opcode_id::MSG_CORPSE_QUERY, writer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_query_response_matches_5875_shape() {
        let row = NameQueryRow {
            name: "Groktar".to_string(),
            race: 2,
            gender: 0,
            class: 1,
        };
        let packet = build_name_query_response(2, &row);
        assert_eq!(packet.opcode(), opcode_id::SMSG_NAME_QUERY_RESPONSE);

        let mut expected = Vec::new();
        expected.extend_from_slice(&2u64.to_le_bytes());
        expected.extend_from_slice(b"Groktar\0\0");
        expected.extend_from_slice(&2u32.to_le_bytes());
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&1u32.to_le_bytes());
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn corpse_query_response_matches_5875_shape() {
        let packet = build_corpse_query_response(None);
        assert_eq!(packet.opcode(), opcode_id::MSG_CORPSE_QUERY);
        assert_eq!(packet.body(), [0u8].as_slice());

        let packet = build_corpse_query_response(Some((0, -8949.95, -132.493, 83.5312, 36)));
        assert_eq!(packet.opcode(), opcode_id::MSG_CORPSE_QUERY);
        let mut expected = vec![1u8];
        expected.extend_from_slice(&0i32.to_le_bytes());
        expected.extend_from_slice(&(-8949.95f32).to_le_bytes());
        expected.extend_from_slice(&(-132.493f32).to_le_bytes());
        expected.extend_from_slice(&83.5312f32.to_le_bytes());
        expected.extend_from_slice(&36u32.to_le_bytes());
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn creature_query_response_matches_5875_shape() {
        let info = CreatureInfo {
            name: "Mottled Boar".to_string(),
            subname: "Boar".to_string(),
            static_flags1: 0x0021_0010,
            static_flags2: 0x0000_0008,
            creature_type: 1,
            pet_family: 5,
            rank: 1,
            pet_spell_list_id: 9,
            display_id: [123, 456, 0, 0],
            civilian: true,
            racial_leader: true,
            ..CreatureInfo::default()
        };

        let packet = build_creature_query_response(3098, Some(&info), 0, None);
        assert_eq!(packet.opcode(), opcode_id::SMSG_CREATURE_QUERY_RESPONSE);

        let mut expected = Vec::new();
        expected.extend_from_slice(&3098u32.to_le_bytes());
        expected.extend_from_slice(b"Mottled Boar\0\0\0\0Boar\0");
        expected.extend_from_slice(&0x47u32.to_le_bytes());
        expected.extend_from_slice(&1u32.to_le_bytes());
        expected.extend_from_slice(&5u32.to_le_bytes());
        expected.extend_from_slice(&1u32.to_le_bytes());
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&9u32.to_le_bytes());
        expected.extend_from_slice(&123u32.to_le_bytes());
        expected.extend_from_slice(&[1, 1]);
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn gameobject_query_response_matches_5875_shape() {
        let mut data = [0; 24];
        data[0] = -1;
        data[1] = 2;
        data[23] = 24;
        let info = GameObjectInfo {
            go_type: 3,
            display_id: 259,
            name: "Battered Chest".to_string(),
            icon: "ICON".to_string(),
            data,
            ..GameObjectInfo::default()
        };

        let packet = build_gameobject_query_response(2843, Some(&info), 0, None);
        assert_eq!(packet.opcode(), opcode_id::SMSG_GAMEOBJECT_QUERY_RESPONSE);

        let mut expected = Vec::new();
        expected.extend_from_slice(&2843u32.to_le_bytes());
        expected.extend_from_slice(&3u32.to_le_bytes());
        expected.extend_from_slice(&259u32.to_le_bytes());
        expected.extend_from_slice(b"Battered Chest\0\0\0\0ICON\0");
        expected.extend_from_slice(&u32::MAX.to_le_bytes());
        expected.extend_from_slice(&2u32.to_le_bytes());
        expected.extend_from_slice(&[0; 21 * 4]);
        expected.extend_from_slice(&24u32.to_le_bytes());
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn item_query_response_matches_5875_shape() {
        use mangos_world_data::item_prototype::{ItemDamage, ItemSpell, ItemStat};

        let mut proto = ItemPrototype {
            item_id: 6948,
            class: 15,
            subclass: 1,
            name: "Hearthstone".to_string(),
            description: "Returns you home.".to_string(),
            display_id: 6418,
            quality: 1,
            flags: 0x8,
            allowable_class: u32::MAX,
            allowable_race: u32::MAX,
            armor: -3,
            delay: 2000,
            ranged_mod_range: 15.0,
            bonding: 1,
            material: -1,
            block: 7,
            max_durability: 42,
            discovered: true,
            ..ItemPrototype::default()
        };
        proto.stats[0] = ItemStat {
            stat_type: 4,
            value: -2,
        };
        proto.damages[0] = ItemDamage {
            min: 1.5,
            max: 3.5,
            damage_type: 2,
        };
        proto.spells[0] = ItemSpell {
            spell_id: 8690,
            charges: -1,
            cooldown: -1,
            category: 44,
            category_cooldown: -1,
            ..ItemSpell::default()
        };
        proto.spells[1] = ItemSpell {
            spell_id: 123,
            trigger: 1,
            charges: 2,
            cooldown: 500,
            category: 9,
            category_cooldown: 600,
            ..ItemSpell::default()
        };
        proto.spells[2] = ItemSpell {
            spell_id: 999,
            ..ItemSpell::default()
        };

        let mut spells = HashMap::new();
        spells.insert(
            8690,
            SpellEntry {
                id: 8690,
                category: 45,
                recovery_time: 3_600_000,
                category_recovery_time: 7000,
                ..SpellEntry::default()
            },
        );
        spells.insert(
            123,
            SpellEntry {
                id: 123,
                category: 10,
                recovery_time: 8000,
                category_recovery_time: 9000,
                ..SpellEntry::default()
            },
        );

        let packet = build_item_query_response(6948, Some(&proto), false, &spells, 0, None);
        assert_eq!(packet.opcode(), opcode_id::SMSG_ITEM_QUERY_SINGLE_RESPONSE);
        let body = packet.body();
        assert_eq!(body.len(), 485);
        let word = |offset: usize| u32::from_le_bytes(body[offset..offset + 4].try_into().unwrap());
        assert_eq!(word(0), 6948);
        assert_eq!(word(4), 15);
        assert_eq!(word(8), 1);
        assert_eq!(&body[12..27], b"Hearthstone\0\0\0\0");
        assert_eq!(word(27), 6418);
        assert_eq!(word(107), 4);
        assert_eq!(word(111), (-2i32) as u32);
        assert_eq!(word(287), 8690);
        assert_eq!(word(295), (-1i32) as u32);
        assert_eq!(word(299), 3_600_000); // Spell.dbc fallback
        assert_eq!(word(303), 45);
        assert_eq!(word(307), 7000);
        assert_eq!(word(311), 123);
        assert_eq!(word(323), 500); // item_template cooldown wins
        assert_eq!(word(327), 9);
        assert_eq!(word(331), 600);
        assert_eq!(word(335), 0); // missing spell slot
        assert_eq!(word(347), u32::MAX);
        assert_eq!(word(407), 1); // bonding
        assert_eq!(word(449), u32::MAX); // material -1
        assert_eq!(word(461), 7); // block
        assert_eq!(word(469), 42); // max durability
    }

    #[test]
    fn missing_templates_send_only_the_not_found_entry() {
        let creature = build_creature_query_response(0x4d, None, 0, None);
        assert_eq!(creature.body(), (0x4du32 | 0x8000_0000).to_le_bytes());

        let gameobject = build_gameobject_query_response(0x58, None, 0, None);
        assert_eq!(gameobject.body(), (0x58u32 | 0x8000_0000).to_le_bytes());

        let undiscovered = ItemPrototype {
            item_id: 0x59,
            ..ItemPrototype::default()
        };
        let item =
            build_item_query_response(0x59, Some(&undiscovered), false, &HashMap::new(), 0, None);
        assert_eq!(item.body(), (0x59u32 | 0x8000_0000).to_le_bytes());
    }

    #[test]
    fn npc_text_update_unknown_text_sends_eight_default_blocks() {
        let packet = build_npc_text_update(4937, None, &BroadcastTextMap::new());
        let body = packet.body();
        // text id + 8 * (f32 + "Greetings $N\0" * 2 + 7 * u32)
        assert_eq!(body.len(), 4 + 8 * (4 + 13 + 13 + 28));
        assert_eq!(&body[0..4], 4937u32.to_le_bytes());
        assert_eq!(&body[4..8], 0.0f32.to_le_bytes());
        assert_eq!(&body[8..21], b"Greetings $N\0");
        assert_eq!(&body[21..34], b"Greetings $N\0");
        assert!(body[34..62].iter().all(|b| *b == 0));
    }

    #[test]
    fn npc_text_update_option_uses_broadcast_text_with_gender_fallback() {
        use mangos_scripts_engine::{BroadcastText, NpcTextOption};

        let mut broadcast_texts = BroadcastTextMap::new();
        broadcast_texts.insert(
            42,
            BroadcastText {
                entry: 42,
                male_text: "Hello $N".to_string(),
                female_text: String::new(),
                chat_type: 0,
                sound_id: 0,
                language_id: 7,
                emote_ids: [4, 5, 6],
                emote_delays: [1, 2, 3],
            },
        );
        let mut npc_text = NpcText::default();
        npc_text.options[0] = NpcTextOption {
            probability: 0.5,
            broadcast_text_id: 42,
        };

        let packet = build_npc_text_update(9, Some(&npc_text), &broadcast_texts);
        let body = packet.body();
        let mut expected = Vec::new();
        expected.extend_from_slice(&9u32.to_le_bytes());
        expected.extend_from_slice(&0.5f32.to_le_bytes());
        expected.extend_from_slice(b"Hello $N\0");
        // empty female text falls back to the male text
        expected.extend_from_slice(b"Hello $N\0");
        for word in [7u32, 1, 4, 2, 5, 3, 6] {
            expected.extend_from_slice(&word.to_le_bytes());
        }
        assert_eq!(&body[..expected.len()], expected.as_slice());
        // the remaining 7 options are fork default blocks
        assert_eq!(body.len(), expected.len() + 7 * (4 + 13 + 13 + 28));
    }

    #[test]
    fn query_time_page_text_and_item_name_shapes() {
        let packet = build_query_time_response(1_700_000_000);
        assert_eq!(packet.opcode(), opcode_id::SMSG_QUERY_TIME_RESPONSE);
        assert_eq!(packet.body(), 1_700_000_000u32.to_le_bytes());

        let packet = build_page_text_missing(123);
        assert_eq!(packet.opcode(), opcode_id::SMSG_PAGE_TEXT_QUERY_RESPONSE);
        let mut expected = Vec::new();
        expected.extend_from_slice(&123u32.to_le_bytes());
        expected.extend_from_slice(b"Item page missing.\0");
        expected.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(packet.body(), expected.as_slice());

        assert!(build_item_name_response(None, 0, None).is_none());
        let proto = ItemPrototype {
            item_id: 2589,
            name: "Linen".to_string(),
            ..ItemPrototype::default()
        };
        let packet = build_item_name_response(Some(&proto), 0, None).expect("reply");
        assert_eq!(packet.opcode(), opcode_id::SMSG_ITEM_NAME_QUERY_RESPONSE);
        let mut expected = Vec::new();
        expected.extend_from_slice(&2589u32.to_le_bytes());
        expected.extend_from_slice(b"Linen\0");
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn locale_slots_replace_base_text() {
        use mangos_world_data::locales::{CreatureLocale, GameObjectLocale, ItemLocale};
        use std::collections::HashMap;

        let info = CreatureInfo {
            name: "Mottled Boar".to_string(),
            subname: "Boar".to_string(),
            ..CreatureInfo::default()
        };
        let mut loc = CreatureLocale::default();
        loc.names[2] = Some("Sanglier tacheté".to_string());
        // locale 0 ignores even present slots
        let packet = build_creature_query_response(3098, Some(&info), 0, Some(&loc));
        assert!(packet.body().windows(12).any(|w| w == b"Mottled Boar"));
        // locale 3 (slot 2) selects the localized name; the subname slot
        // is empty so the base subname stays
        let packet = build_creature_query_response(3098, Some(&info), 3, Some(&loc));
        let body = packet.body();
        let needle = "Sanglier tacheté".as_bytes();
        assert!(body.windows(needle.len()).any(|w| w == needle));
        assert!(body.windows(4).any(|w| w == b"Boar"));
        // locale without a row falls back to base text
        let packet = build_creature_query_response(3098, Some(&info), 3, None);
        assert!(packet.body().windows(12).any(|w| w == b"Mottled Boar"));

        let go = GameObjectInfo {
            name: "Battered Chest".to_string(),
            ..GameObjectInfo::default()
        };
        let mut go_loc = GameObjectLocale::default();
        go_loc.names[0] = Some("Coffre cabossé".to_string());
        let packet = build_gameobject_query_response(2843, Some(&go), 1, Some(&go_loc));
        assert!(
            packet
                .body()
                .windows(15)
                .any(|w| w == "Coffre cabossé".as_bytes())
        );

        let proto = ItemPrototype {
            item_id: 6948,
            name: "Hearthstone".to_string(),
            description: "Returns you home.".to_string(),
            discovered: true,
            ..ItemPrototype::default()
        };
        let mut item_loc = ItemLocale::default();
        item_loc.names[4] = Some("Pierre de foyer".to_string());
        item_loc.descriptions[4] = Some("Vous renvoie chez vous.".to_string());
        let packet = build_item_query_response(
            6948,
            Some(&proto),
            false,
            &HashMap::new(),
            5,
            Some(&item_loc),
        );
        let body = packet.body();
        for needle in ["Pierre de foyer", "Vous renvoie chez vous."] {
            let needle = needle.as_bytes();
            assert!(body.windows(needle.len()).any(|w| w == needle));
        }
        // undiscovered + no privilege still hides, locale or not
        let hidden = ItemPrototype {
            discovered: false,
            ..ItemPrototype::default()
        };
        let packet =
            build_item_query_response(1, Some(&hidden), false, &HashMap::new(), 5, Some(&item_loc));
        assert_eq!(packet.body(), (1u32 | 0x8000_0000).to_le_bytes());
    }
}
