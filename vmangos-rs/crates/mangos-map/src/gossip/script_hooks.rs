//! Creature/GO gossip and quest script dispatch plus script arms.

#![allow(
    clippy::unreadable_literal,
    clippy::excessive_precision,
    clippy::too_many_lines,
    clippy::unused_self,
    clippy::unnecessary_wraps,
    clippy::match_same_arms,
    clippy::match_single_binding
)]

#[allow(clippy::wildcard_imports)]
use super::*;

impl Map {
    /// `pGossipHello` dispatch: `Some(menu)` when a
    /// script handles the interaction.
    pub fn gossip_script_on_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        match self.gossip_script_name(npc)?.as_str() {
            "npc_res_fixes" => Some(self.res_fixer_on_gossip_hello(player)),
            "npc_klinfran" => self.npc_klinfran_gossip_hello(player, npc),
            "npc_joseph_redpath" => self.npc_joseph_redpath_gossip_hello(player, npc),
            "npc_dying_archaeologist" => self.npc_dying_archaeologist_gossip_hello(player, npc),
            "npc_squire_rowe" => self.npc_squire_rowe_gossip_hello(player, npc),
            "npc_reginald_windsor" => self.npc_reginald_windsor_gossip_hello(player, npc),
            "npc_mikhail" => self.npc_mikhail_gossip_hello(player, npc),
            "npc_mistress_nagmara" => self.npc_mistress_nagmara_gossip_hello(player, npc),
            "boss_vaelastrasz" => self.boss_vael_gossip_hello(player, npc),
            "npc_blastmaster_emi_shortfuse" => {
                self.npc_blastmaster_emi_shortfuse_gossip_hello(player, npc)
            }
            "mob_craftsman_omarion" => self.npc_master_craftsman_omarion_gossip_hello(player, npc),
            "npc_knot_thimblejack" => self.npc_knot_thimblejack_gossip_hello(player, npc),
            "boss_kromcrush" => self.boss_kromcrush_gossip_hello(player, npc),
            "npc_sergeant_bly" => self.npc_sergeant_bly_gossip_hello(player, npc),
            "npc_disciple_of_naralex" => self.npc_disciple_of_naralex_gossip_hello(player, npc),
            "npc_weegli_blastfuse" => self.npc_weegli_blastfuse_gossip_hello(player, npc),
            "npc_threshwackonator" => self.npc_threshwackonator_gossip_hello(player, npc),
            "npc_lady_jaina_proudmoore" => self.npc_lady_jaina_proudmoore_gossip_hello(player, npc),
            "npc_screecher_spirit" => self.npc_screecher_spirit_gossip_hello(player, npc),
            "npc_plucky_johnson" => self.plucky_johnson_gossip_hello(player, npc),
            "npc_simone_the_inconspicuous" => {
                self.simone_the_inconspicuous_gossip_hello(player, npc)
            }
            "npc_Krug_SkullSplit" => self.krug_skullsplit_gossip_hello(player, npc),
            "npc_kwee_peddlefeet" => self.npc_kwee_peddlefeet_gossip_hello(player, npc),
            "npc_argent_emissary" => self.npc_argent_emissary_gossip_hello(player, npc),
            "npc_spirit_guide" => Some(self.npc_spirit_guide_gossip_hello(player, npc)),
            "npc_AV_blood_collector" => self.npc_av_blood_collector_gossip_hello(player, npc),
            "npc_AQwar_collector" => self.npc_aqwar_collector_gossip_hello(player, npc),
            "custom_teleport_npc" => self.teleport_npc_gossip_hello(player, npc),
            "custom_enchant_npc" => self.enchant_npc_gossip_hello(player, npc),
            "custom_professions_npc" => self.profession_npc_gossip_hello(player, npc),
            "custom_premade_gear_npc" => self.premade_gear_npc_gossip_hello(player, npc),
            "custom_premade_spec_npc" => self.premade_spec_npc_gossip_hello(player, npc),
            _ => None,
        }
    }

    /// `pGossipSelect` dispatch: `Some(outcome)`
    /// when a script handles the selection.
    pub fn gossip_script_on_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        match self.gossip_script_name(npc)?.as_str() {
            "npc_res_fixes" => Some(self.res_fixer_on_gossip_select(player, sender, action)),
            "npc_klinfran" => self.npc_klinfran_gossip_select(player, npc, sender, action),
            "npc_squire_rowe" => self.npc_squire_rowe_gossip_select(player, npc, sender, action),
            "npc_reginald_windsor" => {
                self.npc_reginald_windsor_gossip_select(player, npc, sender, action)
            }
            "npc_mistress_nagmara" => {
                self.npc_mistress_nagmara_gossip_select(player, npc, sender, action)
            }
            "boss_vaelastrasz" => self.boss_vael_gossip_select(player, npc, sender, action),
            "npc_blastmaster_emi_shortfuse" => {
                self.npc_blastmaster_emi_shortfuse_gossip_select(player, npc, sender, action)
            }
            "mob_craftsman_omarion" => {
                self.npc_master_craftsman_omarion_gossip_select(player, npc, sender, action)
            }
            "npc_knot_thimblejack" => {
                self.npc_knot_thimblejack_gossip_select(player, npc, sender, action)
            }
            "boss_kromcrush" => self.boss_kromcrush_gossip_select(player, npc, sender, action),
            "npc_sergeant_bly" => self.npc_sergeant_bly_gossip_select(player, npc, sender, action),
            "npc_disciple_of_naralex" => {
                self.npc_disciple_of_naralex_gossip_select(player, npc, sender, action)
            }
            "npc_weegli_blastfuse" => {
                self.npc_weegli_blastfuse_gossip_select(player, npc, sender, action)
            }
            "npc_threshwackonator" => {
                self.npc_threshwackonator_gossip_select(player, npc, sender, action)
            }
            "npc_lady_jaina_proudmoore" => {
                self.npc_lady_jaina_proudmoore_gossip_select(player, npc, sender, action)
            }
            "npc_plucky_johnson" => self.plucky_johnson_gossip_select(player, npc, sender, action),
            "npc_simone_the_inconspicuous" => {
                self.simone_the_inconspicuous_gossip_select(player, npc, sender, action)
            }
            "npc_Krug_SkullSplit" => {
                self.krug_skullsplit_gossip_select(player, npc, sender, action)
            }
            "npc_AV_blood_collector" => {
                Some(self.npc_av_blood_collector_gossip_select(player, npc, sender, action))
            }
            "npc_argent_emissary" => {
                self.npc_argent_emissary_gossip_select(player, npc, sender, action)
            }
            "custom_teleport_npc" => self.teleport_npc_gossip_select(player, npc, sender, action),
            "custom_enchant_npc" => self.enchant_npc_gossip_select(player, npc, sender, action),
            "custom_professions_npc" => {
                self.profession_npc_gossip_select(player, npc, sender, action)
            }
            "custom_premade_gear_npc" => {
                self.premade_gear_npc_gossip_select(player, npc, sender, action)
            }
            "custom_premade_spec_npc" => {
                self.premade_spec_npc_gossip_select(player, npc, sender, action)
            }
            _ => None,
        }
    }

    /// Quest-accept dispatch (after add-quest succeeds).
    pub fn quest_script_on_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        let Some(name) = self.gossip_script_name(npc) else {
            return;
        };
        match name.as_str() {
            "npc_professor_phizzlethorpe" => {
                self.npc_professor_phizzlethorpe_quest_accept(player, npc, quest_id);
            }
            "npc_shakes_o_breen" => self.npc_shakes_o_breen_quest_accept(player, npc, quest_id),
            "npc_kinelory" => self.npc_kinelory_quest_accept(player, npc, quest_id),
            "npc_grark_lorkrub" => self.npc_grark_lorkrub_quest_accept(player, npc, quest_id),
            "npc_eris_havenfire" => self.npc_eris_havenfire_quest_accept(player, npc, quest_id),
            "npc_rinji" => self.npc_rinji_quest_accept(player, npc, quest_id),
            "npc_miran" => self.npc_miran_quest_accept(player, npc, quest_id),
            "npc_corporal_keeshan" => self.npc_corporal_keeshan_quest_accept(player, npc, quest_id),
            "npc_dying_archaeologist" => {
                self.npc_dying_archaeologist_quest_accept(player, npc, quest_id);
            }
            "npc_deathstalker_erland" => {
                self.npc_deathstalker_erland_quest_accept(player, npc, quest_id);
            }
            "npc_reginald_windsor" => self.npc_reginald_windsor_quest_accept(player, npc, quest_id),
            "npc_bartleby" => self.npc_bartleby_quest_accept(player, npc, quest_id),
            "npc_dashel_stonefist" => self.npc_dashel_stonefist_quest_accept(player, npc, quest_id),
            "npc_galen_goodward" => self.npc_galen_goodward_quest_accept(player, npc, quest_id),
            "npc_daphne_stilwell" => self.npc_daphne_stilwell_quest_accept(player, npc, quest_id),
            "npc_mikhail" => self.npc_mikhail_quest_accept(player, npc, quest_id),
            "boss_vaelastrasz" => self.vaelastrasz_quest_accept(player, npc, quest_id),
            "npc_marshal_windsor" => self.npc_marshal_windsor_quest_accept(player, npc, quest_id),
            "npc_kernobee" => self.npc_kernobee_quest_accept(player, npc, quest_id),
            "npc_ruul_snowhoof" => self.npc_ruul_snowhoof_quest_accept(player, npc, quest_id),
            "npc_torek" => self.npc_torek_quest_accept(player, npc, quest_id),
            "npc_feero_ironhand" => self.npc_feero_ironhand_quest_accept(player, npc, quest_id),
            "npc_kerlonian" => self.npc_kerlonian_quest_accept(player, npc, quest_id),
            "npc_prospector_remtravel" => {
                self.npc_prospector_remtravel_quest_accept(player, npc, quest_id);
            }
            "npc_therylune" => self.npc_therylune_quest_accept(player, npc, quest_id),
            "npc_volcor" => self.npc_volcor_quest_accept(player, npc, quest_id),
            "npc_melizza_brimbuzzle" => {
                self.npc_melizza_brimbuzzle_quest_accept(player, npc, quest_id);
            }
            "npc_dalinda_malem" => self.npc_dalinda_malem_quest_accept(player, npc, quest_id),
            "npc_cork_gizelton" => self.npc_cork_gizelton_quest_accept(player, npc, quest_id),
            "npc_rigger_gizelton" => self.npc_rigger_gizelton_quest_accept(player, npc, quest_id),
            "celebras_spirit" => self.celebras_spirit_quest_accept(player, npc, quest_id),
            "npc_stinky_ignatz" => self.npc_stinky_ignatz_quest_accept(player, npc, quest_id),
            "npc_captured_arkonarin" => {
                self.npc_captured_arkonarin_quest_accept(player, npc, quest_id);
            }
            "npc_arei" => self.npc_arei_quest_accept(player, npc, quest_id),
            "npc_shay_leafrunner" => self.npc_shay_leafrunner_quest_accept(player, npc, quest_id),
            "npc_kindal_moonweaver" => {
                self.npc_kindal_moonweaver_quest_accept(player, npc, quest_id);
            }
            "npc_keeper_remulos" => self.keeper_remulos_quest_accept(player, npc, quest_id),
            "npc_piznik" => self.piznik_quest_accept(player, npc, quest_id),
            "npc_tooga" => self.tooga_quest_accept(player, npc, quest_id),
            "npc_mist" => self.mist_quest_accept(player, npc, quest_id),
            "npc_gilthares" => self.gilthares_quest_accept(player, npc, quest_id),
            "npc_wizzlecranks_shredder" => {
                self.wizzlecranks_shredder_quest_accept(player, npc, quest_id);
            }
            "npc_belnistrasz" => self.belnistrasz_quest_accept(player, npc, quest_id),
            "npc_willix_the_importer" => {
                self.willix_the_importer_quest_accept(player, npc, quest_id);
            }
            "npc_lakota_windsong" => self.lakota_windsong_quest_accept(player, npc, quest_id),
            "npc_paoka_swiftmountain" => {
                self.paoka_swiftmountain_quest_accept(player, npc, quest_id);
            }
            "npc_ame01" => self.ame01_quest_accept(player, npc, quest_id),
            "npc_ringo" => self.ringo_quest_accept(player, npc, quest_id),
            "npc_doctor" => self.npc_doctor_quest_accept(player, npc, quest_id),
            _ => {}
        }
        let _ = (player, npc, quest_id);
    }

    /// Quest-rewarded dispatch (at the end of reward-quest).
    /// Returns the oracle `pQuestRewardedNPC` value: true suppresses
    /// the `quest_end_scripts` run (`Player::RewardQuest`), false lets
    /// the `CompleteScript` DB script take over.
    pub fn quest_script_on_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        let Some(name) = self.gossip_script_name(npc) else {
            return false;
        };
        match name.as_str() {
            "npc_AV_blood_collector" => {
                self.npc_av_blood_collector_quest_rewarded(player, npc, quest_id)
            }
            "npc_AV_troops_chief" => self.npc_av_troops_chief_quest_rewarded(player, npc, quest_id),
            "npc_sirra_vonindi" => self.npc_sirra_vonindi_quest_rewarded(player, npc, quest_id),
            "npc_witch_doctor_unbagwa" => {
                self.npc_witch_doctor_unbagwa_quest_rewarded(player, npc, quest_id)
            }
            "npc_mistress_nagmara" => {
                self.npc_mistress_nagmara_quest_rewarded(player, npc, quest_id)
            }
            "npc_rocknot" => self.npc_rocknot_quest_rewarded(player, npc, quest_id),
            "npc_knot_thimblejack" => {
                self.npc_knot_thimblejack_quest_rewarded(player, npc, quest_id)
            }
            "npc_terenthis" => self.npc_terenthis_quest_rewarded(player, npc, quest_id),
            "npc_archmage_tervosh" => {
                self.npc_archmage_tervosh_quest_rewarded(player, npc, quest_id)
            }
            "npc_yehkinya" => self.yehkinya_quest_rewarded(player, npc, quest_id),
            "npc_treshala_fallowbrook" => {
                self.treshala_fallowbrook_quest_rewarded(player, npc, quest_id)
            }
            "npc_Geologist_Larksbane" => {
                self.geologist_larksbane_quest_rewarded(player, npc, quest_id)
            }
            "npc_riggle_bassbait" => self.npc_riggle_bassbait_quest_rewarded(player, npc, quest_id),
            "npc_kwee_peddlefeet" => self.npc_kwee_peddlefeet_quest_rewarded(player, npc, quest_id),
            "npc_AQwar_collector" => self.npc_aqwar_collector_quest_rewarded(player, npc, quest_id),
            _ => false,
        }
    }

    /// `GossipHello_npc_res_fixer`: one chat item
    /// (broadcast text 8995), menu text 6440.
    /// `GossipHello_npc_spirit_guide`: the player
    /// self-casts `SPELL_WAITING_TO_RESURRECT` 2584
    /// (opt-in for the 30 s spirit-heal wave). The
    /// sends no menu (unhandled); the
    /// default-text empty menu is the host's
    /// closest shape (klinfran precedent).
    fn npc_spirit_guide_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> GossipMenuData {
        let _ = self.cast_spell(
            player,
            2584,
            crate::spells::CastTarget::SelfCast,
            crate::spells::CastOptions {
                triggered: true,
                skip_known: true,
                ..Default::default()
            },
        );
        GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: vec![],
        }
    }

    fn res_fixer_on_gossip_hello(&mut self, player: ObjectGuid) -> GossipMenuData {
        GossipMenuData {
            text_id: 6440,
            items: vec![GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(8995, player),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF + 1,
            }],
        }
    }

    /// `GossipSelect_npc_res_fixer`: remove the
    /// race resurrection sickness aura, repair all
    /// durability free, close. Any other action
    /// also returns handled.
    fn res_fixer_on_gossip_select(
        &mut self,
        player: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> GossipSelectOutcome {
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            let race = self.unit_base(player).map_or(0, |u| u32::from(u.race()));
            let spell_id = self
                .stores
                .player_infos
                .res_sickness_spell_id(race)
                .unwrap_or(SPELL_PASSIVE_RESURRECTION_SICKNESS);
            self.remove_auras_due_to_spell(player, spell_id);
            self.durability_repair_all(player);
        }
        GossipSelectOutcome::Close
    }

    /// `Player::DurabilityRepairAll` subset: every
    /// inventory item with a max durability is
    /// restored to full (no cost handling — the
    /// res fixer passes 0 discount/free).
    fn durability_repair_all(&mut self, player: ObjectGuid) {
        let entries: Vec<u32> = self
            .player(player)
            .map(|p| {
                p.deferred
                    .inventory
                    .iter()
                    .map(|inv| inv.item.item_id)
                    .collect()
            })
            .unwrap_or_default();
        let fixes: Vec<u32> = entries
            .iter()
            .map(|entry| {
                self.stores
                    .item_prototypes
                    .get(*entry)
                    .map_or(0, |p| p.max_durability)
            })
            .collect();
        if let Some(p) = self.player_mut(player) {
            for (inv, max) in p.deferred.inventory.iter_mut().zip(fixes) {
                if max > 0 {
                    inv.item.durability = u16::try_from(max).unwrap_or(u16::MAX);
                }
            }
        }
    }

    /// Keeps `CastTarget` referenced for lanes that
    /// cast from gossip selects.
    #[allow(dead_code)]
    fn _cast_target_use(_: CastTarget) {}

    // ---- gq_ek_a ----
    /// `QuestAccept_npc_professor_phizzlethorpe`
    /// (`arathi_highlands.cpp:102-113`): quest 665 (Sunken Treasure) sets
    /// faction 113, says text 845, then starts the escort (instant respawn).
    fn npc_professor_phizzlethorpe_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_SUNKEN_TREASURE: u32 = 665;
        const SAY_PROGRESS_1: i32 = 845;
        // `FACTION_ESCORT_N_NEUTRAL_PASSIVE` (`arathi_highlands.cpp:106`).
        const FACTION_ESCORT_N_NEUTRAL_PASSIVE: u32 = 113;
        if quest_id == QUEST_SUNKEN_TREASURE {
            self.set_faction_template_id(npc, FACTION_ESCORT_N_NEUTRAL_PASSIVE);
            self.do_script_text(SAY_PROGRESS_1, npc, Some(player), -1);
            self.escort_start(npc, false, Some(player), quest_id, true, false);
        }
    }

    /// `QuestAccept_npc_shakes_o_breen`: quest
    /// 667 (Death from Below) monster-yells, then starts the paused escort.
    fn npc_shakes_o_breen_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_DEATH_FROM_BELOW: u32 = 667;
        const BREEN_YELL_1: i32 = 6372;
        if quest_id == QUEST_DEATH_FROM_BELOW {
            // Monster yell; numeric id via `do_script_text`.
            // (`arathi_highlands.cpp:275-289`: yell, `Start(false, ...)`,
            // `SetEscortPaused(true)`, facing 2.67.)
            self.do_script_text(BREEN_YELL_1, npc, None, -1);
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.escort_set_paused(npc, true);
            // Faces orientation 2.67.
            self.set_orientation(npc, 2.67);
        }
    }

    /// `QuestAccept_npc_kinelory`: quest 660
    /// (Hints of a New Plague) says text 816, then starts the escort.
    fn npc_kinelory_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_HINTS_NEW_PLAGUE: u32 = 660;
        const SAY_START: i32 = 816;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_HINTS_NEW_PLAGUE {
            // (`arathi_highlands.cpp:411-423`: say, flag clear,
            // `Start(false, ...)`.)
            self.do_script_text(SAY_START, npc, None, -1);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_grark_lorkrub`: quest
    /// 4121 (Precarious Predicament) starts the escort; nothing else modelable.
    fn npc_grark_lorkrub_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_PRECARIOUS_PREDICAMENT: u32 = 4121;
        if quest_id == QUEST_PRECARIOUS_PREDICAMENT {
            // (`burning_steppes.cpp:365-376`: `Start(false, ...)`.)
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
        // Unhandled when the quest does not match (declines the escort);
        // the host accept dispatch returns ().
    }

    /// `GossipHello_npc_klinfran`: offers the
    /// reveal item while quest 7636 is incomplete, then sends the creature's
    /// default gossip text; always returns a menu.
    fn npc_klinfran_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const QUEST_STAVE_OF_THE_ANCIENTS: u32 = 7636;
        let mut items = Vec::new();
        if self.player_quest_incomplete(player, QUEST_STAVE_OF_THE_ANCIENTS) {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: "Show me your real face, demon.".to_string(),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF,
            });
        }
        // Creature's default menu id.
        let text_id = self.creature(npc).map_or(0, |c| c.gossip_menu_id);
        Some(GossipMenuData { text_id, items })
    }

    /// `GossipSelect_npc_klinfran`: closes the
    /// menu and begins the Franklin->Klinfran transform event.
    fn npc_klinfran_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        let _ = (sender, action);
        // (`eastern_plaguelands.cpp` klinfran select: `BeginEvent`
        // transform scheduling + npc-flags clear.)
        self.klinfran_begin_event(npc, player);
        Some(GossipSelectOutcome::Close)
    }

    /// `QuestAccept_npc_eris_havenfire`:
    /// quest 7622 (Balance of Light and Shadow) begins the chapel event.
    fn npc_eris_havenfire_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_BALANCE_OF_LIGHT: u32 = 7622;
        if quest_id == QUEST_BALANCE_OF_LIGHT {
            // (`burning_steppes.cpp` eris accept: `BeginEvent` wave
            // scheduling + archer summons + chapel light.)
            self.eris_havenfire_begin_event(npc, player);
        }
    }

    /// `GossipHello_npc_joseph_redpath`:
    /// menu 3861; on incomplete quest 5721 grants the Joseph credit, bows, and
    /// starts the reunion walk.
    fn npc_joseph_redpath_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const QUEST_BATTLE_DARROWSHIRE: u32 = 5721;
        const NPC_JOSEPH_REDPATH: u32 = 10936;
        const EMOTE_ONESHOT_BEG: u32 = 20;
        if self.player_quest_incomplete(player, QUEST_BATTLE_DARROWSHIRE) {
            // (`eastern_plaguelands.cpp:1672-1683`: credit, beg emote,
            // `BeginEvent` on the escort script.)
            self.quest_kill_credit_one(player, npc, NPC_JOSEPH_REDPATH);
            self.handle_emote_command(npc, EMOTE_ONESHOT_BEG);
            // F6 (JEF-290 S19e appendix): `BeginEvent` arms the
            // escort-machine timers (`joseph_redpath_begin_event`).
            self.joseph_redpath_begin_event(npc);
        }
        Some(GossipMenuData {
            text_id: 3861,
            items: Vec::new(),
        })
    }

    /// `QuestAccept_npc_rinji` (`hinterlands.cpp:195-209`): quest 2742
    /// (Rin'ji is Trapped) opens the cage, sets the escort faction, drops
    /// the NPC-immune flag, and starts the escort.
    fn npc_rinji_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_RINJI_TRAPPED: u32 = 2742;
        const GO_RINJI_CAGE: u32 = 142036;
        const FACTION_ESCORTEE: u32 = 33;
        // `INTERACTION_DISTANCE` (`ObjectDefines.h:24`).
        const INTERACTION_DISTANCE: f32 = 5.0;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_RINJI_TRAPPED {
            if let Some(cage) =
                self.nearest_gameobject_with_entry(npc, GO_RINJI_CAGE, INTERACTION_DISTANCE)
            {
                self.go_use_direct(npc, cage);
            }
            self.set_faction_temporary(npc, FACTION_ESCORTEE, TEMPFACTION_RESTORE_RESPAWN);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_miran`: quest 309
    /// (Protecting the Shipment) starts the escort; nothing else modelable.
    fn npc_miran_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_PROTECTING_THE_SHIPMENT: u32 = 309;
        if quest_id == QUEST_PROTECTING_THE_SHIPMENT {
            // (`loch_modan.cpp:99-107`: `Start(false, ...)`.)
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_corporal_keeshan`:
    /// quest 219 (Missing in Action) says text 25, then starts the escort.
    fn npc_corporal_keeshan_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_MISSING_IN_ACTION: u32 = 219;
        const FACTION_ESCORTEE: u32 = 10;
        const SAY_CORPORAL_KEESHAN_1: i32 = 25;
        if quest_id == QUEST_MISSING_IN_ACTION {
            // (`redridge_mountains.cpp:124-136`: say, faction-temp,
            // `Start(false, ...)`.)
            self.do_script_text(SAY_CORPORAL_KEESHAN_1, npc, Some(player), -1);
            self.set_faction_temporary(npc, FACTION_ESCORTEE, TEMPFACTION_RESTORE_RESPAWN);
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `GossipHello_npc_dying_archaeologist`:
    /// silent (unhandled) while Obsidion is near; otherwise the default message
    /// plus the quest 3566 menu. Returns a menu in the menu arm.
    fn npc_dying_archaeologist_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const NPC_OBSIDION: u32 = 8400;
        const VISIBLE_RANGE: f32 = 166.0;
        const DEFAULT_GOSSIP_MESSAGE: u32 = 0xffffff;
        const QUEST_RISE_OBSIDION: u32 = 3566;
        let _ = (player, QUEST_RISE_OBSIDION);
        // Nearest-creature check; `None` is unhandled.
        if self
            .nearest_creature_with_entry(npc, NPC_OBSIDION, VISIBLE_RANGE)
            .is_some()
        {
            return None;
        }
        // Covered by the script-arm quest rows (`on_gossip_hello` appends
        // the questgiver's quest menu): the explicit-3566 filter is the
        // only subset — other relation quests would list too
        // (`searing_gorge.cpp:191`).
        Some(GossipMenuData {
            text_id: DEFAULT_GOSSIP_MESSAGE,
            items: Vec::new(),
        })
    }

    /// `QuestAccept_npc_dying_archaeologist` (`searing_gorge.cpp:196-211`):
    /// quest 3566 (Rise, Obsidion!) wakes the nearby Obsidion escort.
    fn npc_dying_archaeologist_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_RISE_OBSIDION: u32 = 3566;
        const NPC_OBSIDION: u32 = 8400;
        const VISIBLE_RANGE: f32 = 166.0;
        if quest_id == QUEST_RISE_OBSIDION
            && let Some(obsidion) =
                self.nearest_creature_with_entry(npc, NPC_OBSIDION, VISIBLE_RANGE)
        {
            // The `!IsEventRunning && IsAlive` gate inside `StartEvent`
            // stays narrowed; the escort starts on the found Obsidion.
            self.escort_start(obsidion, false, Some(player), quest_id, false, false);
        }
        // Unhandled except when Obsidion is absent (quest proceeds without
        // starting); the host accept dispatch returns ().
    }

    /// `QuestAccept_npc_deathstalker_erland`:
    /// quest 435 says text 481, then starts the escort.
    fn npc_deathstalker_erland_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_ERLAND: u32 = 435;
        const FACTION_ESCORTEE: u32 = 232;
        const SAY_START_1: i32 = 481;
        if quest_id == QUEST_ERLAND {
            // (`silverpine_forest.cpp:164-175`: say, faction-temp,
            // `Start(false, ...)`.)
            self.do_script_text(SAY_START_1, npc, None, -1);
            self.set_faction_temporary(npc, FACTION_ESCORTEE, TEMPFACTION_RESTORE_RESPAWN);
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    // ---- gq_ek_b ----
    /// `GossipHello_npc_squire_rowe`:
    /// ready item (chat icon, literal text, sender 1, action 1000) plus menu
    /// 9065; busy menu 9064; completed menu 9066; default menu 9063.
    fn npc_squire_rowe_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        let rendezvous = self.player(player).map_or(EKB_QUEST_STATUS_NONE, |p| {
            p.quest_status(EKB_QUEST_STORMWIND_RENDEZVOUS)
        });
        let masquerade = self.player(player).map_or(EKB_QUEST_STATUS_NONE, |p| {
            p.quest_status(EKB_QUEST_THE_GREAT_MASQUERADE)
        });
        if rendezvous == EKB_QUEST_STATUS_COMPLETE && masquerade != EKB_QUEST_STATUS_COMPLETE {
            // (`quest_stormwind_rendezvous.cpp:937-960`: `m_bWindsorUp`
            // picks the busy menu, else the ready item.)
            if self.rowe_windsor_up(npc) {
                return Some(GossipMenuData {
                    text_id: EKB_GOSSIP_ROWE_BUSY,
                    items: Vec::new(),
                });
            }
            return Some(GossipMenuData {
                text_id: EKB_GOSSIP_ROWE_READY,
                items: vec![GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Let Marshal Windsor know that I am ready.".to_string(),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF,
                }],
            });
        }
        if masquerade == EKB_QUEST_STATUS_COMPLETE {
            return Some(GossipMenuData {
                text_id: EKB_GOSSIP_ROWE_COMPLETED,
                items: vec![],
            });
        }
        Some(GossipMenuData {
            text_id: EKB_GOSSIP_ROWE_NOTHING,
            items: vec![],
        })
    }

    /// `GossipSelect_npc_squire_rowe`:
    /// action 1000 starts the Windsor event, then closes.
    fn npc_squire_rowe_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        if action == GOSSIP_ACTION_INFO_DEF {
            if self.player(player).map_or(EKB_QUEST_STATUS_NONE, |p| {
                p.quest_status(EKB_QUEST_STORMWIND_RENDEZVOUS)
            }) == EKB_QUEST_STATUS_COMPLETE
            {
                self.rowe_gossip_select(player, npc);
            }
            return Some(GossipSelectOutcome::Close);
        }
        // Unhandled with no packet for other actions; nothing to send.
        None
    }

    /// `GossipHello_npc_reginald_windsor`: gossip item 8256 plus menu
    /// 5633; quest list comes from `PrepareQuestMenu`.
    fn npc_reginald_windsor_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        // (`quest_stormwind_rendezvous.cpp:804-816`: the item shows only
        // for the accepted player; else the questgiver's quest menu, which
        // the script-arm quest rows cover — see `send_gossip_menu`.)
        let mut items = Vec::new();
        if self.windsor_greeted_player(npc, player) {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(EKB_WINDSOR_GOSSIP_ITEM_TEXT, player),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF,
            });
        }
        Some(GossipMenuData {
            text_id: EKB_WINDSOR_GOSSIP_TEXT,
            items,
        })
    }

    /// `GossipSelect_npc_reginald_windsor`: action 1000 begins the
    /// escort dialogue, then closes.
    fn npc_reginald_windsor_gossip_select(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        if action == GOSSIP_ACTION_INFO_DEF {
            self.windsor_gossip_select(npc);
            return Some(GossipSelectOutcome::Close);
        }
        // Unhandled with no packet for other actions; nothing to send.
        None
    }

    /// `QuestAccept_npc_reginald_windsor`: arms the Windsor event on
    /// quest 6403 accept.
    fn npc_reginald_windsor_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        if quest_id == EKB_QUEST_THE_GREAT_MASQUERADE {
            // (`quest_stormwind_rendezvous.cpp:787-801`; the 30-minute
            // despawn timer stays narrowed — no Map timer.)
            self.windsor_quest_accept(player, npc);
        }
    }

    /// `QuestAccept_npc_bartleby`: quest 1640
    /// turns Bartleby hostile and starts the beating.
    fn npc_bartleby_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        if quest_id == EKB_QUEST_BEAT {
            if let Some(c) = self.creature_mut(npc) {
                c.unit.set_faction_template(EKB_FACTION_ENEMY);
            }
            self.attack_start(npc, player);
        }
    }

    /// `QuestAccept_npc_dashel_stonefist`:
    /// quest 1447 starts the brawl that ends the Missing Diplomat chain.
    fn npc_dashel_stonefist_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        // `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`).
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        if quest_id == EKB_QUEST_MISSING_DIPLO_PT8 {
            // (`stormwind_city.cpp:419-460`: say, faction, questgiver-flag
            // clear, thug summons + attacks, quest-fight arming.)
            self.do_script_text(EKB_SAY_PROGRESS_1_DAS, npc, Some(player), -1);
            if let Some(c) = self.creature_mut(npc) {
                c.unit.set_faction_template(EKB_FACTION_NEUTRAL);
            }
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.dashel_quest_accept(player, npc);
        }
        // Oracle returns false when thug 1 is missing (blocks the accept);
        // the host accept dispatch runs after the add, so no veto exists.
    }

    /// `QuestAccept_npc_galen_goodward`: quest 1393 starts Galen's escort.
    fn npc_galen_goodward_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        // `SAY_QUEST_ACCEPTED` (`swamp_of_sorrows.cpp:41`).
        const SAY_QUEST_ACCEPTED: i32 = 1854;
        if quest_id == EKB_QUEST_GALENS_ESCAPE {
            // The commented `SetFactionTemplateId` arm is not applied.
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.set_faction_temporary(
                npc,
                GALEN_FACTION_ESCORT_ACTIVE,
                TEMPFACTION_RESTORE_RESPAWN,
            );
            self.do_script_text(SAY_QUEST_ACCEPTED, npc, None, -1);
        }
    }

    /// `QuestAccept_npc_daphne_stilwell`: quest 1651
    /// starts Daphne's escort.
    fn npc_daphne_stilwell_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const SAY_DS_START: i32 = 2360;
        if quest_id == EKB_QUEST_TOME_VALOR {
            self.do_script_text(SAY_DS_START, npc, None, -1);
            self.escort_start(npc, true, Some(player), quest_id, true, false);
        }
    }

    /// `QuestAccept_npc_mikhail` (`wetlands.cpp:417-445`): quest 1249
    /// hands the escort to Tapoke Slim Jahn.
    fn npc_mikhail_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        // `NPC_TAPOKE_SLIM_JAHN` (`wetlands.cpp:63`).
        const NPC_TAPOKE_SLIM_JAHN: u32 = 4962;
        if quest_id == EKB_QUEST_MISSING_DIPLOMAT_PART11 {
            // Slim lookup (20.0f); `DespawnFriendIfExists` then start
            // (S7b escort-content).
            if let Some(slim) = self.nearest_creature_with_entry(npc, NPC_TAPOKE_SLIM_JAHN, 20.0) {
                self.tapoke_despawn_friend(slim);
                self.escort_start(slim, false, Some(player), quest_id, false, false);
            }
            // Oracle returns false when Slim is missing (blocks the
            // accept); the host accept dispatch runs after the add, so
            // no veto exists.
        }
    }

    /// `GossipHello_npc_mikhail`: Missing Diplomat
    /// gate; every branch ends in a plain menu or the core quest list.
    fn npc_mikhail_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        // `NPC_TAPOKE_SLIM_JAHN` (`wetlands.cpp:63`).
        const NPC_TAPOKE_SLIM_JAHN: u32 = 4962;
        let part10 = self.player(player).map_or(EKB_QUEST_STATUS_NONE, |p| {
            p.quest_status(EKB_QUEST_MISSING_DIPLOMAT_PART10)
        });
        let part11 = self.player(player).map_or(EKB_QUEST_STATUS_NONE, |p| {
            p.quest_status(EKB_QUEST_MISSING_DIPLOMAT_PART11)
        });
        if part10 == EKB_QUEST_STATUS_COMPLETE && part11 == EKB_QUEST_STATUS_NONE {
            // (`wetlands.cpp:447-496`: Slim missing, dead, or already
            // escorting shows npc_text 1713; else the core quest path.)
            let slim_ready = self
                .nearest_creature_with_entry(npc, NPC_TAPOKE_SLIM_JAHN, 20.0)
                .is_some_and(|slim| {
                    self.creatures.get(&slim).is_some_and(|c| c.unit.is_alive())
                        && !self.escort_has_state(slim, crate::escort::STATE_ESCORT_ESCORTING)
                });
            if !slim_ready {
                return Some(GossipMenuData {
                    text_id: EKB_MIKHAIL_FALLBACK_TEXT,
                    items: Vec::new(),
                });
            }
        }
        // Quest offers ride the core quest-giver path, not a gossip menu.
        None
    }

    /// `QuestRewarded_npc_sirra_vonindi` (`duskwood.cpp`): quest 401
    /// reward launches the Stitches event; the return is
    /// `!SummonStitches()` — a failed summon lets the DB script
    /// take over.
    fn npc_sirra_vonindi_quest_rewarded(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        if quest_id == EKB_QUEST_WAIT_FOR_SIRRA_TO_FINISH {
            // The oracle `static_cast` gate: without the sirra AI the
            // arm falls through to false.
            let has_ai = self.ai.get(&npc).is_some_and(|ai| {
                matches!(
                    ai.script.as_ref(),
                    Some(crate::content::CreatureScriptAi::SirraVonindi(_))
                )
            });
            if has_ai {
                // (`duskwood.cpp` sirra rewarded: `SummonStitches` at
                // (-10277.63, 54.27, 42.2, 4.22), scale 2.0, then
                // `LaunchStitches` inside the summon path; S7b.)
                let summoned = self.sirra_vonindi_summon_stitches(npc);
                let _ = (EKB_NPC_STITCHES, EKB_NPC_TOWN_CRIER);
                return !summoned;
            }
        }
        false
    }

    /// `QuestRewarded_npc_witch_doctor_unbagwa`
    /// (`stranglethorn_vale.cpp`): quest 349 starts Unbagwa's event;
    /// always handled.
    fn npc_witch_doctor_unbagwa_quest_rewarded(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        if quest_id == EKB_QUEST_STRANHLETHORN_FEVER {
            // (`eastern_kingdoms/stranglethorn_vale.cpp` unbagwa rewarded:
            // `StartEvent` questgiver-flag clear + neutral-passive faction.)
            self.unbagwa_start_event(npc);
        }
        true
    }

    /// Keeps `EKB_QUEST_STATUS_INCOMPLETE` referenced for lanes whose proxy
    /// checks only use NONE/COMPLETE today.
    #[allow(dead_code)]
    fn gq_ek_b_status_use(&self, status: i32) -> bool {
        status == EKB_QUEST_STATUS_INCOMPLETE
    }

    // ---- gq_instances ----

    /// `GossipHello_npc_mistress_nagmara`: quest
    /// menu plus the love-potion item (broadcast 5040) when quest 4201 is
    /// rewarded, else the plain menu.
    fn npc_mistress_nagmara_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_QUEST_POTION_LOVE: u32 = 4201; // `QUEST_POTION_LOVE`.
        const GQI_BCT_NAGMARA_ITEM: u32 = 5040; // `GOSSIP_ITEM_NAGMARA` (broadcast text).
        const GQI_MENU_NAGMARA: u32 = 2727; // `GOSSIP_ID_NAGMARA`.
        const GQI_MENU_NAGMARA_REWARDED: u32 = 2729; // `GOSSIP_ID_NAGMARA_2`.
        let _ = npc;
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `blackrock_depths.cpp:822-823`).
        let rewarded = self.player(player).is_some_and(|p| {
            p.quest_row(GQI_QUEST_POTION_LOVE)
                .is_some_and(|r| r.rewarded != 0)
        });
        let mut items = Vec::new();
        let text_id = if rewarded {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_NAGMARA_ITEM, player),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF + 1,
            });
            GQI_MENU_NAGMARA_REWARDED
        } else {
            GQI_MENU_NAGMARA
        };
        Some(GossipMenuData { text_id, items })
    }

    /// `GossipSelect_npc_mistress_nagmara`:
    /// action 1001 closes the menu and starts Nagmara's Potion of Love walk.
    fn npc_mistress_nagmara_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        let _ = (sender,);
        if action != GOSSIP_ACTION_INFO_DEF + 1 {
            // Unhandled with no packet for other actions (unrepresentable outcome).
            return None;
        }
        // (`blackrock_depths.cpp` nagmara select: `DoPotionOfLoveIfCan`
        // flag clears + Rocknot follow walk.)
        let _ = (player, npc);
        self.nagmara_do_potion_of_love(npc);
        Some(GossipSelectOutcome::Close)
    }

    /// `QuestRewarded_npc_mistress_nagmara` (`blackrock_depths.cpp`):
    /// quest 4201 (Love Potion) starts Nagmara's Potion of Love walk;
    /// always handled (the oracle returns true on every path,
    /// including the no-instance arm).
    fn npc_mistress_nagmara_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const GQI_QUEST_POTION_LOVE: u32 = 4201; // `QUEST_POTION_LOVE`.
        let _ = player;
        if quest_id == GQI_QUEST_POTION_LOVE {
            // (Same `DoPotionOfLoveIfCan` arm as the select path.)
            self.nagmara_do_potion_of_love(npc);
        }
        true
    }

    /// `QuestRewarded_npc_rocknot` (`blackrock_depths.cpp`): quest 4295
    /// (Ale) says text 5172 and moves the Rocknot bar state to SPECIAL;
    /// always handled (the oracle returns true on every path, including
    /// the wrong-quest arm).
    fn npc_rocknot_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const GQI_QUEST_ALE: u32 = 4295; // `QUEST_ALE`.
        const GQI_SAY_GOT_BEER: i32 = 5172; // `SAY_GOT_BEER`.
        let _ = player;
        if self.brd_get_data(BRD_TYPE_ROCKNOT) == Some(DONE)
            || self.brd_get_data(BRD_TYPE_ROCKNOT) == Some(BRD_SPECIAL)
        {
            return true;
        }
        if quest_id != GQI_QUEST_ALE {
            return true;
        }
        if self.brd_get_data(BRD_TYPE_ROCKNOT) != Some(IN_PROGRESS) {
            self.brd_set_data(BRD_TYPE_ROCKNOT, IN_PROGRESS);
        }
        // Faces the player.
        self.set_facing_to_object(npc, player);
        self.do_script_text(GQI_SAY_GOT_BEER, npc, None, -1);
        // Narrowed remainder: the Rocknot cheer/emote timer
        // (`m_uiEmoteTimer = 1500`) — no Rocknot AI is ported, so the
        // bar-state advance above is the wired half.
        self.brd_set_data(BRD_TYPE_ROCKNOT, BRD_SPECIAL);
        true
    }

    /// `QuestAccept_npc_marshal_windsor`:
    /// quest 4322 (Jail Break!) starts the Windsor escort.
    fn npc_marshal_windsor_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const GQI_QUEST_JAIL_BREAK: u32 = 4322; // QUEST_JAIL_BREAK.
        const GQI_FACTION_WINDSOR: u32 = 11; // `SetFactionTemplateId(11)` (cpp 2181, literal).
        if quest_id != GQI_QUEST_JAIL_BREAK {
            return;
        }
        // Reads the player's instance data; this Map is that instance.
        if self.brd_get_data(BRD_TYPE_QUEST_JAIL_BREAK) != Some(BRD_NOT_STARTED) {
            return;
        }
        self.brd_set_data(BRD_TYPE_QUEST_JAIL_BREAK, IN_PROGRESS);
        let _ = self.object_set_field(
            npc,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            GQI_FACTION_WINDSOR,
        );
        // (`blackrock_depths.cpp:2181-2190`: instance gate, faction, Start.)
        self.escort_start(npc, false, Some(player), quest_id, false, false);
    }

    /// `GossipHello_boss_vael`: Razorgore must be
    /// DONE; offers the first Vaelastrasz item (broadcast 9847), menu 7156.
    /// Unhandled without an instance or while Razorgore lives.
    fn boss_vael_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_BCT_VAEL_ITEM_1: u32 = 9847; // `GOSSIP_ITEM_VAEL_1` (broadcast text).
        const GQI_TEXT_VAEL_1: u32 = 7156; // `GOSSIP_TEXT_VAEL_1`.
        let _ = npc;
        // Game masters exempt from the Razorgore gate elsewhere; no GM helper exists on Map.
        if self.bwl_get_data(BWL_TYPE_RAZORGORE) != Some(DONE) {
            return None;
        }
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `boss_vaelastrasz.cpp:465-467`): the `SCEPTER_RUN == NOT_STARTED`
        // gate stays narrowed — quests list even while a run is active.
        let items = vec![GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: self.gossip_broadcast_text(GQI_BCT_VAEL_ITEM_1, player),
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF + 1,
        }];
        Some(GossipMenuData {
            text_id: GQI_TEXT_VAEL_1,
            items,
        })
    }

    /// `GossipSelect_boss_vael`: action 1001
    /// shows the second menu (7256); action 1002 closes and starts the speech.
    fn boss_vael_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GQI_BCT_VAEL_ITEM_2: u32 = 10011; // `GOSSIP_ITEM_VAEL_2` (broadcast text).
        const GQI_TEXT_VAEL_2: u32 = 7256; // `GOSSIP_TEXT_VAEL_2`.
        let _ = (npc, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            let menu = GossipMenuData {
                text_id: GQI_TEXT_VAEL_2,
                items: vec![GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: self.gossip_broadcast_text(GQI_BCT_VAEL_ITEM_2, player),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 2,
                }],
            };
            return Some(GossipSelectOutcome::ShowMenu(menu));
        }
        if action == GOSSIP_ACTION_INFO_DEF + 2 {
            // (`boss_vaelastrasz.cpp:440-450`: `BeginSpeech` — speech
            // scheduling + npc-flags clear + scepter-run fail arm.)
            self.vaelastrasz_begin_speech(npc, player);
            return Some(GossipSelectOutcome::Close);
        }
        // Unhandled with no packet for other actions (unrepresentable outcome).
        None
    }

    /// `QuestAccept_vaelastrasz`: quest 8730
    /// (Nefarius Corruption) starts the scepter run for a single champion.
    /// Unhandled without an instance or for other quests.
    fn vaelastrasz_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const GQI_QUEST_NEFARIUS_CORRUPTION: u32 = 8730; // QUEST_NEFARIUS_CORRUPTION.
        let _ = npc;
        if quest_id != GQI_QUEST_NEFARIUS_CORRUPTION {
            return;
        }
        let Some(run) = self.bwl_get_data(BWL_TYPE_SCEPTER_RUN) else {
            return;
        };
        if run != BWL_NOT_STARTED {
            // (`boss_vaelastrasz.cpp:487`: `FailQuest(8730)`.)
            self.fail_quest(player, GQI_QUEST_NEFARIUS_CORRUPTION);
            return;
        }
        self.bwl_set_data(BWL_TYPE_SCEPTER_RUN, BWL_SPECIAL);
        // The champion's full guid is stored; the data slot is u32 so the low bits ride (counter-only player raws round-trip).
        self.bwl_set_data(BWL_DATA_SCEPTER_CHAMPION, player.raw() as u32);
        // Narrowed remainder: `BindToInstanceOrRaid(player, respawn, true)`
        // (`boss_vaelastrasz.cpp:495`; no instance-binding helper on Map;
        // S12 owns the instance trigger store).
    }

    /// `GossipHello_npc_blastmaster_emi_shortfuse`:
    /// offers the start item (broadcast 4084) while Grubbis is `NOT_STARTED` or
    /// FAIL; menu text is the creature's default gossip text.
    fn npc_blastmaster_emi_shortfuse_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_NOT_STARTED: u32 = 0; // `EncounterState::NOT_STARTED` (no GNO_ variant in content.rs).
        const GQI_BCT_SHORTFUSE_START: u32 = 4084; // `GOSSIP_ITEM_START` (broadcast text).
        let grubbis = self.gno_get_data(GNO_TYPE_GRUBBIS);
        let mut items = Vec::new();
        if grubbis == Some(GQI_NOT_STARTED) || grubbis == Some(GNO_FAIL) {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_SHORTFUSE_START, player),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF + 1,
            });
        }
        // DB gossip_menu_id of the creature.
        let text_id = self.creature(npc).map_or(0, |c| c.gossip_menu_id);
        Some(GossipMenuData { text_id, items })
    }

    /// `GossipSelect_npc_blastmaster_emi_shortfuse`:
    /// action 1001 starts the Grubbis event while Grubbis is `NOT_STARTED` or FAIL,
    /// then always closes.
    fn npc_blastmaster_emi_shortfuse_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GQI_NOT_STARTED: u32 = 0; // `EncounterState::NOT_STARTED` (no GNO_ variant in content.rs).
        let _ = (player, npc, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            let grubbis = self.gno_get_data(GNO_TYPE_GRUBBIS);
            if grubbis == Some(GQI_NOT_STARTED) || grubbis == Some(GNO_FAIL) {
                // `npc_blastmaster_emi_shortfuseAI::StartEvent(player)`
                // (`gnomeregan.cpp:258-268`; S7b escort-content).
                self.blastmaster_start_event(npc, player);
            }
        }
        Some(GossipSelectOutcome::Close)
    }

    /// `QuestAccept_npc_kernobee`: quest 2904
    /// (A Fine Mess) starts Kernobee's follow.
    fn npc_kernobee_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const GQI_QUEST_A_FINE_MESS: u32 = 2904; // `QUEST_A_FINE_MESS`.
        // `SAY_KERNOBEE_START` / `SAY_BOMB_START` + the bomb data64 key
        // (`gnomeregan.cpp:649-651`, `gnomeregan.h:25`).
        const SAY_KERNOBEE_START: i32 = 3881;
        const SAY_BOMB_START: i32 = 3927;
        const NPC_ALARM_A_BOMB_2600: u32 = 7897;
        // `UNIT_STAND_STATE_STAND` + `UNIT_FLAG_IMMUNE_TO_NPC`.
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == GQI_QUEST_A_FINE_MESS {
            // (`gnomeregan.cpp:842-860`: say, stand, flag clear,
            // `StartFollow(player, 0, quest)`.)
            self.do_script_text(SAY_KERNOBEE_START, npc, None, -1);
            self.set_stand_state(npc, STAND_STATE_STAND);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.follower_start(npc, player, 0, quest_id, crate::pets::PET_FOLLOW_DIST);
            // Bomb arm (`gnomeregan.cpp:848-858`): pause the follow and
            // send the bomb after Kernobee when the instance knows it;
            // then arm the follower machine (S7b escort-content).
            if let Some(bomb) = self.instance_get_data64(NPC_ALARM_A_BOMB_2600) {
                self.follower_set_paused(npc, true);
                // (`gnomeregan.cpp:853-854`: the bomb `SetWalk` stays
                // commented out; the walk change lands on Kernobee.)
                self.set_walk(npc, false);
                self.creature_move_follow(
                    bomb,
                    npc,
                    crate::pets::PET_FOLLOW_DIST,
                    crate::pets::PET_FOLLOW_ANGLE,
                );
                self.do_script_text(SAY_BOMB_START, bomb, None, -1);
                self.kernobee_on_quest_accept(npc, bomb);
            }
        }
    }

    /// `GossipHello_npc_MasterCraftsmanOmarion`: profession items (tailoring 197 /
    /// blacksmithing 164 / leatherworking 165 at 225+) plus the no-craftsman
    /// item, menu 8507, then Omarion laughs.
    fn npc_master_craftsman_omarion_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_SKILL_TAILORING: u32 = 197; // SKILL_TAILORING.
        const GQI_SKILL_BLACKSMITHING: u32 = 164; // SKILL_BLACKSMITHING.
        const GQI_SKILL_LEATHERWORKING: u32 = 165; // SKILL_LEATHERWORKING.
        const GQI_PROFESSION_GATE: u32 = 225;
        const GQI_BCT_TAILOR: u32 = 12251; // `BC_TAILOR_TEXT` (broadcast text).
        const GQI_BCT_BLACKSMITH: u32 = 12269; // `BC_BLACKSMITH_TEXT` (broadcast text).
        const GQI_BCT_LEATHERWORKER: u32 = 12257; // `BC_LEATHERWORKER_TEXT` (broadcast text).
        const GQI_BCT_NO_CRAFT: u32 = 12279; // `BC_NO_CRAFT_TEXT` (broadcast text).
        const GQI_MENU_INTRO: u32 = 8507; // `GOSSIP_MENU_INTRO`.
        const GQI_SELECT_TAILOR: u32 = 1001; // `GOSSIP_SELECT_TAILOR`.
        const GQI_SELECT_BS: u32 = 1002; // `GOSSIP_SELECT_BS`.
        const GQI_SELECT_LW: u32 = 1003; // `GOSSIP_SELECT_LW`.
        const GQI_SELECT_NOCRAFT: u32 = 1004; // `GOSSIP_SELECT_NOCRAFT`.
        const GQI_EMOTE_ONESHOT_LAUGH: u32 = 11; // EMOTE_ONESHOT_LAUGH.
        let tailor = self.player(player).map_or(0, |p| {
            p.deferred
                .skills
                .iter()
                .find(|s| s.skill == GQI_SKILL_TAILORING)
                .map_or(0, |s| s.value)
        });
        let blacksmith = self.player(player).map_or(0, |p| {
            p.deferred
                .skills
                .iter()
                .find(|s| s.skill == GQI_SKILL_BLACKSMITHING)
                .map_or(0, |s| s.value)
        });
        let leatherwork = self.player(player).map_or(0, |p| {
            p.deferred
                .skills
                .iter()
                .find(|s| s.skill == GQI_SKILL_LEATHERWORKING)
                .map_or(0, |s| s.value)
        });
        let mut items = Vec::new();
        if tailor >= GQI_PROFESSION_GATE {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_TAILOR, player),
                sender: GQI_SELECT_TAILOR,
                action: GQI_SELECT_TAILOR,
            });
        }
        if blacksmith >= GQI_PROFESSION_GATE {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_BLACKSMITH, player),
                sender: GQI_SELECT_BS,
                action: GQI_SELECT_BS,
            });
        }
        if leatherwork >= GQI_PROFESSION_GATE {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_LEATHERWORKER, player),
                sender: GQI_SELECT_LW,
                action: GQI_SELECT_LW,
            });
        }
        items.push(GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: self.gossip_broadcast_text(GQI_BCT_NO_CRAFT, player),
            sender: GOSSIP_SENDER_MAIN,
            action: GQI_SELECT_NOCRAFT,
        });
        self.handle_emote_command(npc, GQI_EMOTE_ONESHOT_LAUGH);
        Some(GossipMenuData {
            text_id: GQI_MENU_INTRO,
            items,
        })
    }

    /// `GossipSelect_npc_MasterCraftsmanOmarion`: Argent Dawn rank gates (revered 6 /
    /// exalted 7) pick the craft submenus; craft arms teach the pattern spell
    /// when the trade skill is 300+ and fall through to the crafter menu (8508).
    fn npc_master_craftsman_omarion_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GQI_SKILL_TAILORING: u32 = 197; // SKILL_TAILORING.
        const GQI_SKILL_BLACKSMITHING: u32 = 164; // SKILL_BLACKSMITHING.
        const GQI_SKILL_LEATHERWORKING: u32 = 165; // SKILL_LEATHERWORKING.
        const GQI_FACTION_ARGENT_DAWN: u32 = 529;
        const GQI_REP_REVERED: u32 = 6; // REP_REVERED.
        const GQI_REP_EXALTED: u32 = 7; // REP_EXALTED.
        const GQI_CRAFT_SKILL_GATE: u32 = 300;
        const GQI_BCT_CLOSE_CRAFTER: u32 = 12270; // `BC_CLOSE_CRAFTER` (broadcast text).
        const GQI_BCT_CLOSE_NO_CRAFTER: u32 = 12281; // `BC_CLOSE_NO_CRAFTER` (broadcast text).
        const GQI_MENU_CRAFTER: u32 = 8508; // `GOSSIP_MENU_CRAFTER`.
        const GQI_MENU_NOCRAFT: u32 = 8516; // `GOSSIP_MENU_NOCRAFT`.
        const GQI_SELECT_TAILOR: u32 = 1001;
        const GQI_SELECT_BS: u32 = 1002;
        const GQI_SELECT_LW: u32 = 1003;
        const GQI_SELECT_NOCRAFT: u32 = 1004;
        const GQI_CLOSE: u32 = 100; // `GOSSIP_CLOSE`.
        const GQI_POINTS_IN_RANK: [i32; 8] = [36000, 3000, 3000, 3000, 6000, 12000, 21000, 1000]; // POINTS_IN_RANK.
        const GQI_ITEM_ARCANE_TOME: u32 = 22719; // granted by the no-craftsman arm.
        let _ = npc;
        let skill_value = |skill: u32| {
            self.player(player).map_or(0, |p| {
                p.deferred
                    .skills
                    .iter()
                    .find(|s| s.skill == skill)
                    .map_or(0, |s| s.value)
            })
        };
        let tailor_skill = skill_value(GQI_SKILL_TAILORING);
        let blacksmith_skill = skill_value(GQI_SKILL_BLACKSMITHING);
        let leatherwork_skill = skill_value(GQI_SKILL_LEATHERWORKING);
        // `ReputationMgr::GetRank` for Argent Dawn: base + standing through
        // `ReputationToRank` (world_actor.rs `reputation_rank`).
        let standing = self.player(player).map_or(0, |p| {
            p.deferred
                .reputation
                .iter()
                .find(|r| r.faction == GQI_FACTION_ARGENT_DAWN)
                .map_or(0, |r| r.standing)
        });
        let (race_mask, class_mask) = self.unit_base(player).map_or((0, 0), |u| {
            (
                1u32 << u32::from(u.race()).saturating_sub(1),
                1u32 << u32::from(u.class()).saturating_sub(1),
            )
        });
        let base = self
            .stores
            .factions
            .get(GQI_FACTION_ARGENT_DAWN)
            .map_or(0, |e| {
                e.index_fit_to(race_mask, class_mask)
                    .map_or(0, |i| e.base_values[i])
            });
        let reputation = base + standing;
        let mut argent_dawn_rep = 0u32;
        let mut limit = 43_000i32; // Reputation_Cap + 1.
        for rank in (0..8u32).rev() {
            limit -= GQI_POINTS_IN_RANK[rank as usize];
            if reputation >= limit {
                argent_dawn_rep = rank;
                break;
            }
        }
        if action == GQI_CLOSE {
            return Some(GossipSelectOutcome::Close);
        }
        // Spits on the player below honored/revered, then closes; the emote has no helper.
        if argent_dawn_rep < GQI_REP_REVERED {
            return Some(GossipSelectOutcome::Close);
        }
        if action == GQI_SELECT_TAILOR {
            let mut items = Vec::new();
            if argent_dawn_rep >= GQI_REP_REVERED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Glacial Gloves".to_string(),
                    sender: GQI_SELECT_TAILOR,
                    action: 1011,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Glacial Wrists".to_string(),
                    sender: GQI_SELECT_TAILOR,
                    action: 1012,
                });
            }
            if argent_dawn_rep >= GQI_REP_EXALTED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Glacial Vest".to_string(),
                    sender: GQI_SELECT_TAILOR,
                    action: 1013,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Glacial Cloak".to_string(),
                    sender: GQI_SELECT_TAILOR,
                    action: 1014,
                });
            }
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_CLOSE_CRAFTER, player),
                sender: GQI_SELECT_TAILOR,
                action: GQI_CLOSE,
            });
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: GQI_MENU_CRAFTER,
                items,
            }));
        }
        if action == GQI_SELECT_BS {
            let mut items = Vec::new();
            if argent_dawn_rep >= GQI_REP_REVERED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icebane Gauntlets".to_string(),
                    sender: GQI_SELECT_BS,
                    action: 1021,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icebane Bracers".to_string(),
                    sender: GQI_SELECT_BS,
                    action: 1022,
                });
            }
            if argent_dawn_rep >= GQI_REP_EXALTED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icebane Breastplate".to_string(),
                    sender: GQI_SELECT_BS,
                    action: 1023,
                });
            }
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_CLOSE_CRAFTER, player),
                sender: GQI_SELECT_BS,
                action: GQI_CLOSE,
            });
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: GQI_MENU_CRAFTER,
                items,
            }));
        }
        if action == GQI_SELECT_LW {
            let mut items = Vec::new();
            if argent_dawn_rep >= GQI_REP_REVERED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Polar Gloves".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1015,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icy Scale Gauntlets".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1018,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Polar Bracers".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1016,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icy Scale Bracers".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1019,
                });
            }
            if argent_dawn_rep >= GQI_REP_EXALTED {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Polar Tunic".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1017,
                });
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Icy Scale Breastplate".to_string(),
                    sender: GQI_SELECT_LW,
                    action: 1020,
                });
            }
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_CLOSE_CRAFTER, player),
                sender: GQI_SELECT_LW,
                action: GQI_CLOSE,
            });
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: GQI_MENU_CRAFTER,
                items,
            }));
        }
        if action == GQI_SELECT_NOCRAFT {
            let items = vec![GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_CLOSE_NO_CRAFTER, player),
                sender: GOSSIP_SENDER_MAIN,
                action: GQI_CLOSE,
            }];
            if self
                .player(player)
                .is_some_and(|p| p.quest_item_count(GQI_ITEM_ARCANE_TOME) == 0)
            {
                // (`instance_naxxramas.cpp:1875-1878`: `AddItem(22719)`;
                // the actor stores it, silently skipping when full —
                // exactly the `CanStoreNewItem` gate, no error packet.)
                self.events.push(crate::map::MapEvent::GrantItem {
                    player,
                    entry: GQI_ITEM_ARCANE_TOME,
                    count: 1,
                });
            }
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: GQI_MENU_NOCRAFT,
                items,
            }));
        }
        // Craft arms (`LearnCraftIfCan`: rank gate, 300 skill gate, skip when
        // already known, then falls through to the crafter menu).
        let craft = match action {
            1011 => Some((28212, 28205, GQI_REP_REVERED, tailor_skill)),
            1012 => Some((28215, 28209, GQI_REP_REVERED, tailor_skill)),
            1013 => Some((28213, 28207, GQI_REP_EXALTED, tailor_skill)),
            1014 => Some((28214, 28208, GQI_REP_EXALTED, tailor_skill)),
            1015 => Some((28229, 28220, GQI_REP_REVERED, leatherwork_skill)),
            1016 => Some((28230, 28221, GQI_REP_REVERED, leatherwork_skill)),
            1017 => Some((28228, 28219, GQI_REP_EXALTED, leatherwork_skill)),
            1018 => Some((28232, 28223, GQI_REP_REVERED, leatherwork_skill)),
            1019 => Some((28233, 28224, GQI_REP_REVERED, leatherwork_skill)),
            1020 => Some((28231, 28222, GQI_REP_EXALTED, leatherwork_skill)),
            1021 => Some((28248, 28243, GQI_REP_REVERED, blacksmith_skill)),
            1022 => Some((28249, 28244, GQI_REP_REVERED, blacksmith_skill)),
            1023 => Some((28245, 28242, GQI_REP_EXALTED, blacksmith_skill)),
            _ => None,
        };
        if let Some((learn_id, know_id, min_rank, skill)) = craft {
            if argent_dawn_rep >= min_rank
                && skill >= GQI_CRAFT_SKILL_GATE
                && !self.player_knows_spell(player, know_id)
            {
                let _ = self.cast_spell(
                    player,
                    learn_id,
                    crate::spells::CastTarget::SelfCast,
                    crate::spells::CastOptions {
                        triggered: false,
                        skip_known: true,
                        ..Default::default()
                    },
                );
            }
        } else {
            // Unhandled with no packet for other actions (unrepresentable outcome).
            return None;
        }
        let menu = GossipMenuData {
            text_id: GQI_MENU_CRAFTER,
            items: vec![GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: self.gossip_broadcast_text(GQI_BCT_CLOSE_CRAFTER, player),
                sender,
                action: GQI_CLOSE,
            }],
        };
        Some(GossipSelectOutcome::ShowMenu(menu))
    }

    /// `GossipHello_npc_knot_thimblejack`:
    /// the "why bother" item (action 1001) plus the suit-teaching items for
    /// leatherworkers/tailors at 275+ who completed quest 5518 but lack the
    /// pattern, menu 6795.
    fn npc_knot_thimblejack_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_QUEST_GORDOK_OGRE_SUIT: u32 = 5518; // `QUEST_GORDOK_OGRE_SUIT`.
        const GQI_SKILL_LEATHERWORKING: u32 = 165; // SKILL_LEATHERWORKING.
        const GQI_SKILL_TAILORING: u32 = 197; // SKILL_TAILORING.
        const GQI_SUIT_SKILL_GATE: u32 = 275;
        const GQI_SPELL_SUIT_KNOWN_L: u32 = 22815; // `SPELL_GORDOK_OGRE_SUIT_L`.
        const GQI_SPELL_SUIT_KNOWN_T: u32 = 22813; // `SPELL_GORDOK_OGRE_SUIT_T`.
        const GQI_MENU_1: u32 = 6795; // `GOSSIP_MENU_1`.
        const GQI_QUEST_COMPLETE: u32 = 1; // QUEST_STATUS_COMPLETE.
        let _ = npc;
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `instance_dire_maul.cpp:951-952`).
        let mut items = vec![GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: "Why should I bother fixing the trap? Why not just eliminate the guard the old fashioned way?".to_string(),
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF + 1,
        }];
        let rewarded_suit = self.player(player).is_some_and(|p| {
            p.quest_row(GQI_QUEST_GORDOK_OGRE_SUIT)
                .is_some_and(|r| r.rewarded != 0)
        });
        let suit_complete = self.player(player).is_some_and(|p| {
            u32::try_from(p.quest_status(GQI_QUEST_GORDOK_OGRE_SUIT)).unwrap_or(u32::MAX)
                == GQI_QUEST_COMPLETE
        });
        if rewarded_suit && suit_complete {
            let leatherwork = self.player(player).map_or(0, |p| {
                p.deferred
                    .skills
                    .iter()
                    .find(|s| s.skill == GQI_SKILL_LEATHERWORKING)
                    .map_or(0, |s| s.value)
            });
            if leatherwork >= GQI_SUIT_SKILL_GATE
                && !self.player_knows_spell(player, GQI_SPELL_SUIT_KNOWN_L)
            {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Please teach me how to make a Gordok Ogre Suit!".to_string(),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 2,
                });
            }
            let tailor = self.player(player).map_or(0, |p| {
                p.deferred
                    .skills
                    .iter()
                    .find(|s| s.skill == GQI_SKILL_TAILORING)
                    .map_or(0, |s| s.value)
            });
            if tailor >= GQI_SUIT_SKILL_GATE
                && !self.player_knows_spell(player, GQI_SPELL_SUIT_KNOWN_T)
            {
                items.push(GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: "Please teach me how to make a Gordok Ogre Suit!".to_string(),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 3,
                });
            }
        }
        Some(GossipMenuData {
            text_id: GQI_MENU_1,
            items,
        })
    }

    /// `GossipSelect_npc_knot_thimblejack`:
    /// action 1001 shows menu 6883; actions 1002/1003 teach the suit pattern.
    fn npc_knot_thimblejack_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GQI_SPELL_LEARN_GOS_L: u32 = 22816; // `SPELL_LEARN_GOS_L`.
        const GQI_SPELL_LEARN_GOS_T: u32 = 22814; // `SPELL_LEARN_GOS_T`.
        const GQI_MENU_2: u32 = 6883; // `GOSSIP_MENU_2`.
        let _ = (npc, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            let menu = GossipMenuData {
                text_id: GQI_MENU_2,
                items: Vec::new(),
            };
            return Some(GossipSelectOutcome::ShowMenu(menu));
        }
        // Triggered player cast.
        if action == GOSSIP_ACTION_INFO_DEF + 2 {
            let _ = self.cast_spell(
                player,
                GQI_SPELL_LEARN_GOS_L,
                crate::spells::CastTarget::SelfCast,
                crate::spells::CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            // Clears the menus with no follow-up packet; Close is the closest outcome.
            return Some(GossipSelectOutcome::Close);
        }
        if action == GOSSIP_ACTION_INFO_DEF + 3 {
            let _ = self.cast_spell(
                player,
                GQI_SPELL_LEARN_GOS_T,
                crate::spells::CastTarget::SelfCast,
                crate::spells::CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
            // Clears the menus with no follow-up packet; Close is the closest outcome.
            return Some(GossipSelectOutcome::Close);
        }
        // Unhandled with no packet for other actions (unrepresentable outcome).
        None
    }

    /// `QuestRewarded_npc_knot_thimblejack`:
    /// quests 5525 / 7429 free Knot: the ball-and-chain is deleted and Knot
    /// walks out. Unhandled when nothing applies.
    fn npc_knot_thimblejack_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const GQI_QUEST_FREE_KNOT: u32 = 5525; // `QUEST_FREE_KNOT`.
        const GQI_QUEST_FREE_KNOT_REPEATABLE: u32 = 7429; // `QUEST_FREE_KNOT_REPEATABLE`.
        const GQI_GO_KNOTS_BALL_AND_CHAIN: u32 = 179511; // `GO_KNOTS_BALL_AND_CHAIN`.
        const GQI_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01; // UNIT_NPC_FLAG_GOSSIP.
        const GQI_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02; // UNIT_NPC_FLAG_QUESTGIVER.
        let _ = player;
        // No instance data: the oracle skips to false
        // (`instance_dire_maul.cpp:989-1007`).
        if self.dire_maul().is_none() {
            return false;
        }
        if quest_id != GQI_QUEST_FREE_KNOT && quest_id != GQI_QUEST_FREE_KNOT_REPEATABLE {
            return false;
        }
        // (`dire_maul.cpp` Knot rewarded: nearest ball-and-chain delete.)
        if let Some(ball) =
            self.nearest_gameobject_with_entry(npc, GQI_GO_KNOTS_BALL_AND_CHAIN, 20.0)
        {
            self.despawn_gameobject_now(ball);
        }
        let flags = self.object_get_field(npc, offsets::UNIT_NPC_FLAGS);
        let _ = self.object_set_field(
            npc,
            u32::from(offsets::UNIT_NPC_FLAGS),
            flags & !(GQI_UNIT_NPC_FLAG_GOSSIP | GQI_UNIT_NPC_FLAG_QUESTGIVER),
        );
        // Moves to point 1 (518.325, 542.00, -23.901, no orientation given).
        self.creature_move_point(
            npc,
            1,
            Position::new(518.325, 542.00, -23.901, 0.0),
            0,
            0.0,
            0.0,
        );
        // Handled (`instance_dire_maul.cpp:1004-1005`).
        true
    }

    /// `GossipHello_boss_kromcrush`:
    /// tribute-DONE picks the king row, else the guard row. Unhandled
    /// without an instance.
    fn boss_kromcrush_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_KROMCRUSH_TEXT: [(u32, &str); 4] = [
            (
                6913,
                "Um, I'm taking some prisoners we found outside before the king for punishment.",
            ),
            (
                6915,
                "Er... that's how I found them. I wanted to show the king that they were a threat. Say Captain... I overhead Guard Fengus calling you a fat, useless knoll lover. ",
            ),
            (
                6914,
                "So, now that I'm the king... what have you got for me?!",
            ),
            (6920, "This sounds like a task worthy of the new king!"),
        ]; // sKromcrushGossips.
        let _ = player;
        self.dire_maul()?;
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `instance_dire_maul.cpp:1489-1490`).
        let menu_item = if self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) == Some(DONE) {
            2
        } else {
            0
        };
        let (text_id, text) = GQI_KROMCRUSH_TEXT[menu_item];
        let items = vec![GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: text.to_string(),
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF,
        }];
        let _ = npc;
        Some(GossipMenuData { text_id, items })
    }

    /// `GossipSelect_boss_kromcrush`:
    /// action 1000 shows the follow-up row; action 1001 closes and either flags
    /// the king questgiver (tribute DONE) or sends Kromcrush to Fengus.
    fn boss_kromcrush_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GQI_KROMCRUSH_TEXT: [(u32, &str); 4] = [
            (
                6913,
                "Um, I'm taking some prisoners we found outside before the king for punishment.",
            ),
            (
                6915,
                "Er... that's how I found them. I wanted to show the king that they were a threat. Say Captain... I overhead Guard Fengus calling you a fat, useless knoll lover. ",
            ),
            (
                6914,
                "So, now that I'm the king... what have you got for me?!",
            ),
            (6920, "This sounds like a task worthy of the new king!"),
        ]; // sKromcrushGossips.
        const GQI_UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x02; // UNIT_NPC_FLAG_QUESTGIVER.
        let _ = (player, sender);
        let tribute_done = self.dm_get_data(DM_TYPE_GORDOK_TRIBUTE) == Some(DONE);
        let menu_item = if tribute_done { 3 } else { 1 };
        if action == GOSSIP_ACTION_INFO_DEF {
            let (text_id, text) = GQI_KROMCRUSH_TEXT[menu_item];
            let menu = GossipMenuData {
                text_id,
                items: vec![GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: text.to_string(),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 1,
                }],
            };
            return Some(GossipSelectOutcome::ShowMenu(menu));
        }
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            if menu_item == 3 {
                let flags = self.object_get_field(npc, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    npc,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | GQI_UNIT_NPC_FLAG_QUESTGIVER,
                );
            } else {
                // (`instance_dire_maul.cpp` kromcrush tribute select:
                // `goToFengus` scripted walk to Fengus.)
                self.kromcrush_go_to_fengus(npc);
            }
            return Some(GossipSelectOutcome::Close);
        }
        // Unhandled with no packet for other actions (unrepresentable outcome).
        None
    }

    /// `OnGossipHello_npc_sergeant_bly`: pyramid
    /// `KILLED_ALL_TROLLS` offers the battlefield item (menu 1517); `NOT_STARTED`
    /// shows 1515; otherwise 1516. Unhandled without an instance.
    fn npc_sergeant_bly_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_MENU_BLY_FIGHT: u32 = 1517;
        const GQI_MENU_BLY_IDLE: u32 = 1515;
        const GQI_MENU_BLY_BUSY: u32 = 1516;
        let _ = npc;
        let phase = self.zf_get_data(ZF_EVENT_PYRAMID)?;
        let mut items = Vec::new();
        let text_id = if phase == ZF_PYRAMID_KILLED_ALL_TROLLS {
            items.push(GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: "That's it! I'm tired of helping you out.  It's time we settled things on the battlefield!".to_string(),
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF + 1,
        });
            GQI_MENU_BLY_FIGHT
        } else if phase == ZF_PYRAMID_NOT_STARTED {
            GQI_MENU_BLY_IDLE
        } else {
            GQI_MENU_BLY_BUSY
        };
        let _ = player;
        Some(GossipMenuData { text_id, items })
    }

    /// `OnGossipSelect_npc_sergeant_bly`: action 1001
    /// closes the menu and starts Bly's crew event.
    fn npc_sergeant_bly_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        let _ = (player, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            // (`zulfarrak/zulfarrak.cpp` bly select: `OnScriptEventHappened`
            // post-gossip step.)
            self.sergeant_bly_on_script_event(npc, 0, 0);
        }
        Some(GossipSelectOutcome::Close)
    }

    /// `GossipHello_npc_disciple_of_naralex`: the instance `SPECIAL`
    /// arm sets menu 202 (`instance_wailing_caverns.cpp:163-168`); the
    /// menu option row itself lives in world DB, so the hello mirrors
    /// the menu id with no hardcoded item, and the select below starts
    /// the escort.
    fn npc_disciple_of_naralex_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        let _ = (player, npc);
        Some(GossipMenuData {
            text_id: DISC_GOSSIP_MENU_SPECIAL,
            items: Vec::new(),
        })
    }

    /// `GossipSelect_npc_disciple_of_naralex`: action 1001 fires the
    /// script event (`wailing_caverns.cpp:587-601`: `TYPE_DISCIPLE ==
    /// SPECIAL` starts the escort), then always closes.
    fn npc_disciple_of_naralex_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        let _ = sender;
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            self.disciple_on_script_event(npc, player);
        }
        Some(GossipSelectOutcome::Close)
    }

    /// `OnGossipHello_npc_weegli_blastfuse`: pyramid
    /// `KILLED_ALL_TROLLS` offers the blow-the-door item (menu 1514);
    /// `NOT_STARTED` shows 1511; otherwise 1513. Unhandled without
    /// an instance.
    fn npc_weegli_blastfuse_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GQI_MENU_WEEGLI_READY: u32 = 1514;
        const GQI_MENU_WEEGLI_IDLE: u32 = 1511;
        const GQI_MENU_WEEGLI_BUSY: u32 = 1513;
        let _ = npc;
        let phase = self.zf_get_data(ZF_EVENT_PYRAMID)?;
        let mut items = Vec::new();
        let text_id = if phase == ZF_PYRAMID_KILLED_ALL_TROLLS {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: "Will you blow up that door now?".to_string(),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF + 1,
            });
            GQI_MENU_WEEGLI_READY
        } else if phase == ZF_PYRAMID_NOT_STARTED {
            GQI_MENU_WEEGLI_IDLE
        } else {
            GQI_MENU_WEEGLI_BUSY
        };
        let _ = player;
        Some(GossipMenuData { text_id, items })
    }

    /// `OnGossipSelect_npc_weegli_blastfuse`: action
    /// 1001 closes the menu and sends Weegli to blow the door.
    fn npc_weegli_blastfuse_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        let _ = (player, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            // (`zulfarrak/zulfarrak.cpp` weegli select:
            // `OnScriptEventHappened` starts the `DestroyDoor` run; the
            // charge/door-use ticks run in the converted update.)
            self.weegli_blastfuse_on_script_event(npc, 0, 0);
        }
        Some(GossipSelectOutcome::Close)
    }

    // ---- gq_kal_a ----
    /// `QuestAccept_npc_ruul_snowhoof` (`ashenvale.cpp:81-92`):
    /// quest 6482 sets escort faction/stand and starts the escort.
    fn npc_ruul_snowhoof_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_FREEDOM_TO_RUUL: u32 = 6482;
        // `FACTION_ESCORTEE`.
        const FACTION_ESCORTEE: u32 = 33;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`).
        const STAND_STATE_STAND: u8 = 0;
        if quest_id != QUEST_FREEDOM_TO_RUUL {
            return;
        }
        self.set_faction_template_id(npc, FACTION_ESCORTEE);
        self.set_stand_state(npc, STAND_STATE_STAND);
        self.escort_start(npc, false, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_torek`:
    /// quest 6544 plays `SAY_READY`, flips raider faction, starts escort.
    fn npc_torek_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_TOREK_ASSULT: u32 = 6544;
        const SAY_READY: i32 = 8284;
        // (`ashenvale.cpp:207-226`: Torek + nearby raiders go
        // Orgrimmar-temporary, then `Start(true, ...)`.)
        const FACTION_ORGRIMMAR: u32 = 1174;
        const NPC_SPLINTERTREE_RAIDER: u32 = 12859;
        if quest_id != QUEST_TOREK_ASSULT {
            return;
        }
        // TODO comment about companions is informational only.
        self.do_script_text(SAY_READY, npc, Some(player), -1);
        self.set_faction_temporary(npc, FACTION_ORGRIMMAR, TEMPFACTION_RESTORE_RESPAWN);
        if let Some(raider) = self.nearest_creature_with_entry(npc, NPC_SPLINTERTREE_RAIDER, 40.0) {
            self.set_faction_temporary(raider, FACTION_ORGRIMMAR, TEMPFACTION_RESTORE_RESPAWN);
        }
        // Nearest-only: the oracle flips every raider in 40.0f; single
        // spawn data carries one raider, the extra flips are unobservable
        // there (narrowed remainder).
        self.escort_start(npc, true, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_feero_ironhand`:
    /// quest 976 plays `SAY_QUEST_START`, sets escort faction, starts escort.
    fn npc_feero_ironhand_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_SUPPLIES_TO_AUBERDINE: u32 = 976;
        const SAY_QUEST_START: i32 = 1292;
        // `FACTION_ESCORT_A_NEUTRAL_PASSIVE` + `UNIT_FLAG_IMMUNE_TO_NPC`
        // (`ashenvale.cpp:386-399`).
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_SUPPLIES_TO_AUBERDINE {
            return;
        }
        self.do_script_text(SAY_QUEST_START, npc, Some(player), -1);
        self.set_faction_template_id(npc, FACTION_ESCORT_A_NEUTRAL_PASSIVE);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.escort_start(npc, true, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_kerlonian` (`darkshore.cpp:181-195`):
    /// quest 5321 wakes Kerlonian and starts the follow.
    fn npc_kerlonian_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_SLEEPER_AWAKENED: u32 = 5321;
        const SAY_KER_START: i32 = 6540;
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`).
        const STAND_STATE_STAND: u8 = 0;
        if quest_id != QUEST_SLEEPER_AWAKENED {
            return;
        }
        self.unit_set_byte(npc, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.do_script_text(SAY_KER_START, npc, Some(player), -1);
        self.follower_start(
            npc,
            player,
            FACTION_ESCORT_A_NEUTRAL_PASSIVE,
            QUEST_SLEEPER_AWAKENED,
            crate::pets::PET_FOLLOW_DIST,
        );
    }

    /// `QuestAccept_npc_prospector_remtravel`:
    /// quest 731 sets escort faction, emotes, starts escort.
    fn npc_prospector_remtravel_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_ABSENT_MINDED_PT2: u32 = 731;
        const SAY_REM_START: i32 = 925;
        const EMOTE_ONESHOT_QUESTION: u32 = 6;
        // `FACTION_ESCORT_A_NEUTRAL_PASSIVE` + `UNIT_FLAG_IMMUNE_TO_NPC`
        // (`darkshore.cpp:311-327`, instant-respawn start).
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_ABSENT_MINDED_PT2 {
            return;
        }
        self.set_faction_template_id(npc, FACTION_ESCORT_A_NEUTRAL_PASSIVE);
        self.do_script_text(SAY_REM_START, npc, Some(player), -1);
        self.handle_emote_command(npc, EMOTE_ONESHOT_QUESTION);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.escort_start(npc, false, Some(player), quest_id, true, false);
    }

    /// `GossipHello_npc_threshwackonator`:
    /// quest 2078-incomplete offers the insert-key item; menu text is the
    /// creature DB gossip id.
    fn npc_threshwackonator_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const QUEST_GYROMAST_REV: u32 = 2078;
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        let mut items = Vec::new();
        if self
            .player(player)
            .is_some_and(|p| p.quest_status(QUEST_GYROMAST_REV) == 3)
        {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: "[PH] Insert key".to_string(),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF + 1,
            });
        }
        // DB gossip_menu_id of the creature.
        let text_id = self.creature(npc).map_or(0, |c| c.gossip_menu_id);
        Some(GossipMenuData { text_id, items })
    }

    /// `GossipSelect_npc_threshwackonator`:
    /// action 1001 closes the menu, emotes, and starts the follow.
    fn npc_threshwackonator_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const EMOTE_START: i32 = 3012;
        let _ = (player, sender);
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            self.do_script_text(EMOTE_START, npc, None, -1);
            // `StartFollow(player)` with no faction keeps the template
            // faction (`darkshore.cpp:392-396`).
            self.follower_start(npc, player, 0, 0, crate::pets::PET_FOLLOW_DIST);
            return Some(GossipSelectOutcome::Close);
        }
        // Verified against the oracle (`darkshore.cpp:386-400`): it
        // closes the menu explicitly only on 1001 but returns handled
        // on every action, which closes the menu with nothing further
        // — `Close` for non-1001 is faithful, and the follow only
        // starts on 1001.
        Some(GossipSelectOutcome::Close)
    }

    /// `QuestAccept_npc_therylune` (`darkshore.cpp:447-461`):
    /// quest 945 starts the escort, plays `SAY_THERYLUNE_START`, sets faction.
    fn npc_therylune_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_ID_THERYLUNE_ESCAPE: u32 = 945;
        const SAY_THERYLUNE_START: i32 = 1189;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_ID_THERYLUNE_ESCAPE {
            return;
        }
        self.escort_start(npc, false, Some(player), quest_id, false, false);
        self.do_script_text(SAY_THERYLUNE_START, npc, Some(player), -1);
        self.set_faction_temporary(npc, 79, TEMPFACTION_RESTORE_RESPAWN);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
    }

    /// `QuestAccept_npc_volcor` (`darkshore.cpp:586-609`
    /// `StartEscort` via `QuestAccept_npc_volcor` at :751-760):
    /// quests 994/995 start the volcor escort.
    fn npc_volcor_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_ESCAPE_THROUGH_FORCE: u32 = 994;
        const QUEST_ESCAPE_THROUGH_STEALTH: u32 = 995;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`).
        const STAND_STATE_STAND: u8 = 0;
        // `FACTION_FRIENDLY` (`darkshore.cpp` stealth arm).
        const FACTION_FRIENDLY: u32 = 35;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_ESCAPE_THROUGH_FORCE && quest_id != QUEST_ESCAPE_THROUGH_STEALTH {
            return;
        }
        self.set_stand_state(npc, STAND_STATE_STAND);
        self.set_facing_to_object(npc, player);
        if quest_id == QUEST_ESCAPE_THROUGH_STEALTH {
            // Stealth runs paused (faction may not be blizzlike,
            // per the oracle comment).
            self.set_faction_temporary(npc, FACTION_FRIENDLY, TEMPFACTION_RESTORE_RESPAWN);
            self.escort_start(npc, true, Some(player), quest_id, false, false);
            self.escort_set_paused(npc, true);
        } else {
            // Force walks, drops the NPC-immune flag.
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
        }
        // Narrowed remainder: the force-dialogue state plus the
        // WaypointReached ambush summons and dialogue (escort-content
        // follow-up owns the volcor waypoint script).
    }

    /// `QuestComplete_npc_terenthis` (`darkshore.cpp:855-884`):
    /// registered as pQuestRewardedNPC; the return value gates the
    /// `quest_end_scripts` run — false lets the `CompleteScript` DB
    /// script take over from here. Quest 994/995 summons Sentinel
    /// Selarin, quest 985 checks Grimclaw.
    fn npc_terenthis_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_ESCAPE_THROUGH_FORCE: u32 = 994;
        const QUEST_ESCAPE_THROUGH_STEALTH: u32 = 995;
        const QUEST_HOW_BIG_A_THREAT_2: u32 = 985;
        const NPC_SENTINEL_SELARIN: u32 = 3694;
        const NPC_GRIMCLAW: u32 = 3695;
        const TEMPSUMMON_TIMED_COMBAT_OR_DEAD_DESPAWN: u32 = 9;
        let _ = player;
        if quest_id == QUEST_ESCAPE_THROUGH_FORCE || quest_id == QUEST_ESCAPE_THROUGH_STEALTH {
            // Sentinel already stands nearby: prevent starting the
            // DB script (`darkshore.cpp:865-866`).
            if self
                .nearest_creature_with_entry(npc, NPC_SENTINEL_SELARIN, 40.0)
                .is_some()
            {
                return true;
            }
            let at = mangos_movement::movement_info::Position::new(6409.01, 381.597, 13.7997, 1.0);
            if let Some(summoned) = self.summon_creature(
                NPC_SENTINEL_SELARIN,
                at,
                npc,
                TEMPSUMMON_TIMED_COMBAT_OR_DEAD_DESPAWN,
                120000,
            ) {
                self.set_walk(summoned, false);
                // Summoned: let the quest-end DB script take over
                // (`darkshore.cpp:867-871`).
                return false;
            }
            // Summon failed: prevent starting the DB script
            // (`darkshore.cpp:872-873`).
            return true;
        } else if quest_id == QUEST_HOW_BIG_A_THREAT_2 {
            // Grimclaw nearby prevents the DB script, else the DB
            // script takes over (`darkshore.cpp:875-881`).
            return self
                .nearest_creature_with_entry(npc, NPC_GRIMCLAW, 40.0)
                .is_some();
        }
        // Any other quest: the DB script takes over
        // (`darkshore.cpp:883`).
        false
    }

    /// `QuestAccept_npc_melizza_brimbuzzle` (`desolace.cpp:225-234`):
    /// quest 6132 starts the escort.
    fn npc_melizza_brimbuzzle_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_GET_ME_OUT_OF_HERE: u32 = 6132;
        if quest_id != QUEST_GET_ME_OUT_OF_HERE {
            return;
        }
        self.escort_start(npc, false, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_dalinda_malem` (`desolace.cpp:271-283`):
    /// quest 1440 sets escort faction and starts the escort.
    fn npc_dalinda_malem_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_RETURN_TO_VAHLARRIEL: u32 = 1440;
        // `FACTION_ESCORT_A_NEUTRAL_PASSIVE` + `UNIT_FLAG_IMMUNE_TO_NPC`.
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_RETURN_TO_VAHLARRIEL {
            return;
        }
        self.set_faction_temporary(
            npc,
            FACTION_ESCORT_A_NEUTRAL_PASSIVE,
            TEMPFACTION_RESTORE_RESPAWN,
        );
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.escort_start(npc, false, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_cork_gizelton` (`desolace.cpp:956-965`):
    /// quest 5821 resumes the caravan path.
    fn npc_cork_gizelton_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_TOP: u32 = 5821;
        if quest_id != QUEST_TOP {
            return;
        }
        // Narrowed remainder: `ResumePath` arms Cork's own caravan AI
        // (`m_bWaitingForDepart`, player guid, `GiveQuest(false)` plus the
        // waypoint/dialogue machine — `desolace.cpp:772-780`), not the
        // generic escort framework; the follow-up escort-content slice
        // owns the Cork caravan port.
        let _ = (player, npc);
    }

    /// `QuestAccept_npc_rigger_gizelton` (`desolace.cpp:967-979`):
    /// quest 5943 resumes Cork's caravan path via the nearby Cork.
    fn npc_rigger_gizelton_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_BOTTOM: u32 = 5943;
        const NPC_CORK_GIZELTON: u32 = 11625;
        if quest_id != QUEST_BOTTOM {
            return;
        }
        let _ = self.nearest_creature_with_entry(npc, NPC_CORK_GIZELTON, 100.0);
        // Narrowed remainder: same Cork caravan AI as the Cork arm above
        // (follow-up escort-content owns it).
        let _ = player;
    }

    /// `QuestAccept_celebras_spirit`:
    /// quest 7046 resets the spirit AI, plays `SAY_ACCEPT`, starts escort.
    fn celebras_spirit_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_SCEPTER: u32 = 7046;
        const SAY_ACCEPT: i32 = 8952;
        if quest_id != QUEST_SCEPTER {
            return;
        }
        // Celebras spirit quest-accepted: reset,
        // text, escort start (run).
        self.creature_script_reset(npc);
        self.do_script_text(SAY_ACCEPT, npc, None, -1);
        self.escort_start(npc, true, Some(player), quest_id, false, false);
        // Narrowed remainder: the celebras waypoint/phase event machine
        // (`JustStartedEscort` pause + phase timers); the follow-up
        // escort-content slice owns it.
    }

    /// `GossipHello_npc_lady_jaina_proudmoore`: autograph item on quest 558;
    /// menu text follows Missing Diplomat chain (1267 -> 3158, else 3157).
    fn npc_lady_jaina_proudmoore_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const QUEST_JAINAS_AUTOGRAPH: u32 = 558;
        const QUEST_MISSING_DIPLO_PT16: u32 = 1324;
        const QUEST_MISSING_DIPLO_PT17: u32 = 1267;
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `dustwallow_marsh.cpp:360-378`) except the PT16 arm, which shows
        // the 1267 offer directly (narrowed below).
        let incomplete = |qid: u32| {
            self.player(player)
                .is_some_and(|p| p.quest_status(qid) == 3)
        };
        let complete = |qid: u32| {
            self.player(player)
                .is_some_and(|p| p.quest_status(qid) == 1)
        };
        let mut items = Vec::new();
        if incomplete(QUEST_JAINAS_AUTOGRAPH) {
            items.push(GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text: "I know this is rather silly but i have a young ward who is a bit shy and would like your autograph.".to_string(),
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF,
        });
        }
        if complete(QUEST_MISSING_DIPLO_PT17) {
            return Some(GossipMenuData {
                text_id: 3158,
                items,
            });
        }
        if complete(QUEST_MISSING_DIPLO_PT16) {
            // Narrowed remainder (`dustwallow_marsh.cpp:380-381`):
            // `SendPreparedQuest` shows the 1267 quest offer directly,
            // which needs a hello→quest-offer outcome channel (the hello
            // dispatch returns gossip menus only). Until that channel
            // exists, the arm falls through to the default menu, where
            // the script-arm quest rows still offer the quest.
            return None;
        }
        let _ = npc;
        Some(GossipMenuData {
            text_id: 3157,
            items,
        })
    }

    /// `GossipSelect_npc_lady_jaina_proudmoore`: action 1000 shows menu 7012 and
    /// casts Jaina's autograph spell on the player.
    fn npc_lady_jaina_proudmoore_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const SPELL_JAINAS_AUTOGRAPH: u32 = 23122;
        let _ = (npc, sender);
        if action != GOSSIP_ACTION_INFO_DEF {
            return None;
        }
        let menu = GossipMenuData {
            text_id: 7012,
            items: Vec::new(),
        };
        let _ = self.cast_spell(
            player,
            SPELL_JAINAS_AUTOGRAPH,
            crate::spells::CastTarget::Unit(player),
            crate::spells::CastOptions {
                triggered: false,
                skip_known: true,
                ..Default::default()
            },
        );
        Some(GossipSelectOutcome::ShowMenu(menu))
    }

    /// `QuestRewarded_npc_archmage_tervosh`: quest 1265 plays text 1751 and
    /// casts Proudmoore's Defense on the player.
    /// `QuestRewarded_npc_archmage_tervosh` (`dustwallow_marsh.cpp:182-203`):
    /// quest 1265 says the farewell line and casts Proudmoore's Defense;
    /// always handled (the oracle returns true on every path — the
    /// null guard cannot fire at this call site).
    fn npc_archmage_tervosh_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_MISSING_DIPLO_PT14: u32 = 1265;
        const TERVOSH_SAY_ON_QUEST_MD_PT14: i32 = 1751;
        const SPELL_PROUDMOORES_DEFENSE: u32 = 7120;
        if quest_id == QUEST_MISSING_DIPLO_PT14 {
            // The `dynamic_cast` gate (`dustwallow_marsh.cpp:189`) always
            // succeeds here: this arm runs only for script
            // `npc_archmage_tervosh`, which binds `ArchmageTervoshAi`
            // (`content.rs:1123`).
            self.do_script_text(TERVOSH_SAY_ON_QUEST_MD_PT14, npc, None, -1);
            let _ = self.cast_spell(
                npc,
                SPELL_PROUDMOORES_DEFENSE,
                crate::spells::CastTarget::Unit(player),
                crate::spells::CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        true
    }

    /// `QuestAccept_npc_stinky_ignatz` (`dustwallow_marsh.cpp:573-585`):
    /// quests 1222/1270 set faction 113/stand and start the escort.
    fn npc_stinky_ignatz_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_STINKYS_ESCAPE_A: u32 = 1222;
        const QUEST_STINKYS_ESCAPE_H: u32 = 1270;
        // `FACTION_ESCORT_N_NEUTRAL_PASSIVE`.
        const FACTION_ESCORT_N_NEUTRAL_PASSIVE: u32 = 113;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`).
        const STAND_STATE_STAND: u8 = 0;
        if quest_id != QUEST_STINKYS_ESCAPE_A && quest_id != QUEST_STINKYS_ESCAPE_H {
            return;
        }
        self.set_faction_template_id(npc, FACTION_ESCORT_N_NEUTRAL_PASSIVE);
        self.set_stand_state(npc, STAND_STATE_STAND);
        self.escort_start(npc, false, Some(player), quest_id, false, false);
    }

    /// `QuestAccept_npc_captured_arkonarin` (`felwood.cpp:275-291`):
    /// quest 5203 stands Arkonarin, opens the cage, starts the escort.
    fn npc_captured_arkonarin_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_ID_RESCUE_JAEDENAR: u32 = 5203;
        const GO_ARKONARIN_CAGE: u32 = 176306;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`) +
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_ID_RESCUE_JAEDENAR {
            return;
        }
        self.escort_start(npc, false, Some(player), quest_id, false, false);
        self.set_stand_state(npc, STAND_STATE_STAND);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        if let Some(cage) = self.nearest_gameobject_with_entry(npc, GO_ARKONARIN_CAGE, 5.0) {
            self.go_use_direct(npc, cage);
        }
    }

    /// `QuestAccept_npc_arei` (`felwood.cpp:471-483`):
    /// quest 4261 starts the escort, sets faction, plays `SAY_AREI_ESCORT_START`.
    fn npc_arei_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_ID_ANCIENT_SPIRIT: u32 = 4261;
        const SAY_AREI_ESCORT_START: i32 = 5004;
        // `FACTION_ESCORT_A_NEUTRAL_PASSIVE`.
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        if quest_id != QUEST_ID_ANCIENT_SPIRIT {
            return;
        }
        self.escort_start(npc, false, Some(player), quest_id, false, false);
        self.set_faction_temporary(
            npc,
            FACTION_ESCORT_A_NEUTRAL_PASSIVE,
            TEMPFACTION_RESTORE_RESPAWN,
        );
        self.do_script_text(SAY_AREI_ESCORT_START, npc, Some(player), -1);
    }

    /// `GossipHello_npc_screecher_spirit`:
    /// fixed menu 2039, kill credit, then unselectable.
    fn npc_screecher_spirit_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        // `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h`).
        const UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
        let entry = self.creature(npc).map_or(0, |c| c.info.entry);
        // Kill credit for the spirit on talk.
        self.quest_kill_credit_one(player, npc, entry);
        self.object_add_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_NOT_SELECTABLE,
        );
        Some(GossipMenuData {
            text_id: 2039,
            items: Vec::new(),
        })
    }

    /// `QuestAccept_npc_shay_leafrunner` (`feralas.cpp:214-224`):
    /// quest 2845 plays `SAY_ESCORT_START` and starts the follow.
    fn npc_shay_leafrunner_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_ID_WANDERING_SHAY: u32 = 2845;
        const SAY_ESCORT_START: i32 = 3921;
        // `FACTION_ESCORT_A_NEUTRAL_PASSIVE` + `UNIT_FLAG_IMMUNE_TO_NPC`.
        const FACTION_ESCORT_A_NEUTRAL_PASSIVE: u32 = 10;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_ID_WANDERING_SHAY {
            return;
        }
        self.do_script_text(SAY_ESCORT_START, npc, None, -1);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        // `StartFollow(pPlayer, faction, pQuest, 5)` (`feralas.cpp:221`):
        // follow distance 5, not the pet default.
        self.follower_start(npc, player, FACTION_ESCORT_A_NEUTRAL_PASSIVE, quest_id, 5.0);
        // `BeforeStartFollow` timer arming (`:141-146`).
        self.shay_on_quest_accept(npc);
    }

    /// `QuestAccept_npc_kindal_moonweaver` (`feralas.cpp:852-880`):
    /// quest 2969 plays `SAY_KINDAL_BEGIN`, starts the follow + sprite event.
    fn npc_kindal_moonweaver_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_FREEDOM_FOR_ALL_CREATURES: u32 = 2969;
        const SAY_KINDAL_BEGIN: i32 = 4079;
        // `FACTION_ESCORTEE_KINDAL` (`feralas.cpp`) + stand/immune bits.
        const FACTION_ESCORTEE_KINDAL: u32 = 231;
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id != QUEST_FREEDOM_FOR_ALL_CREATURES {
            return;
        }
        // Faces the player.
        self.set_facing_to_object(npc, player);
        self.set_stand_state(npc, STAND_STATE_STAND);
        self.object_remove_flag(
            npc,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
        self.do_script_text(SAY_KINDAL_BEGIN, npc, Some(player), -1);
        self.follower_start(
            npc,
            player,
            FACTION_ESCORTEE_KINDAL,
            quest_id,
            crate::pets::PET_FOLLOW_DIST,
        );
        // `BeginEvent` (`feralas.cpp:863`): cage GO state + sprite-darter
        // wiring (S12 kindal-cage GO arm).
        self.kindal_begin_event(npc);
        self.follower_set_paused(npc, true);
        self.follower_set_unpause_in(npc, 3000);
        // Narrowed remainder: `OnEscortFailed` aggro-fail say
        // (`SAY_KINDAL_FAIL_TIMER`): no per-script escort-failed
        // dispatcher exists yet (`creature_script_escort_failed` is a
        // stub; escort-framework follow-up, not S12).
    }

    // ---- gq_kal_b ----

    /// `GossipHello_npc_plucky_johnson`.
    fn plucky_johnson_gossip_hello(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const QUEST_SCOOP: u32 = 1950;
        let mut items = Vec::new();
        if self.player_quest_incomplete(player, QUEST_SCOOP) {
            items.push(GossipItem {
                icon: GOSSIP_ICON_CHAT,
                text: String::from("Please tell me the Phrase.."),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF,
            });
        }
        Some(GossipMenuData {
            text_id: 720,
            items,
        })
    }

    /// `GossipSelect_npc_plucky_johnson`.
    fn plucky_johnson_gossip_select(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const QUEST_SCOOP: u32 = 1950;
        if action == GOSSIP_ACTION_INFO_DEF {
            // (`thousand_needles.cpp:287-296`: menu 738 + explore credit.)
            self.area_explored_or_event_happens(player, QUEST_SCOOP);
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: 738,
                items: Vec::new(),
            }));
        }
        // No menu for other actions; no modeled behavior.
        None
    }

    /// `GossipHello_npc_simone_the_inconspicuous`.
    fn simone_the_inconspicuous_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const QUEST_STAVE_OF_THE_ANCIENTS: u32 = 7636;
        let mut items = Vec::new();
        if self.player_quest_incomplete(player, QUEST_STAVE_OF_THE_ANCIENTS) {
            items.push(GossipItem {
                icon: 0,
                text: String::from("Show me your real face, demon."),
                sender: GOSSIP_SENDER_MAIN,
                action: GOSSIP_ACTION_INFO_DEF,
            });
        }
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items,
        })
    }

    /// `GossipSelect_npc_simone_the_inconspicuous`
    /// (`ungoro_crater.cpp:873-879`): close, begin the reveal event, laugh.
    fn simone_the_inconspicuous_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        _action: u32,
    ) -> Option<GossipSelectOutcome> {
        const EMOTE_ONESHOT_LAUGH: u32 = 11;
        self.inconspicuous_begin_event(npc, player);
        self.handle_emote_command(npc, EMOTE_ONESHOT_LAUGH);
        Some(GossipSelectOutcome::Close)
    }

    /// `GossipHello_npc_Krug_SkullSplit` (`silithus.cpp:2690-2713`):
    /// incomplete + `NOT_STARTED` offers `Continue`; incomplete + `COMPLETE`
    /// shows the quest menu (via the script-arm quest rows); else the
    /// plain menu.
    fn krug_skullsplit_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const QUEST_FIELD_DUTY: u32 = 8731;
        use crate::content::KRUG_EVENT_NOT_STARTED;
        let status = self.krug_event_status(npc);
        if self.player_quest_incomplete(player, QUEST_FIELD_DUTY)
            && status == KRUG_EVENT_NOT_STARTED
        {
            return Some(GossipMenuData {
                text_id: self.gossip_text_id(npc),
                items: vec![GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: String::from("Continue."),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 1,
                }],
            });
        }
        // Covered by the script-arm quest rows (`on_gossip_hello`;
        // `silithus.cpp:2698-2703`): the COMPLETE-only gate stays
        // narrowed — the actor appends rows whenever the creature is
        // questgiver-flagged, so the STARTED/else arms list quests the
        // oracle omits.
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: Vec::new(),
        })
    }

    /// `GossipSelect_npc_Krug_SkullSplit`.
    fn krug_skullsplit_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        if action == GOSSIP_ACTION_INFO_DEF + 1 {
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: self.gossip_text_id(npc),
                items: vec![GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: String::from("Very well, let's go!"),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 2,
                }],
            }));
        }
        if action == GOSSIP_ACTION_INFO_DEF + 2 {
            // (`silithus.cpp:2716-2727`: `StartEvent` hunter-killer summon
            // + gossip-flag clear + respawn delay.)
            self.krug_start_event(npc, player);
            return Some(GossipSelectOutcome::Close);
        }
        None
    }

    /// `QuestAccept_npc_keeper_remulos` (`moonglade.cpp:895-917`):
    /// quests 8736/8447 clear the questgiver flag and start the escort.
    fn keeper_remulos_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_NIGHTMARE_MANIFESTS: u32 = 8736;
        const QUEST_WAKING_LEGENDS: u32 = 8447;
        // `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`).
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        if quest_id == QUEST_NIGHTMARE_MANIFESTS {
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.escort_set_max_distance(npc, 0.0);
        }
        if quest_id == QUEST_WAKING_LEGENDS {
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_piznik` (`stonetalon_mountains.cpp:138-157`):
    /// quest 1090 starts the piznik event.
    fn piznik_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_GERENOS_ORDERS: u32 = 1090;
        if quest_id == QUEST_GERENOS_ORDERS {
            // Narrowed remainder: `StartEvent` on the piznik gossip machine
            // (follow-up escort-content owns the port).
            let _ = (player, npc);
        }
    }

    /// `QuestAccept_npc_tooga` (`tanaris.cpp:177-186`).
    fn tooga_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_TOOGA: u32 = 1560;
        // `FACTION_ESCORT_N_FRIEND_PASSIVE` (`ScriptMgr.h:94`).
        const FACTION_ESCORT_N_FRIEND_PASSIVE: u32 = 290;
        if quest_id == QUEST_TOOGA {
            self.follower_start(
                npc,
                player,
                FACTION_ESCORT_N_FRIEND_PASSIVE,
                QUEST_TOOGA,
                crate::pets::PET_FOLLOW_DIST,
            );
        }
    }

    /// `QuestAccept_npc_mist` (`teldrassil.cpp:95-108`): quest 938
    /// sets the Darnassus temp faction, drops the NPC-immune flag,
    /// and starts the follow.
    fn mist_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_MIST: u32 = 938;
        // `FACTION_DARNASSUS` (`teldrassil.cpp:40`).
        const FACTION_DARNASSUS: u32 = 79;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_MIST {
            self.set_faction_temporary(npc, FACTION_DARNASSUS, TEMPFACTION_RESTORE_RESPAWN);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.follower_start(
                npc,
                player,
                FACTION_DARNASSUS,
                QUEST_MIST,
                crate::pets::PET_FOLLOW_DIST,
            );
        }
    }

    /// `QuestAccept_npc_gilthares` (`the_barrens.cpp:160-174`):
    /// quest 898 sets faction 232/stand and starts the escort.
    fn gilthares_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_FREE_FROM_HOLD: u32 = 898;
        const SAY_GIL_START: i32 = 1065;
        // `FACTION_ESCORT_H_NEUTRAL_ACTIVE` + stand/immune bits.
        const FACTION_ESCORT_H_NEUTRAL_ACTIVE: u32 = 232;
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_FREE_FROM_HOLD {
            self.set_faction_template_id(npc, FACTION_ESCORT_H_NEUTRAL_ACTIVE);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.set_stand_state(npc, STAND_STATE_STAND);
            self.do_script_text(SAY_GIL_START, npc, Some(player), -1);
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_wizzlecranks_shredder` (`the_barrens.cpp:549-560`):
    /// quest 863 sets faction 637 and starts the escort (run).
    fn wizzlecranks_shredder_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_ESCAPE: u32 = 863;
        const SAY_START: i32 = 1031;
        // `FACTION_RATCHET`.
        const FACTION_RATCHET: u32 = 637;
        if quest_id == QUEST_ESCAPE {
            self.do_script_text(SAY_START, npc, None, -1);
            self.set_faction_template_id(npc, FACTION_RATCHET);
            self.escort_start(npc, true, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_belnistrasz` (`razorfen_downs.cpp:275-287`):
    /// quest 3525 starts the escort and sets faction 250.
    fn belnistrasz_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_EXTINGUISHING_THE_IDOL: u32 = 3525;
        const SAY_BELNISTRASZ_READY: i32 = 4493;
        // `FACTION_ESCORT_N_NEUTRAL_ACTIVE`.
        const FACTION_ESCORT_N_NEUTRAL_ACTIVE: u32 = 250;
        if quest_id == QUEST_EXTINGUISHING_THE_IDOL {
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.do_script_text(SAY_BELNISTRASZ_READY, npc, Some(player), -1);
            self.set_faction_template_id(npc, FACTION_ESCORT_N_NEUTRAL_ACTIVE);
        }
    }

    /// `QuestAccept_npc_willix_the_importer`.
    fn willix_the_importer_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_WILLIX_THE_IMPORTER: u32 = 1144;
        const SAY_WILLIX_READY: i32 = 1482;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_WILLIX_THE_IMPORTER {
            // After 4.0.1 set run = true; this port keeps
            // the 1.12 walk (`Start(false, ...)`).
            self.escort_start(npc, false, Some(player), quest_id, false, false);
            self.do_script_text(SAY_WILLIX_READY, npc, Some(player), -1);
            self.set_faction_temporary(
                npc,
                WILLIX_FACTION_ESCORT_PASSIVE,
                TEMPFACTION_RESTORE_RESPAWN,
            );
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
        }
    }

    /// `QuestAccept_npc_lakota_windsong` (`thousand_needles.cpp:103-116`):
    /// quest 4904 sets escort faction and starts the escort.
    fn lakota_windsong_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_FREE_AT_LAST: u32 = 4904;
        const SAY_LAKO_START: i32 = 5926;
        // `FACTION_ESCORTEE` + `UNIT_FLAG_IMMUNE_TO_NPC`.
        const FACTION_ESCORTEE: u32 = 33;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_FREE_AT_LAST {
            self.do_script_text(SAY_LAKO_START, npc, Some(player), -1);
            self.set_faction_temporary(npc, FACTION_ESCORTEE, TEMPFACTION_RESTORE_RESPAWN);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_paoka_swiftmountain` (`thousand_needles.cpp:173-186`):
    /// quest 4770 sets faction 232 and starts the escort.
    fn paoka_swiftmountain_quest_accept(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_HOMEWARD: u32 = 4770;
        const SAY_START: i32 = 5648;
        // `FACTION_ESCORT_H_NEUTRAL_ACTIVE` + `UNIT_FLAG_IMMUNE_TO_NPC`.
        const FACTION_ESCORT_H_NEUTRAL_ACTIVE: u32 = 232;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_HOMEWARD {
            self.do_script_text(SAY_START, npc, Some(player), -1);
            self.set_faction_template_id(npc, FACTION_ESCORT_H_NEUTRAL_ACTIVE);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_ame01` (`ungoro_crater.cpp:102-115`):
    /// quest 4245 stands Ame, sets faction 113, starts the escort.
    fn ame01_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_CHASING_AME: u32 = 4245;
        // `FACTION_ESCORT_N_NEUTRAL_PASSIVE` + stand/immune bits.
        const FACTION_ESCORT_N_NEUTRAL_PASSIVE: u32 = 113;
        const STAND_STATE_STAND: u8 = 0;
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        if quest_id == QUEST_CHASING_AME {
            self.set_stand_state(npc, STAND_STATE_STAND);
            self.set_faction_temporary(
                npc,
                FACTION_ESCORT_N_NEUTRAL_PASSIVE,
                TEMPFACTION_RESTORE_RESPAWN,
            );
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.escort_start(npc, false, Some(player), quest_id, false, false);
        }
    }

    /// `QuestAccept_npc_ringo` (`ungoro_crater.cpp:308-321`).
    fn ringo_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_A_LITTLE_HELP: u32 = 4491;
        // `FACTION_ESCORT_N_NEUTRAL_PASSIVE` (`ScriptMgr.h:94`).
        const FACTION_ESCORT_N_NEUTRAL_PASSIVE: u32 = 113;
        // `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        // `UNIT_STAND_STATE_STAND` (`UnitDefines.h:105`).
        const STAND_STATE_STAND: u8 = 0;
        if quest_id == QUEST_A_LITTLE_HELP {
            self.unit_set_byte(npc, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_FIELD_FLAGS),
                UNIT_FLAG_IMMUNE_TO_NPC,
            );
            self.follower_start(
                npc,
                player,
                FACTION_ESCORT_N_NEUTRAL_PASSIVE,
                QUEST_A_LITTLE_HELP,
                crate::pets::PET_FOLLOW_DIST,
            );
        }
    }

    /// `QuestRewarded_npc_yehkinya` (`tanaris.cpp:361-374`): quest 8181
    /// starts the playerless escort (instant respawn) and walks Yehkinya;
    /// always handled.
    fn yehkinya_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_HAKKAR_EVENT: u32 = 8181;
        const SAY_HAKKAR_EVENT_1: i32 = 10456;
        if quest_id == QUEST_HAKKAR_EVENT {
            self.do_script_text(SAY_HAKKAR_EVENT_1, npc, Some(player), -1);
            self.escort_start(npc, true, None, 0, true, false);
            self.set_walk(npc, false);
        }
        true
    }

    /// `QuestComplete_npc_treshala_fallowbrook` (`teldrassil.cpp:116-128`):
    /// registered as `pQuestRewardedNPC`; always lets the DB script
    /// take over (the oracle comment notes there is nothing in the DB
    /// anyway).
    fn treshala_fallowbrook_quest_rewarded(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_MORTALITY_WANES: u32 = 1142;
        const EMOTE_ONESHOT_CRY: u32 = 18;
        // A quest-complete-style handler filed under REWARDED.
        if quest_id == QUEST_MORTALITY_WANES {
            self.handle_emote_command(npc, EMOTE_ONESHOT_CRY);
        }
        false
    }

    /// `QuestComplete_npc_Geologist_Larksbane` (`silithus.cpp:906-917`):
    /// registered as `pQuestRewardedNPC`; only quest 8315 (The Calling)
    /// is handled, every other quest lets the DB script take over.
    fn geologist_larksbane_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        // A quest-complete-style handler filed under REWARDED.
        if quest_id == 8315 {
            // (`silithus.cpp:636-642` crystal scene glue.)
            self.larksbane_quest_completed(npc);
            let _ = player;
            return true;
        }
        false
    }

    // ---- gq_world_custom ----
    /// `QuestAccept_npc_doctor` (`npcs_special.cpp:354-362`): quest
    /// 6622/6624 starts the triage event.
    fn npc_doctor_quest_accept(&mut self, player: ObjectGuid, npc: ObjectGuid, quest_id: u32) {
        const QUEST_TRIAGE_H: u32 = 6622;
        const QUEST_TRIAGE_A: u32 = 6624;
        if quest_id != QUEST_TRIAGE_A && quest_id != QUEST_TRIAGE_H {
            return;
        }
        // Patient summons tick in the converted doctor update; the
        // `GroupEventHappens`/`FailQuest` credit lands in `EndEvent`.
        self.doctor_begin_event(npc, player);
    }

    /// `QuestRewarded_npc_riggle_bassbait` (`npcs_special.cpp`):
    /// quest 8193 records the fishing winner and yells to zone;
    /// always handled (`VAR_STV_*`; texts 10608/10610/10609).
    fn npc_riggle_bassbait_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_MASTER_ANGLER: u32 = 8193;
        const VAR_STV_FISHING_PREV_WIN_TIME: u32 = 30021;
        const VAR_STV_FISHING_HAS_WINNER: u32 = 30056;
        const YELL_WINNER: i32 = 10610;
        // `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`).
        const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
        if quest_id == QUEST_MASTER_ANGLER {
            // Narrowed remainder: `SetSavedVariable(PREV_WIN_TIME,
            // time(nullptr))` needs wall-clock epoch seconds; Map tracks
            // ms-since-boot only (needs actor/system-time injection).
            let _ = VAR_STV_FISHING_PREV_WIN_TIME;
            // Persisted at once (S14; was in-memory-only before).
            self.set_saved_variable(VAR_STV_FISHING_HAS_WINNER, 1);
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.do_script_text(YELL_WINNER, npc, Some(player), -1);
        }
        true
    }

    /// `GossipHello_npc_kwee_peddlefeet`:
    /// contest-result menu (texts 8315/8316/8320); `false` (no menu) when the
    /// Love-is-in-the-Air event is running.
    /// `VAR_KWEE_*` 2200-2207, quests 8981/8993, `TEXT_ID_*` (`cpp:1831-1847`).
    fn npc_kwee_peddlefeet_gossip_hello(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const VAR_KWEE_HORDE: u32 = 2207;
        const VAR_KWEE_ALLIANCE: u32 = 2206;
        const TEXT_ID_VICTORY_A: u32 = 8315;
        const TEXT_ID_VICTORY_H: u32 = 8316;
        const TEXT_ID_TIE: u32 = 8320;
        // (`npcs_special.cpp:1989-2008`: world states, event gate,
        // winner-faction menu.)
        const VAR_KWEE_FIRST: u32 = 2200;
        const VAR_KWEE_LAST: u32 = 2207;
        // `EVENT_LOVE_IS_IN_THE_AIR` (`GameEventMgr.h`).
        const EVENT_LOVE_IS_IN_THE_AIR: u32 = 8;
        for var in VAR_KWEE_FIRST..=VAR_KWEE_LAST {
            let packet = crate::battlegrounds::build_update_world_state_packet(
                var,
                self.saved_variables.get(&var).copied().unwrap_or(0),
            );
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
        }
        if self.game_event_active(EVENT_LOVE_IS_IN_THE_AIR) {
            return None;
        }
        // The kwee `dynamic_cast` gate is vacuous (STATELESS AI binds by
        // script name); the winner faction recompute below reproduces
        // `SetVariables` from the 2206/2207 totals.
        let horde = self
            .saved_variables
            .get(&VAR_KWEE_HORDE)
            .copied()
            .unwrap_or(0);
        let alliance = self
            .saved_variables
            .get(&VAR_KWEE_ALLIANCE)
            .copied()
            .unwrap_or(0);
        let text_id = match horde.cmp(&alliance) {
            std::cmp::Ordering::Greater => TEXT_ID_VICTORY_H,
            std::cmp::Ordering::Less => TEXT_ID_VICTORY_A,
            std::cmp::Ordering::Equal => TEXT_ID_TIE,
        };
        let _ = player;
        Some(GossipMenuData {
            text_id,
            items: Vec::new(),
        })
    }

    /// `QuestRewarded_npc_kwee_peddlefeet` (`npcs_special.cpp:1849-1879`):
    /// quest 8981/8993 adds `ReqItemCount[0]` to the city boss var and the
    /// faction total (`CityZones`); always handled — the oracle returns
    /// true even on the wrong-quest arm.
    fn npc_kwee_peddlefeet_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_GIFT_H: u32 = 8981;
        const QUEST_GIFT_A: u32 = 8993;
        const VAR_KWEE_THRALL: u32 = 2200;
        const VAR_KWEE_TYRANDE: u32 = 2205;
        const VAR_KWEE_BOLVAR: u32 = 2203;
        const VAR_KWEE_ALLIANCE: u32 = 2206;
        const VAR_KWEE_HORDE: u32 = 2207;
        const CITY_ZONES: [u32; 6] = [1637, 1638, 1497, 1519, 1537, 1657];
        if quest_id == QUEST_GIFT_A || quest_id == QUEST_GIFT_H {
            // A missing template reads a zero count (the oracle sums
            // `ReqItemCount[0]` unconditionally).
            let count = self
                .stores
                .quest_templates
                .get(quest_id)
                .map_or(0, |template| template.req_item_counts[0]);
            // Reads the creature's zone; the player shares the interaction
            // position, and only the player zone helper exists on Map.
            let zone = self.player_zone_id(player);
            let mut boss_var = 0;
            let mut faction_var = 0;
            for i in VAR_KWEE_THRALL..=VAR_KWEE_TYRANDE {
                if zone == CITY_ZONES[(i - VAR_KWEE_THRALL) as usize] {
                    boss_var = i;
                    faction_var = if i < VAR_KWEE_BOLVAR {
                        VAR_KWEE_HORDE
                    } else {
                        VAR_KWEE_ALLIANCE
                    };
                }
            }
            if boss_var != 0 {
                let stock = self.get_saved_variable(boss_var, 0);
                // Persisted at once (S14; was in-memory-only before).
                self.set_saved_variable(boss_var, stock + count);
            }
            if faction_var != 0 {
                let stock = self.get_saved_variable(faction_var, 0);
                // Persisted at once (S14; was in-memory-only before).
                self.set_saved_variable(faction_var, stock + count);
            }
        }
        true
    }

    /// `GossipHello_npc_argent_emissary`: world-state pushes plus the
    /// four-question menu (text 8434).
    /// `VARIABLE_SI_*` = 17000 + subevent (with scourge-invasion event 17):
    /// attack count 17000, Winterspring
    /// 17090, Tanaris 17091, Azshara 17092, Blasted Lands 17093, Eastern
    /// Plaguelands 17094, Burning Steppes 17095. World-state ids 2219,
    /// 2279-2284.
    fn npc_argent_emissary_gossip_hello(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const BCT_OPTION_0: u32 = 12176;
        const BCT_OPTION_1: u32 = 12207;
        const BCT_OPTION_2: u32 = 12434;
        const BCT_OPTION_3: u32 = 12398;
        const BCT_GOSSIP: u32 = 8434;
        // (`scourge_invasion.cpp:1128-1139` argent emissary hello: 7x
        // `SendUpdateWorldState` from the saved vars.)
        const BCT_WORLD_STATES: [(u32, u32); 7] = [
            (2219, 17000),
            (2279, 17092),
            (2280, 17093),
            (2281, 17095),
            (2282, 17094),
            (2283, 17091),
            (2284, 17090),
        ];
        for (field, var) in BCT_WORLD_STATES {
            let packet = crate::battlegrounds::build_update_world_state_packet(
                field,
                self.saved_variables.get(&var).copied().unwrap_or(0),
            );
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
        }
        Some(GossipMenuData {
            text_id: BCT_GOSSIP,
            items: vec![
                GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: self.gossip_broadcast_text(BCT_OPTION_0, player),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 1,
                },
                GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: self.gossip_broadcast_text(BCT_OPTION_1, player),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 2,
                },
                GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: self.gossip_broadcast_text(BCT_OPTION_2, player),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 3,
                },
                GossipItem {
                    icon: GOSSIP_ICON_CHAT,
                    text: self.gossip_broadcast_text(BCT_OPTION_3, player),
                    sender: GOSSIP_SENDER_MAIN,
                    action: GOSSIP_ACTION_INFO_DEF + 4,
                },
            ],
        })
    }

    /// `GossipSelect_npc_argent_emissary`: every arm rebuilds a menu
    /// (never closes).
    /// Answer texts: 8471/8486/8573, sub-answers 8480/8482/8483/8484/8593/
    /// 8594, battle-count answers 8551/8554/8555, area-free 8481, back-option
    /// 12478, sub-options 12198/12201/12203/12205/12476/12477.
    fn npc_argent_emissary_gossip_select(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const GOSSIP_ICON_CHAT: u8 = 0;
        const GOSSIP_SENDER_MAIN: u32 = 1;
        const GOSSIP_ACTION_INFO_DEF: u32 = 1000;
        const BCT_OPTION: u32 = 12478;
        const BCT_OPTION_0: u32 = 12176;
        const BCT_OPTION_1: u32 = 12207;
        const BCT_OPTION_2: u32 = 12434;
        const BCT_OPTION_3: u32 = 12398;
        const BCT_SUB_0: u32 = 12198;
        const BCT_SUB_1: u32 = 12201;
        const BCT_SUB_2: u32 = 12203;
        const BCT_SUB_3: u32 = 12205;
        const BCT_SUB_4: u32 = 12476;
        const BCT_SUB_5: u32 = 12477;
        const BCT_GOSSIP: u32 = 8434;
        const BCT_A0: u32 = 8471;
        const BCT_A1: u32 = 8486;
        const BCT_A2: u32 = 8573;
        const BCT_A2S0: u32 = 8480;
        const BCT_A2S1: u32 = 8482;
        const BCT_A2S2: u32 = 8483;
        const BCT_A2S3: u32 = 8484;
        const BCT_A2S4: u32 = 8593;
        const BCT_A2S5: u32 = 8594;
        const BCT_B0: u32 = 8551;
        const BCT_B1: u32 = 8554;
        const BCT_B2: u32 = 8555;
        const BCT_FREE: u32 = 8481;
        const VAR_SI_WINTERSPRING_REMAINING: u32 = 17090;
        const VAR_SI_TANARIS_REMAINING: u32 = 17091;
        const VAR_SI_AZSHARA_REMAINING: u32 = 17092;
        const VAR_SI_BLASTED_LANDS_REMAINING: u32 = 17093;
        const VAR_SI_EASTERN_PLAGUELANDS_REMAINING: u32 = 17094;
        const VAR_SI_BURNING_STEPPES_REMAINING: u32 = 17095;
        // Random pick over the three battle-count answers (rolled up
        // front so the menu closures below can hold `&self`).
        let battle_pick = if self.roll_chance_i(34) {
            BCT_B0
        } else if self.roll_chance_i(50) {
            BCT_B1
        } else {
            BCT_B2
        };
        let item = |text: String| GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text,
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF + 5,
        };
        let back = |text: String| GossipItem {
            icon: GOSSIP_ICON_CHAT,
            text,
            sender: GOSSIP_SENDER_MAIN,
            action: GOSSIP_ACTION_INFO_DEF + 3,
        };
        let menu = |text_id: u32, items: Vec<GossipItem>| GossipMenuData { text_id, items };
        let t = |id: u32| self.gossip_broadcast_text(id, player);
        let remaining = |var: u32| self.saved_variables.get(&var).copied().unwrap_or(0);
        let area_menu = |text_id: u32| menu(text_id, vec![back(t(BCT_OPTION))]);
        match action {
            a if a == GOSSIP_ACTION_INFO_DEF + 1 => Some(GossipSelectOutcome::ShowMenu(menu(
                BCT_A0,
                vec![item(t(BCT_OPTION))],
            ))),
            a if a == GOSSIP_ACTION_INFO_DEF + 2 => Some(GossipSelectOutcome::ShowMenu(menu(
                BCT_A1,
                vec![item(t(BCT_OPTION))],
            ))),
            a if a == GOSSIP_ACTION_INFO_DEF + 3 => Some(GossipSelectOutcome::ShowMenu(menu(
                BCT_A2,
                vec![
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_4),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 10,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_2),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 8,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_3),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 9,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_1),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 7,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_5),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 11,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_SUB_0),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 6,
                    },
                    item(t(BCT_OPTION)),
                ],
            ))),
            a if a == GOSSIP_ACTION_INFO_DEF + 4 => Some(GossipSelectOutcome::ShowMenu(menu(
                battle_pick,
                vec![item(t(BCT_OPTION))],
            ))),
            a if a == GOSSIP_ACTION_INFO_DEF + 5 => Some(GossipSelectOutcome::ShowMenu(menu(
                BCT_GOSSIP,
                vec![
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_OPTION_0),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 1,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_OPTION_1),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 2,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_OPTION_2),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 3,
                    },
                    GossipItem {
                        icon: GOSSIP_ICON_CHAT,
                        text: t(BCT_OPTION_3),
                        sender: GOSSIP_SENDER_MAIN,
                        action: GOSSIP_ACTION_INFO_DEF + 4,
                    },
                ],
            ))),
            a if a == GOSSIP_ACTION_INFO_DEF + 6 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_WINTERSPRING_REMAINING) > 0 {
                    area_menu(BCT_A2S0)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            a if a == GOSSIP_ACTION_INFO_DEF + 7 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_TANARIS_REMAINING) > 0 {
                    area_menu(BCT_A2S1)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            a if a == GOSSIP_ACTION_INFO_DEF + 8 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_BLASTED_LANDS_REMAINING) > 0 {
                    area_menu(BCT_A2S2)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            a if a == GOSSIP_ACTION_INFO_DEF + 9 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_BURNING_STEPPES_REMAINING) > 0 {
                    area_menu(BCT_A2S3)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            a if a == GOSSIP_ACTION_INFO_DEF + 10 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_AZSHARA_REMAINING) > 0 {
                    area_menu(BCT_A2S4)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            a if a == GOSSIP_ACTION_INFO_DEF + 11 => Some(GossipSelectOutcome::ShowMenu(
                if remaining(VAR_SI_EASTERN_PLAGUELANDS_REMAINING) > 0 {
                    area_menu(BCT_A2S5)
                } else {
                    area_menu(BCT_FREE)
                },
            )),
            // Switch has no default arm; unknown actions fall through with no menu sent.
            _ => None,
        }
    }

    /// `GossipHello_npc_AQwar_collector`: objective-gated menu with
    /// the per-resource gossip text (`GetWarEffortGossipTextId`, cpp:211-243).
    /// Table: shared items map to
    /// (progress ally, progress horde, complete ally, complete horde).
    fn npc_aqwar_collector_gossip_hello(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const GOSSIP_ROWS: [[u32; 5]; 25] = [
            [2840, 7824, 7866, 7823, 7867],
            [8831, 7835, 7907, 7836, 7908],
            [4304, 7845, 7912, 7846, 7846],
            [6887, 7861, 7927, 7862, 7928],
            [14529, 7853, 7923, 7854, 7924],
            [3575, 7829, 0, 7830, 0],
            [12359, 7831, 0, 7832, 0],
            [8836, 7837, 0, 7838, 0],
            [3820, 7833, 0, 7834, 0],
            [2318, 7840, 0, 7842, 0],
            [2319, 7843, 0, 7844, 0],
            [12210, 7859, 0, 7860, 0],
            [5095, 7856, 0, 7857, 0],
            [1251, 7847, 0, 7848, 0],
            [6450, 7851, 0, 7852, 0],
            [3576, 0, 7870, 0, 7871],
            [3860, 0, 7876, 0, 7877],
            [2447, 0, 7878, 0, 7879],
            [4625, 0, 7905, 0, 7906],
            [4234, 0, 7909, 0, 7910],
            [8170, 0, 7914, 0, 7915],
            [12209, 0, 7925, 0, 7926],
            [13935, 0, 7929, 0, 7930],
            [3530, 0, 7918, 0, 7919],
            [8544, 0, 7920, 0, 7921],
        ];
        // The resource mirrors the oracle assignment (`resourceItemId =
        // ReqItemId[0]` per related quest, last one wins when none
        // reached): the last nonzero turn-in/start item over this
        // collector's related quests. Unknown without quest stores, so
        // row 0 (item 2840) is the documented fallback. Still
        // narrowed: the per-resource world-state push
        // (`SendWorldStateUpdateToPlayer`, worldstate lane).
        let entry = self.creature(npc).map_or(0, |c| c.info.entry);
        let relations = &self.stores.quest_relations;
        let templates = &self.stores.quest_templates;
        let mut resource = 0;
        for quest_id in relations
            .creature_ends(entry)
            .iter()
            .chain(relations.creature_starts(entry).iter())
        {
            if let Some(item) = templates
                .get(*quest_id)
                .map(|q| q.req_item_ids[0])
                .filter(|item| *item != 0)
            {
                resource = item;
            }
        }
        let row = GOSSIP_ROWS
            .iter()
            .find(|row| row[0] == resource)
            .copied()
            .unwrap_or(GOSSIP_ROWS[0]);
        let alliance = self
            .player(player)
            .is_some_and(|p| p.team == Team::Alliance);
        // Reached branch (`GossipHello_npc_AQwar_collector`,
        // `world_event_wareffort.cpp:559-591`, S16): complete text
        // rows + bow; the not-reached branch keeps the progress
        // text with the script-arm quest rows (`on_gossip_hello`
        // drives `PrepareQuestMenu`, as before).
        if resource != 0 && self.war_effort_objective_reached(player, resource) {
            // `EMOTE_ONESHOT_BOW` = 2.
            const EMOTE_ONESHOT_BOW: u32 = 2;
            self.handle_emote_command(npc, EMOTE_ONESHOT_BOW);
            let mut text_id = if alliance { row[3] } else { row[4] };
            if text_id == 0 {
                text_id = 2;
            }
            return Some(GossipMenuData {
                text_id,
                items: Vec::new(),
            });
        }
        let mut text_id = if alliance { row[1] } else { row[2] };
        if text_id == 0 {
            text_id = 2;
        }
        Some(GossipMenuData {
            text_id,
            items: Vec::new(),
        })
    }

    /// War-effort resource goals (`world_event_wareffort.h`,
    /// S16): (item, required). Shared rows ride the
    /// `GetSharedSavedVar` stock vars; faction rows ride the
    /// item id itself as the var. No DB table backs this —
    /// the oracle holds the goals as static code tables, so
    /// this `const` is the port (recorded: no migration,
    /// no census change).
    const WAR_EFFORT_GOALS: [[u32; 2]; 25] = [
        // Shared.
        [2840, 90_000],
        [8831, 26_000],
        [4304, 80_000],
        [6887, 17_000],
        [14529, 400_000],
        // Alliance.
        [3575, 28_000],
        [12359, 24_000],
        [8836, 20_000],
        [3820, 33_000],
        [2318, 180_000],
        [2319, 110_000],
        [12210, 20_000],
        [5095, 14_000],
        [1251, 800_000],
        [6450, 600_000],
        // Horde.
        [3576, 22_000],
        [3860, 18_000],
        [2447, 96_000],
        [4625, 19_000],
        [4234, 60_000],
        [8170, 60_000],
        [12209, 10_000],
        [13935, 10_000],
        [3530, 250_000],
        [8544, 250_000],
    ];

    /// Goal-table read (`ObjectiveReached(pQuest)` stock-vs-goal
    /// half, `world_event_wareffort.cpp:444-500`): the stock
    /// for `resource` (team-mapped like the rewarded arm)
    /// meets the table goal. Unknown resources read
    /// not-reached (oracle logs and returns false).
    pub(crate) fn war_effort_objective_reached(&self, player: ObjectGuid, resource: u32) -> bool {
        let goal = Self::WAR_EFFORT_GOALS
            .iter()
            .find(|row| row[0] == resource)
            .map_or(0, |row| row[1]);
        if goal == 0 {
            return false;
        }
        let alliance = self
            .player(player)
            .is_some_and(|p| p.team == Team::Alliance);
        let mut saved_var = resource;
        for (i, item) in [2840, 8831, 4304, 6887, 14529].iter().enumerate() {
            if resource == *item {
                saved_var = if alliance {
                    [30024, 30026, 30028, 30030, 30032][i]
                } else {
                    [30025, 30027, 30029, 30031, 30033][i]
                };
                break;
            }
        }
        self.get_saved_variable(saved_var, 0) >= goal
    }

    /// `QuestComplete_npc_AQwar_collector` (`world_event_wareffort.cpp`):
    /// registered as `pQuestRewardedNPC` (treat as REWARDED): adds
    /// `ReqItemCount[0]` to the resource stock var and cheers on completion.
    /// Handled once the req-item/req-count gate passes; the gate miss
    /// lets the DB script take over.
    /// Shared items {2840, 8831, 4304, 6887, 14529} map per team via
    /// `GetSharedSavedVar` to 30024/30026/30028/30030/30032 (alliance) and
    /// 30025/30027/30029/30031/30033 (horde);
    /// faction items use the item id itself as the var.
    fn npc_aqwar_collector_quest_rewarded(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const SHARED_ITEMS: [u32; 5] = [2840, 8831, 4304, 6887, 14529];
        const SHARED_VARS_ALLIANCE: [u32; 5] = [30024, 30026, 30028, 30030, 30032];
        const SHARED_VARS_HORDE: [u32; 5] = [30025, 30027, 30029, 30031, 30033];
        // A missing template reads zero req fields, which take the
        // oracle unhandled arm (`wareffort.cpp` req-item/req-count check).
        let (req_item, req_count) = self
            .stores
            .quest_templates
            .get(quest_id)
            .map_or((0, 0), |template| {
                (template.req_item_ids[0], template.req_item_counts[0])
            });
        if req_item == 0 || req_count == 0 {
            return false;
        }
        let alliance = self
            .player(player)
            .is_some_and(|p| p.team == Team::Alliance);
        let mut saved_var = req_item;
        for (i, item) in SHARED_ITEMS.iter().enumerate() {
            if req_item == *item {
                saved_var = if alliance {
                    SHARED_VARS_ALLIANCE[i]
                } else {
                    SHARED_VARS_HORDE[i]
                };
                break;
            }
        }
        let stock = self.get_saved_variable(saved_var, 0);
        // Persisted at once (S14; was in-memory-only before).
        self.set_saved_variable(saved_var, stock + req_count);
        // Objective completion (`world_event_wareffort.cpp:619-634`,
        // S16): stock-vs-goal read; on reached, clear the
        // questgiver flag (`RemoveQuestGiverFlag`) and cheer
        // (`EMOTE_ONESHOT_CHEER` = 4). The return stays handled:
        // the oracle returns true once the req-item/req-count gate
        // passes, even when the objective is not reached. Still
        // narrowed: the `EVENT_WAR_EFFORT_CH_ATTACK` event gate
        // (see `cai_world.rs` note) and the per-resource worldstate
        // push (`SendWorldStateUpdateToPlayer`) ride the
        // game-event/worldstate lanes.
        if self.war_effort_objective_reached(player, req_item) {
            // `UNIT_NPC_FLAG_QUESTGIVER` (`UnitDefines.h`);
            // `EMOTE_ONESHOT_CHEER` = 4.
            const UNIT_NPC_FLAG_QUESTGIVER: u32 = 0x0000_0002;
            const EMOTE_ONESHOT_CHEER: u32 = 4;
            self.object_remove_flag(
                npc,
                u32::from(offsets::UNIT_NPC_FLAGS),
                UNIT_NPC_FLAG_QUESTGIVER,
            );
            self.handle_emote_command(npc, EMOTE_ONESHOT_CHEER);
        }
        true
    }

    /// `GossipHello_TeleportNPC`: horde
    /// cities action 1 / alliance 2, starting areas 3/4, instances 5, raids
    /// 101, Gurubashi 4015, Kalimdor zones 6010, EK zones 6020; menu text
    /// `DEFAULT_GOSSIP_MESSAGE` (16777215). Icon 5 is `GOSSIP_ICON_INTERACT_2`.
    fn teleport_npc_gossip_hello(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        Some(self.teleport_npc_menu(player, 0))
    }

    /// `SendDefaultMenu_TeleportNPC`
    /// as a menu builder: submenu actions rebuild the menu, `action` 0 is the
    /// hello main menu (picked by team).
    fn teleport_npc_menu(&self, player: ObjectGuid, action: u32) -> GossipMenuData {
        const INTERACT_2: u8 = 5;
        const TALK: u8 = 7;
        const SENDER_MAIN: u32 = 1;
        const DEFAULT_GOSSIP_MESSAGE: u32 = 16777215;
        let horde = self.player(player).is_some_and(|p| p.team == Team::Horde);
        let gi = |icon: u8, text: &str, action: u32| GossipItem {
            icon,
            text: text.to_string(),
            sender: SENDER_MAIN,
            action,
        };
        let main: Vec<GossipItem> = if horde {
            vec![
                gi(INTERACT_2, "Major Cities", 1),
                gi(INTERACT_2, "Starting Areas", 3),
                gi(INTERACT_2, "Instances", 5),
                gi(INTERACT_2, "Raids", 101),
                gi(INTERACT_2, "Gurubashi Arena", 4015),
                gi(INTERACT_2, "Zones - Kalimdor", 6010),
                gi(INTERACT_2, "Zones - Eastern Kingdoms", 6020),
            ]
        } else {
            vec![
                gi(INTERACT_2, "Major Cities", 2),
                gi(INTERACT_2, "Starting Areas", 4),
                gi(INTERACT_2, "Instances", 5),
                gi(INTERACT_2, "Raids", 101),
                gi(INTERACT_2, "Gurubashi Arena", 4015),
                gi(INTERACT_2, "Zones - Kalimdor", 6010),
                gi(INTERACT_2, "Zones - Eastern Kingdoms", 6020),
            ]
        };
        let back_main = vec![gi(INTERACT_2, "<-[Main Menu]", 100)];
        let tail = |mut items: Vec<GossipItem>| -> Vec<GossipItem> {
            items.extend(back_main.clone());
            items
        };
        let items = match action {
            0 => main,
            1 => tail(vec![
                gi(INTERACT_2, "Orgrimmar", 20),
                gi(INTERACT_2, "Undercity", 21),
                gi(INTERACT_2, "Thunderbluff", 22),
            ]),
            2 => tail(vec![
                gi(INTERACT_2, "Stormwind City", 23),
                gi(INTERACT_2, "Ironforge", 24),
                gi(INTERACT_2, "Darnassus", 25),
            ]),
            3 => tail(vec![
                gi(INTERACT_2, "Shadow Grave", 40),
                gi(INTERACT_2, "Valley of Trials", 41),
                gi(INTERACT_2, "Camp Narache", 42),
            ]),
            4 => tail(vec![
                gi(INTERACT_2, "Northshire Valley", 43),
                gi(INTERACT_2, "Coldridge Valley", 44),
                gi(INTERACT_2, "Shadowglen", 45),
            ]),
            5 => tail(vec![
                gi(INTERACT_2, "The Wailing Caverns", 1249),
                gi(INTERACT_2, "Deadmines", 1250),
                gi(INTERACT_2, "Shadowfang Keep", 1251),
                gi(INTERACT_2, "Blackfathom Deeps", 1252),
                gi(INTERACT_2, "Razorfen Kraul", 1254),
                gi(INTERACT_2, "Razorfen Downs", 1256),
                gi(INTERACT_2, "Scarlet Monastery", 1257),
                gi(TALK, "[More] ->", 5551),
            ]),
            5551 => {
                let mut items = vec![
                    gi(INTERACT_2, "Uldaman", 1258),
                    gi(INTERACT_2, "Zul'Farrak", 1259),
                    gi(INTERACT_2, "Maraudon", 1260),
                    gi(INTERACT_2, "The Sunken Temple", 1261),
                    gi(INTERACT_2, "Blackrock Depths", 1262),
                    gi(INTERACT_2, "Dire Maul", 1263),
                    gi(INTERACT_2, "Blackrock Spire", 1264),
                    gi(INTERACT_2, "Stratholme", 1265),
                    gi(INTERACT_2, "Scholomance", 1266),
                    gi(TALK, "<- [Back]", 5),
                ];
                items.extend(back_main.clone());
                items
            }
            101 => tail(vec![
                gi(INTERACT_2, "Zul'Gurub", 4000),
                gi(INTERACT_2, "Onyxia's Lair", 4001),
                gi(INTERACT_2, "Molten Core", 4002),
                gi(INTERACT_2, "Blackwing Lair", 4003),
                gi(INTERACT_2, "Ruins of Ahn'Qiraj", 4004),
                gi(INTERACT_2, "Temple of Ahn'Qiraj", 4005),
                gi(INTERACT_2, "Naxxramas", 4006),
            ]),
            6010 => tail(vec![
                gi(INTERACT_2, "Ashenvale", 601),
                gi(INTERACT_2, "Darkshore", 602),
                gi(INTERACT_2, "Desolace", 603),
                gi(INTERACT_2, "Durotar", 604),
                gi(INTERACT_2, "Dustwallow Marsh", 605),
                gi(INTERACT_2, "Feralas", 606),
                gi(INTERACT_2, "Silithus", 607),
                gi(INTERACT_2, "Stonetalon Mountains", 608),
                gi(INTERACT_2, "Tanaris", 609),
                gi(INTERACT_2, "The Barrens", 610),
                gi(INTERACT_2, "Thousand Needles", 611),
                gi(INTERACT_2, "Winterspring", 612),
            ]),
            6020 => tail(vec![
                gi(INTERACT_2, "Arathi Highlands", 613),
                gi(INTERACT_2, "Badlands", 614),
                gi(INTERACT_2, "Dun Morogh", 615),
                gi(INTERACT_2, "Duskwood", 616),
                gi(INTERACT_2, "Eastern Plaguelands", 617),
                gi(INTERACT_2, "Elwynn Forest", 618),
                gi(INTERACT_2, "Hillsbrad Foothills", 619),
                gi(INTERACT_2, "Redridge Mountains", 620),
                gi(INTERACT_2, "Silverpine Forest", 621),
                gi(TALK, "[More] ->", 6021),
            ]),
            6021 => {
                let mut items = vec![
                    gi(INTERACT_2, "Stranglethorn Vale", 622),
                    gi(INTERACT_2, "Swamp of Sorrows", 623),
                    gi(INTERACT_2, "The Hinterlands", 624),
                    gi(INTERACT_2, "Tirisfal Glades", 625),
                    gi(INTERACT_2, "Westfall", 626),
                    gi(INTERACT_2, "Wetlands", 627),
                    gi(TALK, "<- [Back]", 6020),
                ];
                items.extend(back_main.clone());
                items
            }
            100 => main,
            _ => Vec::new(),
        };
        GossipMenuData {
            text_id: DEFAULT_GOSSIP_MESSAGE,
            items,
        }
    }

    /// `GossipSelect_TeleportNPC`:
    /// `GOSSIP_SENDER_MAIN` re-enters the menu builder; teleport arms
    /// `CLOSE_GOSSIP_MENU` + `TeleportTo` (map ids in the header comment).
    /// Actions 50-58/70-73 have no menu link (dead arms); action 74 is commented out (no-op).
    fn teleport_npc_gossip_select(
        &mut self,
        player: ObjectGuid,
        _npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const SENDER_MAIN: u32 = 1;
        const MAP_EASTERN_KINGDOMS: u16 = 0;
        const MAP_KALIMDOR: u16 = 1;
        const MAP_BLACKROCK_DEPTHS: u16 = 230;
        const MAP_BLACKWING_LAIR: u16 = 469;
        const MAP_NAXXRAMAS: u16 = 533;
        if sender != SENDER_MAIN {
            return None;
        }
        match action {
            1 | 2 | 3 | 4 | 5 | 5551 | 101 | 6010 | 6020 | 6021 | 100 => Some(
                GossipSelectOutcome::ShowMenu(self.teleport_npc_menu(player, action)),
            ),
            // Action 74 (PreTBC Mall) is commented out: no-op arm.
            74 => None,
            _ => {
                let dest = match action {
                    20 => (MAP_KALIMDOR, 1437.0, -4421.0, 25.24, 1.65),
                    21 => (MAP_EASTERN_KINGDOMS, 1822.0999, 238.638_85, 60.694_81, 0.0),
                    22 => (MAP_KALIMDOR, -1_272.703_7, 116.886_49, 131.016_86, 0.0),
                    23 => (MAP_EASTERN_KINGDOMS, -8_828.231, 627.927_5, 94.055664, 0.0),
                    24 => (MAP_EASTERN_KINGDOMS, -4917.0, -955.0, 502.0, 0.0),
                    25 => (MAP_KALIMDOR, 9_962.713, 2_280.142_8, 1_341.394_4, 0.0),
                    40 => (MAP_EASTERN_KINGDOMS, 1663.517, 1_678.187_7, 120.5303, 0.0),
                    41 => (MAP_KALIMDOR, -602.1253, -4_262.421, 38.956_34, 0.0),
                    42 => (MAP_KALIMDOR, -2_914.17, -266.061_8, 53.658_21, 0.0),
                    43 => (
                        MAP_EASTERN_KINGDOMS,
                        -8_943.134,
                        -132.934_92,
                        83.704_27,
                        0.0,
                    ),
                    44 => (
                        MAP_EASTERN_KINGDOMS,
                        -6_231.106_4,
                        332.270_48,
                        383.153_93,
                        0.0,
                    ),
                    45 => (MAP_KALIMDOR, 10_329.919, 833.500_3, 1_326.260_6, 0.0),
                    50 => (MAP_KALIMDOR, -3_762.340_8, 1_216.537_6, 127.434_61, 0.0),
                    51 => (
                        MAP_EASTERN_KINGDOMS,
                        -7_528.554_7,
                        -1_222.907_2,
                        285.732_94,
                        0.0,
                    ),
                    52 => (MAP_EASTERN_KINGDOMS, -11_916.18, -1_190.977, 85.137_9, 0.0),
                    53 => (MAP_KALIMDOR, -4_682.391_6, -3_709.857_4, 46.792862, 0.0),
                    54 => (
                        MAP_EASTERN_KINGDOMS,
                        -7_342.27,
                        -1_096.863_9,
                        277.069_3,
                        0.0,
                    ),
                    55 => (
                        MAP_EASTERN_KINGDOMS,
                        3_121.061_8,
                        -3_689.973_4,
                        133.458_79,
                        0.0,
                    ),
                    56 => (
                        MAP_EASTERN_KINGDOMS,
                        3_160.417,
                        -4_038.750_2,
                        104.177376,
                        0.0,
                    ),
                    57 => (
                        MAP_EASTERN_KINGDOMS,
                        3_357.214_4,
                        -3_379.713_1,
                        144.780_85,
                        0.0,
                    ),
                    58 => (
                        MAP_EASTERN_KINGDOMS,
                        1_252.319_8,
                        -2_587.151_1,
                        92.886_77,
                        0.0,
                    ),
                    70 => (MAP_KALIMDOR, -7_430.070_3, 1_002.554_57, 1.249787, 0.0),
                    71 => (MAP_KALIMDOR, 1_006.426_8, -4_439.259, 11.352882, 0.0),
                    72 => (MAP_KALIMDOR, 1_922.842_7, -2_169.429_7, 94.327_4, 0.0),
                    73 => (MAP_KALIMDOR, -7_180.401_4, -3_773.328_4, 8.728_32, 0.0),
                    4015 => (MAP_EASTERN_KINGDOMS, -13261.3, 168.294, 35.0792, 1.00688),
                    4017 => (MAP_KALIMDOR, 315.721, -4743.4, 10.4867, 0.0),
                    4018 => (MAP_EASTERN_KINGDOMS, -9464.0, 62.0, 56.0, 0.0),
                    1249 => (MAP_KALIMDOR, -722.53, -2226.30, 16.94, 2.71),
                    1250 => (MAP_EASTERN_KINGDOMS, -11212.04, 1658.58, 25.67, 1.45),
                    1251 => (MAP_EASTERN_KINGDOMS, -254.47, 1524.68, 76.89, 1.56),
                    1252 => (MAP_KALIMDOR, 4254.58, 664.74, -29.04, 1.97),
                    1254 => (MAP_KALIMDOR, -4484.04, -1739.40, 86.47, 1.23),
                    1256 => (MAP_KALIMDOR, -4645.08, -2470.85, 85.53, 4.39),
                    1257 => (MAP_EASTERN_KINGDOMS, 2843.89, -693.74, 139.32, 5.11),
                    1258 => (MAP_EASTERN_KINGDOMS, -6119.70, -2957.30, 204.11, 0.03),
                    1259 => (MAP_KALIMDOR, -6839.39, -2911.03, 8.87, 0.41),
                    1260 => (MAP_KALIMDOR, -1433.33, 2955.34, 96.21, 4.82),
                    1261 => (MAP_EASTERN_KINGDOMS, -10346.92, -3851.90, -43.41, 6.09),
                    1262 => (MAP_EASTERN_KINGDOMS, -7301.03, -913.19, 165.37, 0.08),
                    1263 => (MAP_KALIMDOR, -3982.47, 1127.79, 161.02, 0.05),
                    1264 => (MAP_EASTERN_KINGDOMS, -7535.43, -1212.04, 285.45, 5.29),
                    1265 => (MAP_EASTERN_KINGDOMS, 3263.54, -3379.46, 143.59, 0.0),
                    1266 => (MAP_EASTERN_KINGDOMS, 1219.01, -2604.66, 85.61, 0.50),
                    4000 => (MAP_EASTERN_KINGDOMS, -11916.7, -1212.82, 92.2868, 4.6095),
                    4001 => (MAP_KALIMDOR, -4707.44, -3726.82, 54.6723, 3.8),
                    4002 => (
                        MAP_BLACKROCK_DEPTHS,
                        1_121.451_2,
                        -454.316_77,
                        -101.329_54,
                        3.5,
                    ),
                    4003 => (MAP_BLACKWING_LAIR, -7665.55, -1102.49, 400.679, 0.0),
                    4004 => (MAP_KALIMDOR, -8_409.032, 1_498.830_9, 27.361542, 2.497567),
                    4005 => (MAP_KALIMDOR, -8_245.838, 1_983.736_2, 129.071_69, 0.936195),
                    4006 => (MAP_NAXXRAMAS, 3005.87, -3435.0, 293.89, 0.0),
                    601 => (MAP_KALIMDOR, 3469.43, 847.62, 6.36476, 0.0),
                    602 => (MAP_KALIMDOR, 6207.5, -152.833, 80.8185, 0.0),
                    603 => (MAP_KALIMDOR, -93.1614, 1691.15, 90.0649, 0.0),
                    604 => (MAP_KALIMDOR, 341.42, -4684.7, 31.9493, 0.0),
                    605 => (MAP_KALIMDOR, -3463.26, -4123.13, 18.1043, 0.0),
                    606 => (MAP_KALIMDOR, -4458.93, 243.415, 65.6136, 0.0),
                    607 => (MAP_KALIMDOR, -6824.15, 821.273, 50.6675, 0.0),
                    608 => (MAP_KALIMDOR, 1145.00, 85.664, -6.64, 0.0),
                    609 => (MAP_KALIMDOR, -7373.69, -2950.2, 11.7598, 0.0),
                    610 => (MAP_KALIMDOR, -456.263, -2652.7, 96.615, 0.0),
                    611 => (MAP_KALIMDOR, -4941.66, -1595.42, -33.07, 0.0),
                    612 => (MAP_KALIMDOR, 6107.62, -4181.6, 853.322, 0.0),
                    613 => (MAP_EASTERN_KINGDOMS, -1544.93, -2495.01, 54.11, 0.0),
                    614 => (MAP_EASTERN_KINGDOMS, -6084.95, -3328.44, 253.76, 0.0),
                    615 => (MAP_EASTERN_KINGDOMS, -5660.33, 755.299, 390.605, 0.0),
                    616 => (MAP_EASTERN_KINGDOMS, -10879.85, -327.06, 37.78, 0.0),
                    617 => (MAP_EASTERN_KINGDOMS, 2280.12, -5313.16, 87.74, 0.0),
                    618 => (MAP_EASTERN_KINGDOMS, -9545.78, -51.81, 56.72, 0.0),
                    619 => (MAP_EASTERN_KINGDOMS, -436.03, -583.27, 53.58, 0.0),
                    620 => (MAP_EASTERN_KINGDOMS, -9633.80, -1875.09, 68.39, 0.0),
                    621 => (MAP_EASTERN_KINGDOMS, 641.48, 1297.84, 85.45, 0.0),
                    622 => (MAP_EASTERN_KINGDOMS, -11393.77, -288.94, 58.99, 0.0),
                    623 => (MAP_EASTERN_KINGDOMS, -10522.55, -3028.30, 21.79, 0.0),
                    624 => (MAP_EASTERN_KINGDOMS, 155.14, -2014.95, 122.55, 0.0),
                    625 => (MAP_EASTERN_KINGDOMS, 2255.5, 288.511, 35.1138, 0.0),
                    626 => (MAP_EASTERN_KINGDOMS, -10919.09, 998.47, 35.47, 0.0),
                    627 => (MAP_EASTERN_KINGDOMS, -4086.36, -2610.95, 47.0143, 0.0),
                    _ => return None,
                };
                self.teleport_to_location(
                    player,
                    WorldLocation {
                        map_id: dest.0,
                        x: dest.1,
                        y: dest.2,
                        z: dest.3,
                        o: dest.4,
                    },
                );
                Some(GossipSelectOutcome::Close)
            }
        }
    }

    /// `GossipHello_EnchantNPC`: slot
    /// picker (chest 4, back 14, wrists 8, hands 9, feet 7, mainhand 15,
    /// offhand 16).
    /// Permanent deviation (custom TeleportNPC): `GetGossipTextId` has no
    /// text for custom creatures (no DBC row), so 0 is used.
    fn enchant_npc_gossip_hello(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const INTERACT: u8 = 5;
        const SENDER_MAIN: u32 = 1;
        const EQUIPMENT_SLOT_CHEST: u32 = 4;
        const EQUIPMENT_SLOT_FEET: u32 = 7;
        const EQUIPMENT_SLOT_WRISTS: u32 = 8;
        const EQUIPMENT_SLOT_HANDS: u32 = 9;
        const EQUIPMENT_SLOT_BACK: u32 = 14;
        const EQUIPMENT_SLOT_MAINHAND: u32 = 15;
        const EQUIPMENT_SLOT_OFFHAND: u32 = 16;
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: vec![
                GossipItem {
                    icon: INTERACT,
                    text: "Chest".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_CHEST,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Cloak".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_BACK,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Bracers".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_WRISTS,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Gloves".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_HANDS,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Boots".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_FEET,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Mainhand".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_MAINHAND,
                },
                GossipItem {
                    icon: INTERACT,
                    text: "Offhand".to_string(),
                    sender: SENDER_MAIN,
                    action: EQUIPMENT_SLOT_OFFHAND,
                },
            ],
        })
    }

    /// `GossipSelect_EnchantNPC`:
    /// slot actions (< 20) rebuild the enchant picker; enchant actions apply
    /// the enchant id and close. Enchant-action ids (`cpp:559-599`):
    /// 20-32 weapons, 33-36 offhand, 37-38 chest, 39-43 cloak, 44-48 bracer,
    /// 49-54 gloves, 55-57 boots.
    fn enchant_npc_gossip_select(
        &mut self,
        _player: ObjectGuid,
        _npc: ObjectGuid,
        sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const INTERACT: u8 = 5;
        const SENDER_MAIN: u32 = 1;
        const DEFAULT_GOSSIP_MESSAGE: u32 = 16777215;
        const EQUIPMENT_SLOT_CHEST: u32 = 4;
        const EQUIPMENT_SLOT_FEET: u32 = 7;
        const EQUIPMENT_SLOT_WRISTS: u32 = 8;
        const EQUIPMENT_SLOT_HANDS: u32 = 9;
        const EQUIPMENT_SLOT_BACK: u32 = 14;
        const EQUIPMENT_SLOT_MAINHAND: u32 = 15;
        const EQUIPMENT_SLOT_OFFHAND: u32 = 16;
        if sender != SENDER_MAIN {
            return None;
        }
        let gi = |text: &str, action: u32| GossipItem {
            icon: INTERACT,
            text: text.to_string(),
            sender: SENDER_MAIN,
            action,
        };
        if action < 20 {
            let items = match action {
                a if a == EQUIPMENT_SLOT_CHEST => {
                    vec![gi("Greater Stats", 37), gi("Greater Health", 38)]
                }
                a if a == EQUIPMENT_SLOT_BACK => vec![
                    gi("Agility", 42),
                    gi("Armor", 41),
                    gi("Dodge", 39),
                    gi("Subtlety", 40),
                    gi("Greater Resistance", 43),
                ],
                a if a == EQUIPMENT_SLOT_WRISTS => vec![
                    gi("Stamina", 44),
                    gi("Strength", 45),
                    gi("Healing", 46),
                    gi("Intellect", 47),
                    gi("MP5", 48),
                ],
                a if a == EQUIPMENT_SLOT_HANDS => vec![
                    gi("Strength", 49),
                    gi("Agility", 50),
                    gi("Fire Power", 51),
                    gi("Frost Power", 52),
                    gi("Shadow Power", 53),
                    gi("Healing", 54),
                ],
                a if a == EQUIPMENT_SLOT_FEET => {
                    vec![gi("Stamina", 57), gi("Minor Speed", 56), gi("Agility", 55)]
                }
                a if a == EQUIPMENT_SLOT_MAINHAND => vec![
                    gi("Crusader", 22),
                    gi("1H Strength", 27),
                    gi("1H Agility", 28),
                    gi("2H Agility", 21),
                    gi("2H INT", 31),
                    gi("2H Spirit", 32),
                    gi("Spellpower", 29),
                    gi("Healing", 30),
                    gi("Lifesteal", 23),
                    gi("Fiery", 24),
                    gi("Icy", 25),
                    gi("Demonslaying", 26),
                ],
                a if a == EQUIPMENT_SLOT_OFFHAND => vec![
                    gi("Spirit", 33),
                    gi("Stamina", 34),
                    gi("Frost Resistance", 35),
                    gi("Shield Spike", 36),
                ],
                _ => return None,
            };
            return Some(GossipSelectOutcome::ShowMenu(GossipMenuData {
                text_id: DEFAULT_GOSSIP_MESSAGE,
                items,
            }));
        }
        let enchant_id = match action {
            20 => 1896,
            21 => 2646,
            31 => 2568,
            32 => 2567,
            22 => 1900,
            27 => 2563,
            28 => 2564,
            29 => 2504,
            30 => 2505,
            23 => 1898,
            25 => 1894,
            24 => 803,
            26 => 912,
            33 => 1890,
            35 => 926,
            34 => 929,
            36 => 1704,
            37 => 1891,
            38 => 1892,
            39 => 2622,
            40 => 2621,
            41 => 1889,
            42 => 849,
            43 => 1888,
            44 => 1886,
            45 => 1885,
            46 => 2566,
            47 => 1883,
            48 => 2565,
            49 => 927,
            50 => 2564,
            51 => 2616,
            52 => 2615,
            53 => 2614,
            54 => 2617,
            55 => 904,
            56 => 911,
            57 => 929,
            _ => return None,
        };
        // Permanent deviation (custom EnchantNPC): `GetItemByPos` equipped-item
        // lookup + 2H-weapon/shield subclass checks + `Enchant`
        // (`Clear`/`SetEnchantment(PERM_SLOT)`) have no Map equivalent
        // (equipped items live actor-side), so the arm closes unmodified.
        let _ = enchant_id;
        Some(GossipSelectOutcome::Close)
    }

    /// `GossipHello_ProfessionNPC`:
    /// profession picker, icon 5 (`GOSSIP_ICON_INTERACT_2`).
    /// Permanent deviation (custom NPC): `GetGossipTextId` has no text for
    /// custom creatures, so 0 is used.
    fn profession_npc_gossip_hello(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        const INTERACT_2: u8 = 5;
        const SENDER_MAIN: u32 = 1;
        let gi = |text: &str, action: u32| GossipItem {
            icon: INTERACT_2,
            text: text.to_string(),
            sender: SENDER_MAIN,
            action,
        };
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: vec![
                gi("Alchemy", 1),
                gi("Blacksmithing", 2),
                gi("Leatherworking", 3),
                gi("Tailoring", 4),
                gi("Engineering", 5),
                gi("Enchanting", 6),
                gi("Herbalism", 9),
                gi("Skinning", 10),
                gi("Mining", 11),
                gi("First Aid", 12),
                gi("Fishing", 13),
                gi("Cooking", 14),
            ],
        })
    }

    /// `GossipSelect_ProfessionNPC` (via complete-learn-profession +
    /// learn-all-recipes): learns the picked profession at 300/300 with all
    /// recipes,
    /// then closes. Skill ids: alchemy 171,
    /// blacksmithing 164, leatherworking 165, tailoring 197, engineering 202,
    /// enchanting 333, herbalism 182, skinning 393, mining 186, first aid 129,
    /// fishing 356, cooking 185.
    fn profession_npc_gossip_select(
        &mut self,
        _player: ObjectGuid,
        _npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const SKILL_BY_ACTION: [u32; 15] = [
            0, 171, 164, 165, 197, 202, 333, 0, 0, 182, 393, 186, 129, 356, 185,
        ];
        let action_idx = action as usize;
        if action_idx >= SKILL_BY_ACTION.len() || SKILL_BY_ACTION[action_idx] == 0 {
            // Actions 7/8 are empty arms; all arms then close.
            return Some(GossipSelectOutcome::Close);
        }
        // Permanent deviation (custom ProfessionNPC): `HasSkill` +
        // `CompleteLearnProfession`/`LearnAllRecipesInProfession`
        // (`SetSkill(300/300)` + recipe scan over class/race masks) have no
        // Map equivalent, so the arm closes without learning.
        let _ = SKILL_BY_ACTION[action_idx];
        Some(GossipSelectOutcome::Close)
    }

    /// `GossipHello_PremadeGearNPC`:
    /// one item per gear template of the player's class.
    /// Permanent deviation (custom premade NPC): no premade gear template
    /// store exists; an empty menu is always returned and 0 is used in
    /// place of `GetGossipTextId` text (no DBC row).
    fn premade_gear_npc_gossip_hello(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: Vec::new(),
        })
    }

    /// `GossipSelect_PremadeGearNPC`:
    /// lightning visual (spell 24240) + template apply, then close.
    fn premade_gear_npc_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const SPELL_LIGHTNING_VISUAL: u32 = 24240;
        self.send_spell_go_simple(npc, SPELL_LIGHTNING_VISUAL, player);
        // Permanent deviation (custom premade NPC): no premade gear template
        // store exists, so the arm only plays the visual.
        let _ = action;
        Some(GossipSelectOutcome::Close)
    }

    /// `GossipHello_PremadeSpecNPC`:
    /// one item per spec template of the player's class.
    /// Permanent deviation (custom premade NPC): no premade spec template
    /// store exists; an empty menu is always returned and 0 is used in
    /// place of `GetGossipTextId` text (no DBC row).
    fn premade_spec_npc_gossip_hello(
        &mut self,
        _player: ObjectGuid,
        npc: ObjectGuid,
    ) -> Option<GossipMenuData> {
        Some(GossipMenuData {
            text_id: self.gossip_text_id(npc),
            items: Vec::new(),
        })
    }

    /// `GossipSelect_PremadeSpecNPC`:
    /// lightning visual (spell 24240) + template apply, then close.
    fn premade_spec_npc_gossip_select(
        &mut self,
        player: ObjectGuid,
        npc: ObjectGuid,
        _sender: u32,
        action: u32,
    ) -> Option<GossipSelectOutcome> {
        const SPELL_LIGHTNING_VISUAL: u32 = 24240;
        self.send_spell_go_simple(npc, SPELL_LIGHTNING_VISUAL, player);
        // Permanent deviation (custom premade NPC): no premade spec template
        // store exists, so the arm only plays the visual.
        let _ = action;
        Some(GossipSelectOutcome::Close)
    }
    // ---- go_quest ----
    /// `GOHello_scarab_gong`: questgiver-type gate,
    /// then sends the prepared quest menu. Always true past the gate.
    pub(super) fn go_scarab_gong_hello(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        const GAMEOBJECT_TYPE_QUESTGIVER: u32 = 2;
        let go_type = self
            .gameobjects
            .get(&go)
            .map_or(u32::MAX, |g| g.info.go_type);
        if go_type != GAMEOBJECT_TYPE_QUESTGIVER {
            return false;
        }
        // Prove-equivalent: the `PrepareQuestMenu` + `SendPreparedQuest`
        // pair shows the GO's quest menu, which the actor-side type-2
        // `Use` arm already sends (`content.rs` type-2 arm → quest list);
        // this gate only confirms questgiver type.
        let _ = player;
        true
    }

    /// `QuestAcceptGO_crystalline_tear`: quest 8519
    /// summons Anachronos at the tear unless already nearby; the scene start
    /// is creature-AI owned.
    pub(super) fn go_crystalline_tear_accept(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) {
        const QUEST_A_PAWN_ON_THE_ETERNAL_BOARD: u32 = 8519;
        const NPC_ANACHRONOS_THE_ANCIENT: u32 = 15381;
        const TEMPSUMMON_CORPSE_DESPAWN: u32 = 5;
        if quest_id != QUEST_A_PAWN_ON_THE_ETERNAL_BOARD {
            return;
        }
        if self
            .nearest_creature_with_entry(go, NPC_ANACHRONOS_THE_ANCIENT, 180.0)
            .is_some()
        {
            return;
        }
        let Some(pos) = self.object_position(go) else {
            return;
        };
        let at = Position::new(pos.x, pos.y, pos.z, 3.75);
        // (`silithus.cpp` tear accept: summon unless nearby, then the
        // scene AI takes the player guid and begins.)
        if let Some(summoned) = self.summon_creature(
            NPC_ANACHRONOS_THE_ANCIENT,
            at,
            player,
            TEMPSUMMON_CORPSE_DESPAWN,
            0,
        ) {
            self.anachronos_begin_scene(player, summoned);
        }
    }

    /// `QuestAcceptGO_beached_sea` (`go_beached_quest` script): quest id
    /// selects which beach-found item to grant.
    /// Grants the matching item when one matches; nothing further.
    pub(super) fn go_beached_quest_accept(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) {
        let id: u32 = if quest_id == 4722 || quest_id == 4727 || quest_id == 4732 {
            12289
        } else if quest_id == 4725 || quest_id == 4731 {
            12292
        } else if quest_id == 4723 || quest_id == 4728 || quest_id == 4730 || quest_id == 4733 {
            12242
        } else {
            0
        };
        if id == 0 {
            return;
        }
        // (`darkshore.cpp:889-913`: `CanStoreNewItem` gate + store +
        // `SendNewItem`; the actor path matches it exactly.)
        self.events.push(crate::map::MapEvent::GrantItem {
            player,
            entry: id,
            count: 1,
        });
        let _ = go;
    }

    /// `QuestRewarded_go_helcular_s_grave`
    /// (`hillsbrad_foothills.cpp:31-42`): summon Helcular (2433) at the
    /// grave unless already spawned. The spawned check reads the
    /// GO-AI-stored guid (`CheckHelcularSpawned`, cpp 35); the summon
    /// stores it back (`SetHelcularGuid`, cpp 26/38).
    /// Always handled.
    pub(super) fn go_helcular_s_grave_rewarded(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const NPC_HELCULAR: u32 = 2433;
        const TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
        let _ = (player, quest_id);
        // F6 (JEF-290 S19e appendix): GO-AI-stored guid replaces the old
        // map-wide entry lookup.
        if self.go_ai_helcular_s_grave_helcular(go).is_some() {
            return true;
        }
        let at = Position::new(-741.982, -621.186, 18.3853, 2.05043);
        if let Some(helcular) =
            self.summon_creature(NPC_HELCULAR, at, go, TEMPSUMMON_DEAD_DESPAWN, 0)
        {
            self.go_ai_helcular_s_grave_note_spawned(go, helcular);
        }
        true
    }

    /// `QuestRewarded_go_dusty_rug` (`hillsbrad_foothills.cpp:145-150`):
    /// kicks the rug step-machine (`go_dusty_rugAI::StartEvent`,
    /// cpp 129-141); always handled.
    pub(super) fn go_dusty_rug_rewarded(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        // Step machine (`go_ai_dusty_rug_update`, S12 GO entity):
        // NPC_CAPTURED_FARMER = 2284, GO_TAINTED_KEG = 1729,
        // GO_TAINTED_KEG_SMOKE = 1730. Step 1 (timer 4500): farmers in 30.0f
        // grid move to keg contact point (MOVE_PATHFINDING). Step 2 (timer
        // 2000): front farmer UNIT_STAND_STATE_KNEEL. Step 3 (timer 20000):
        // SummonGameObject(1730, keg x/y/z+1, 120s), front farmer
        // UNIT_STAND_STATE_STAND, then DealDamage(self-kill) each farmer.
        // Step 4: step=0, timer=0. Always handled
        // (`hillsbrad_foothills.cpp:145-150`).
        let _ = (player, quest_id);
        self.go_ai_dusty_rug_start_event(go);
        true
    }

    /// `QuestRewarded_go_corrupted_plant`: cleanse the
    /// plant (`PlantQuestRewarded`, cpp 516-529). Entry pairing is pure and
    /// Entry pairing is pure; the GO summon/despawn half has no Map helper.
    /// `QuestRewarded_go_corrupted_plant` (`felwood.cpp:534-541`):
    /// never handled — the oracle has no quest gate and always
    /// returns false, so the `CompleteScript` DB script takes over.
    pub(super) fn go_corrupted_plant_rewarded(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        /// Corrupted->cleansed entry pairs.
        const PLANT_PAIRS: [[u32; 2]; 30] = [
            [164885, 164881],
            [173324, 173325],
            [174608, 174609],
            [174684, 174685],
            [164886, 164882],
            [171939, 171940],
            [171942, 171943],
            [174594, 174612],
            [174595, 174613],
            [174596, 174614],
            [174598, 174615],
            [174712, 174714],
            [174713, 174715],
            [164888, 164883],
            [173284, 174622],
            [174605, 174623],
            [174606, 174624],
            [174607, 174625],
            [174686, 174687],
            [164887, 164884],
            [173327, 173326],
            [174599, 174616],
            [174600, 174617],
            [174601, 174618],
            [174602, 174619],
            [174603, 174620],
            [174604, 174621],
            [174708, 174710],
            [174709, 174711],
            [0, 0],
        ];
        /// `CLEANSED_PLANT_RESPAWN_TIMER` = 25 * 60.
        const CLEANSED_PLANT_RESPAWN_SECS: u32 = 1500;
        let _ = (player, quest_id);
        // Unhandled; the oracle always returns false.
        let Some(entry) = self.object_entry(go) else {
            return false;
        };
        let Some(cleansed_entry) = PLANT_PAIRS.iter().find_map(|p| {
            if p[0] == entry || p[1] == entry {
                Some(p[1])
            } else {
                None
            }
        }) else {
            return false;
        };
        // (`felwood.cpp` corrupted-plant rewarded: cleansed summon +
        // corrupted despawn. `SetSpawnedByDefault`/respawn-delay and the
        // cleansed-GUID AI tracking stay narrowed — no GO persistence
        // lane; the despawn drops the GO AI state with it.)
        if let Some(pos) = self.object_position(go) {
            let at = Position::new(pos.x, pos.y, pos.z, pos.o);
            let _ = self.summon_gameobject(
                go,
                cleansed_entry,
                at,
                [0.0; 4],
                CLEANSED_PLANT_RESPAWN_SECS,
                false,
            );
        }
        self.despawn_gameobject_now(go);
        false
    }

    /// `QuestRewarded_go_broken_trap`: quest
    /// 1193 marks the trap done, locks interaction, swaps in the fixed trap.
    pub(super) fn go_broken_trap_rewarded(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_A_BROKEN_TRAP: u32 = 1193;
        const TYPE_BROKEN_TRAP: u32 = 7;
        const ENCOUNTER_DONE: u32 = 3;
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        // (`instance_dire_maul.cpp:806-821`: instance data, no-interact
        // flag, fixed-trap summon, broken-trap delete.)
        const GO_FIXED_TRAP: u32 = 179512;
        const FIXED_TRAP_RESPAWN_SECS: u32 = 43200;
        // No instance data, or quest mismatch: the oracle skips
        // to false.
        if self.dire_maul().is_none() || quest_id != QUEST_A_BROKEN_TRAP {
            return false;
        }
        let _ = player;
        let _ = self.instance_set_data(TYPE_BROKEN_TRAP, ENCOUNTER_DONE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | GO_FLAG_NO_INTERACT,
        );
        if let Some(pos) = self.object_position(go) {
            let at = Position::new(pos.x, pos.y, pos.z, pos.o);
            let _ = self.summon_gameobject(
                player,
                GO_FIXED_TRAP,
                at,
                [0.0; 4],
                FIXED_TRAP_RESPAWN_SECS,
                false,
            );
        }
        self.despawn_gameobject_now(go);
        true
    }

    /// `QuestRewarded_scarab_gong`: quest 8743 bumps
    /// the gong counter; the first bang opens the AQ gates.
    pub(super) fn go_scarab_gong_rewarded(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        quest_id: u32,
    ) -> bool {
        const QUEST_BANG_A_GONG: u32 = 8743;
        const VAR_WE_GONG_BANG_TIMES: u32 = 30053;
        // Quest mismatch: the oracle skips to false
        // (`silithus.cpp:2195-2213`).
        if quest_id != QUEST_BANG_A_GONG {
            return false;
        }
        // (`silithus.cpp:2195-2213`: read/inc the bang-times var; the
        // first bang starts the AQ opening event on the gong GO AI.)
        let bangs = self
            .saved_variables
            .get(&VAR_WE_GONG_BANG_TIMES)
            .copied()
            .unwrap_or(0);
        self.saved_variables
            .insert(VAR_WE_GONG_BANG_TIMES, bangs + 1);
        let _ = (player, go);
        // Narrowed remainder: `BeginAQOpeningEvent` (barrier/gate GO
        // states, sounds, broadcasts, war stage) needs the GO-AI lane
        // (S12) + world-event timer.
        true
    }
}
