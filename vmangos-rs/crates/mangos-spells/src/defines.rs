//! Spell defines: wire/DB constants — keep them exact.

/// Spell effect ids, subset.
pub mod effect {
    pub const NONE: u32 = 0;
    pub const INSTAKILL: u32 = 1;
    pub const THREAT: u32 = 63;
    /// Skinning.
    pub const SKINNING: u32 = 95;
    /// Pickpocket.
    pub const PICKPOCKET: u32 = 71;
    pub const DISPEL: u32 = 38;
    pub const LEARN_SPELL: u32 = 36;
    /// Skill-step grant (`Spell::EffectLearnSkill`): the misc
    /// value names the skill, the effect value the step.
    pub const SKILL_STEP: u32 = 44;
    pub const SUMMON_PET: u32 = 56;
    pub const SUMMON: u32 = 28;
    pub const SUMMON_WILD: u32 = 41;
    pub const LEARN_PET_SPELL: u32 = 57;
    pub const CREATE_ITEM: u32 = 24;
    pub const TELEPORT_UNITS: u32 = 5;
    pub const LEAP: u32 = 29;
    pub const TELEPORT_UNITS_FACE_CASTER: u32 = 43;
    pub const KNOCK_BACK: u32 = 98;
    pub const PLAYER_PULL: u32 = 124;
    pub const SCHOOL_DAMAGE: u32 = 2;
    pub const DUMMY: u32 = 3;
    pub const SCRIPT_EFFECT: u32 = 77;
    pub const ENVIRONMENTAL_DAMAGE: u32 = 7;
    pub const POWER_DRAIN: u32 = 8;
    pub const HEALTH_LEECH: u32 = 9;
    pub const POWER_BURN: u32 = 62;
    pub const APPLY_AURA: u32 = 6;
    pub const HEAL: u32 = 10;
    /// Heal to max health (Lay on Hands).
    pub const HEAL_MAX_HEALTH: u32 = 67;
    pub const WEAPON_DAMAGE_NOSCHOOL: u32 = 17;
    pub const RESURRECT: u32 = 18;
    pub const ENCHANT_ITEM_TEMPORARY: u32 = 54;
    /// Permanent item enchant (`Spell.cpp:7395-7418`,
    /// `SpellDefines.h:264`).
    pub const ENCHANT_ITEM: u32 = 53;
    /// Held-item enchant (`Spell.cpp:7440-7442`,
    /// `SpellDefines.h:303`): explicitly no gate.
    pub const ENCHANT_HELD_ITEM: u32 = 92;
    /// Disenchant (`Spell.cpp:7443+`,
    /// `SpellDefines.h:310`).
    pub const DISENCHANT: u32 = 99;
    pub const RESURRECT_NEW: u32 = 113;
    pub const ATTACK_ME: u32 = 114;
    /// Profession-rank spells carry this at index 1.
    pub const SKILL: u32 = 118;
    /// The Remove-Insignia battleground effect.
    pub const SKIN_PLAYER_CORPSE: u32 = 116;
    /// Misc value is the taxi path id.
    pub const SEND_TAXI: u32 = 123;
    /// Wild object summon.
    pub const SUMMON_OBJECT_WILD: u32 = 76;
    /// Slotless totem summon, and the four slot variants
    /// (fire/earth/water/air).
    pub const SUMMON_TOTEM: u32 = 74;
    pub const SUMMON_TOTEM_SLOT1: u32 = 87;
    pub const SUMMON_TOTEM_SLOT2: u32 = 88;
    pub const SUMMON_TOTEM_SLOT3: u32 = 89;
    pub const SUMMON_TOTEM_SLOT4: u32 = 90;
    /// Chest/door opening (misc value is the `LockType` skill case).
    pub const OPEN_LOCK: u32 = 33;
    /// Bobber/gameobject summon (misc value is the
    /// summoned entry; only the fishing-node arm is modeled).
    pub const TRANS_DOOR: u32 = 50;
    /// Summoned-object slots 1..4.
    pub const SUMMON_OBJECT_SLOT1: u32 = 104;
    pub const SUMMON_OBJECT_SLOT2: u32 = 105;
    pub const SUMMON_OBJECT_SLOT3: u32 = 106;
    pub const SUMMON_OBJECT_SLOT4: u32 = 107;
    pub const PERSISTENT_AREA_AURA: u32 = 27;
    /// Sinister-Strike-style combo builders.
    pub const ADD_COMBO_POINTS: u32 = 80;
    pub const ENERGIZE: u32 = 30;
    pub const TRIGGER_SPELL: u32 = 64;
    pub const APPLY_AREA_AURA_PARTY: u32 = 35;
    pub const WEAPON_DAMAGE: u32 = 58;
    pub const WEAPON_PERCENT_DAMAGE: u32 = 31;
    pub const NORMALIZED_WEAPON_DMG: u32 = 121;
    /// C++ `EffectApplyAreaAura` slots
    /// (`SpellEffects.cpp:175` + `:184-185`).
    pub const APPLY_AREA_AURA_PET: u32 = 119;
    pub const APPLY_AREA_AURA_FRIEND: u32 = 128;
    pub const APPLY_AREA_AURA_ENEMY: u32 = 129;
    /// No handler registered at 1.12.1 (null table slots: the
    /// C++ table ends at 131); zero bench rows use them
    /// (verified by SQL).
    pub const APPLY_AREA_AURA_RAID: u32 = 132;
    pub const APPLY_AREA_AURA_OWNER: u32 = 133;
    pub const TOTAL: u32 = 134;
}

/// Aura type ids, subset.
pub mod aura {
    pub const NONE: u32 = 0;
    pub const PERIODIC_DAMAGE: u32 = 3;
    pub const MOD_DAMAGE_DONE: u32 = 13;
    pub const MOD_DAMAGE_TAKEN: u32 = 14;
    pub const MOD_RESISTANCE: u32 = 22;
    pub const MOD_CRIT_PERCENT: u32 = 52;
    pub const SCHOOL_ABSORB: u32 = 69;
    pub const MOD_DAMAGE_PERCENT_DONE: u32 = 79;
    pub const MOD_DAMAGE_PERCENT_TAKEN: u32 = 87;
    pub const MOD_OFFHAND_DAMAGE_PCT: u32 = 122;
    pub const MOD_RANGED_DAMAGE_TAKEN: u32 = 113;
    pub const MOD_RANGED_DAMAGE_TAKEN_PCT: u32 = 114;
    pub const MOD_MELEE_DAMAGE_TAKEN: u32 = 125;
    pub const MOD_MELEE_DAMAGE_TAKEN_PCT: u32 = 126;
    pub const MOD_HEALING_DONE: u32 = 135;
    pub const MOD_HEALING_DONE_PERCENT: u32 = 136;
    pub const MOD_CONFUSE: u32 = 5;
    pub const DAMAGE_SHIELD: u32 = 15;
    pub const MOD_SCALE: u32 = 61;
    pub const MOD_PACIFY: u32 = 25;
    pub const MOD_SILENCE: u32 = 27;
    pub const MOD_PACIFY_SILENCE: u32 = 60;
    pub const PERIODIC_HEAL: u32 = 8;
    pub const DUMMY: u32 = 4;
    pub const PERIODIC_LEECH: u32 = 53;
    pub const MOD_DAMAGE_DONE_CREATURE: u32 = 59;
    pub const MOD_DAMAGE_DONE_VERSUS: u32 = 168;
    pub const MOD_FLAT_SPELL_DAMAGE_VERSUS: u32 = 180;
    pub const OVERRIDE_CLASS_SCRIPTS: u32 = 112;
    pub const MOD_SPELL_DAMAGE_OF_STAT_PERCENT: u32 = 174;
    pub const MOD_SPELL_HEALING_OF_STAT_PERCENT: u32 = 175;
    pub const MOD_HEALING: u32 = 115;
    pub const MOD_HEALING_PCT: u32 = 118;
    pub const EFFECT_IMMUNITY: u32 = 37;
    pub const STATE_IMMUNITY: u32 = 38;
    pub const SCHOOL_IMMUNITY: u32 = 39;
    pub const DAMAGE_IMMUNITY: u32 = 40;
    pub const DISPEL_IMMUNITY: u32 = 41;
    pub const MECHANIC_IMMUNITY: u32 = 77;
    pub const MECHANIC_IMMUNITY_MASK: u32 = 147;
    pub const MOD_ATTACKSPEED: u32 = 9;
    pub const MOD_SKILL: u32 = 30;
    pub const MOD_SKILL_TALENT: u32 = 98;
    pub const MOD_MELEE_HASTE: u32 = 138;
    pub const MOD_RANGED_HASTE: u32 = 140;
    pub const MOD_RANGED_AMMO_HASTE: u32 = 141;
    pub const PERIODIC_TRIGGER_SPELL: u32 = 23;
    pub const PERIODIC_ENERGIZE: u32 = 24;
    pub const MOD_TAUNT: u32 = 11;
    pub const MOD_STUN: u32 = 12;
    /// `SPELL_AURA_MOD_THREAT` (`SpellAuraDefines.h:84`):
    /// threat percent by school; the misc bit mask
    /// selects schools (`Aura::HandleModThreat`,
    /// `SpellAuras.cpp:3777`).
    pub const MOD_THREAT: u32 = 10;
    /// `SPELL_AURA_MOD_TOTAL_THREAT`
    /// (`SpellAuraDefines.h:241`): temp threat on the
    /// target's haters
    /// (`Aura::HandleAuraModTotalThreat`,
    /// `SpellAuras.cpp:3810`).
    pub const MOD_TOTAL_THREAT: u32 = 103;
    /// `SPELL_AURA_MOD_CRITICAL_THREAT`
    /// (`SpellAuraDefines.h:321`): crit-only threat
    /// multiplier by school mask, read in
    /// `ThreatCalcHelper::CalcThreat`
    /// (`ThreatManager.cpp:35`).
    pub const MOD_CRITICAL_THREAT: u32 = 183;
    /// `SPELL_AURA_OBS_MOD_HEALTH` (20,
    /// `SpellAuraDefines.h:133`): percent-of-max
    /// periodic heal, sharing the heal tick arm
    /// (`SpellAuras.cpp:5873`).
    pub const OBS_MOD_HEALTH: u32 = 20;
    /// `SPELL_AURA_OBS_MOD_MANA` (21,
    /// `SpellAuraDefines.h:134`): percent-of-max
    /// periodic mana, sharing the energize shape
    /// (`SpellAuras.cpp:6130`).
    pub const OBS_MOD_MANA: u32 = 21;
    /// `SPELL_AURA_PERIODIC_HEALTH_FUNNEL` (62,
    /// `SpellAuraDefines.h:200`): ticks through the
    /// leech arm (`SpellAuras.cpp:5786`); the apply
    /// handler pre-snapshots Done
    /// (`HandlePeriodicHealthFunnel`,
    /// `SpellAuras.cpp:4343`, already the Rust
    /// apply-time snapshot shape).
    pub const PERIODIC_HEALTH_FUNNEL: u32 = 62;
    /// `SPELL_AURA_PERIODIC_MANA_FUNNEL` (63): oracle-dead
    /// (`HandleUnused`, `SpellAuras.cpp:127`, marked
    /// obsolete there); never ticks, never applies.
    pub const PERIODIC_MANA_FUNNEL: u32 = 63;
    /// `SPELL_AURA_PERIODIC_MANA_LEECH` (64,
    /// `SpellAuraDefines.h:202`): power drain capped at
    /// current, gain times multiple value
    /// (`SpellAuras.cpp:5960`).
    pub const PERIODIC_MANA_LEECH: u32 = 64;
    /// `SPELL_AURA_POWER_BURN_MANA` (162,
    /// `SpellAuraDefines.h:300`): drain converted to
    /// spell damage through the bonus pipeline
    /// (`SpellAuras.cpp:6153`).
    pub const POWER_BURN_MANA: u32 = 162;
    pub const MOD_ROOT: u32 = 26;
    pub const MOD_STAT: u32 = 29;
    pub const PROC_TRIGGER_SPELL: u32 = 42;
    pub const PROC_TRIGGER_DAMAGE: u32 = 43;
    pub const MOD_PERCENT_STAT: u32 = 80;
    pub const MOD_TOTAL_STAT_PERCENTAGE: u32 = 137;
    pub const MOD_INCREASE_SPEED: u32 = 31;
    pub const MOD_DECREASE_SPEED: u32 = 33;
    pub const MOD_INCREASE_SWIM_SPEED: u32 = 58;
    pub const MOD_SPEED_ALWAYS: u32 = 129;
    pub const MOD_MOUNTED_SPEED_ALWAYS: u32 = 130;
    pub const MOD_SPEED_NOT_STACK: u32 = 171;
    pub const MOD_MOUNTED_SPEED_NOT_STACK: u32 = 172;
    pub const MOD_INCREASE_MOUNTED_SPEED: u32 = 32;
    pub const MOUNTED: u32 = 78;
    pub const MOD_FEAR: u32 = 7;
    /// `SPELL_AURA_MOD_POSSESS` (`SpellAuraDefines.h:47`):
    /// debuff-limit category 4 arm.
    pub const MOD_POSSESS: u32 = 2;
    /// `SPELL_AURA_MOD_CHARM` (`SpellAuraDefines.h:64`):
    /// debuff-limit category 4 arm.
    pub const MOD_CHARM: u32 = 6;
    /// `SPELL_AURA_MOD_DISARM` (`SpellAuraDefines.h:205`):
    /// debuff-limit category 3 arm.
    pub const MOD_DISARM: u32 = 67;
    /// `SPELL_AURA_MOD_STALKED` (`SpellAuraDefines.h:206`):
    /// debuff-limit category 3 arm (hunter mark).
    pub const MOD_STALKED: u32 = 68;
    /// `SPELL_AURA_MOD_LANGUAGE` (`SpellAuraDefines.h:213`):
    /// debuff-limit category 3 arm (language curse).
    pub const MOD_LANGUAGE: u32 = 75;
    /// `SPELL_AURA_PREVENTS_FLEEING`
    /// (`SpellAuraDefines.h:230`): debuff-limit
    /// category 3 arm (Curse of Recklessness).
    pub const PREVENTS_FLEEING: u32 = 92;
    /// `SPELL_AURA_MOD_ATTACKER_SPELL_CRIT_CHANCE`
    /// (`SpellAuraDefines.h:317`): debuff-limit
    /// category 3 arm (Winter's Chill).
    pub const MOD_ATTACKER_SPELL_CRIT_CHANCE: u32 = 179;
    /// `SPELL_AURA_MOD_SPELL_CRIT_CHANCE`
    /// (`SpellAuraDefines.h:195`): exclusive-eligible
    /// (`_IsExclusiveSpellAura`, `SpellAuras.cpp:8137`).
    pub const MOD_SPELL_CRIT_CHANCE: u32 = 57;
    /// `SPELL_AURA_MOD_SPELL_CRIT_CHANCE_SCHOOL`
    /// (`SpellAuraDefines.h:209`): school-masked
    /// spell-crit aura, summed by the store per
    /// school (`Unit.cpp:2880-2881`) and read live
    /// on the melee/ranged crit arms
    /// (`Unit.cpp:5470`).
    pub const MOD_SPELL_CRIT_CHANCE_SCHOOL: u32 = 71;
    pub const MOD_INCREASE_HEALTH: u32 = 34;
    pub const MOD_INCREASE_ENERGY: u32 = 35;
    /// Reputation gain mod.
    pub const MOD_REPUTATION_GAIN: u32 = 156;
    /// Faction reputation gain mod.
    pub const MOD_FACTION_REPUTATION_GAIN: u32 = 190;
    pub const MOD_SHAPESHIFT: u32 = 36;
    pub const MOD_STEALTH: u32 = 16;
    pub const MOD_INCREASE_ENERGY_PERCENT: u32 = 132;
    pub const TRANSFORM: u32 = 56;
    pub const MOD_REGEN: u32 = 84;
    pub const GHOST: u32 = 95;
    pub const WATER_WALK: u32 = 104;
    /// `SPELL_AURA_WATER_BREATHING`
    /// (`SpellAuraDefines.h:220`): exclusive-eligible
    /// (`_IsExclusiveSpellAura`, `SpellAuras.cpp:8135`).
    pub const WATER_BREATHING: u32 = 82;
    pub const FEATHER_FALL: u32 = 105;
    pub const HOVER: u32 = 106;
    pub const MOD_POWER_REGEN: u32 = 85;
    pub const MOD_HEALTH_REGEN_PERCENT: u32 = 88;
    pub const PERIODIC_DAMAGE_PERCENT: u32 = 89;
    pub const INTERRUPT_REGEN: u32 = 94;
    pub const MOD_ATTACK_POWER: u32 = 99;
    /// `SPELL_AURA_MOD_RANGED_ATTACK_POWER`
    /// (`SpellAuraDefines.h:262`): ranged flat
    /// attack-power aura (wand-users skip,
    /// `SpellAuras.cpp:5034-5047`).
    pub const MOD_RANGED_ATTACK_POWER: u32 = 124;
    /// `SPELL_AURA_MOD_MELEE_ATTACK_POWER_VERSUS`
    /// (`SpellAuraDefines.h:240`): caster-side AP bonus
    /// for melee spells by victim creature type.
    pub const MOD_MELEE_ATTACK_POWER_VERSUS: u32 = 102;
    /// `SPELL_AURA_MOD_RANGED_ATTACK_POWER_VERSUS`
    /// (`SpellAuraDefines.h:269`): caster-side AP bonus
    /// for ranged spells by victim creature type.
    pub const MOD_RANGED_ATTACK_POWER_VERSUS: u32 = 131;
    /// `SPELL_AURA_RANGED_ATTACK_POWER_ATTACKER_BONUS`
    /// (`SpellAuraDefines.h:265`): victim-side AP bonus
    /// for incoming ranged spells.
    pub const RANGED_ATTACK_POWER_ATTACKER_BONUS: u32 = 127;
    /// `SPELL_AURA_MELEE_ATTACK_POWER_ATTACKER_BONUS`
    /// (`SpellAuraDefines.h:303`): victim-side AP bonus
    /// for incoming melee spells.
    pub const MELEE_ATTACK_POWER_ATTACKER_BONUS: u32 = 165;
    pub const ADD_FLAT_MODIFIER: u32 = 107;
    pub const ADD_PCT_MODIFIER: u32 = 108;
    pub const MOD_POWER_REGEN_PERCENT: u32 = 110;
    pub const MOD_REGEN_DURING_COMBAT: u32 = 116;
    pub const MOD_INCREASE_HEALTH_PERCENT: u32 = 133;
    pub const MOD_MANA_REGEN_INTERRUPT: u32 = 134;
    pub const MOD_HEALTH_REGEN_IN_COMBAT: u32 = 161;
    pub const MOD_ATTACK_POWER_PCT: u32 = 166;
    /// `SPELL_AURA_MOD_RANGED_ATTACK_POWER_PCT`
    /// (`SpellAuraDefines.h:305`): ranged percent
    /// attack-power aura (wand-users skip,
    /// `SpellAuras.cpp:5062-5078`).
    pub const MOD_RANGED_ATTACK_POWER_PCT: u32 = 167;
    pub const RESIST_PUSHBACK: u32 = 149;
    pub const MOD_INVISIBILITY: u32 = 18;
    pub const MOD_CASTING_SPEED_NOT_STACK: u32 = 65;
    pub const FEIGN_DEATH: u32 = 66;
    pub const MOD_POWER_COST_SCHOOL_PCT: u32 = 72;
    pub const MOD_POWER_COST_SCHOOL: u32 = 73;
    /// `SPELL_AURA_REFLECT_SPELLS` (`SpellAuraDefines.h:166`):
    /// flat reflect chance, summed with the school list in
    /// `SpellCaster::SpellHitResult` (`SpellCaster.cpp:198-211`).
    pub const REFLECT_SPELLS: u32 = 28;
    pub const REFLECT_SPELLS_SCHOOL: u32 = 74;
    pub const ADD_TARGET_TRIGGER: u32 = 109;
    pub const MOD_MECHANIC_RESISTANCE: u32 = 117;
    /// `SPELL_AURA_MOD_PARRY_PERCENT`
    /// (`SpellAuraDefines.h:185`).
    pub const MOD_PARRY_PERCENT: u32 = 47;
    /// `SPELL_AURA_MOD_DODGE_PERCENT`
    /// (`SpellAuraDefines.h:187`).
    pub const MOD_DODGE_PERCENT: u32 = 49;
    /// `SPELL_AURA_MOD_BLOCK_PERCENT`
    /// (`SpellAuraDefines.h:189`).
    pub const MOD_BLOCK_PERCENT: u32 = 51;
    /// `SPELL_AURA_MOD_SHIELD_BLOCKVALUE_PCT`
    /// (`SpellAuraDefines.h:288`): players-only
    /// shield-block-value percent, maintained as the
    /// block-value pct register by the aura dispatch
    /// (`HandleShieldBlockValue`, `SpellAuras.cpp:5520`).
    pub const MOD_SHIELD_BLOCKVALUE_PCT: u32 = 150;
    /// `SPELL_AURA_MOD_BASE_RESISTANCE`
    /// (`SpellAuraDefines.h:221`): resist `BASE_VALUE`
    /// arm, no display (`HandleModBaseResistance`,
    /// `SpellAuras.cpp:4475-4487`); folds at the
    /// `unit_resistance` read (EXC-DRV-12 CLOSED).
    pub const MOD_BASE_RESISTANCE: u32 = 83;
    /// `SPELL_AURA_MOD_RESISTANCE_PCT`
    /// (`SpellAuraDefines.h:239`): resist `TOTAL_PCT` arm
    /// (`HandleModResistancePercent`,
    /// `SpellAuras.cpp:4452-4473`); the dispatch writes
    /// the display halves (EXC-DRV-28) and the guarded
    /// product folds at the `unit_resistance` read
    /// (EXC-DRV-12 CLOSED).
    pub const MOD_RESISTANCE_PCT: u32 = 101;
    /// `SPELL_AURA_MOD_BASE_RESISTANCE_PCT`
    /// (`SpellAuraDefines.h:280`): resist `BASE_PCT`
    /// arm, no display
    /// (`HandleAuraModBaseResistancePercent`,
    /// `SpellAuras.cpp:4489-4501`); the guarded product
    /// folds at the `unit_resistance` read (EXC-DRV-12
    /// CLOSED).
    pub const MOD_BASE_RESISTANCE_PCT: u32 = 142;
    /// `SPELL_AURA_MOD_RESISTANCE_EXCLUSIVE`
    /// (`SpellAuraDefines.h:281`): exclusive-max resist
    /// `TOTAL_VALUE` arm
    /// (`HandleAuraModResistanceExclusive`,
    /// `SpellAuras.cpp:4372-4418`); the dispatch writes
    /// the display halves (EXC-DRV-28) and the per-school
    /// max folds at the `unit_resistance` read
    /// (EXC-DRV-12 CLOSED).
    pub const MOD_RESISTANCE_EXCLUSIVE: u32 = 143;
    /// `SPELL_AURA_MOD_RESISTANCE_OF_STAT_PERCENT`
    /// (`SpellAuraDefines.h:320`): intellect-percent
    /// armor term, NORMAL-mask only
    /// (`StatSystem.cpp:131-139`; EXC-DRV-12 CLOSED).
    /// Players only, like the oracle handler
    /// (`SpellAuras.cpp:4651`).
    pub const MOD_RESISTANCE_OF_STAT_PERCENT: u32 = 182;
    /// `SPELL_AURA_MOD_HIT_CHANCE` (`SpellAuraDefines.h:192`):
    /// weapon-based hit bonus (the oracle filters by
    /// equipped-weapon fit; wired on the melee-spell
    /// roll and the white-swing miss chance, per
    /// swinging hand).
    pub const MOD_HIT_CHANCE: u32 = 54;
    /// `SPELL_AURA_MOD_ATTACKER_MELEE_HIT_CHANCE`
    /// (`SpellAuraDefines.h:322`).
    pub const MOD_ATTACKER_MELEE_HIT_CHANCE: u32 = 184;
    /// `SPELL_AURA_MOD_ATTACKER_RANGED_HIT_CHANCE`
    /// (`SpellAuraDefines.h:323`).
    pub const MOD_ATTACKER_RANGED_HIT_CHANCE: u32 = 185;
    /// `SPELL_AURA_MOD_SPELL_HIT_CHANCE`
    /// (`SpellAuraDefines.h:193`): attacker flat spell-hit
    /// bonus, summed in `MagicSpellHitChance`
    /// (`SpellCaster.cpp:597`).
    pub const MOD_SPELL_HIT_CHANCE: u32 = 55;
    /// `SPELL_AURA_MOD_AOE_AVOIDANCE`
    /// (`SpellAuraDefines.h:298`): victim area-spell
    /// hit cut, applied to area spells in
    /// `MagicSpellHitChance` (`SpellCaster.cpp:588`).
    pub const MOD_AOE_AVOIDANCE: u32 = 160;
    /// `SPELL_AURA_MOD_DEBUFF_RESISTANCE`
    /// (`SpellAuraDefines.h:316`): victim resist by dispel
    /// type in `MagicSpellHitChance`
    /// (`SpellCaster.cpp:606`).
    pub const MOD_DEBUFF_RESISTANCE: u32 = 178;
    /// `SPELL_AURA_MOD_ATTACKER_SPELL_HIT_CHANCE`
    /// (`SpellAuraDefines.h:324`): victim aura raising
    /// the attacker's spell-hit chance by school mask,
    /// in `MagicSpellHitChance` (`SpellCaster.cpp:583`).
    pub const MOD_ATTACKER_SPELL_HIT_CHANCE: u32 = 186;
    /// `SPELL_AURA_MOD_ATTACKER_MELEE_CRIT_CHANCE`
    /// (`SpellAuraDefines.h:325`): victim aura raising
    /// the attacker's melee crit chance, flat in
    /// `GetUnitCriticalChance` (`Unit.cpp:2808`). Carried
    /// by JEF-507 for the melee-spell crit arm; JEF-511
    /// reuses it on the white path (first-consumer rule).
    pub const MOD_ATTACKER_MELEE_CRIT_CHANCE: u32 = 187;
    /// `SPELL_AURA_MOD_ATTACKER_RANGED_CRIT_CHANCE`
    /// (`SpellAuraDefines.h:326`): victim aura raising
    /// the attacker's ranged crit chance, flat in
    /// `GetUnitCriticalChance` (`Unit.cpp:2806`). Carried
    /// by JEF-507 for the ranged-spell crit arm; JEF-511
    /// reuses it on the white path (first-consumer rule).
    pub const MOD_ATTACKER_RANGED_CRIT_CHANCE: u32 = 188;
    /// `SPELL_AURA_MOD_TARGET_RESISTANCE`
    /// (`SpellAuraDefines.h:261`): attacker spell
    /// penetration by school mask, summed live into
    /// the resist chance (`SpellCaster.cpp:608-611`).
    pub const MOD_TARGET_RESISTANCE: u32 = 123;
    /// True for the periodic family whose zero amplitude
    /// defaults to 5000 at load.
    #[must_use]
    pub fn amplitude_defaults_5000(aura_type: u32) -> bool {
        // PERIODIC_DAMAGE/HEAL/TRIGGER_SPELL/ENERGIZE/
        // LEECH/HEALTH_FUNNEL/MANA_FUNNEL/MANA_LEECH/
        // DAMAGE_PERCENT/POWER_BURN_MANA.
        matches!(aura_type, 3 | 8 | 23 | 24 | 53 | 62 | 63 | 64 | 89 | 162)
    }
}

/// Spell interrupt flags, subset.
pub mod spell_interrupt_flag {
    pub const DAMAGE_PUSHBACK: u32 = 0x02;
    pub const DAMAGE_CANCELS: u32 = 0x10;
}

/// Proc flags.
pub mod proc_flag {
    pub const NONE: u32 = 0x0000_0000;
    pub const HEARTBEAT: u32 = 0x0000_0001;
    pub const KILL: u32 = 0x0000_0002;
    pub const DEAL_MELEE_SWING: u32 = 0x0000_0004;
    pub const TAKE_MELEE_SWING: u32 = 0x0000_0008;
    pub const DEAL_MELEE_ABILITY: u32 = 0x0000_0010;
    pub const TAKE_MELEE_ABILITY: u32 = 0x0000_0020;
    pub const DEAL_RANGED_ATTACK: u32 = 0x0000_0040;
    pub const TAKE_RANGED_ATTACK: u32 = 0x0000_0080;
    pub const DEAL_RANGED_ABILITY: u32 = 0x0000_0100;
    pub const TAKE_RANGED_ABILITY: u32 = 0x0000_0200;
    pub const DEAL_HELPFUL_ABILITY: u32 = 0x0000_0400;
    pub const TAKE_HELPFUL_ABILITY: u32 = 0x0000_0800;
    pub const DEAL_HARMFUL_ABILITY: u32 = 0x0000_1000;
    pub const TAKE_HARMFUL_ABILITY: u32 = 0x0000_2000;
    pub const DEAL_HELPFUL_SPELL: u32 = 0x0000_4000;
    pub const TAKE_HELPFUL_SPELL: u32 = 0x0000_8000;
    pub const DEAL_HARMFUL_SPELL: u32 = 0x0001_0000;
    pub const TAKE_HARMFUL_SPELL: u32 = 0x0002_0000;
    pub const DEAL_HARMFUL_PERIODIC: u32 = 0x0004_0000;
    pub const TAKE_HARMFUL_PERIODIC: u32 = 0x0008_0000;
    pub const TAKEN_ANY_DAMAGE: u32 = 0x0010_0000;
    pub const ON_TRAP_ACTIVATION: u32 = 0x0020_0000;
    pub const MAIN_HAND_WEAPON_SWING: u32 = 0x0040_0000;
    pub const OFF_HAND_WEAPON_SWING: u32 = 0x0080_0000;
}

/// Extended proc flags.
pub mod proc_ex {
    pub const NONE: u32 = 0x000_0000;
    pub const NORMAL_HIT: u32 = 0x000_0001;
    pub const CRITICAL_HIT: u32 = 0x000_0002;
    pub const MISS: u32 = 0x000_0004;
    pub const RESIST: u32 = 0x000_0008;
    pub const DODGE: u32 = 0x000_0010;
    pub const PARRY: u32 = 0x000_0020;
    pub const BLOCK: u32 = 0x000_0040;
    pub const EVADE: u32 = 0x000_0080;
    pub const IMMUNE: u32 = 0x000_0100;
    pub const DEFLECT: u32 = 0x000_0200;
    pub const ABSORB: u32 = 0x000_0400;
    pub const REFLECT: u32 = 0x000_0800;
    pub const INTERRUPT: u32 = 0x000_1000;
    pub const EX_TRIGGER_ALWAYS: u32 = 0x001_0000;
    pub const NO_PERIODIC: u32 = 0x002_0000;
    pub const PERIODIC_POSITIVE: u32 = 0x004_0000;
    pub const CAST_END: u32 = 0x008_0000;
    /// No-damage outcome mask.
    pub const NO_DAMAGE_MASK: u32 =
        MISS | RESIST | DODGE | PARRY | BLOCK | EVADE | IMMUNE | DEFLECT | ABSORB | REFLECT;
}

/// Spell mod ops, subset (wired in the map spell engine).
/// Full `SpellModOp` list (`SpellDefines.h:565`); ops
/// without a wire site name it on the constant.
pub mod spellmod {
    pub const DAMAGE: u32 = 0;
    pub const DURATION: u32 = 1;
    /// Wired at the damage/heal/bonus-threat call
    /// sites (`ThreatManager.cpp:35`); the in-crate
    /// manager hook stays identity.
    pub const THREAT: u32 = 2;
    pub const ATTACK_POWER: u32 = 3;
    pub const CHARGES: u32 = 4;
    pub const RANGE: u32 = 5;
    pub const RADIUS: u32 = 6;
    pub const CRITICAL_CHANCE: u32 = 7;
    pub const ALL_EFFECTS: u32 = 8;
    pub const NOT_LOSE_CASTING_TIME: u32 = 9;
    pub const CASTING_TIME: u32 = 10;
    pub const COOLDOWN: u32 = 11;
    pub const SPEED: u32 = 12;
    pub const COST: u32 = 14;
    pub const CHANCE_OF_SUCCESS: u32 = 18;
    pub const CRIT_DAMAGE_BONUS: u32 = 15;
    /// Wired in the melee/magic hit rolls; the
    /// `MOD_HIT_CHANCE` weapon-fit filter rides the
    /// melee-spell roll and the white-swing miss
    /// chance (per swinging hand).
    pub const RESIST_MISS_CHANCE: u32 = 16;
    /// Jump-count wire site: the 2/3 near-caster
    /// chain fill (`Spell.cpp:2153`); explicit-target
    /// (6/45) jumps stay S16.
    pub const JUMP_TARGETS: u32 = 17;
    pub const ACTIVATION_TIME: u32 = 19;
    /// Falloff wire site: per-jump `DmgMultiplier`
    /// powers for 2/3 chain-fill hits
    /// (`Spell.cpp:2015`, `SpellEntry.cpp:687`).
    pub const EFFECT_PAST_FIRST: u32 = 20;
    pub const GLOBAL_COOLDOWN: u32 = 21;
    pub const DOT: u32 = 22;
    pub const HASTE: u32 = 23;
    pub const SPELL_BONUS_DAMAGE: u32 = 24;
    pub const MULTIPLE_VALUE: u32 = 27;
    pub const RESIST_DISPEL_CHANCE: u32 = 28;
    pub const MAX: u32 = 29;
}

/// Aura interrupt flags, subset (the channel-interrupt column
/// reads the same enum).
pub mod aura_interrupt_flag {
    pub const DAMAGE_CANCELS: u32 = 0x0000_0002;
    pub const TURNING_CANCELS: u32 = 0x0000_0010;
    pub const DISMOUNT_CANCELS: u32 = 0x0000_0040;
    pub const INVULNERABILITY_BUFF_CANCELS: u32 = 0x0020_0000;
    pub const DAMAGE_CHANNEL_DURATION: u32 = 0x0000_4000;
    pub const MOUNT_CANCELS: u32 = 0x0002_0000;
    pub const SHAPESHIFTING_CANCELS: u32 = 0x0000_8000;
    pub const INTERACTING_CANCELS: u32 = 0x0000_0400;
}

/// Spell target types, subset.
pub mod target {
    pub const NONE: u32 = 0;
    pub const UNIT_CASTER: u32 = 1;
    /// Chain-jump enemy select (`Spell.cpp:2183`, S9x1).
    pub const UNIT_ENEMY_NEAR_CASTER: u32 = 2;
    /// Chain-jump friend select (`Spell.cpp:2245`, S9x1).
    pub const UNIT_FRIEND_NEAR_CASTER: u32 = 3;
    /// No-fill shape: the oracle has no `FillTargetMap`
    /// case, so it pushes no units (S9x1).
    pub const UNIT_NEAR_CASTER: u32 = 4;
    pub const UNIT_CASTER_PET: u32 = 5;
    pub const UNIT_ENEMY: u32 = 6;
    pub const UNIT_CASTER_MASTER: u32 = 27;
    pub const ENUM_UNITS_PARTY_WITHIN_CASTER_RANGE: u32 = 20;
    pub const ENUM_UNITS_ENEMY_IN_CONE: u32 = 24;
    /// Second cone size (`Spell.cpp:2710`); the eight
    /// Shadow Bolt Whirl slices (`:2721-2774`) ride the
    /// data cone instead (recorded deviation).
    pub const ENUM_UNITS_ENEMY_IN_CONE_54: u32 = 54;
    /// Hostile units around the caster (`Spell.cpp:2647`).
    pub const ENUM_UNITS_ENEMY_WITHIN_CASTER_RANGE: u32 = 36;
    pub const UNIT_FRIEND: u32 = 21;
    pub const UNIT: u32 = 25;
    pub const UNIT_PARTY: u32 = 35;
    pub const UNIT_FRIEND_AND_PARTY: u32 = 37;
    pub const ENUM_UNITS_PARTY_AOE_AT_SRC_LOC: u32 = 33;
    pub const ENUM_UNITS_PARTY_AOE_AT_DEST_LOC: u32 = 34;
    pub const ENUM_UNITS_RAID_WITHIN_CASTER_RANGE: u32 = 56;
    pub const LOCATION_CASTER_DEST: u32 = 18;
    pub const LOCATION_UNIT_MINION_POSITION: u32 = 32;
    pub const LOCATION_CASTER_SRC: u32 = 22;
    pub const ENUM_UNITS_ENEMY_AOE_AT_SRC_LOC: u32 = 15;
    pub const ENUM_UNITS_ENEMY_AOE_AT_DEST_LOC: u32 = 16;
    /// Script AOE at dest location.
    pub const ENUM_UNITS_SCRIPT_AOE_AT_DEST_LOC: u32 = 8;
    /// Single-select path only.
    pub const UNIT_SCRIPT_NEAR_CASTER: u32 = 38;
    /// Single-select path only.
    pub const GAMEOBJECT_SCRIPT_NEAR_CASTER: u32 = 40;
    /// Single-select path only.
    pub const LOCATION_SCRIPT_NEAR_CASTER: u32 = 46;
    /// Gameobject victims are unmodeled.
    pub const ENUM_GAMEOBJECTS_SCRIPT_AOE_AT_SRC_LOC: u32 = 51;
    /// Gameobject victims are unmodeled.
    pub const ENUM_GAMEOBJECTS_SCRIPT_AOE_AT_DEST_LOC: u32 = 52;
    /// Script cone (60 degrees).
    pub const ENUM_UNITS_SCRIPT_IN_CONE_60: u32 = 60;
    pub const ENUM_UNITS_ENEMY_AOE_AT_DYNOBJ_LOCATION: u32 = 28;
    pub const ENUM_UNITS_FRIEND_AOE_AT_DYNOBJ_LOCATION: u32 = 29;
    pub const ENUM_UNITS_FRIEND_AOE_AT_SRC_LOC: u32 = 30;
    pub const ENUM_UNITS_FRIEND_AOE_AT_DEST_LOC: u32 = 31;
    pub const ENEMY_AOE_AT_SRC_LOC_SCRIPT: u32 = 7;
    pub const LOCATION_CASTER_HOME_BIND: u32 = 9;
    pub const LOCATION_DATABASE: u32 = 17;
    pub const LOCATION_CASTER_FRONT_RIGHT: u32 = 41;
    pub const LOCATION_CASTER_BACK_RIGHT: u32 = 42;
    pub const LOCATION_CASTER_BACK_LEFT: u32 = 43;
    pub const LOCATION_CASTER_FRONT_LEFT: u32 = 44;
    pub const LOCATION_CASTER_FRONT: u32 = 47;
    pub const LOCATION_CASTER_BACK: u32 = 48;
    pub const LOCATION_CASTER_LEFT: u32 = 49;
    pub const LOCATION_CASTER_RIGHT: u32 = 50;
    pub const LOCATION_CASTER_FRONT_LEAP: u32 = 55;
    /// The fishing cast pushes the caster as unit target.
    pub const LOCATION_CASTER_FISHING_SPOT: u32 = 39;
    pub const UNIT_FRIEND_CHAIN_HEAL: u32 = 45;
    pub const LOCATION_CASTER_TARGET_POSITION: u32 = 53;
    pub const UNIT_RAID: u32 = 57;
    pub const UNIT_RAID_AND_CLASS: u32 = 61;
    /// No-fill shapes: the oracle has no `FillTargetMap`
    /// case for these, so they push no units (S9c).
    pub const PLAYER_RAID_NYI: u32 = 62;
    pub const TARGET_UNK_19: u32 = 19;
    pub const UNIT_RAID_NEAR_CASTER: u32 = 58;
    pub const ENUM_UNITS_FRIEND_IN_CONE: u32 = 59;
    pub const LOCATION_UNIT_POSITION: u32 = 63;
}

/// Power types.
pub mod power {
    pub const MANA: u32 = 0;
    pub const RAGE: u32 = 1;
    pub const FOCUS: u32 = 2;
    pub const ENERGY: u32 = 3;
    /// `POWER_HAPPINESS` (hunter-pet happiness, `UNIT_FIELD_POWER5`).
    pub const HAPPINESS: u32 = 4;
    pub const MAX: u32 = 4;
    pub const HEALTH: u32 = 0xFFFF_FFFE;
}

/// Spell schools.
pub mod school {
    pub const NORMAL: u32 = 0;
    pub const HOLY: u32 = 1;
    pub const FIRE: u32 = 2;
    pub const NATURE: u32 = 3;
    pub const FROST: u32 = 4;
    pub const SHADOW: u32 = 5;
    pub const ARCANE: u32 = 6;

    /// `SPELL_SCHOOL_MASK_NORMAL` bit for a school.
    #[must_use]
    pub const fn mask(school: u32) -> u32 {
        1 << school
    }
}

/// Spell damage classes.
pub mod dmg_class {
    pub const NONE: u32 = 0;
    pub const MAGIC: u32 = 1;
    pub const MELEE: u32 = 2;
    pub const RANGED: u32 = 3;
}

/// Aura states (`SpellDefines.h:599`, `AURA_STATE_*`): the
/// event-driven melee states plus the health-percent states
/// used by target/caster aura-state gates.
pub mod aura_state {
    /// `AURA_STATE_DEFENSE`: dodge (non-rogue), non-hunter
    /// parry, or block opened the 4s window.
    pub const DEFENSE: u32 = 1;
    pub const HEALTHLESS_20_PERCENT: u32 = 2;
    /// `AURA_STATE_HUNTER_PARRY`: hunter parry opened the
    /// 4s window (plus one combo point).
    pub const HUNTER_PARRY: u32 = 7;
}

/// Cast-fail reasons this crate can emit. `SPELL_CAST_OK = 0xFF`
/// is internal only and never sent.
pub mod cast_result {
    /// `SPELL_FAILED_ALREADY_AT_FULL_HEALTH` (1): a
    /// consumable heal effect on a full-health unit target
    /// (`Spell.cpp:7215-7227`; enum-counted from the `= 0x00`
    /// anchor at 1.12.1, `SpellDefines.h:351-353` — no
    /// `SUPPORTED_CLIENT_BUILD` gate precedes it, so the
    /// count holds on every build).
    pub const FAILED_ALREADY_AT_FULL_HEALTH: u8 = 1;
    /// `SPELL_FAILED_ALREADY_AT_FULL_POWER` (2): a
    /// consumable energize effect on a full-power unit target
    /// (or with an out-of-range misc value,
    /// `Spell.cpp:7230-7248`; same anchor,
    /// `SpellDefines.h:351-354`).
    pub const FAILED_ALREADY_AT_FULL_POWER: u8 = 2;
    pub const FAILED_AURA_BOUNCED: u8 = 7;
    pub const FAILED_BAD_IMPLICIT_TARGETS: u8 = 9;
    pub const FAILED_BAD_TARGETS: u8 = 10;
    /// `SPELL_FAILED_CANT_BE_DISENCHANTED` (12): the
    /// disenchant gate (`Spell.cpp:7443-7461`) — missing or
    /// loot-disabled item target, trade-slot owner mismatch,
    /// null prototype, or missing `DisenchantID` /
    /// `NO_DISENCHANT` flag. First-hand enum count at 1.12.1
    /// (`SpellDefines.h:364`; no `SUPPORTED_CLIENT_BUILD`
    /// gate precedes it, so the count holds on every build).
    pub const FAILED_CANT_BE_DISENCHANTED: u8 = 12;
    pub const FAILED_FIZZLE: u8 = 29;
    pub const FAILED_CASTER_DEAD: u8 = 19;
    /// `SPELL_FAILED_CASTER_AURASTATE` (18): the health
    /// power arm (`Spell.cpp:7113-7118`;
    /// enum-counted from the `= 0x00` anchor at
    /// 1.12.1, `SpellDefines.h:351-372`).
    pub const FAILED_CASTER_AURASTATE: u8 = 18;
    pub const FAILED_IMMUNE: u8 = 34;
    /// `SPELL_FAILED_ITEM_GONE` (38): the totem-item arm.
    pub const FAILED_ITEM_GONE: u8 = 38;
    /// `SPELL_FAILED_ITEM_NOT_READY` (40): the reagent arm
    /// (`SPELL_FAILED_REAGENTS` is never emitted server-side).
    pub const FAILED_ITEM_NOT_READY: u8 = 40;
    /// `SPELL_FAILED_NO_CHARGES_REMAIN` (68): a charged
    /// cast-item slot reading zero on the instance
    /// (`Spell.cpp:7194-7197`; first-hand enum count at
    /// 1.12.1, `SpellDefines.h:428` — every
    /// `SUPPORTED_CLIENT_BUILD > ...` gate true, so the
    /// enum counts 0..145 with `CANT_BE_PROSPECTED` at
    /// 13 shifting the tail).
    pub const FAILED_NO_CHARGES_REMAIN: u8 = 68;
    /// `SPELL_FAILED_NO_AMMO` (67): the ammo arm
    /// (`Spell.cpp:7478-7517`) — no ammo id, null ammo
    /// prototype, non-projectile class, wrong
    /// projectile-vs-weapon pairing, or zero count;
    /// first-hand enum count at 1.12.1
    /// (`SpellDefines.h:427`, same all-gates-true count).
    pub const FAILED_NO_AMMO: u8 = 67;
    /// `SPELL_FAILED_NEED_EXOTIC_AMMO` (49): the ammo arm's
    /// exotic gate (`Spell.cpp:7494-7495`) — the spell
    /// carries `SPELL_ATTR_NEED_EXOTIC_AMMO` but the ammo
    /// template lacks `ITEM_FLAG_EXOTIC`; first-hand enum
    /// count at 1.12.1 (`SpellDefines.h:409`, same
    /// all-gates-true count).
    pub const FAILED_NEED_EXOTIC_AMMO: u8 = 49;
    /// `SPELL_FAILED_REQUIRES_SPELL_FOCUS` (94): the
    /// spell-focus arm (`Spell.cpp:7300-7313`) — first-hand
    /// enum count at 1.12.1 (`SpellDefines.h:460`; every
    /// `SUPPORTED_CLIENT_BUILD` gate true).
    pub const FAILED_REQUIRES_SPELL_FOCUS: u8 = 94;
    /// `SPELL_FAILED_EQUIPPED_ITEM` (24): the ammo arm's
    /// missing ranged weapon (`Spell.cpp:7470-7471`) —
    /// first-hand enum count at 1.12.1, `SpellDefines.h:380`
    /// (same all-gates-true count as the 68 pin below).
    pub const FAILED_EQUIPPED_ITEM: u8 = 24;
    /// `SPELL_FAILED_EQUIPPED_ITEM_CLASS` (25): the
    /// target-item fit arm (`Spell.cpp:7266-7267`) and the
    /// equipped-item else arm (`Spell.cpp:7296`) — first-hand
    /// enum count at 1.12.1, `SpellDefines.h:381` (same
    /// all-gates-true count as the 68 pin below).
    pub const FAILED_EQUIPPED_ITEM_CLASS: u8 = 25;
    /// `SPELL_FAILED_EQUIPPED_ITEM_CLASS_MAINHAND` (26):
    /// the EX3 main-hand arm (`Spell.cpp:7287-7289`,
    /// `SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_5_1` true at
    /// 1.12.1, `SpellDefines.h:383`).
    pub const FAILED_EQUIPPED_ITEM_CLASS_MAINHAND: u8 = 26;
    /// `SPELL_FAILED_EQUIPPED_ITEM_CLASS_OFFHAND` (27):
    /// the EX3 off-hand arm (`Spell.cpp:7291-7294`,
    /// `SUPPORTED_CLIENT_BUILD > CLIENT_BUILD_1_9_4` true at
    /// 1.12.1, `SpellDefines.h:386`).
    pub const FAILED_EQUIPPED_ITEM_CLASS_OFFHAND: u8 = 27;
    /// `SPELL_FAILED_MAINHAND_EMPTY` (45): the
    /// `HELD_ITEM_ONLY` arm (`Spell.cpp:7269-7270`,
    /// `SpellDefines.h:405`).
    pub const FAILED_MAINHAND_EMPTY: u8 = 45;
    /// `SPELL_FAILED_ERROR` (28): an enchant arm naming an
    /// unknown `SpellItemEnchantment` id (`Spell.cpp:7411-7413`;
    /// first-hand enum count at 1.12.1, `SpellDefines.h:388`).
    pub const FAILED_ERROR: u8 = 28;
    /// `SPELL_FAILED_NOT_TRADEABLE` (63): an enchant gated to
    /// own items on a trade-slot item (`Spell.cpp:7408,7415`;
    /// first-hand enum count at 1.12.1, `SpellDefines.h:423`).
    pub const FAILED_NOT_TRADEABLE: u8 = 63;
    /// `SPELL_FAILED_TARGET_IS_PLAYER` (109): the
    /// creature-type gate's player arm.
    pub const FAILED_TARGET_IS_PLAYER: u8 = 109;
    pub const FAILED_LINE_OF_SIGHT: u8 = 42;
    /// `SPELL_FAILED_NOT_BEHIND` (51).
    pub const FAILED_NOT_BEHIND: u8 = 51;
    pub const FAILED_NOT_READY: u8 = 60;
    pub const FAILED_NOT_SHAPESHIFT: u8 = 61;
    pub const FAILED_NOT_KNOWN: u8 = 56;
    pub const FAILED_NO_MOUNTS_ALLOWED: u8 = 75;
    pub const FAILED_INTERRUPTED: u8 = 35;
    /// `SPELL_FAILED_NO_COMBO_POINTS` (70).
    pub const FAILED_NO_COMBO_POINTS: u8 = 70;
    pub const FAILED_NO_POWER: u8 = 77;
    pub const FAILED_ONLY_SHAPESHIFT: u8 = 86;
    pub const FAILED_OUT_OF_RANGE: u8 = 89;
    /// `SPELL_FAILED_TOO_CLOSE` (118): target inside the
    /// spell's minimum range (`Spell.cpp:7011`).
    pub const FAILED_TOO_CLOSE: u8 = 118;
    pub const FAILED_SILENCED: u8 = 96;
    pub const FAILED_CONFUSED: u8 = 22;
    pub const FAILED_FLEEING: u8 = 30;
    pub const FAILED_PACIFIED: u8 = 90;
    pub const FAILED_STUNNED: u8 = 100;
    pub const FAILED_SPELL_IN_PROGRESS: u8 = 97;
    /// `SPELL_FAILED_SPELL_UNAVAILABLE` (99): the AV
    /// shredder-charm gate (`SpellDefines.h:465`, all
    /// `SUPPORTED_CLIENT_BUILD` gates true at 1.12.1).
    pub const FAILED_SPELL_UNAVAILABLE: u8 = 99;
    pub const FAILED_TARGETS_DEAD: u8 = 101;
    /// `SPELL_FAILED_TARGET_NOT_DEAD` (110): a
    /// death-only spell on a living unit target
    /// (`Spell.cpp:5593-5594`).
    pub const FAILED_TARGET_NOT_DEAD: u8 = 110;
    pub const FAILED_TARGET_AURASTATE: u8 = 103;
    /// `SPELL_FAILED_LOW_CASTLEVEL` (44).
    pub const FAILED_LOW_CASTLEVEL: u8 = 44;
    /// `SPELL_FAILED_LOWLEVEL` (43): target too low
    /// level, including the auto-downrank miss
    /// (no chain rank qualifies).
    pub const FAILED_LOWLEVEL: u8 = 43;
    /// `SPELL_FAILED_TARGET_NOT_LOOTED` (112).
    pub const FAILED_TARGET_NOT_LOOTED: u8 = 112;
    /// `SPELL_FAILED_TARGET_NO_POCKETS` (114).
    pub const FAILED_TARGET_NO_POCKETS: u8 = 114;
    /// `SPELL_FAILED_TARGET_UNSKINNABLE` (116).
    pub const FAILED_TARGET_UNSKINNABLE: u8 = 116;
    /// `SPELL_FAILED_TRY_AGAIN` (122).
    pub const FAILED_TRY_AGAIN: u8 = 122;
    /// `SPELL_FAILED_NOT_FISHABLE` (52): the bobber missed
    /// fishable water.
    pub const FAILED_NOT_FISHABLE: u8 = 52;
    /// `SPELL_FAILED_NOT_INFRONT` (54): the 1.12.1
    /// target-must-face-caster shape
    /// (`Spell.cpp:5780`, `Attributes == 0x150010`).
    pub const FAILED_NOT_INFRONT: u8 = 54;
    pub const FAILED_UNKNOWN: u8 = 145;
    pub const FAILED_UNIT_NOT_INFRONT: u8 = 124;
    /// `SPELL_FAILED_NO_PET` (76): the pet-target
    /// presence arm (`Spell.cpp:5679`).
    pub const FAILED_NO_PET: u8 = 76;
    /// `SPELL_FAILED_DONT_REPORT` (23): silent fail
    /// for aura-triggered pet-missing casts
    /// (`Spell.cpp:5679`).
    pub const FAILED_DONT_REPORT: u8 = 23;
}

/// `spell_group_stack_rules` values (`SpellMgr.h:80-87`
/// `SpellGroupStackRule`): rule 2
/// (`EXCLUSIVE_FROM_SAME_CASTER`) is unused and
/// unimplemented in C++, so it has no name here, but a
/// stored 2 still counts as a firing rule (any nonzero
/// rule displaces; only `POWERFULL_CHAIN` can veto).
pub mod group_stack_rule {
    pub const DEFAULT: u8 = 0;
    pub const EXCLUSIVE: u8 = 1;
    pub const POWERFULL_CHAIN: u8 = 3;
    /// `SPELL_GROUP_STACK_RULE_MAX`: stored rules must be
    /// below this (`SpellMgr.cpp:596`).
    pub const MAX: u8 = 4;
}

#[cfg(test)]
mod cast_result_tests {
    use super::cast_result;

    #[test]
    fn item_fail_codes_match_oracle_enum() {
        // `SpellDefines.h` order under the 1.12.1 build flags (every
        // `SUPPORTED_CLIENT_BUILD` gate true, so
        // `SPELL_FAILED_CANT_BE_PROSPECTED` sits at 13 and shifts
        // the tail by one): `ITEM_GONE` is 38, `ITEM_NOT_FOUND`
        // 39, `ITEM_NOT_READY` 40. The pre-existing 37/39 values
        // missed that shift; neighbors (e.g. `FIZZLE` 29,
        // `LINE_OF_SIGHT` 42, `TRY_AGAIN` 122) already matched,
        // so only this pair moves.
        assert_eq!(cast_result::FAILED_ALREADY_AT_FULL_HEALTH, 1);
        assert_eq!(cast_result::FAILED_ALREADY_AT_FULL_POWER, 2);
        assert_eq!(cast_result::FAILED_EQUIPPED_ITEM_CLASS, 25);
        assert_eq!(cast_result::FAILED_EQUIPPED_ITEM_CLASS_MAINHAND, 26);
        assert_eq!(cast_result::FAILED_EQUIPPED_ITEM_CLASS_OFFHAND, 27);
        assert_eq!(cast_result::FAILED_MAINHAND_EMPTY, 45);
        assert_eq!(cast_result::FAILED_ERROR, 28);
        assert_eq!(cast_result::FAILED_NOT_TRADEABLE, 63);
        assert_eq!(cast_result::FAILED_ITEM_GONE, 38);
        assert_eq!(cast_result::FAILED_ITEM_NOT_READY, 40);
        assert_eq!(cast_result::FAILED_NO_CHARGES_REMAIN, 68);
        assert_eq!(cast_result::FAILED_EQUIPPED_ITEM, 24);
        assert_eq!(cast_result::FAILED_NO_AMMO, 67);
        assert_eq!(cast_result::FAILED_NEED_EXOTIC_AMMO, 49);
        assert_eq!(cast_result::FAILED_REQUIRES_SPELL_FOCUS, 94);
        assert_eq!(cast_result::FAILED_FIZZLE, 29);
        assert_eq!(cast_result::FAILED_LINE_OF_SIGHT, 42);
        assert_eq!(cast_result::FAILED_OUT_OF_RANGE, 89);
        assert_eq!(cast_result::FAILED_TOO_CLOSE, 118);
        assert_eq!(cast_result::FAILED_TRY_AGAIN, 122);
    }
}
