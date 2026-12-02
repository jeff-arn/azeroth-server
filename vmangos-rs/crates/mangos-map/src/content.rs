//! Scripted instance, creature, and gameobject
//! content: shared encounter/script state, dispatch
//! into per-script bodies, and helpers used across
//! content lanes. Per-area bodies may live in child
//! modules (for example `cai_tirisfal`); this root
//! keeps the shared enums, dispatchers, and helpers.
//!
//! Deadmines deviations: instance objects are
//! resolved lazily by entry instead of create-hook
//! GUID caches; the Darkmoon chest area trigger has
//! no backing system (the chest stays hidden); Mr.
//! Smite's random-attack-point reposition quirk is
//! left to the chase generator; the implemented
//! spell-effect subset applies to his casts (stomp
//! stun/AoE are inert there).

use mangos_entities::creature::{SpawnRng, VirtualItemPrototype};
use mangos_entities::unit::UnitVisibility;
use mangos_guid::ObjectGuid;
use mangos_movement::movement_info::{MovementFlags, Position};
use mangos_protocol::update_field_table::offsets;

use crate::map::Map;
use crate::pets::{PET_FOLLOW_ANGLE, PET_FOLLOW_DIST, REACT_AGGRESSIVE, REACT_PASSIVE};
use crate::scripts::MonsterSayKind;
use crate::spells::{CastOptions, CastOutcome, CastTarget};

mod cai_tirisfal;

pub(crate) use cai_tirisfal::{
    ArcanistDoanAi, HighInquisitorFairbanksAi, HoundmasterLokseyAi, InterrogatorVishasAi,
};

mod cai_herod;

pub(crate) use cai_herod::{HerodAi, ScarletTraineeAi};

mod cai_brd;

pub(crate) use cai_brd::{
    AnubshiahAi, DoomrelAi, EmperorThaurissanAi, GeneralAngerforgeAi, GolemLordArgelmachAi,
    GoroshTheDervishAi, GrizzleAi, HighInterrogatorGerstahnAi, KorvAi, LeftyAi, MagmusAi,
    MalgenLongspearAi, MistressNagmaraAi, MoiraBronzebeardAi, PhalanxAi, PluggerSpazzringAi,
    SnokhBlackspineAi, TheldrenAi, VaJashniAi, VolidaAi, WatchmanDoomgripAi,
};

mod cai_bwl;

pub(crate) use cai_bwl::{
    BWL_NOT_STARTED, BWL_SPECIAL, BroodlordAi, COMBAT_AREA_NPC_BROODLORD, COMBAT_AREA_NPC_SYLVANAS,
    COMBAT_AREA_NPC_VARIMATHRAS, COMBAT_AREA_NPC_VISCIDUS, CONTACT_DISTANCE, ChromaggusAi,
    CorruptedTotemAi, DeathTalonCaptainAi, DeathTalonSeetherAi, EbonrocAi, FiremawAi, FlamegorAi,
    NefarianAi, RazorgoreAi, TriggerOrbAi, VaelastraszAi, VictorNefariusAi,
};

mod cai_mc;

pub(crate) use cai_mc::{
    AncientCoreHoundAi, BaronGeddonAi, CoreHoundAi, CoreRagerAi, FirelordAi, FireswornAi,
    FirewalkerAi, GarrAi, GehennasAi, GolemaggAi, LavaSurgerAi, LucifronAi, MajordomoAi,
    RagnarosAi, ShazzrahAi, SulfuronAi,
};

mod cai_spire_steppes;

pub(crate) use cai_spire_steppes::{
    BlackhandVeteranAi, HalyconAi, HighlordOmokkAi, KlinfranAi, OverlordWyrmthalakAi, ShadowVoshAi,
    TheBeastAi, UROK_GO_CHALLENGE, UrokEnforcerAi, UrokOgreMagusAi, WarmasterVooneAi,
};

mod cai_stratholme;

pub(crate) use cai_stratholme::{
    BaronessAnastariAi, CannonMasterWilleyAi, CrimsonGuardsmanAi, CristalZigguratAi,
    DathrohanBalnazzarAi, MagistrateBarthilasAi, MalekiThePallidAi, NerubenkanAi,
    PostmasterMalownAi, RamsteinTheGorgerAi, RatPestifereAi, RestlessSoulAi,
    STUDENT_TRIGGER_DB_GUID, SilverHandBossesAi, SpectralGhostlyCitizenAi, TIMMY_SPELL_ENRAGE,
    TimmyTheCruelAi,
};

mod cai_naxx;

pub(crate) use cai_naxx::{
    AnubrekhanAi, BlaumeuxAi, CryptguardAi, DarkTouchedWarriorAi, DkUnderstudyAi, EyeStalkAi,
    FaerlinaAi, FeugenAi, GluthAi, GothikAi, GrobbulusAi, HeiganAi, KelthuzadAi, KorthazzAi,
    KtAbomAi, KtGuardianAi, KtShadowFissureAi, KtSoldierAi, KtSoulweaverAi, LoathebAi, MaexxnaAi,
    MograineAi, NaxxGargoyleAi, NaxxPlagueSlimeAi, NothAi, PatchwerkAi, RazuviousAi,
    RottingMaggotAi, SapphironAi, SapphironBlizzardAi, SpiritOfNaxxramasAi, StalaggAi, TeslaCoilAi,
    ThaddiusAi, ToxicTunnelAi, WebwrapAi, ZeliekAi, ZombieChowAi,
};

mod cai_scholomance_wpl;

pub(crate) use cai_scholomance_wpl::{
    AlexeiBarovAi, HighprotectorLorikAi, IlluciaBarovAi, InstructorMaliciaAi, JandiceBarovAi,
    JandiceIllusionAi, LorekeeperPolkeltAi, RasFrostwhisperAi, ScholomanceStudentAi, TheRavenianAi,
    TheolenKrastinovAi, VectusAi,
};

mod cai_zg_stv;

pub(crate) use cai_zg_stv::{
    ArlokkAi, AssistantKryllAi, BatriderAi, BrainWashTotemAi, ChainedSpiritAi, FilsHakkarAi,
    GahzrankaAi, GuruBatRiderAi, GurubashiAxeThrowerAi, GurubashiBerserkerAi, HakkarAi,
    HakkariDoctorAi, JeklikAi, JindoAi, JinxedVoodooPileAi, MandokirAi, MarliAi, OhganAi,
    PatsHellfireGuyAi, ProwlerAi, RenatakiAi, ShadeOfJindoAi, VenoxisAi, WitchDoctorUnbagwaAi,
    YennikuAi, ZG_NOT_STARTED,
};

mod cai_ek_instances;

pub(crate) use cai_ek_instances::{
    AnnoraAi, ArchaedasAi, ArchaedasMinionAi, BartlebyAi, DashelAi, IronayaAi, JadespineAi,
    MalfurionAi, NarmFaulkAi, RoweAi, StoneKeeperAi, ThermapluggAi, WindsorAi,
};

#[cfg(test)]
pub(crate) use cai_ek_instances::{WINDSOR_EVENT_MOVE, WINDSOR_NPC_MARCUS_JONATHAN};

mod cai_ek_zones;

pub(crate) use cai_ek_zones::{
    CommanderFelstromAi, DemetriaAi, ErisHavenfireAi, ErisHavenfirePeasantAi, GuardDidierAi,
    HenzeFaulkAi, JosephRedpathAi, ObsidionAi, SirraVonindiAi, SlimsFriendAi, SylvanasAi,
    TwilightCorrupterAi, WatcherBlombergAi,
};

mod cai_aq_ruins;

pub(crate) use cai_aq_ruins::{
    AnubisathGuardianAi, AyamissAi, BuruAi, FleshHunterAi, GenericRandomMoveAi, HiveZaraSoldierAi,
    HiveZaraStingerAi, KurinnaxxAi, MoamAi, ObsidianDestroyerAi, OssirianAi, QirajiGladiatorAi,
    QirajiSwarmguardAi, QirajiWarriorAi, SandstalkerAi, SilicateFeederAi, SwarmguardNeedlerAi,
    TuubidAi, ZaraLarvaAi,
};

mod cai_aq_temple;

pub(crate) use cai_aq_temple::{
    AnubisathSentinelAi, ClawTentacleAi, CthunAi, DirtMoundAi, EyeOfCthunAi, EyeTentacleAi,
    FankrissAi, FleshTentacleAi, GiantClawTentacleAi, GiantEyeTentacleAi, HuhuranAi, KriAi, OuroAi,
    OuroScarabAi, OuroSpawnerAi, QirajiMindslayerAi, SarturaAi, SarturaRoyalGuardAi, SkeramAi,
    SpawnFankrissAi, TwinsBugAi, VeklorAi, VeknilashAi, VeknissGuardianAi, VeknissHatchlingAi,
    VemAi, ViscidusAi, ViscidusGlobAi, ViscidusTriggerAi, YaujAi,
};

mod cai_dire_maul_feralas;

pub(crate) use cai_dire_maul_feralas::{
    AlzzinTheWildshaperAi, ArcaneAberrationAi, CapturedSpriteDarterAi, ChoRushAi, FerraAi,
    GordokBruteAi, GuardsAi, ImmolTharAi, KingGordokAi, KromcrushAi, LordHelNurathAi,
    MagisterKalendrisAi, MizzleTheCraftyAi, MushgogAi, PrinceTortheldrinAi, ResidualMontruosityAi,
    ResteManaAi, SkarrTheUnbreakableAi, TendrisWarpwoodAi, TheRazzaAi, XorothianDreadsteedAi,
    ZevrimAi,
};

mod cai_kal_instances;

pub(crate) use cai_kal_instances::{
    CelebrasTheCursedAi, DaphneStilwellAi, EvolvingEctoplasmAi, LandslideAi, NoxxionAi, OnyxiaAi,
    SergeantBlyAi, WardZumrahAi, WeegliBlastfuseAi,
};

mod cai_kal_zones;

pub(crate) use cai_kal_zones::{
    AnachronosAi, ArchmageTervoshAi, ArtoriusAi, CapturedFelwoodOozeAi, ColossusAi, CursedOozeAi,
    EmberstrifeAi, EmissaryRomankhanAi, EnragedFoulwealdAi, EranikusAi, GeologistLarksbaneAi,
    GrenkaBloodscreechAi, HiveRegalHunterKillerAi, KrugSkullSplitAi, LadyJainaAi, LazyPeonAi,
    MagramiSpectreAi, MawsAi, MerokAi, MurkdeepAi, PiznikAi, PluckyJohnsonAi, PollyAi,
    PreciousDevourerAi, SarilusFoulborneAi, ShaiAi, SimoneInconspicuousAi, SimoneSeductressAi,
    SolenorAi, SummonDebugAi, TaintedOozeAi, TrainingDummyAi, TwiggyFlatheadAi,
};

mod cai_av;

pub(crate) use cai_av::{
    AlteracBowmanAi, AlteracDardoshAi, AvCommanderAi, AvDismountAi, AvMineNpcAi, AvMinesAi,
    AvWarRiderAi, BalindaAi, DrektharAi, DruidOfGroveAi, EtendardAi, FrostwolfShamanAi,
    GalvangarAi, KorrakAi, SpiritGuideAi, VanndarAi, WarMasterAi,
};

mod cai_world;

pub(crate) use cai_world::{
    AqCollectorAi, ArcaniteDragonlingAi, BattleChickenAi, BombDispenserAi, CenarionAttackAi,
    ChickenCluckAi, CleanerAi, CultistEngineerAi, DementedDruidAi, DoctorAi, DreamFogAi,
    EmeraldWhelpAi, EmerissAi, ExplosiveSheepAi, FelhoundMinionAi, FireworkGuyAi, GoblinLandMineAi,
    InfantrymanAi, InjuredPatientAi, InvaderAi, JeeveeDreadsteedAi, JeeveeScholomanceAi, LethonAi,
    MinionSpawnerAi, MouthAi, NecropolisHealthAi, NecroticShardAi, OozelingJubjubAi,
    PallidHorrorAi, ResonatingCrystalAi, RiggleBassbaitAi, SaurfangAi, ScourgeMinionAi,
    ShadeOfTaerarAi, ShahramAi, SicklyCritterAi, SpiritShadeAi, SteamTonkAi, TaerarAi,
    TargetDummyAi, TonkMineAi, TonkMortarAi, YsondreAi,
};

mod cai_states;

pub(crate) use cai_states::{
    BRD_AURA_ROCKNOT_NAGMARA, BRD_DATA_ANGERREL, BRD_DATA_ARGELMACH_AGGRO, BRD_DATA_DOPEREL,
    BRD_DATA_EMPEROR, BRD_DATA_GLOOMREL, BRD_DATA_HATEREL, BRD_DATA_PHALANX, BRD_DATA_PLUGGER,
    BRD_DATA_PRINCESS, BRD_DATA_ROCKNOT, BRD_DATA_SEETHREL, BRD_DATA_VILEREL,
    BRD_EVENT_BAR_PATRONS, BRD_FACTION_DARK_IRON, BRD_FAIL, BRD_GO_JAIL_DOOR_CREST,
    BRD_NOT_STARTED, BRD_NPC_ANVILRAGE_MEDIC, BRD_NPC_CREST, BRD_PATRON_HOSTILE, BRD_SPECIAL,
    BRD_TEMPSUMMON_DEAD_DESPAWN, BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, BRD_TYPE_DOOMGRIP,
    BRD_TYPE_IRON_HALL, BRD_TYPE_LYCEUM, BRD_TYPE_NAGMARA, BRD_TYPE_PATROL, BRD_TYPE_PLUGGER,
    BRD_TYPE_QUEST_JAIL_BREAK, BRD_TYPE_RELIC_COFFER, BRD_TYPE_ROCKNOT, BRD_TYPE_THUNDERBREW,
    BRD_TYPE_TOMB_OF_SEVEN, BRD_TYPE_VAULT, BWL_DATA_DOOR_CHROMAGGUS_SIDE, BWL_DATA_NEFARIUS_GUID,
    BWL_DATA_ORB_DOMINATION_GUID, BWL_DATA_RAZORGORE_GUID, BWL_DATA_SCEPTER_CHAMPION,
    BWL_DATA_SCEPTER_RUN_TIME, BWL_DATA_TRIGGER_GUID, BWL_EGGS_COUNT, BWL_FAIL,
    BWL_MOVE_PATHFINDING, BWL_NPC_BLACKWING_GUARDSMAN, BWL_NPC_BLACKWING_SPELLBINDER,
    BWL_NPC_BLACKWING_TECHNICIAN, BWL_NPC_BLACKWING_WARLOCK, BWL_NPC_DEATH_TALON_FLAMESCALE,
    BWL_NPC_DEATH_TALON_OVERSEER, BWL_NPC_DEATH_TALON_SEETHER, BWL_NPC_DEATH_TALON_WYRMKIN,
    BWL_NPC_GRETHOK_THE_CONTROLLER, BWL_NPC_LORD_NEFARIAN, BWL_NPC_NEFARIAN,
    BWL_NPC_ORB_OF_DOMINATION, BWL_TYPE_CHROMAGGUS, BWL_TYPE_EBONROC, BWL_TYPE_FIREMAW,
    BWL_TYPE_FLAMEGOR, BWL_TYPE_LASHLAYER, BWL_TYPE_NEFARIAN, BWL_TYPE_RAZORGORE,
    BWL_TYPE_SCEPTER_RUN, BWL_TYPE_VAEL_EVENT, BWL_TYPE_VAELASTRASZ, BWL_UNIT_FLAG_IMMUNE_TO_NPC,
    BWL_UNIT_FLAG_NOT_SELECTABLE, BWL_UNIT_FLAG_SPAWNING, DATHROHAN_NPC_BALNAZZAR,
    DM_DATA_DREADSTEED_RITUAL_PLAYER, DM_DATA_TENDRIS_AGGRO, DM_GO_RITUAL_CANDLE_AURA,
    DM_NPC_CHORUSH, DM_NPC_GUARD_SLIPKIK, DM_NPC_KING_GORDOK, DM_SPECIAL,
    DM_TEMPSUMMON_DEAD_DESPAWN, DM_TYPE_ALZZIN, DM_TYPE_BOSS_ZEVRIM, DM_TYPE_CRISTAL_EVENT,
    DM_TYPE_GORDOK_OGRE_SUIT, DM_TYPE_GORDOK_TRIBUTE, DM_TYPE_IMMOL_THAR, InstanceKind,
    InstanceState, NAX_FAIL, NAX_NOT_STARTED, NAX_NPC_ANUB_REKHAN, NAX_NPC_BLAUMEUX,
    NAX_NPC_BLIZZARD, NAX_NPC_FAERLINA, NAX_NPC_GLUTH, NAX_NPC_GOTHIK, NAX_NPC_GROBBULUS,
    NAX_NPC_HEIGAN, NAX_NPC_KELTHUZAD, NAX_NPC_LOATHEB, NAX_NPC_MOGRAINE, NAX_NPC_NOTH,
    NAX_NPC_RAZUVIOUS, NAX_NPC_SAPPHIRON, NAX_NPC_THANE, NAX_NPC_VOID_ZONE, NAX_NPC_ZELIEK,
    NAX_SPECIAL, NAX_TEMPSUMMON_TIMED_DESPAWN, NAX_TYPE_ANUB_REKHAN, NAX_TYPE_FAERLINA,
    NAX_TYPE_FOUR_HORSEMEN, NAX_TYPE_GLUTH, NAX_TYPE_GOTHIK, NAX_TYPE_GROBBULUS, NAX_TYPE_HEIGAN,
    NAX_TYPE_KELTHUZAD, NAX_TYPE_LOATHEB, NAX_TYPE_MAEXXNA, NAX_TYPE_NOTH, NAX_TYPE_PATCHWERK,
    NAX_TYPE_RAZUVIOUS, NAX_TYPE_SAPPHIRON, NAX_TYPE_THADDIUS, STRAT_FAIL, STRAT_NOT_STARTED,
    STRAT_NPC_DATHROHAN, STRAT_NPC_PLAGUED_INSECT, STRAT_NPC_PLAGUED_MAGGOT, STRAT_NPC_PLAGUED_RAT,
    STRAT_SPECIAL, STRAT_TEMPSUMMON_DEAD_DESPAWN, STRAT_TYPE_BARON_RUN, STRAT_TYPE_BARONESS,
    STRAT_TYPE_CRISTAL_ALL_DIE, STRAT_TYPE_CRISTAL_DIE, STRAT_TYPE_NERUB, STRAT_TYPE_PALLID,
    STRAT_TYPE_POSTMASTER, STRAT_TYPE_RAMSTEIN, STRAT_TYPE_SH_AELMAR, STRAT_TYPE_SH_CATHELA,
    STRAT_TYPE_SH_GREGOR, STRAT_TYPE_SH_NEMAS, STRAT_TYPE_SH_VICAR, STRAT_UNIT_FLAG_NOT_SELECTABLE,
    STRAT_UNIT_FLAG_SPAWNING,
};

mod go_ai;

pub(crate) use go_ai::{GoAiState, InconspicuousLandmarkGoAi, LardsPicnicBasketGoAi};

// deadmines.h
const TYPE_DEFIAS_ENDDOOR: u32 = 1;
const DATA_DEFIAS_DOOR: u32 = 2;
const INST_SAY_ALARM1: i32 = 1148;
const INST_SAY_ALARM2: i32 = 1149;
const GO_DOOR1: u32 = 13965;
const GO_DOOR2: u32 = 16400;
const GO_DOOR3: u32 = 16399;
const GUN_POWDER_EVENT: u32 = 5000;
const GO_IRON_CLAD: u32 = 16397;
const GO_DMF_CHEST: u32 = 180_024;
const NPC_MR_SMITE: u32 = 646;
const NPC_SNEED: u32 = 643;
const NPC_RHAHKZOR: u32 = 644;
const NPC_GILDNID: u32 = 1763;
// EncounterState
pub(crate) const IN_PROGRESS: u32 = 1;
pub(crate) const DONE: u32 = 3;

// `instance_shadowfang_keep.cpp` enums.
const SFK_TYPE_FREE_NPC: u32 = 1;
const SFK_TYPE_RETHILGORE: u32 = 2;
const SFK_TYPE_FENRUS: u32 = 3;
const SFK_TYPE_NANDOS: u32 = 4;
const SFK_TYPE_INTRO: u32 = 5;
const SFK_TYPE_VOIDWALKER: u32 = 6;
const SFK_NPC_BARON_SILVERLAINE: u32 = 3887;
const SFK_NPC_CMD_SPRINGVALE: u32 = 4278;
const SFK_NPC_ASH: u32 = 3850;
const SFK_NPC_ADA: u32 = 3849;
const SFK_NPC_ARUGAL: u32 = 10000;
const SFK_NPC_FENRUS: u32 = 4274;
const SFK_NPC_VINCENT: u32 = 4444;
const SFK_NPC_NANDOS: u32 = 3927;
const SFK_NPC_WOLF_GUARD: u32 = 3854;
const SFK_GO_COURTYARD_DOOR: u32 = 18895;
const SFK_GO_SORCERER_DOOR: u32 = 18972;
const SFK_GO_ARUGAL_DOOR: u32 = 18971;
const SFK_SOUND_FENRUS_AGGRO: u32 = 6017;

// def_wailing_caverns.h
const WC_TYPE_ANACONDRA: u32 = 0;
const WC_TYPE_COBRAHN: u32 = 1;
const WC_TYPE_PYTHAS: u32 = 2;
const WC_TYPE_SERPENTIS: u32 = 3;
const WC_TYPE_DISCIPLE: u32 = 4;
const WC_TYPE_MUTANUS: u32 = 5;
const WC_DATA_NARALEX: u32 = 6;
const WC_YELL_AFTER_GOSSIP: i32 = 2101;
const WC_SERPENTIS_YELL: i32 = 2102;
const WC_GO_DMF_CHEST: u32 = 180_055;
// `EncounterState` values with no `content.rs` home yet.
const WC_NOT_STARTED: u32 = 0;
const WC_SPECIAL: u32 = 4;
// Creature entries used by `instance_wailing_caverns.cpp`.
const WC_NPC_DISCIPLE: u32 = 3678;
const WC_NPC_NARALEX: u32 = 3679;
const WC_NPC_SERPENTIS: u32 = 3673;
const WC_NPC_ANACONDRA: u32 = 3671;
const WC_NPC_DRUID: u32 = 3840;
const WC_NPC_KRESH: u32 = 3653;
// `CreatureType::CRITTER` (`CreatureDefines.h`).
const WC_CREATURE_TYPE_CRITTER: u32 = 8;
// `INTERACTION_DISTANCE` (`ObjectDefines.h`).
const WC_INTERACTION_DISTANCE: f32 = 5.0;

// `razorfen_kraul.h` enums.
const RFK_TYPE_AGATHELOS: u32 = 1;
const RFK_GO_AGATHELOS_WARD: u32 = 21099;
const RFK_NPC_WARD_KEEPER: u32 = 4625;
const RFK_NPC_AGATHELOS: u32 = 4422;

// `razorfen_downs.h` enums.

/// `eData::BOSS_TUTEN_KASH`.
const RFD_BOSS_TUTEN_KASH: u32 = 0;
/// `eData::DATA_GONG_WAVES`.
const RFD_DATA_GONG_WAVES: u32 = 1;
/// `eData::EXTINGUISH_FIRES`.
const RFD_EXTINGUISH_FIRES: u32 = 2;
/// `eData64::DATA_GONG`.
const RFD_DATA_GONG: u32 = 0;
/// `eGameObject::GO_GONG`.
const RFD_GO_GONG: u32 = 148_917;
/// `eGameObject::GO_IDOL_CUP_FIRE`.
const RFD_GO_IDOL_CUP_FIRE: u32 = 151_952;
/// `eCreature::CREATURE_TOMB_FIEND`.
const RFD_CREATURE_TOMB_FIEND: u32 = 7349;
/// `eCreature::CREATURE_TOMB_REAVER`.
const RFD_CREATURE_TOMB_REAVER: u32 = 7351;
/// `eCreature::CREATURE_TUTEN_KASH`.
const RFD_CREATURE_TUTEN_KASH: u32 = 7355;
/// `GO_FLAG_NO_INTERACT` (`GameObjectDefines.h:79`). No flag helper
/// exists on `Map`, so set/clear goes through the `GAMEOBJECT_FLAGS`
/// word with the existing field helpers.
const RFD_GO_FLAG_NO_INTERACT: u32 = 0x10;
/// `MOVE_PATHFINDING` (`MotionMaster.h:71`); same bit as `motion.rs`.
const RFD_MOVE_PATHFINDING: u32 = 0x001;
/// Default `Object::SummonCreature` summon type (`Object.h:750`,
/// `TEMPSUMMON_DEAD_DESPAWN`); despawn time default there is 25000 ms
/// (only meaningful for timed kinds; kind 7 ignores it on our side).
const RFD_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// `instance_onyxia_lair.h` + `.cpp` enums.
const ONY_DATA_ONYXIA_EVENT: u32 = 0;
const ONY_GO_WHELP_SPAWNER: u32 = 176_510;
const ONY_SPELL_SUMMON_WHELP: u32 = 17_646;

// `maraudon.h` enums.
const MAR_TYPE_LARVA_SPEWER: u32 = 0;
const MAR_TYPE_CELEBRAS: u32 = 1;
const MAR_NPC_SPEWED_LARVA: u32 = 13533;
const MAR_NPC_CELEBRAS_REDEEMED: u32 = 13716;
const MAR_GO_HEALED_CELEBRIAN_VINE: u32 = 178_904;
const MAR_GO_VYLESTEM_VINE: u32 = 178_905;
const MAR_GO_LARVA_SPEWER: u32 = 178_559;
/// `GOState::GO_STATE_ACTIVE_ALTERNATIVE` (`GameObjectDefines.h:181`);
/// content.rs only defines `GO_STATE_ACTIVE`/`GO_STATE_READY`.
const MAR_GO_STATE_ACTIVE_ALTERNATIVE: u32 = 2;
/// `INTERACTION_DISTANCE` (`ObjectDefines.h:24`).
const MAR_INTERACTION_DISTANCE: f32 = 5.0;

// `scholomance.h` GO entries.
const SCH_GO_GATE_KIRTONOS: u32 = 175_570;
const SCH_GO_BRAZIER_KIRTONOS: u32 = 175_564;
const SCH_GO_GATE_GANDLING: u32 = 177_374;
const SCH_GO_GATE_MALICIA: u32 = 177_375;
const SCH_GO_GATE_THEOLEN: u32 = 177_377;
const SCH_GO_GATE_POLKELT: u32 = 177_376;
const SCH_GO_GATE_RAVENIAN: u32 = 177_372;
const SCH_GO_GATE_BAROV: u32 = 177_373;
const SCH_GO_GATE_ILLUCIA: u32 = 177_371;
const SCH_GO_VIEWING_ROOM_DOOR: u32 = 175_167;
// `scholomance.h` sound.
// `scholomance.h` NPC entries.
const SCH_NPC_KIRTONOS: u32 = 10_506;
const SCH_NPC_GANDLING: u32 = 1853;
const SCH_NPC_VECTUS: u32 = 10_432;
const SCH_NPC_MARDUKE: u32 = 10_433;
// `scholomance.h` TYPE_/DATA_ fields.
const SCH_TYPE_GANDLING: u32 = 0;
const SCH_TYPE_THEOLEN: u32 = 1;
const SCH_TYPE_MALICIA: u32 = 2;
const SCH_TYPE_ILLUCIABAROV: u32 = 3;
const SCH_TYPE_ALEXEIBAROV: u32 = 4;
const SCH_TYPE_POLKELT: u32 = 5;
const SCH_TYPE_RAVENIAN: u32 = 6;
const SCH_TYPE_KIRTONOS: u32 = 7;
const SCH_TYPE_VIEWING_ROOM_DOOR: u32 = 14;
const SCH_TYPE_DARKREAVER: u32 = 15;
const SCH_MAX_ENCOUNTER: usize = 16;
const SCH_DATA_VECTUS: u32 = 16;
const SCH_DATA_MARDUKE: u32 = 17;
// `EncounterState` (`ScriptedInstance.h`) values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
const SCH_NOT_STARTED: u32 = 0;
const SCH_FAIL: u32 = 2;
const SCH_SPECIAL: u32 = 4;
// `TEMPSUMMON_DEAD_DESPAWN` (`Object.h`); same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN`.
const SCH_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// `gnomeregan.h` enums.
const GNO_MAX_GNOME_FACES: usize = 6;
const GNO_MAX_EXPLOSIVES_PER_SIDE: usize = 2;
pub(crate) const GNO_TYPE_GRUBBIS: u32 = 0;
const GNO_TYPE_THERMAPLUGG: u32 = 1;
const GNO_TYPE_EXPLOSIVE_CHARGE: u32 = 2;
const GNO_DATA_EXPLOSIVE_CHARGE_1: u32 = 1;
const GNO_DATA_EXPLOSIVE_CHARGE_2: u32 = 2;
const GNO_DATA_EXPLOSIVE_CHARGE_3: u32 = 3;
const GNO_DATA_EXPLOSIVE_CHARGE_4: u32 = 4;
const GNO_DATA_EXPLOSIVE_CHARGE_USE: u32 = 5;
const GNO_NPC_BLASTMASTER_SHORTFUSE: u32 = 7998;
const GNO_NPC_ALARM_A_BOMB_2600: u32 = 7897;
const GNO_GO_RED_ROCKET: u32 = 103_820;
const GNO_GO_CAVE_IN_NORTH: u32 = 146_085;
const GNO_GO_CAVE_IN_SOUTH: u32 = 146_086;
const GNO_GO_EXPLOSIVE_CHARGE: u32 = 144_065;
const GNO_GO_THE_FINAL_CHAMBER: u32 = 142_207;
const GNO_GO_GNOME_FACE_1: u32 = 142_211;
const GNO_GO_GNOME_FACE_2: u32 = 142_210;
const GNO_GO_GNOME_FACE_3: u32 = 142_209;
const GNO_GO_GNOME_FACE_4: u32 = 142_208;
const GNO_GO_GNOME_FACE_5: u32 = 142_213;
const GNO_GO_GNOME_FACE_6: u32 = 142_212;
/// `EncounterState::FAIL` (`ScriptedInstance.h:19`); `content.rs` only
/// defines `IN_PROGRESS`/`DONE`.
pub(crate) const GNO_FAIL: u32 = 2;
/// `GO_FLAG_LOCKED` (`GameObjectDefines.h:76`); same set/clear-through-
/// `GAMEOBJECT_FLAGS` pattern as `RFD_GO_FLAG_NO_INTERACT`.
const GNO_GO_FLAG_LOCKED: u32 = 0x02;

// `zulfarrak.h` `zfEntries`.
const ZF_ENTRY_ZUMRAH: u32 = 7271;
const ZF_ENTRY_BLY: u32 = 7604;
const ZF_ENTRY_RAVEN: u32 = 7605;
const ZF_ENTRY_ORO: u32 = 7606;
const ZF_ENTRY_WEEGLI: u32 = 7607;
const ZF_ENTRY_MURTA: u32 = 7608;
const ZF_ENTRY_UKORZ: u32 = 7267;
const ZF_GO_END_DOOR: u32 = 146_084;
pub(crate) const ZF_EVENT_PYRAMID: u32 = 1;
// (Header `EVENT_GAHZRILLA` = 2 has no SetData/GetData arm.)
const ZF_EVENT_END_DOOR: u32 = 3;
const ZF_EVENT_ZUMRAH: u32 = 4;
const ZF_EVENT_ANTUSUL: u32 = 5;

// `zulfarrak.h` `zfPyramidPhases`.
pub(crate) const ZF_PYRAMID_NOT_STARTED: u32 = 0;
// (`PYRAMID_CAGES_OPEN` = 1: set externally, no Update arm.)
const ZF_PYRAMID_ARRIVED_AT_STAIR: u32 = 2;
const ZF_PYRAMID_WAVE_1: u32 = 3;
const ZF_PYRAMID_PRE_WAVE_2: u32 = 4;
const ZF_PYRAMID_WAVE_2: u32 = 5;
const ZF_PYRAMID_PRE_WAVE_3: u32 = 6;
const ZF_PYRAMID_WAVE_3: u32 = 7;
pub(crate) const ZF_PYRAMID_KILLED_ALL_TROLLS: u32 = 8;

// `instance_zulfarrak.cpp:21` (`#define NPC_GAHZRILLA`).
const ZF_NPC_GAHZRILLA: u32 = 7273;

// `EncounterState::NOT_STARTED` (`ScriptedInstance.h:17`); `content.rs`
// only defines `IN_PROGRESS`/`DONE` so far.
const ZF_NOT_STARTED: u32 = 0;

// `TEMPSUMMON_DEAD_DESPAWN` (default `Object::SummonCreature` summon type;
// same kind value as `RFD_TEMPSUMMON_DEAD_DESPAWN`; kind 7 ignores the
// despawn delay on our side, matching the fork default of 25000 ms).
const ZF_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;

// `MOVE_PATHFINDING` / `MOVE_WALK_MODE` / `MOVE_RUN_MODE`
// (`MotionMaster.h`); same bits as `motion.rs`.
const ZF_MOVE_PATHFINDING: u32 = 0x001;
const ZF_MOVE_WALK_MODE: u32 = 0x002;
const ZF_MOVE_RUN_MODE: u32 = 0x004;

// `pyramidSpawns` (`instance_zulfarrak.cpp:27-28`, 54 rows):
// wave id, creature entry, x, y (z is always 8.87, o always 0.0).
const ZF_PYRAMID_SPAWNS: [[f32; 4]; 54] = [
    [1.0, 7789.0, 1894.64, 1206.29],
    [1.0, 7787.0, 1890.08, 1218.68],
    [1.0, 8876.0, 1883.76, 1222.3],
    [1.0, 7789.0, 1874.18, 1221.24],
    [1.0, 7787.0, 1892.28, 1225.49],
    [1.0, 7788.0, 1889.94, 1212.21],
    [1.0, 7787.0, 1879.02, 1223.06],
    [1.0, 7789.0, 1874.45, 1204.44],
    [1.0, 8876.0, 1898.23, 1217.97],
    [1.0, 7787.0, 1882.07, 1225.7],
    [1.0, 8877.0, 1896.46, 1205.62],
    [1.0, 7787.0, 1886.97, 1225.86],
    [1.0, 7787.0, 1894.72, 1221.91],
    [1.0, 7787.0, 1883.5, 1218.25],
    [1.0, 7787.0, 1886.93, 1221.4],
    [1.0, 8876.0, 1889.82, 1222.51],
    [1.0, 7788.0, 1893.07, 1215.26],
    [1.0, 7788.0, 1878.57, 1214.16],
    [1.0, 7788.0, 1883.74, 1212.35],
    [1.0, 8877.0, 1877.0, 1207.27],
    [1.0, 8877.0, 1873.63, 1204.65],
    [1.0, 8876.0, 1877.4, 1216.41],
    [1.0, 8877.0, 1899.63, 1202.52],
    [2.0, 7789.0, 1902.83, 1223.41],
    [2.0, 8876.0, 1889.82, 1222.51],
    [2.0, 7787.0, 1883.5, 1218.25],
    [2.0, 7788.0, 1883.74, 1212.35],
    [2.0, 8877.0, 1877.0, 1207.27],
    [2.0, 7787.0, 1890.08, 1218.68],
    [2.0, 7789.0, 1894.64, 1206.29],
    [2.0, 8876.0, 1877.4, 1216.41],
    [2.0, 7787.0, 1892.28, 1225.49],
    [2.0, 7788.0, 1893.07, 1215.26],
    [2.0, 8877.0, 1896.46, 1205.62],
    [2.0, 7789.0, 1874.45, 1204.44],
    [2.0, 7789.0, 1874.18, 1221.24],
    [2.0, 7787.0, 1879.02, 1223.06],
    [2.0, 8876.0, 1898.23, 1217.97],
    [2.0, 7787.0, 1882.07, 1225.7],
    [2.0, 8877.0, 1873.63, 1204.65],
    [2.0, 7787.0, 1886.97, 1225.86],
    [2.0, 7788.0, 1878.57, 1214.16],
    [2.0, 7787.0, 1894.72, 1221.91],
    [2.0, 7787.0, 1886.93, 1221.4],
    [2.0, 8876.0, 1883.76, 1222.3],
    [2.0, 7788.0, 1889.94, 1212.21],
    [2.0, 8877.0, 1899.63, 1202.52],
    [3.0, 7788.0, 1878.57, 1214.16],
    [3.0, 7787.0, 1894.72, 1221.91],
    [3.0, 7787.0, 1886.93, 1221.4],
    [3.0, 8876.0, 1883.76, 1222.3],
    [3.0, 7788.0, 1889.94, 1212.21],
    [3.0, 7275.0, 1889.23, 1207.72],
    [3.0, 7796.0, 1879.77, 1207.96],
];

// `blackfathom_deeps.h` enums.
const BFD_DATA_SHRINE1: u32 = 1;
const BFD_DATA_SHRINE2: u32 = 2;
const BFD_DATA_SHRINE3: u32 = 3;
const BFD_DATA_SHRINE4: u32 = 4;
const BFD_DATA_TWILIGHT_LORD_KELRIS: u32 = 5;
const BFD_DATA_SHRINE_OF_GELIHAST: u32 = 6;
const BFD_DATA_MAINDOOR: u32 = 8;
const BFD_TYPE_KELRIS: u32 = 10;
// `GO_FLAG_NO_INTERACT` (`GameObjectDefines.h:79`).
const BFD_GO_FLAG_NO_INTERACT: u32 = 0x10;
const BFD_TYPE_SHRINE: u32 = 11;
const BFD_TYPE_AQUANIS: u32 = 12;
const BFD_NPC_BARON_AQUANIS: u32 = 12_876;
const BFD_NPC_AKUMAI_SERVANT: u32 = 4978;
const BFD_NPC_AKUMAI_SNAPJAW: u32 = 4825;
const BFD_NPC_MURKSHALLOW_SNAPCLAW: u32 = 4815;
const BFD_NPC_MURKSHALLOW_SOFTSHELL: u32 = 4977;
const BFD_GO_PORTAL_DOOR: u32 = 21_117;
const BFD_GO_SHRINE_1: u32 = 21_118;
const BFD_GO_SHRINE_2: u32 = 21_119;
const BFD_GO_SHRINE_3: u32 = 21_120;
const BFD_GO_SHRINE_4: u32 = 21_121;
const BFD_ENCOUNTER_KELRIS: u32 = 0;
const BFD_ENCOUNTER_SHRINE: u32 = 1;
const BFD_ENCOUNTER_AQUANIS: u32 = 2;
const BFD_MAX_ENCOUNTER: usize = 3;
/// Hardcoded in the `.cpp`, absent from the header:
/// Kelris entry (`OnCreatureCreate`, cpp 117).
const BFD_NPC_TWILIGHT_LORD_KELRIS: u32 = 4832;
/// Hardcoded in `OnObjectCreate` (cpp 137/140).
const BFD_GO_SHRINE_OF_GELIHAST: u32 = 103_015;
const BFD_GO_ALTAR_OF_THE_DEEPS: u32 = 103_016;
/// `Summoned Demon` visual cast on wave spawns (cpp 293).
const BFD_SPELL_SUMMONED_DEMON_VISUAL: u32 = 7741;
/// `TEMPSUMMON_DEAD_DESPAWN` (`Object.h`); same kind value as
/// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN`.
const BFD_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
/// `INTERACTION_DISTANCE` (`ObjectDefines.h`); same value as
/// `WC_INTERACTION_DISTANCE` / `MAR_INTERACTION_DISTANCE`.
const BFD_INTERACTION_DISTANCE: f32 = 5.0;

/// One `Locations` row (cpp 51-54).
#[derive(Clone, Copy, Debug)]
struct BfdSpawnLocation {
    x: f32,
    y: f32,
    z: f32,
    o: f32,
}

/// `aSpawnLocations` (cpp 56-59).
const BFD_SPAWN_LOCATIONS: [BfdSpawnLocation; 6] = [
    BfdSpawnLocation {
        x: -768.949,
        y: -174.413,
        z: -25.87,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -768.888,
        y: -164.238,
        z: -25.87,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -768.951,
        y: -153.911,
        z: -25.88,
        o: 3.09,
    },
    BfdSpawnLocation {
        x: -867.782,
        y: -174.352,
        z: -25.87,
        o: 6.27,
    },
    BfdSpawnLocation {
        x: -867.875,
        y: -164.089,
        z: -25.87,
        o: 6.27,
    },
    BfdSpawnLocation {
        x: -867.859,
        y: -153.927,
        z: -25.88,
        o: 6.27,
    },
];

/// One `PosCount` row (cpp 61-64).
#[derive(Clone, Copy, Debug)]
struct BfdPosCount {
    count: u8,
    summon_position: u8,
}

/// One `SummonInformation` row (cpp 66-71).
#[derive(Clone, Copy, Debug)]
struct BfdSummonInfo {
    wave_index: u8,
    npc_entry: u32,
    slots: [BfdPosCount; 3],
}

/// `aWaveSummonInformation` (cpp 73).
const BFD_WAVE_SUMMON_INFORMATION: [BfdSummonInfo; 7] = [
    BfdSummonInfo {
        wave_index: 0,
        npc_entry: BFD_NPC_AKUMAI_SNAPJAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 5,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 0,
        npc_entry: BFD_NPC_AKUMAI_SNAPJAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 1,
        npc_entry: BFD_NPC_AKUMAI_SERVANT,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 2,
        npc_entry: BFD_NPC_MURKSHALLOW_SNAPCLAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 2,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 2,
        npc_entry: BFD_NPC_MURKSHALLOW_SNAPCLAW,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 3,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 0,
                summon_position: 0,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 3,
        npc_entry: BFD_NPC_MURKSHALLOW_SOFTSHELL,
        slots: [
            BfdPosCount {
                count: 2,
                summon_position: 0,
            },
            BfdPosCount {
                count: 1,
                summon_position: 1,
            },
            BfdPosCount {
                count: 1,
                summon_position: 2,
            },
        ],
    },
    BfdSummonInfo {
        wave_index: 3,
        npc_entry: BFD_NPC_MURKSHALLOW_SOFTSHELL,
        slots: [
            BfdPosCount {
                count: 1,
                summon_position: 3,
            },
            BfdPosCount {
                count: 1,
                summon_position: 4,
            },
            BfdPosCount {
                count: 2,
                summon_position: 5,
            },
        ],
    },
];

// `scarlet_monastery.h` encounter / data fields.
const SM_MAX_ENCOUNTER: usize = 2;
const SM_TYPE_MOGRAINE_AND_WHITE_EVENT: u32 = 1;
const SM_TYPE_ASHBRINGER_EVENT: u32 = 2;
const SM_DATA_MOGRAINE: u32 = 2;
const SM_DATA_WHITEMANE: u32 = 3;
const SM_DATA_DOOR_WHITEMANE: u32 = 4;
const SM_DATA_VORREL: u32 = 5;
const SM_DATA_DOOR_CHAPEL: u32 = 6;

// `AshbringerEventMisc` NPC entries referenced by the instance overrides.
const SM_NPC_SCARLET_SORCERER: u32 = 4294;
const SM_NPC_SCARLET_MYRIDON: u32 = 4295;
const SM_NPC_SCARLET_DEFENDER: u32 = 4298;
const SM_NPC_SCARLET_CHAPLAIN: u32 = 4299;
const SM_NPC_SCARLET_WIZARD: u32 = 4300;
const SM_NPC_SCARLET_CENTURION: u32 = 4301;
const SM_NPC_SCARLET_CHAMPION: u32 = 4302;
const SM_NPC_SCARLET_ABBOT: u32 = 4303;
const SM_NPC_SCARLET_MONK: u32 = 4540;
const SM_NPC_FAIRBANKS: u32 = 4542;
const SM_NPC_COMMANDER_MOGRAINE: u32 = 3976;
const SM_NPC_INQUISITOR_WHITEMANE: u32 = 3977;
const SM_NPC_HIGHLORD_MOGRAINE: u32 = 16062;
const SM_NPC_VORREL_SENGUTZ: u32 = 3981;

// `AshbringerEventMisc` gameobjects referenced by the instance overrides.
const SM_GO_CHAPEL_DOOR: u32 = 104_591;
const SM_GO_HIGH_INQUISITOR_DOOR: u32 = 104_600;

// Broadcast texts referenced by the instance overrides.
const SM_SAY_COMMANDER1: i32 = 12390;
const SM_SAY_COMMANDER2: i32 = 12470;
const SM_SAY_COMMANDER3: i32 = 12472;
const SM_SAY_ASHBRINGER1: i32 = 12469;
const SM_SAY_ASHBRINGER2: i32 = 12471;
const SM_SAY_ASHBRINGER3: i32 = 12473;
const SM_YELL_WHITEMANE: i32 = 2973;

// Spells cast by the instance script itself.
const SM_SPELL_FORGIVENESS: u32 = 28697;
// `SPELL_AB_EFFECT_000` (cpp 58): the Corrupted Ashbringer proc
// that triggers the apparition event.
const SM_SPELL_AB_EFFECT: u32 = 28441;
const SM_SPELL_MOGRAINE_COMETH_DND: u32 = 28688;

// `STAGE_MOGRAINE_*` (`AshbringerEventMisc`); note `DONE` here is 4,
// not the `EncounterState::DONE` (3) used by the Ashbringer arm.
const SM_STAGE_MOGRAINE_NOT_STARTED: u32 = 0;
const SM_STAGE_MOGRAINE_IN_PROGRESS: u32 = 1;
const SM_STAGE_MOGRAINE_DIED_ONCE: u32 = 2;
const SM_STAGE_MOGRAINE_REVIVED: u32 = 3;
const SM_STAGE_MOGRAINE_DONE: u32 = 4;

// `eEvents` (`EventMap` ids for the Ashbringer apparition).
const SM_EVENT_KNEEL: u32 = 1;
const SM_EVENT_TALK1: u32 = 2;
const SM_EVENT_SUMMON: u32 = 3;
const SM_EVENT_TALK2: u32 = 4;
const SM_EVENT_STAND: u32 = 5;
const SM_EVENT_TALK3: u32 = 6;
const SM_EVENT_TALK4: u32 = 7;
const SM_EVENT_SECOND_DOUBT: u32 = 8;
const SM_EVENT_POINT: u32 = 9;
const SM_EVENT_ROAR: u32 = 10;
const SM_EVENT_TALK5: u32 = 11;
const SM_EVENT_SPELL: u32 = 12;
const SM_EVENT_FORGIVEN: u32 = 13;
const SM_EVENT_DESPAWN: u32 = 14;

// `MOVE_PATHFINDING` / `MOVE_RUN_MODE` (`MotionMaster.h`); same bits as
// `motion.rs` (mirrors `ZF_MOVE_*`).
const SM_MOVE_PATHFINDING: u32 = 0x001;
const SM_MOVE_RUN_MODE: u32 = 0x004;

// `TEMPSUMMON_TIMED_DESPAWN` (`ObjectDefines.h:63`).
const SM_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;

// `EMOTE_STATE_STAND` (`SharedDefines.h:495`) for `HandleEmoteCommand`.
const SM_EMOTE_STATE_STAND: u32 = 26;

// Mechanical transcription of `instance_zulgurub.cpp` / `zulgurub.h`
// (`eastern_kingdoms/stranglethorn_vale/zulgurub/`) for `content.rs`.
// Shape mirrors the `ShadowfangKeepState` exemplar: module consts,
// `ZulGurubState` + `new()` (mirrors `Initialize`, cpp 33-44), one
// `impl Map` method per C++ override. `DONE`/`IN_PROGRESS` already
// exist in `content.rs` and are not redefined. Accessors
// (`zul_gurub` / `zul_gurub_mut`), `InstanceState` / `InstanceKind`
// variants and `instance_*` dispatchers are left to the integrator.

// `zulgurub.h` enums.
const ZG_MAX_ENCOUNTER: usize = 13;
// `EncounterState::SPECIAL` (`ScriptedInstance.h:21`); `content.rs`
// only defines `DONE`/`IN_PROGRESS`.
const ZG_SPECIAL: u32 = 4;
const ZG_TYPE_HAKKAR_POWER: u32 = 0;
const ZG_TYPE_ARLOKK: u32 = 1;
const ZG_TYPE_JEKLIK: u32 = 2;
const ZG_TYPE_VENOXIS: u32 = 3;
const ZG_TYPE_MARLI: u32 = 4;
const ZG_TYPE_OHGAN: u32 = 5;
const ZG_TYPE_THEKAL: u32 = 6;
const ZG_TYPE_THEKAL_DEATH_TIME: u32 = 7;
const ZG_TYPE_THEKAL_REZ_TIME: u32 = 8;
const ZG_TYPE_HAKKAR: u32 = 9;
const ZG_TYPE_RANDOM_BOSS: u32 = 10;
const ZG_TYPE_JINDO: u32 = 11;
pub(crate) const ZG_TYPE_GAHZRANKA: u32 = 12;
const ZG_DATA_JINDO: u32 = 13;
const ZG_DATA_LORKHAN: u32 = 14;
const ZG_DATA_THEKAL: u32 = 15;
const ZG_DATA_ZATH: u32 = 16;
const ZG_DATA_HAKKAR: u32 = 17;
pub(crate) const ZG_DATA_GAHZRANKA: u32 = 18;
const ZG_DATA_THEKAL_NEED_REZ: u32 = 19;
const ZG_SPELL_THEKAL_RESURRECTION: u32 = 24_173;
const ZG_SPELL_HAKKAR_POWER: u32 = 24_692;
const ZG_NPC_LORKHAN: u32 = 11_347;
const ZG_NPC_ZATH: u32 = 11_348;
const ZG_NPC_THEKAL: u32 = 14_509;
const ZG_NPC_JINDO: u32 = 11_380;
const ZG_NPC_HAKKAR: u32 = 14_834;
const ZG_NPC_VENOXIS: u32 = 14_507;
const ZG_NPC_ARLOKK: u32 = 14_515;
const ZG_NPC_MARLI: u32 = 14_510;
const ZG_NPC_RAZZASHI_SKITTERER: u32 = 14_880;
const ZG_NPC_RAZZASHI_VENOMBROOD: u32 = 14_532;
const ZG_NPC_HAKARI_SHADOWCASTER: u32 = 11_338;
const ZG_NPC_RAZZASHI_BROODWIDOW: u32 = 11_370;
const ZG_NPC_GAHZRANKA: u32 = 15_114;
const ZG_NPC_JEKLIK: u32 = 14_517;
const ZG_NPC_NIGHTMARE_ILLUSION: u32 = 15_163;

// `uldaman.h` encounters.
const ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR: u32 = 0;
pub(crate) const ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS: u32 = 1;
pub(crate) const ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS: u32 = 2;
const ULD_ULDAMAN_MAX_ENCOUNTER: u32 = 3;
// `uldaman.h` data fields.
const ULD_DATA_KEEPERS_ALTAR: u32 = 10;
const ULD_DATA_ANCIENT_DOOR: u32 = 11;
const ULD_DATA_ARCHAEDAS_ALTAR: u32 = 12;
// `uldaman.h` gameobjects.
const ULD_GO_ALTAR_ARCHAEDAS: u32 = 133_234;
const ULD_GO_ALTAR_KEEPERS: u32 = 130_511;
const ULD_GO_IRONAYA_SEAL_DOOR: u32 = 124_372;
const ULD_GO_ARCHAEDAS_TEMPLE_DOOR: u32 = 141_869;
const ULD_GO_ALTAR_OF_THE_KEEPER_TEMPLE_DOOR: u32 = 124_367;
const ULD_GO_ANCIENT_VAULT_DOOR: u32 = 124_369;
const ULD_GO_KEYSTONE: u32 = 124_371;
// `uldaman.h` creatures.
const ULD_NPC_ARCHAEDAS: u32 = 2748;
const ULD_NPC_STONE_KEEPER: u32 = 4857;
const ULD_NPC_EARTHEN_HALLSHAPER: u32 = 7077;
const ULD_NPC_EARTHEN_GUARDIAN: u32 = 7076;
const ULD_NPC_IRONAYA: u32 = 7228;
const ULD_NPC_EARTHEN_CUSTODIAN: u32 = 7309;
const ULD_NPC_VAULT_WARDER: u32 = 10_120;
// `uldaman.h` spells used by the instance script.
const ULD_SPELL_STONED: u32 = 10_255;
const ULD_SPELL_AWAKEN_EARTHEN_DWARF: u32 = 10_259;
const ULD_SPELL_ARCHAEDAS_AWAKEN: u32 = 10_347;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
const ULD_NOT_STARTED: u32 = 0;
const ULD_FAIL: u32 = 2;
// `GO_FLAG_NO_INTERACT` / `GO_FLAG_INTERACT_COND`
// (`GameObjectDefines.h`); same set/clear-through-`GAMEOBJECT_FLAGS`
// pattern as `RFD_GO_FLAG_NO_INTERACT`.
const ULD_GO_FLAG_NO_INTERACT: u32 = 0x10;
const ULD_GO_FLAG_INTERACT_COND: u32 = 0x04;
// `UNIT_FLAG_IMMUNE_TO_PLAYER` / `UNIT_FLAG_IMMUNE_TO_NPC` /
// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h`); read-modify-write
// through `UNIT_FIELD_FLAGS` (no flag helper on `Map`).
const ULD_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x100;
const ULD_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
const ULD_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// Frozen-stone bitmask used by `SetFrozenState` / `RespawnMinion` checks.
const ULD_UNIT_FLAG_FROZEN: u32 =
    ULD_UNIT_FLAG_IMMUNE_TO_PLAYER | ULD_UNIT_FLAG_IMMUNE_TO_NPC | ULD_UNIT_FLAG_NOT_SELECTABLE;

// `sunken_temple.h` TYPE_ fields. Obsolete ACID-handled types 1-3
// (`TYPE_ATALARION_OBSOLET`, `TYPE_PROTECTORS_OBS`, `TYPE_JAMMALAN_OBS`)
// are never referenced by the script and are dropped.
const ST_TYPE_SECRET_CIRCLE: u32 = 4;
const ST_TYPE_PROTECTORS: u32 = 5;
const ST_TYPE_JAMMALAN: u32 = 6;
const ST_TYPE_MALFURION: u32 = 7;
const ST_TYPE_AVATAR: u32 = 8;
const ST_TYPE_ERANIKUS: u32 = 9;
const ST_TYPE_ETERNAL_FLAME: u32 = 10;
// `sunken_temple.h` encounter size.
const ST_MAX_ENCOUNTER: usize = 6;
// `sunken_temple.h` statue count.
const ST_MAX_STATUES: u32 = 6;
// `sunken_temple.h` NPC entries.
const ST_NPC_ATALARION: u32 = 8580;
const ST_NPC_DREAMSCYTH: u32 = 5721;
const ST_NPC_WEAVER: u32 = 5720;
const ST_NPC_JAMMALAN: u32 = 5710;
const ST_NPC_AVATAR_OF_HAKKAR: u32 = 8443;
const ST_NPC_SHADE_OF_ERANIKUS: u32 = 5709;
const ST_NPC_ZOLO: u32 = 5712;
const ST_NPC_GASHER: u32 = 5713;
const ST_NPC_LORO: u32 = 5714;
const ST_NPC_HUKKU: u32 = 5715;
const ST_NPC_ZULLOR: u32 = 5716;
const ST_NPC_MIJAN: u32 = 5717;
const ST_NPC_SHADE_OF_HAKKAR: u32 = 8440;
// Jammalain-hall wave mobs (cpp 432-434, inline literals there).
const ST_NPC_MUMMIFIED_ATALAI: u32 = 5263;
const ST_NPC_ATALAI_DEATHWALKER: u32 = 5271;
const ST_NPC_ATALAI_HIGH_PRIEST: u32 = 5273;
// Eranikus-hall wave mobs (cpp 471-474, inline literals there).
const ST_NPC_NIGHTMARE_SCALEBANE: u32 = 5277;
const ST_NPC_NIGHTMARE_WYRMKIN: u32 = 5280;
const ST_NPC_NIGHTMARE_WHELP: u32 = 8319;
const ST_NPC_NIGHTMARE_WANDERER: u32 = 5283;
// `sunken_temple.h` GO entries.
const ST_GO_IDOL_OF_HAKKAR: u32 = 148_838;
const ST_GO_ATALAI_STATUE_1: u32 = 148_830;
const ST_GO_ATALAI_STATUE_2: u32 = 148_831;
const ST_GO_ATALAI_STATUE_3: u32 = 148_832;
const ST_GO_ATALAI_STATUE_4: u32 = 148_833;
const ST_GO_ATALAI_STATUE_5: u32 = 148_834;
const ST_GO_ATALAI_STATUE_6: u32 = 148_835;
const ST_GO_ATALAI_LIGHT: u32 = 148_883;
const ST_GO_ATALAI_LIGHT_BIG: u32 = 148_937;
const ST_GO_ATALAI_TRAP_1: u32 = 177_484;
const ST_GO_ATALAI_TRAP_2: u32 = 177_485;
const ST_GO_ATALAI_TRAP_3: u32 = 148_837;
const ST_GO_JAMMALAN_BARRIER: u32 = 149_431;
// `sunken_temple.h` script texts.
const ST_SAY_JAMMALAN_INTRO: i32 = 4490;
const ST_SAY_DREAMSCYTHE_INTRO: i32 = 4364;
const ST_SAY_DREAMSCYTHE_AGGRO: i32 = 6220;
const ST_SAY_ATALALARION_AGGRO: i32 = 6216;
const ST_SAY_ATALALARION_SPAWN: i32 = 4485;
// `EncounterState` (`ScriptedInstance.h`) values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
const ST_NOT_STARTED: u32 = 0;
const ST_SPECIAL: u32 = 4;
/// `GO_FLAG_NO_INTERACT` (`GameObjectDefines.h:79`); same set/clear-
/// through-`GAMEOBJECT_FLAGS` pattern as `RFD_GO_FLAG_NO_INTERACT`.
const ST_GO_FLAG_NO_INTERACT: u32 = 0x10;
/// `UNIT_FLAG_SPAWNING` (`UnitDefines.h:542`).
const ST_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
/// `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`).
const ST_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
/// `UNIT_FLAG_NOT_SELECTABLE` (`UnitDefines.h:566`).
const ST_UNIT_FLAG_NOT_SELECTABLE: u32 = 0x0200_0000;
/// `UNIT_STAND_STATE_SLEEP` (`UnitDefines.h:105`); `STAND` reuses the
/// existing `STAND_STATE_STAND` in `content.rs`.
const ST_STAND_STATE_SLEEP: u8 = 3;
/// `INTERACTION_DISTANCE` (`ObjectDefines.h`); same value as
/// `WC_INTERACTION_DISTANCE` / `MAR_INTERACTION_DISTANCE`.
const ST_INTERACTION_DISTANCE: f32 = 5.0;
/// Required statue activation order (cpp 31-38, `m_atalaiStatueEntries`).
const ST_ATALAI_STATUE_ORDER: [u32; 6] = [
    ST_GO_ATALAI_STATUE_1,
    ST_GO_ATALAI_STATUE_2,
    ST_GO_ATALAI_STATUE_3,
    ST_GO_ATALAI_STATUE_4,
    ST_GO_ATALAI_STATUE_5,
    ST_GO_ATALAI_STATUE_6,
];

// `ruins_of_ahnqiraj.h` (`kalimdor/silithus/ruins_of_ahnqiraj/`) for
// `RuinsOfAhnqirajState` + `new()` (mirrors `Initialize`, cpp 32-58),
// one `impl Map` method per C++ override. `DONE`/`IN_PROGRESS` already
// exist in `content.rs` and are not redefined. Accessors
// (`ruins_of_ahnqiraj` / `ruins_of_ahnqiraj_mut`), `InstanceState` /
// `InstanceKind` variants and `instance_*` dispatchers are left to the

// `ruins_of_ahnqiraj.h` enums.
const AQ20_MAX_ENCOUNTER: usize = 7;
const AQ20_TYPE_KURINNAXX: u32 = 0;
const AQ20_TYPE_GENERAL_ANDOROV: u32 = 1;
const AQ20_TYPE_RAJAXX: u32 = 2;
const AQ20_TYPE_BURU: u32 = 3;
const AQ20_TYPE_MOAM: u32 = 4;
const AQ20_TYPE_AYAMISS: u32 = 5;
const AQ20_TYPE_OSSIRIAN: u32 = 6;
const AQ20_TYPE_QIRAJI_GLADIATOR: u32 = 8;
const AQ20_DATA_KURINNAXX: u32 = 0;
const AQ20_DATA_RAJAXX: u32 = 1;
const AQ20_DATA_BURU: u32 = 2;
const AQ20_DATA_AYAMISS: u32 = 3;
const AQ20_DATA_MOAM: u32 = 4;
const AQ20_DATA_OSSIRIAN: u32 = 5;
const AQ20_DATA_ANDOROV: u32 = 6;
const AQ20_DATA_QEEZ: u32 = 7;
const AQ20_DATA_TUUBID: u32 = 8;
const AQ20_DATA_DRENN: u32 = 9;
const AQ20_DATA_XURREM: u32 = 10;
const AQ20_DATA_YEGGETH: u32 = 11;
const AQ20_DATA_PAKKON: u32 = 12;
const AQ20_DATA_ZERRAN: u32 = 13;
const AQ20_DATA_YEGGETH_SHIELD: u32 = 16;
const AQ20_NPC_MOAM: u32 = 15_340;
/// `OBJ_LARGE_OBSIDIAN_CHUNK` 181069 / `OBJ_SMALL_OBSIDIAN_CHUNK`
/// 181068 (header lines 50-51): `JustDied` obsidian summons.
const AQ20_GO_LARGE_OBSIDIAN_CHUNK: u32 = 181_069;
const AQ20_GO_SMALL_OBSIDIAN_CHUNK: u32 = 181_068;
const AQ20_NPC_AYAMISS: u32 = 15_369;
const AQ20_NPC_OSSIRIAN: u32 = 15_339;
const AQ20_NPC_BURU: u32 = 15_370;
const AQ20_NPC_RAJAXX: u32 = 15_341;
const AQ20_NPC_SWARMGUARD_NEEDLER: u32 = 15_344;
const AQ20_NPC_KURINNAXX: u32 = 15_348;
const AQ20_NPC_COLONEL_ZERRAN: u32 = 15_385;
const AQ20_NPC_MAJOR_YEGGETH: u32 = 15_386;
const AQ20_NPC_QIRAJI_WARRIOR: u32 = 15_387;
const AQ20_NPC_MAJOR_PAKKON: u32 = 15_388;
const AQ20_NPC_CAPTAIN_DRENN: u32 = 15_389;
const AQ20_NPC_CAPTAIN_XURREM: u32 = 15_390;
const AQ20_NPC_CAPTAIN_TUUBID: u32 = 15_392;
const AQ20_NPC_CAPTAIN_QEEZ: u32 = 15_391;
const AQ20_NPC_KALDOREI_ELITE: u32 = 15_473;
const AQ20_NPC_GENERAL_ANDOROV: u32 = 15_471;
// `ANDOROV_START_SCRIPT` (`ruins_of_ahnqiraj.h:84`).
const AQ20_ANDOROV_START_SCRIPT: u32 = 154_710;
// `AQ_RESPAWN_FOUR_DAYS` (header line 190, non-`DEBUG_MODE`).
const AQ20_RESPAWN_FOUR_DAYS: u32 = 345_600;
// `EncounterState` (`ScriptedInstance.h`) values with no `content.rs`
// home yet (`IN_PROGRESS`/`DONE` already exist there).
const AQ20_NOT_STARTED: u32 = 0;
const AQ20_FAIL: u32 = 2;
const AQ20_SPECIAL: u32 = 4;
// `UNIT_FLAG_IMMUNE_TO_NPC` (`UnitDefines.h:550`); set/clear goes
// through `UNIT_FIELD_FLAGS` with the existing field helpers (no flag
// helper on `Map`), same pattern as `ULD_UNIT_FLAG_IMMUNE_TO_NPC`.
const AQ20_UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x200;
// `UNIT_NPC_FLAG_GOSSIP` / `UNIT_NPC_FLAG_VENDOR`
// (`UnitDefines.h:653/655`); same read-modify-write pattern through
// `UNIT_NPC_FLAGS`.
const AQ20_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;
const AQ20_UNIT_NPC_FLAG_VENDOR: u32 = 0x04;

// `molten_core.h` encounter types.
const MC_TYPE_SULFURON: u32 = 0;
const MC_TYPE_GEDDON: u32 = 1;
const MC_TYPE_SHAZZRAH: u32 = 2;
const MC_TYPE_GOLEMAGG: u32 = 3;
const MC_TYPE_GARR: u32 = 4;
const MC_TYPE_MAGMADAR: u32 = 5;
const MC_TYPE_GEHENNAS: u32 = 6;
const MC_TYPE_LUCIFRON: u32 = 7;
const MC_TYPE_MAJORDOMO: u32 = 8;
const MC_TYPE_RAGNAROS: u32 = 9;
// `molten_core.h`: `INSTANCE_MC_MAX_ENCOUNTER`.
const MC_INSTANCE_MC_MAX_ENCOUNTER: usize = 10;
// `molten_core.h` data fields (`DATA_BOSSES_DEAD_CHECK` is commented
// out in the header; no const emitted).
const MC_DATA_SULFURON: u32 = 11;
const MC_DATA_GOLEMAGG: u32 = 12;
const MC_DATA_GARR: u32 = 13;
const MC_DATA_MAJORDOMO: u32 = 14;
const MC_DATA_RUNE_ACTIVE_0: u32 = 16;
const MC_DATA_RUNE_ACTIVE_1: u32 = 17;
const MC_DATA_RUNE_ACTIVE_2: u32 = 18;
const MC_DATA_RUNE_ACTIVE_3: u32 = 19;
const MC_DATA_RUNE_ACTIVE_4: u32 = 20;
const MC_DATA_RUNE_ACTIVE_5: u32 = 21;
const MC_DATA_RUNE_ACTIVE_6: u32 = 22;
const MC_DATA_DOMO_SPAWNED: u32 = 23;
// `go_rune_MC` (instance cpp): Majordomo text,
// summon kinds, crash-recovery field writes.
const MC_SAY_RUNES_DESTROYED: i32 = 7_566;
const MC_TEMPSUMMON_MANUAL_DESPAWN: u32 = 8;
const MC_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `UNIT_FLAG_PET_RENAME | UNIT_FLAG_IMMUNE_TO_PLAYER
// | UNIT_FLAG_IN_COMBAT` (`UnitDefines.h`).
const MC_DOMO_RECOVERY_FLAGS: u32 = 0x10 | 0x100 | 0x0008_0000;
// `UNIT_NPC_FLAG_GOSSIP`.
const MC_UNIT_NPC_FLAG_GOSSIP: u32 = 0x1;
// `molten_core.h` creatures referenced by the instance overrides.
// (Dropped header NPCs, whose create arms only store a never-read
// GUID: LUCIFRON 12118, MAGMADAR 11982, GEHENNAS 12259, GEDDON
// 12056, SHAZZRAH 12264, RAGNAROS 11502; see unresolved.)
const MC_NPC_SULFURON: u32 = 12_098;
const MC_NPC_GOLEMAGG: u32 = 11_988;
const MC_NPC_GARR: u32 = 12_057;
const MC_NPC_MAJORDOMO: u32 = 12_018;
const MC_NPC_FLAMEWAKER: u32 = 11_661;
const MC_NPC_FLAMEWAKER_PRIEST: u32 = 11_662;
const MC_NPC_FLAMEWAKER_PROTECTOR: u32 = 12_119;
const MC_NPC_FLAMEWAKER_HEALER: u32 = 11_663;
const MC_NPC_FLAMEWAKER_ELITE: u32 = 11_664;
const MC_NPC_CORE_HOUND: u32 = 11_671;
const MC_NPC_ANCIENT_CORE_HOUND: u32 = 11_673;
const MC_NPC_CORE_RAGER: u32 = 11_672;
const MC_NPC_FIRESWORN: u32 = 12_099;
const MC_NPC_LAVA_SURGER: u32 = 12_101;
const MC_NPC_LAVA_SPAWN: u32 = 12_265;
// `molten_core.h` gameobjects referenced by the instance overrides.
const MC_RUNE_SULFURON: u32 = 176_951;
const MC_RUNE_GEDDON: u32 = 176_952;
const MC_RUNE_SHAZZRAH: u32 = 176_953;
const MC_RUNE_GOLEMAGG: u32 = 176_954;
const MC_RUNE_GARR: u32 = 176_955;
const MC_RUNE_MAGMADAR: u32 = 176_956;
const MC_RUNE_GEHENNAS: u32 = 176_957;
const MC_RUNE_MAJORDOMO: u32 = 179_703;
const MC_GO_HOT_COALS: u32 = 177_000;
// Rune fire-anim gameobjects, hardcoded in `Update` (cpp 629-663),
// indexed by rune slot (SULFURON..GEHENNAS).
const MC_GO_RUNE_FIRE_ANIM: [u32; 7] = [
    178_187, 178_188, 178_189, 178_190, 178_191, 178_192, 178_193,
];
// `molten_core.h`: `MAX_LAVA_SPAWNS`.
const MC_MAX_LAVA_SPAWNS: usize = 18;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
const MC_NOT_STARTED: u32 = 0;
const MC_SPECIAL: u32 = 4;
// `GO_FLAG_IN_USE` (`GameObjectDefines.h:75`); set through
// `GAMEOBJECT_FLAGS` (no flag helper on `Map`).
const MC_GO_FLAG_IN_USE: u32 = 0x01;

// `blackrock_spire.cpp` `instance_blackrock_spire` class only). Shape mirrors
// the `ShadowfangKeepState` exemplar: module consts, `BlackrockSpireState` +
// `new()` (mirrors `Initialize`, cpp 130-137), one `impl Map` method per C++
// override. `DONE`/`IN_PROGRESS`/`GO_STATE_ACTIVE`/`GO_STATE_READY` already
// exist in `content.rs` and are not redefined. Accessors
// (`blackrock_spire` / `blackrock_spire_mut`), `InstanceState` /
// `InstanceKind` variants and `instance_*` dispatchers are left to the
// `InstanceKind::BlackrockSpire`.

// `blackrock_spire.h` TYPE_ fields.
const BRS_TYPE_ROOM_EVENT: u32 = 0;
const BRS_TYPE_EMBERSEER: u32 = 1;
const BRS_TYPE_FLAMEWREATH: u32 = 2; // Only summon once per instance
const BRS_TYPE_STADIUM: u32 = 3;
const BRS_TYPE_VALTHALAK: u32 = 4; // Only summon once per instance
const BRS_TYPE_EVENT_DOOR_UBRS: u32 = 5; // UBRS door event
const BRS_TYPE_SOLAKAR: u32 = 6; // Rookery event
const BRS_TYPE_DRAKKISATH: u32 = 7;
const BRS_MAX_ENCOUNTER: usize = 8;
const BRS_MAX_ROOMS: usize = 7;
const BRS_MAX_STADIUM_WAVES: u32 = 7;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS`/`DONE` already exist there).
const BRS_NOT_STARTED: u32 = 0;
const BRS_FAIL: u32 = 2;
// `blackrock_spire.h` NPC entries. `NPC_BANNOK_GRIMAXE` (9596) and
// `NPC_BLACKHAND_INCANCERATOR` (10316) are dropped: the former is only an
// `UpdateEntry` target (no helper, see unresolved) and the latter only feeds
// `GetIncanceratorGUIDList`, which has no `Map` dispatcher and no callers.
const BRS_NPC_SCARSHIELD_INFILTRATOR: u32 = 10_299;
const BRS_NPC_BLACKHAND_SUMMONER: u32 = 9818;
const BRS_NPC_BLACKHAND_VETERAN: u32 = 9819;
const BRS_NPC_BLACKHAND_ELITE: u32 = 10_317;
const BRS_NPC_LORD_VICTOR_NEFARIUS: u32 = 10_162;
const BRS_NPC_REND_BLACKHAND: u32 = 10_429;
const BRS_NPC_GYTH: u32 = 10_339;
const BRS_NPC_SOLAKAR: u32 = 10_264;
const BRS_NPC_ROOKERY_GUARDIAN: u32 = 10_258;
const BRS_NPC_ROOKERY_HATCHER: u32 = 10_683;
const BRS_NPC_DRAKKISATH: u32 = 10_363;
const BRS_NPC_THE_BEAST: u32 = 10_430;
const BRS_NPC_CHROMATIC_WHELP: u32 = 10_442; // Gyth arena event
const BRS_NPC_CHROMATIC_DRAGON: u32 = 10_447;
const BRS_NPC_BLACKHAND_HANDLER: u32 = 10_742;
const BRS_NPC_FIREBRAND_GRUNT: u32 = 9259;
// `blackrock_spire.h` gameobjects. `GO_DOORS` (175_705) is dropped: the fork
// only stores it (cpp 152-153) and the header leaves it to a boss script
// that does not exist in this fork. `GO_FATHER_FLAME` (175_245) is dropped:
// the fork stores it (cpp 206) but only reads it in commented-out code.
// `GO_ROOKERY_EGG` (175_124) is dropped with its list (see below).
const BRS_GO_EMBERSEER_IN: u32 = 175_244;
const BRS_GO_EMBERSEER_OUT: u32 = 175_153;
const BRS_GO_GYTH_ENTRY_DOOR: u32 = 164_726;
const BRS_GO_GYTH_COMBAT_DOOR: u32 = 175_185;
const BRS_GO_GYTH_EXIT_DOOR: u32 = 175_186;
const BRS_GO_DRAKKISATH_DOOR1: u32 = 175_946;
const BRS_GO_DRAKKISATH_DOOR2: u32 = 175_947;
const BRS_GO_BLACKROCK_ALTAR: u32 = 175_706;
const BRS_GO_ROOM_7_RUNE: u32 = 175_194;
const BRS_GO_ROOM_3_RUNE: u32 = 175_195;
const BRS_GO_ROOM_6_RUNE: u32 = 175_196;
const BRS_GO_ROOM_1_RUNE: u32 = 175_197;
const BRS_GO_ROOM_5_RUNE: u32 = 175_198;
const BRS_GO_ROOM_2_RUNE: u32 = 175_199;
const BRS_GO_ROOM_4_RUNE: u32 = 175_200;
const BRS_GO_DOOR_URBS: u32 = 164_725;
const BRS_GO_BRAZIER01: u32 = 175_528;
const BRS_GO_BRAZIER02: u32 = 175_529;
const BRS_GO_BRAZIER03: u32 = 175_530;
const BRS_GO_BRAZIER04: u32 = 175_531;
const BRS_GO_BRAZIER05: u32 = 175_532;
const BRS_GO_BRAZIER06: u32 = 175_533;
// `TEMPSUMMON_DEAD_DESPAWN` (`Object.h`); same kind value as
// `RFD_TEMPSUMMON_DEAD_DESPAWN` / `SCH_TEMPSUMMON_DEAD_DESPAWN` /
// `ZF_TEMPSUMMON_DEAD_DESPAWN`.
const BRS_TEMPSUMMON_DEAD_DESPAWN: u32 = 7;
// Script texts referenced by transcribed arms (cpp 37-58). Dropped:
// `SAY_NEFARIUS_INTRO_1` (5635), `SAY_NEFARIUS_INTRO_2` (5640),
// `SAY_NEFARIUS_LOSE1` (5709), `SAY_REND_ATTACK` (5722) — all are only
// `StartNextDialogueText` arguments (no dialogue helper on `Map`).
const BRS_SAY_NEFARIUS_WARCHIEF: i32 = 5720;
const BRS_SAY_NEFARIUS_PACING: i32 = 5721;
const BRS_SAY_NEFARIUS_VICTORY: i32 = 5824;
const BRS_SAY_NEFARIUS_TAUNT1: i32 = 5665;
const BRS_SAY_NEFARIUS_TAUNT2: i32 = 5671;
const BRS_SAY_NEFARIUS_TAUNT3: i32 = 5666;
const BRS_SAY_NEFARIUS_TAUNT4: i32 = 5667;
const BRS_SAY_NEFARIUS_TAUNT5: i32 = 5668;
const BRS_SAY_NEFARIUS_TAUNT6: i32 = 5669;
const BRS_SAY_NEFARIUS_TAUNT7: i32 = 5664;
const BRS_SAY_NEFARIUS_TAUNT8: i32 = 5719;
const BRS_SAY_REND_TAUNT1: i32 = 5672;
const BRS_SAY_REND_TAUNT2: i32 = 5678;
const BRS_SAY_REND_TAUNT3: i32 = 5673;
const BRS_SAY_REND_TAUNT4: i32 = 5674;
// Local cpp enum (cpp 594-597).
const BRS_SAY_ROOKERY_EVENT_START: i32 = 5538;
// Stadium spectator entries (cpp 76 `aStadiumSpectators`).
const BRS_SPECTATOR_ENTRIES: [u32; 12] = [
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_ELITE,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_ELITE,
    BRS_NPC_BLACKHAND_VETERAN,
    BRS_NPC_BLACKHAND_VETERAN,
];
// Stadium spectator spawn positions (cpp 78-80, x/y/z/o).
#[allow(clippy::approx_constant)] // fork spawn-table literals
const BRS_SPECTATOR_SPAWNS: [[f32; 4]; 12] = [
    [163.320_9, -340.981_8, 111.021_6, 4.818_223],
    [164.247_1, -339.031_3, 111.036_8, 1.413_717],
    [161.124, -339.517_8, 111.038_1, 3.001_966],
    [162.504_5, -337.810_1, 111.036_7, 4.136_43],
    [160.989_6, -337.771_5, 111.036_8, 1.117_011],
    [161.834_7, -335.792_3, 111.035_2, 2.286_381],
    [113.972_6, -366.080_5, 116.919_5, 6.252_025],
    [112.724_5, -368.963_5, 116.930_7, 4.677_482],
    [110.575_7, -368.212_3, 116.927_8, 4.310_963],
    [109.334_3, -366.478_5, 116.926_1, 2.740_167],
    [110.133_1, -363.982_4, 116.927_2, 0.523_598_8],
    [111.997_1, -363.094_8, 116.929, 5.951_573],
];
// Stadium spectator target positions (cpp 82-84, x/y/z/o).
const BRS_SPECTATOR_TARGETS: [[f32; 4]; 12] = [
    [160.619, -395.826, 121.975_2, -1.502_597],
    [162.142_8, -395.117_5, 121.975_1, -1.677_53],
    [158.682_2, -395.709_7, 121.975_3, -1.787_977],
    [164.384, -395.378_7, 121.975_1, -1.502_597],
    [156.966_9, -395.218_8, 121.975_2, -1.678_662],
    [166.251_5, -395.036_6, 121.975, -1.791_467],
    [143.814, -396.709_2, 121.975_3, -1.401_36],
    [145.389_3, -396.195_9, 121.975_2, -1.419_479],
    [142.159_8, -396.028_4, 121.975_2, -1.661_444],
    [147.727_4, -396.304_2, 121.975_3, -1.401_36],
    [139.944_6, -396.727_7, 121.975_3, -1.428_414],
    [149.375_4, -395.749_7, 121.975_3, -1.714_769],
];
// Stadium positions (cpp 86-94, x/y/z/o): 0 dragons, 1 Gyth, 2 center,
// 3 Nefarius summon, 4 Rend summon, 5 Nefarius move, 6 Rend move.
#[allow(clippy::approx_constant)] // fork spawn-table literals
const BRS_STADIUM_LOCS: [[f32; 4]; 7] = [
    [210.00, -420.30, 110.94, 3.14],
    [211.762, -397.58, 111.18, 4.74],
    [163.62, -420.33, 110.47, 0.0],
    [164.63, -444.04, 121.97, 3.22],
    [161.01, -443.73, 121.97, 6.26],
    [164.64, -443.30, 121.97, 1.61],
    [165.74, -466.46, 116.80, 0.0],
];
// Stadium wave composition (cpp 97-99 `aStadiumEventNpcs`).
const BRS_STADIUM_EVENT_NPCS: [[u32; 5]; 7] = [
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
        0,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
    [
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_WHELP,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_CHROMATIC_DRAGON,
        BRS_NPC_BLACKHAND_HANDLER,
    ],
];

// (`temple_of_ahnqiraj.h`) for the vmangos-rs migration.
// `vmangos-rs/crates/mangos-map/src/content.rs`:
// module consts, `TempleOfAhnqirajState` + `new()`
// (mirroring `Initialize()`), and ONE `impl Map` block
// with `aq40_*` methods. NOT included here (integrator
// variant + `for_script("instance_temple_of_ahnqiraj")`
// arm, the `temple_of_ahnqiraj()` /
// `temple_of_ahnqiraj_mut()` accessors, or dispatcher
// `GO_STATE_READY`, and `STAND_STATE_STAND` already live
// in `content.rs` and are reused, not redefined.

// `temple_of_ahnqiraj.h` encounter fields.
const AQ40_TYPE_SKERAM: u32 = 0;
const AQ40_TYPE_SARTURA: u32 = 1;
const AQ40_TYPE_FANKRISS: u32 = 2;
const AQ40_TYPE_HUHURAN: u32 = 3;
const AQ40_TYPE_TWINS: u32 = 4;
const AQ40_TYPE_CTHUN: u32 = 5;
const AQ40_TYPE_BUG_TRIO: u32 = 6;
const AQ40_TYPE_VISCIDUS: u32 = 7;
const AQ40_TYPE_OURO: u32 = 8;
const AQ40_MAX_ENCOUNTER: usize = 10;
// `EncounterState` values with no `content.rs` home yet
// (`IN_PROGRESS` / `DONE` already exist there).
const AQ40_NOT_STARTED: u32 = 0;
const AQ40_FAIL: u32 = 2;
const AQ40_SPECIAL: u32 = 4;

// Creature entries referenced by the transcribed methods
// (`OnCreatureCreate` storage arms for twin/eye/portal/
// yauj/vem/kri bosses are dropped: bosses re-resolve via
// `find_creature_by_entry`, Deadmines precedent).
const AQ40_NPC_ANUBISATH_SENTINEL: u32 = 15_264;
const AQ40_NPC_OBSIDIAN_ERADICATOR: u32 = 15_262;
const AQ40_NPC_QIRAJI_BRAINWASHER: u32 = 15_247;
const AQ40_NPC_VEKNISS_GUARDIAN: u32 = 15_233;
const AQ40_NPC_VEKNISS_WARRIOR: u32 = 15_230;
const AQ40_NPC_SARTURA_S_ROYAL_GUARD: u32 = 15_984;
const AQ40_NPC_VEKNISS_DRONE: u32 = 15_300;
const AQ40_NPC_VEKNISS_SOLDIER: u32 = 15_229;
const AQ40_NPC_VEKNISS_HIVE_CRAWLER: u32 = 15_240;
const AQ40_NPC_VEKNISS_WASP: u32 = 15_236;
const AQ40_NPC_QIRAJI_LASHER: u32 = 15_249;
const AQ40_NPC_VEKNISS_STINGER: u32 = 15_235;
const AQ40_NPC_ANUBISATH_DEFENDER: u32 = 15_277;
const AQ40_NPC_QIRAJI_SCARAB: u32 = 15_316;
const AQ40_NPC_QIRAJI_SCORPION: u32 = 15_317;
const AQ40_NPC_OURO_SCARAB: u32 = 15_718;
const AQ40_NPC_QIRAJI_MINDSLAYER: u32 = 15_246;
const AQ40_NPC_QIRAJI_SLAYER: u32 = 15_250;
const AQ40_NPC_QIRAJI_CHAMPION: u32 = 15_252;
const AQ40_NPC_ANUBISATH_WARDER: u32 = 15_311;
const AQ40_NPC_OBSIDIAN_NULLIFIER: u32 = 15_312;
const AQ40_NPC_MASTERS_EYE: u32 = 15_963;
const AQ40_NPC_CAELESTRASZ: u32 = 15_379;
const AQ40_NPC_BATTLEGUARD_SARTURA: u32 = 15_116;
const AQ40_NPC_OURO_SPAWNER: u32 = 15_957;
const AQ40_NPC_CTHUN: u32 = 15_727;

// Gameobject entries read by the transcribed methods.
const AQ40_GO_SKERAM_GATE: u32 = 180_636;
const AQ40_GO_TWINS_ENTER_DOOR: u32 = 180_634;
const AQ40_GO_TWINS_EXIT_DOOR: u32 = 180_635;
const AQ40_GO_GRASP_OF_CTHUN: u32 = 180_745;

// Stomach spells (`eStomachSpells`; `SPELL_PORT_OUT_STOMACH`
// is defined but never used in the fork: dropped).
const AQ40_SPELL_PUNT_UPWARD: u32 = 26_224;
const AQ40_SPELL_EXIT_STOMACH_KNOCKBACK: u32 = 26_230;
const AQ40_SPELL_DIGESTIVE_ACID: u32 = 26_476;
const AQ40_EXIT_KNOCKBACK_CREATURE: u32 = 15_800;
const AQ40_PUNT_CREATURE: u32 = 15_922;
const AQ40_SPELL_QUAKE: u32 = 26_093;

// C'thun whisper range endpoints (cpp 486; the six texts
// between them are only named by the range: dropped).
const AQ40_SAY_CTHUN_WHISPER_1: i32 = -1_531_033;
const AQ40_SAY_CTHUN_WHISPER_8: i32 = -1_531_040;

// C'thun whisper pacing (cpp 30-33).
const AQ40_CTHUN_WHISPER_MUTE_DURATION: u32 = 600_000;
const AQ40_CTHUN_FIRST_WHISPER: u32 = 90_000;
const AQ40_CTHUN_WHISPER_FREQ_MIN: u32 = 30_000;
const AQ40_CTHUN_WHISPER_FREQ_MAX: u32 = 60_000;

// `StomachTimers` rates (header `eStomachSpells` block).
const AQ40_STOMACH_PUNT_CAST_TIME: u32 = 3000;
const AQ40_STOMACH_ACID_REFRESH_RATE: u32 = 5000;

// Area triggers served by this script.
const AQ40_AREATRIGGER_TWIN_EMPERORS: u32 = 4047;
const AQ40_AREATRIGGER_SARTURA: u32 = 4052;
const AQ40_AREATRIGGER_STOMACH_GROUND: u32 = 4033;
const AQ40_AREATRIGGER_STOMACH_AIR: u32 = 4034;
const AQ40_AREATRIGGER_CTHUN_KNOCKBACK: u32 = 4036;

// `TEMPSUMMON_TIMED_DESPAWN` (`ObjectDefines.h:63`).
const AQ40_TEMPSUMMON_TIMED_DESPAWN: u32 = 3;
// `UNIT_NPC_FLAG_GOSSIP` (`UnitDefines.h:653`); set through
// the existing `UNIT_NPC_FLAGS` field helpers (no flag
// helper exists on `Map`).
const AQ40_UNIT_NPC_FLAG_GOSSIP: u32 = 0x01;

/// `instance_razorfen_downs` state (`m_auiEncounter` + GUID registry).
/// `GO_STATE_ACTIVE` (open).
const GO_STATE_ACTIVE: u32 = 0;
/// `GO_STATE_READY` (closed).
const GO_STATE_READY: u32 = 1;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`.
const TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;

// boss_mr_smite.cpp
const SAY_PHASE_2: i32 = 1344;
const SAY_PHASE_3: i32 = 1345;
const EQUIP_ID_AXE: u32 = 2183;
const EQUIP_ID_HAMMER: u32 = 10756;
const SPELL_NIBLE_REFLEXES: u32 = 6433;
const SPELL_SMITE_SLAM: u32 = 6435;
const SPELL_SMITE_STOMP: u32 = 6432;
const SPELL_SMITE_HAMMER: u32 = 6436;
const SPELL_THRASH: u32 = 3391;
const GO_SMITE_CHEST: u32 = 144_111;
/// `UNIT_STAND_STATE_STAND`.
const STAND_STATE_STAND: u8 = 0;
/// `UNIT_STAND_STATE_KNEEL`.
const STAND_STATE_KNEEL: u8 = 8;
/// `SHEATH_STATE_UNARMED`.
const SHEATH_UNARMED: u8 = 0;
/// `SHEATH_STATE_MELEE`.
const SHEATH_MELEE: u8 = 1;

/// Mr. Smite phase machine (`m_uiPhase` family).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmitePhase {
    Phase1,
    Phase2,
    Phase3,
    EquipNull,
    EquipStart,
    EquipProcess,
    EquipEnd,
}

/// `boss_mr_smiteAI` state.
pub(crate) struct SmiteState {
    pub phase: SmitePhase,
    pub equip_timer_ms: u32,
    pub slam_timer_ms: u32,
    pub thrash_timer_ms: u32,
    pub equiping: bool,
    pub in_spline: bool,
}

impl SmiteState {
    pub(crate) fn new() -> Self {
        Self {
            phase: SmitePhase::Phase1,
            equip_timer_ms: 0,
            slam_timer_ms: 9000,
            thrash_timer_ms: 4000,
            equiping: false,
            in_spline: false,
        }
    }
}

// ---------------------------------------------------------------------------
// CreatureAI script framework (Tier 3 Slice 2 step 3): one enum variant per
// hand-ported `CreatureAI` (`ScriptedAI`) script, bound by
// `creature_template.script_name` at AI creation (fork `GetAI` factory).
// Dispatchers on `Map` mirror the fork virtuals: `creature_script_reset`
// (ctor + evade `Reset`), `creature_script_aggro` (`Aggro`),
// `creature_script_update` (`UpdateAI`, replaces the generic combat loop —
// bodies drive victim/chase via `script_combat_drive`; melee swings are
// ticked globally, so fork `DoMeleeAttackIfReady()` transcribes to
// nothing), `creature_script_enter_evade` (`EnterEvadeMode` pre-base),
// `creature_script_just_died` / `creature_script_killed_unit`,
// `creature_script_just_summoned` (creature summoner),
// `creature_script_movement_inform` (point motion). Surfaces no ported
// script reaches yet (`DamageTaken`, `SpellHit`, `SummonedCreatureJustDied`
// creature-side, `MoveInLineOfSight` override) get dispatchers when a port
// lands, per the unmodeled-runtime rule.
// ---------------------------------------------------------------------------

/// Hand-ported `CreatureAI` state, one variant per script.
#[allow(clippy::large_enum_variant)] // one state per scripted creature
pub(crate) enum CreatureScriptAi {
    MrSmite(SmiteState),
    Herod(HerodAi),
    ScarletTrainee(ScarletTraineeAi),
    RottingMaggot(RottingMaggotAi),
    DiseasedMaggot(RottingMaggotAi),
    Anubshiah(AnubshiahAi),
    Doomrel(DoomrelAi),
    EmperorThaurissan(EmperorThaurissanAi),
    GeneralAngerforge(GeneralAngerforgeAi),
    GoroshTheDervish(GoroshTheDervishAi),
    Grizzle(GrizzleAi),
    HighInterrogatorGerstahn(HighInterrogatorGerstahnAi),
    Magmus(MagmusAi),
    MoiraBronzebeard(MoiraBronzebeardAi),
    PluggerSpazzring(PluggerSpazzringAi),
    Phalanx(PhalanxAi),
    GolemLordArgelmach(GolemLordArgelmachAi),
    Korv(KorvAi),
    Lefty(LeftyAi),
    MalgenLongspear(MalgenLongspearAi),
    MistressNagmara(MistressNagmaraAi),
    SnokhBlackspine(SnokhBlackspineAi),
    Theldren(TheldrenAi),
    VaJashni(VaJashniAi),
    Volida(VolidaAi),
    WatchmanDoomgrip(WatchmanDoomgripAi),
    Broodlord(BroodlordAi),
    Chromaggus(ChromaggusAi),
    Ebonroc(EbonrocAi),
    Firemaw(FiremawAi),
    Flamegor(FlamegorAi),
    Nefarian(NefarianAi),
    Razorgore(RazorgoreAi),
    Vaelastrasz(VaelastraszAi),
    VictorNefarius(VictorNefariusAi),
    CorruptedTotem(CorruptedTotemAi),
    DeathTalonCaptain(DeathTalonCaptainAi),
    DeathTalonSeether(DeathTalonSeetherAi),
    TriggerOrbOfCommand(TriggerOrbAi),
    BaronGeddon(BaronGeddonAi),
    Garr(GarrAi),
    Gehennas(GehennasAi),
    Golemagg(GolemaggAi),
    Lucifron(LucifronAi),
    Majordomo(MajordomoAi),
    Ragnaros(RagnarosAi),
    Shazzrah(ShazzrahAi),
    Sulfuron(SulfuronAi),
    AncientCoreHound(AncientCoreHoundAi),
    CoreHound(CoreHoundAi),
    CoreRager(CoreRagerAi),
    Firelord(FirelordAi),
    Firesworn(FireswornAi),
    Firewalker(FirewalkerAi),
    LavaSurger(LavaSurgerAi),
    Halycon(HalyconAi),
    HighlordOmokk(HighlordOmokkAi),
    OverlordWyrmthalak(OverlordWyrmthalakAi),
    ShadowVosh(ShadowVoshAi),
    TheBeast(TheBeastAi),
    WarmasterVoone(WarmasterVooneAi),
    BlackhandVeteran(BlackhandVeteranAi),
    Klinfran(KlinfranAi),
    UrokEnforcer(UrokEnforcerAi),
    UrokOgreMagus(UrokOgreMagusAi),
    BaronessAnastari(BaronessAnastariAi),
    CannonMasterWilley(CannonMasterWilleyAi),
    DathrohanBalnazzar(DathrohanBalnazzarAi),
    MagistrateBarthilas(MagistrateBarthilasAi),
    MalekiThePallid(MalekiThePallidAi),
    Nerubenkan(NerubenkanAi),
    PostmasterMalown(PostmasterMalownAi),
    RamsteinTheGorger(RamsteinTheGorgerAi),
    SilverHandBosses(SilverHandBossesAi),
    TimmyTheCruel(TimmyTheCruelAi),
    FreedSoul,
    RestlessSoul(RestlessSoulAi),
    CristalZiggurat(CristalZigguratAi),
    RatPestifere(RatPestifereAi),
    SpectralGhostlyCitizen(SpectralGhostlyCitizenAi),
    CrimsonGuardsman(CrimsonGuardsmanAi),
    Anubrekhan(AnubrekhanAi),
    Faerlina(FaerlinaAi),
    Feugen(FeugenAi),
    Gluth(GluthAi),
    Gothik(GothikAi),
    Grobbulus(GrobbulusAi),
    Heigan(HeiganAi),
    Mograine(MograineAi),
    Kelthuzad(KelthuzadAi),
    Blaumeux(BlaumeuxAi),
    Loatheb(LoathebAi),
    Maexxna(MaexxnaAi),
    Noth(NothAi),
    Patchwerk(PatchwerkAi),
    Razuvious(RazuviousAi),
    Sapphiron(SapphironAi),
    Zeliek(ZeliekAi),
    Stalagg(StalaggAi),
    Thaddius(ThaddiusAi),
    Korthazz(KorthazzAi),
    DarkTouchedWarrior(DarkTouchedWarriorAi),
    DkUnderstudy(DkUnderstudyAi),
    Cryptguard(CryptguardAi),
    EyeStalk(EyeStalkAi),
    KtGuardian(KtGuardianAi),
    KtShadowFissure(KtShadowFissureAi),
    Webwrap(WebwrapAi),
    ZombieChow(ZombieChowAi),
    NaxxGargoyle(NaxxGargoyleAi),
    NaxxPlagueSlime(NaxxPlagueSlimeAi),
    SapphironBlizzard(SapphironBlizzardAi),
    TeslaCoil(TeslaCoilAi),
    KtSoldier(KtSoldierAi),
    KtSoulweaver(KtSoulweaverAi),
    SpiritOfNaxxramas(SpiritOfNaxxramasAi),
    ToxicTunnel(ToxicTunnelAi),
    KtAbom(KtAbomAi),
    RasFrostwhisper(RasFrostwhisperAi),
    TheolenKrastinov(TheolenKrastinovAi),
    IlluciaBarov(IlluciaBarovAi),
    InstructorMalicia(InstructorMaliciaAi),
    JandiceBarov(JandiceBarovAi),
    AlexeiBarov(AlexeiBarovAi),
    LorekeeperPolkelt(LorekeeperPolkeltAi),
    TheRavenian(TheRavenianAi),
    Vectus(VectusAi),
    JandiceIllusion(JandiceIllusionAi),
    AndorhalTower,
    HighprotectorLorik(HighprotectorLorikAi),
    ScholomanceStudent(ScholomanceStudentAi),
    ScourgeCauldron,
    Arlokk(ArlokkAi),
    Gahzranka(GahzrankaAi),
    Hakkar(HakkarAi),
    Jeklik(JeklikAi),
    Jindo(JindoAi),
    Mandokir(MandokirAi),
    Marli(MarliAi),
    Renataki(RenatakiAi),
    Venoxis(VenoxisAi),
    AssistantKryll(AssistantKryllAi),
    Batrider(BatriderAi),
    BrainWashTotem(BrainWashTotemAi),
    ChainedSpirit(ChainedSpiritAi),
    Ohgan(OhganAi),
    Prowler(ProwlerAi),
    ShadeOfJindo(ShadeOfJindoAi),
    Vilebranche,
    Yenniku(YennikuAi),
    EspritVaudou,
    FilsHakkar(FilsHakkarAi),
    GuruBatRider(GuruBatRiderAi),
    GurubashiAxeThrower(GurubashiAxeThrowerAi),
    GurubashiBerserker(GurubashiBerserkerAi),
    HakkariDoctor(HakkariDoctorAi),
    JinxedVoodooPile(JinxedVoodooPileAi),
    PatsHellfireGuy(PatsHellfireGuyAi),
    WitchDoctorUnbagwa(WitchDoctorUnbagwaAi),
    ArcanistDoan(ArcanistDoanAi),
    HighInquisitorFairbanks(HighInquisitorFairbanksAi),
    HoundmasterLoksey(HoundmasterLokseyAi),
    InterrogatorVishas(InterrogatorVishasAi),
    Archaedas(ArchaedasAi),
    Ironaya(IronayaAi),
    Thermaplugg(ThermapluggAi),
    Annora(AnnoraAi),
    ArchaedasMinion(ArchaedasMinionAi),
    JadespineBasilisk(JadespineAi),
    StoneKeeper(StoneKeeperAi),
    Bartleby(BartlebyAi),
    DashelStonefist(DashelAi),
    Malfurion(MalfurionAi),
    NarmFaulk(NarmFaulkAi),
    ReginaldWindsor(WindsorAi),
    SquireRowe(RoweAi),
    CommanderFelstrom(CommanderFelstromAi),
    Demetria(DemetriaAi),
    ErisHavenfire(ErisHavenfireAi),
    ErisHavenfirePeasant(ErisHavenfirePeasantAi),
    GuardDidier(GuardDidierAi),
    HenzeFaulk(HenzeFaulkAi),
    JosephRedpath(JosephRedpathAi),
    Sylvanas(SylvanasAi),
    Obsidion(ObsidionAi),
    SirraVonindi(SirraVonindiAi),
    SlimsFriend(SlimsFriendAi),
    TwilightCorrupter(TwilightCorrupterAi),
    WatcherBlomberg(WatcherBlombergAi),
    Ayamiss(AyamissAi),
    ZaraLarva(ZaraLarvaAi),
    Buru(BuruAi),
    BuruEgg,
    Kurinnaxx(KurinnaxxAi),
    Moam(MoamAi),
    Ossirian(OssirianAi),
    GenericRandomMove(GenericRandomMoveAi),
    Sandstalker(SandstalkerAi),
    AnubisathGuardian(AnubisathGuardianAi),
    OssirianTornado,
    FleshHunter(FleshHunterAi),
    ObsidianDestroyer(ObsidianDestroyerAi),
    HiveZaraSoldier(HiveZaraSoldierAi),
    SilicateFeeder(SilicateFeederAi),
    QirajiSwarmguard(QirajiSwarmguardAi),
    QirajiGladiator(QirajiGladiatorAi),
    HiveZaraStinger(HiveZaraStingerAi),
    Tuubid(TuubidAi),
    QirajiWarrior(QirajiWarriorAi),
    SwarmguardNeedler(SwarmguardNeedlerAi),
    Huhuran(HuhuranAi),
    Skeram(SkeramAi),
    SpawnFankriss(SpawnFankrissAi),
    VeknissHatchling(VeknissHatchlingAi),
    Fankriss(FankrissAi),
    Kri(KriAi),
    Yauj(YaujAi),
    Vem(VemAi),
    Sartura(SarturaAi),
    SarturaRoyalGuard(SarturaRoyalGuardAi),
    VeknissGuardian(VeknissGuardianAi),
    Ouro(OuroAi),
    OuroSpawner(OuroSpawnerAi),
    DirtMound(DirtMoundAi),
    OuroScarab(OuroScarabAi),
    ViscidusGlob(ViscidusGlobAi),
    ViscidusTrigger(ViscidusTriggerAi),
    Viscidus(ViscidusAi),
    TwinsBug(TwinsBugAi),
    Veklor(VeklorAi),
    Veknilash(VeknilashAi),
    EyeTentacle(EyeTentacleAi),
    ClawTentacle(ClawTentacleAi),
    GiantClawTentacle(GiantClawTentacleAi),
    GiantEyeTentacle(GiantEyeTentacleAi),
    FleshTentacle(FleshTentacleAi),
    EyeOfCthun(EyeOfCthunAi),
    Cthun(CthunAi),
    QirajiMindslayer(QirajiMindslayerAi),
    AnubisathSentinel(AnubisathSentinelAi),
    KingGordok(KingGordokAi),
    Chorush(ChoRushAi),
    ImmolThar(ImmolTharAi),
    TendrisWarpwood(TendrisWarpwoodAi),
    Zevrim(ZevrimAi),
    LordHelNurath(LordHelNurathAi),
    XorothianDreadsteed(XorothianDreadsteedAi),
    ResteMana(ResteManaAi),
    ArcaneAberration(ArcaneAberrationAi),
    ResidualMontruosity(ResidualMontruosityAi),
    MizzleTheCrafty(MizzleTheCraftyAi),
    KnotThimblejack,
    GordokBrute(GordokBruteAi),
    Guards(GuardsAi),
    Kromcrush(KromcrushAi),
    PrinceTortheldrin(PrinceTortheldrinAi),
    AlzzinTheWildshaper(AlzzinTheWildshaperAi),
    AlzzinsMinion,
    Ferra(FerraAi),
    MagisterKalendris(MagisterKalendrisAi),
    Mushgog(MushgogAi),
    TheRazza(TheRazzaAi),
    SkarrTheUnbreakable(SkarrTheUnbreakableAi),
    CapturedSpriteDarter(CapturedSpriteDarterAi),
    CelebrasTheCursed(CelebrasTheCursedAi),
    Landslide(LandslideAi),
    Noxxion(NoxxionAi),
    Onyxia(OnyxiaAi),
    OnyxianWhelp,
    SergeantBly(SergeantBlyAi),
    WeegliBlastfuse(WeegliBlastfuseAi),
    WardZumrah(WardZumrahAi),
    EvolvingEctoplasm(EvolvingEctoplasmAi),
    EnragedFoulweald(EnragedFoulwealdAi),
    Maws(MawsAi),
    LazyPeon(LazyPeonAi),
    DaphneStilwell(DaphneStilwellAi),
    Piznik(PiznikAi),
    Murkdeep(MurkdeepAi),
    MagramiSpectre(MagramiSpectreAi),
    ArchmageTervosh(ArchmageTervoshAi),
    LadyJaina(LadyJainaAi),
    Emberstrife(EmberstrifeAi),
    CursedOoze(CursedOozeAi),
    TaintedOoze(TaintedOozeAi),
    Omen,
    Eranikus(EranikusAi),
    CreepingDoom,
    Colossus(ColossusAi),
    GeologistLarksbane(GeologistLarksbaneAi),
    EmissaryRomankhan(EmissaryRomankhanAi),
    Anachronos(AnachronosAi),
    HiveRegalHunterKiller(HiveRegalHunterKillerAi),
    KrugSkullSplit(KrugSkullSplitAi),
    CapturedFelwoodOoze(CapturedFelwoodOozeAi),
    PreciousDevourer(PreciousDevourerAi),
    SimoneSeductress(SimoneSeductressAi),
    SimoneInconspicuous(SimoneInconspicuousAi),
    UmiYeti,
    Polly(PollyAi),
    TwiggyFlathead(TwiggyFlatheadAi),
    MissionPossible,
    SarilusFoulborne(SarilusFoulborneAi),
    PluckyJohnson(PluckyJohnsonAi),
    GrenkaBloodscreech(GrenkaBloodscreechAi),
    Solenor(SolenorAi),
    Artorius(ArtoriusAi),
    Merok(MerokAi),
    Shai(ShaiAi),
    SpiritGuide(SpiritGuideAi),
    Etendard(EtendardAi),
    Vanndar(VanndarAi),
    Drekthar(DrektharAi),
    Balinda(BalindaAi),
    Galvangar(GalvangarAi),
    WarMaster(WarMasterAi),
    AlteracBowman(AlteracBowmanAi),
    #[allow(dead_code)] // never registered in fork
    AlteracDardosh(AlteracDardoshAi),
    Korrak(KorrakAi),
    AvWarRider(AvWarRiderAi),
    AvCommander(AvCommanderAi),
    AvDismount(AvDismountAi),
    FrostwolfShaman(FrostwolfShamanAi),
    DruidOfGrove(DruidOfGroveAi),
    AvMineNpc(AvMineNpcAi),
    AvMines(AvMinesAi),
    AvTriggerQuest,
    TrainingDummy(TrainingDummyAi),
    SummonDebug(SummonDebugAi),
    #[allow(dead_code)] // never registered in fork
    DragonEmeriss(EmerissAi),
    #[allow(dead_code)] // never registered in fork
    DragonLethon(LethonAi),
    #[allow(dead_code)] // never registered in fork
    DragonTaerar(TaerarAi),
    #[allow(dead_code)] // never registered in fork
    DragonYsondre(YsondreAi),
    DreamFog(DreamFogAi),
    SpiritShade(SpiritShadeAi),
    ShadeOfTaerar(ShadeOfTaerarAi),
    DementedDruid(DementedDruidAi),
    WateryInvader(InvaderAi),
    WhirlingInvader(InvaderAi),
    BlazingInvader(InvaderAi),
    ThunderingInvader(InvaderAi),
    JeeveeDreadsteed(JeeveeDreadsteedAi),
    ChickenCluck(ChickenCluckAi),
    Doctor(DoctorAi),
    InjuredPatient(InjuredPatientAi),
    TonkMine(TonkMineAi),
    TonkMortar(TonkMortarAi),
    SteamTonk(SteamTonkAi),
    FelhoundMinion(FelhoundMinionAi),
    BattleChicken(BattleChickenAi),
    ArcaniteDragonling(ArcaniteDragonlingAi),
    EmeraldWhelp(EmeraldWhelpAi),
    CannonballRunner,
    Cleaner(CleanerAi),
    FireworkGuy(FireworkGuyAi),
    SummonPossessed,
    RiggleBassbait(RiggleBassbaitAi),
    TargetDummy(TargetDummyAi),
    Shahram(ShahramAi),
    GoblinLandMine(GoblinLandMineAi),
    SicklyCritter(SicklyCritterAi),
    BombDispenser(BombDispenserAi),
    ExplosiveSheep(ExplosiveSheepAi),
    KweePeddlefeet,
    OozelingJubjub(OozelingJubjubAi),
    MouthOfKelthuzad(MouthAi),
    Necropolis,
    NecropolisHealth(NecropolisHealthAi),
    NecropolisProxy,
    NecropolisRelay,
    NecroticShard(NecroticShardAi),
    MinionSpawner(MinionSpawnerAi),
    CultistEngineer(CultistEngineerAi),
    ScourgeMinion(ScourgeMinionAi),
    PallidHorror(PallidHorrorAi),
    AqCollector(AqCollectorAi),
    ResonatingCrystal(ResonatingCrystalAi),
    IronforgeInfantry(InfantrymanAi),
    OrgrimmarInfantry(InfantrymanAi),
    OrgrimmarRifleman(InfantrymanAi),
    Priestess(InfantrymanAi),
    Saurfang(SaurfangAi),
    CenarionAttack(CenarionAttackAi),
    TotemGlebe,
    JeeveeScholomance(JeeveeScholomanceAi),
}

impl CreatureScriptAi {
    #[allow(clippy::too_many_lines)]
    /// Fork `GetAI` gates that pick the class by map/entry
    /// instead of the script name alone: `npc_j_eevee`
    /// (Dire Maul 429 vs Scholomance 289,
    /// `npc_j_eevee.cpp:253-261`) and
    /// `boss_dragon_of_nightmare` (entry switch,
    /// `boss_dragon_of_nightmare.cpp:208-227`; the
    /// saved-variable `UpdateEntry` permutation above the
    /// switch is not modeled). Other names fall through to
    /// [`Self::for_script`].
    pub(crate) fn for_script_gated(script_name: &str, map_id: u32, entry: u32) -> Option<Self> {
        match script_name {
            "npc_j_eevee" => match map_id {
                429 => Some(Self::JeeveeDreadsteed(JeeveeDreadsteedAi::new())),
                289 => Some(Self::JeeveeScholomance(JeeveeScholomanceAi::new())),
                _ => None,
            },
            "boss_dragon_of_nightmare" => match entry {
                14_889 => Some(Self::DragonEmeriss(EmerissAi::new())),
                14_888 => Some(Self::DragonLethon(LethonAi::new())),
                14_890 => Some(Self::DragonTaerar(TaerarAi::new())),
                14_887 => Some(Self::DragonYsondre(YsondreAi::new())),
                _ => None,
            },
            _ => Self::for_script(script_name),
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn for_script(script_name: &str) -> Option<Self> {
        match script_name {
            "boss_mr_smite" => Some(Self::MrSmite(SmiteState::new())),
            "boss_herod" => Some(Self::Herod(HerodAi::new())),
            "mob_scarlet_trainee" => Some(Self::ScarletTrainee(ScarletTraineeAi::new())),
            "mob_rotting_maggot" => Some(Self::RottingMaggot(RottingMaggotAi::new())),
            "mob_diseased_maggot" => Some(Self::DiseasedMaggot(RottingMaggotAi::new_diseased())),
            "boss_anubshiah" => Some(Self::Anubshiah(AnubshiahAi::new())),
            "boss_doomrel" => Some(Self::Doomrel(DoomrelAi::new())),
            "boss_emperor_dagran_thaurissan" => {
                Some(Self::EmperorThaurissan(EmperorThaurissanAi::new()))
            }
            "boss_general_angerforge" => Some(Self::GeneralAngerforge(GeneralAngerforgeAi::new())),
            "boss_gorosh_the_dervish" => Some(Self::GoroshTheDervish(GoroshTheDervishAi::new())),
            "boss_grizzle" => Some(Self::Grizzle(GrizzleAi::new())),
            "boss_high_interrogator_gerstahn" => Some(Self::HighInterrogatorGerstahn(
                HighInterrogatorGerstahnAi::new(),
            )),
            "boss_magmus" => Some(Self::Magmus(MagmusAi::new())),
            "boss_moira_bronzebeard" => Some(Self::MoiraBronzebeard(MoiraBronzebeardAi::new())),
            "boss_plugger_spazzring" => Some(Self::PluggerSpazzring(PluggerSpazzringAi::new())),
            "mob_phalanx" => Some(Self::Phalanx(PhalanxAi::new())),
            "npc_golem_lord_argelmach" => {
                Some(Self::GolemLordArgelmach(GolemLordArgelmachAi::new()))
            }
            "npc_korv" => Some(Self::Korv(KorvAi::new())),
            "npc_lefty" => Some(Self::Lefty(LeftyAi::new())),
            "npc_malgen_longspear" => Some(Self::MalgenLongspear(MalgenLongspearAi::new())),
            "npc_mistress_nagmara" => Some(Self::MistressNagmara(MistressNagmaraAi::new())),
            "npc_snokh_blackspine" => Some(Self::SnokhBlackspine(SnokhBlackspineAi::new())),
            "npc_theldren" => Some(Self::Theldren(TheldrenAi::new())),
            "npc_va_jashni" => Some(Self::VaJashni(VaJashniAi::new())),
            "npc_volida" => Some(Self::Volida(VolidaAi::new())),
            "npc_watchman_doomgrip" => Some(Self::WatchmanDoomgrip(WatchmanDoomgripAi::new())),
            "boss_broodlord" => Some(Self::Broodlord(BroodlordAi::new())),
            "boss_chromaggus" => Some(Self::Chromaggus(ChromaggusAi::new())),
            "boss_ebonroc" => Some(Self::Ebonroc(EbonrocAi::new())),
            "boss_firemaw" => Some(Self::Firemaw(FiremawAi::new())),
            "boss_flamegor" => Some(Self::Flamegor(FlamegorAi::new())),
            "boss_nefarian" => Some(Self::Nefarian(NefarianAi::new())),
            "boss_razorgore" => Some(Self::Razorgore(RazorgoreAi::new())),
            "boss_vaelastrasz" => Some(Self::Vaelastrasz(VaelastraszAi::new())),
            "boss_victor_nefarius" => Some(Self::VictorNefarius(VictorNefariusAi::new())),
            "npc_corrupted_totem" => Some(Self::CorruptedTotem(CorruptedTotemAi::new())),
            "npc_death_talon_Captain" => Some(Self::DeathTalonCaptain(DeathTalonCaptainAi::new())),
            "npc_death_talon_Seether" => Some(Self::DeathTalonSeether(DeathTalonSeetherAi::new())),
            "trigger_orb_of_command" => Some(Self::TriggerOrbOfCommand(TriggerOrbAi::new())),
            "boss_baron_geddon" => Some(Self::BaronGeddon(BaronGeddonAi::new())),
            "boss_garr" => Some(Self::Garr(GarrAi::new())),
            "boss_gehennas" => Some(Self::Gehennas(GehennasAi::new())),
            "boss_golemagg" => Some(Self::Golemagg(GolemaggAi::new())),
            "boss_lucifron" => Some(Self::Lucifron(LucifronAi::new())),
            "boss_majordomo" => Some(Self::Majordomo(MajordomoAi::new())),
            "boss_ragnaros" => Some(Self::Ragnaros(RagnarosAi::new())),
            "boss_shazzrah" => Some(Self::Shazzrah(ShazzrahAi::new())),
            "boss_sulfuron" => Some(Self::Sulfuron(SulfuronAi::new())),
            "mob_ancient_core_hound" => Some(Self::AncientCoreHound(AncientCoreHoundAi::new())),
            "mob_core_hound" => Some(Self::CoreHound(CoreHoundAi::new())),
            "mob_core_rager" => Some(Self::CoreRager(CoreRagerAi::new())),
            "mob_firelord" => Some(Self::Firelord(FirelordAi::new())),
            "mob_firesworn" => Some(Self::Firesworn(FireswornAi::new())),
            "mob_firewalker" => Some(Self::Firewalker(FirewalkerAi::new())),
            "mob_lava_surger" => Some(Self::LavaSurger(LavaSurgerAi::new())),
            "boss_halycon" => Some(Self::Halycon(HalyconAi::new())),
            "boss_highlord_omokk" => Some(Self::HighlordOmokk(HighlordOmokkAi::new())),
            "boss_overlord_wyrmthalak" => {
                Some(Self::OverlordWyrmthalak(OverlordWyrmthalakAi::new()))
            }
            "boss_shadow_hunter_voshgajin" => Some(Self::ShadowVosh(ShadowVoshAi::new())),
            "boss_the_beast" => Some(Self::TheBeast(TheBeastAi::new())),
            "boss_warmaster_voone" => Some(Self::WarmasterVoone(WarmasterVooneAi::new())),
            "npc_blackhand_veteran" => Some(Self::BlackhandVeteran(BlackhandVeteranAi::new())),
            "npc_klinfran" => Some(Self::Klinfran(KlinfranAi::new())),
            "npc_urok_enforcer" => Some(Self::UrokEnforcer(UrokEnforcerAi::new())),
            "npc_urok_ogre_magus" => Some(Self::UrokOgreMagus(UrokOgreMagusAi::new())),
            "boss_baroness_anastari" => Some(Self::BaronessAnastari(BaronessAnastariAi::new())),
            "boss_cannon_master_willey" => {
                Some(Self::CannonMasterWilley(CannonMasterWilleyAi::new()))
            }
            "boss_dathrohan_balnazzar" => {
                Some(Self::DathrohanBalnazzar(DathrohanBalnazzarAi::new()))
            }
            "boss_magistrate_barthilas" => {
                Some(Self::MagistrateBarthilas(MagistrateBarthilasAi::new()))
            }
            "boss_maleki_the_pallid" => Some(Self::MalekiThePallid(MalekiThePallidAi::new())),
            "boss_nerubenkan" => Some(Self::Nerubenkan(NerubenkanAi::new())),
            "boss_postmaster_malown" => Some(Self::PostmasterMalown(PostmasterMalownAi::new())),
            "boss_ramstein_the_gorger" => Some(Self::RamsteinTheGorger(RamsteinTheGorgerAi::new())),
            "boss_silver_hand_bosses" => Some(Self::SilverHandBosses(SilverHandBossesAi::new())),
            "boss_timmy_the_cruel" => Some(Self::TimmyTheCruel(TimmyTheCruelAi::new())),
            "mob_freed_soul" => Some(Self::FreedSoul),
            "mob_restless_soul" => Some(Self::RestlessSoul(RestlessSoulAi::new())),
            "mobs_cristal_zuggurat" => Some(Self::CristalZiggurat(CristalZigguratAi::new())),
            "mobs_rat_pestifere" => Some(Self::RatPestifere(RatPestifereAi::new())),
            "mobs_spectral_ghostly_citizen" => {
                Some(Self::SpectralGhostlyCitizen(SpectralGhostlyCitizenAi::new()))
            }
            "npc_crimson_guardsman" => Some(Self::CrimsonGuardsman(CrimsonGuardsmanAi::new())),
            "boss_anubrekhan" => Some(Self::Anubrekhan(AnubrekhanAi::new())),
            "boss_faerlina" => Some(Self::Faerlina(FaerlinaAi::new())),
            "boss_feugen" => Some(Self::Feugen(FeugenAi::new())),
            "boss_gluth" => Some(Self::Gluth(GluthAi::new())),
            "boss_gothik" => Some(Self::Gothik(GothikAi::new())),
            "boss_grobbulus" => Some(Self::Grobbulus(GrobbulusAi::new())),
            "boss_heigan" => Some(Self::Heigan(HeiganAi::new())),
            "boss_highlord_mograine" => Some(Self::Mograine(MograineAi::new())),
            "boss_kelthuzad" => Some(Self::Kelthuzad(KelthuzadAi::new())),
            "boss_lady_blaumeux" => Some(Self::Blaumeux(BlaumeuxAi::new())),
            "boss_loatheb" => Some(Self::Loatheb(LoathebAi::new())),
            "boss_maexxna" => Some(Self::Maexxna(MaexxnaAi::new())),
            "boss_noth" => Some(Self::Noth(NothAi::new())),
            "boss_patchwerk" => Some(Self::Patchwerk(PatchwerkAi::new())),
            "boss_razuvious" => Some(Self::Razuvious(RazuviousAi::new())),
            "boss_sapphiron" => Some(Self::Sapphiron(SapphironAi::new())),
            "boss_sir_zeliek" => Some(Self::Zeliek(ZeliekAi::new())),
            "boss_stalagg" => Some(Self::Stalagg(StalaggAi::new())),
            "boss_thaddius" => Some(Self::Thaddius(ThaddiusAi::new())),
            "boss_thane_korthazz" => Some(Self::Korthazz(KorthazzAi::new())),
            "dark_touched_warriorAI" => Some(Self::DarkTouchedWarrior(DarkTouchedWarriorAi::new())),
            "deathknight_understudy_ai" => Some(Self::DkUnderstudy(DkUnderstudyAi::new())),
            "mob_cryptguards" => Some(Self::Cryptguard(CryptguardAi::new())),
            "mob_eye_stalk" => Some(Self::EyeStalk(EyeStalkAi::new())),
            "mob_guardian_icecrownAI" => Some(Self::KtGuardian(KtGuardianAi::new())),
            "mob_shadow_fissure" => Some(Self::KtShadowFissure(KtShadowFissureAi::new())),
            "mob_webwrap" => Some(Self::Webwrap(WebwrapAi::new())),
            "mob_zombie_chow" => Some(Self::ZombieChow(ZombieChowAi::new())),
            "naxxramas_gargoyle_ai" => Some(Self::NaxxGargoyle(NaxxGargoyleAi::new())),
            "naxxramas_plague_slime_ai" => Some(Self::NaxxPlagueSlime(NaxxPlagueSlimeAi::new())),
            "npc_sapphiron_blizzard" => Some(Self::SapphironBlizzard(SapphironBlizzardAi::new())),
            "npc_tesla_coil" => Some(Self::TeslaCoil(TeslaCoilAi::new())),
            "soldier_frozen_wastes_ai" => Some(Self::KtSoldier(KtSoldierAi::new())),
            "soul_weaver_ai" => Some(Self::KtSoulweaver(KtSoulweaverAi::new())),
            "spirit_of_naxxramas_ai" => Some(Self::SpiritOfNaxxramas(SpiritOfNaxxramasAi::new())),
            "toxic_tunnel_ai" => Some(Self::ToxicTunnel(ToxicTunnelAi::new())),
            "unstoppable_abomination_ai" => Some(Self::KtAbom(KtAbomAi::new())),
            "boss_boss_ras_frostwhisper" => Some(Self::RasFrostwhisper(RasFrostwhisperAi::new())),
            "boss_doctor_theolen_krastinov" => {
                Some(Self::TheolenKrastinov(TheolenKrastinovAi::new()))
            }
            "boss_illucia_barov" => Some(Self::IlluciaBarov(IlluciaBarovAi::new())),
            "boss_instructor_malicia" => Some(Self::InstructorMalicia(InstructorMaliciaAi::new())),
            "boss_jandice_barov" => Some(Self::JandiceBarov(JandiceBarovAi::new())),
            "boss_lord_alexei_barov" => Some(Self::AlexeiBarov(AlexeiBarovAi::new())),
            "boss_lorekeeper_polkelt" => Some(Self::LorekeeperPolkelt(LorekeeperPolkeltAi::new())),
            "boss_the_ravenian" => Some(Self::TheRavenian(TheRavenianAi::new())),
            "boss_vectus" => Some(Self::Vectus(VectusAi::new())),
            "mob_illusionofjandicebarov" => Some(Self::JandiceIllusion(JandiceIllusionAi::new())),
            "npc_andorhal_tower" => Some(Self::AndorhalTower),
            "npc_highprotectorlorik" => Some(Self::HighprotectorLorik(HighprotectorLorikAi::new())),
            "npc_scholomance_student" => {
                Some(Self::ScholomanceStudent(ScholomanceStudentAi::new()))
            }
            "npc_the_scourge_cauldron" => Some(Self::ScourgeCauldron),
            "boss_arlokk" => Some(Self::Arlokk(ArlokkAi::new())),
            "boss_gahzranka" => Some(Self::Gahzranka(GahzrankaAi::new())),
            "boss_hakkar" => Some(Self::Hakkar(HakkarAi::new())),
            "boss_jeklik" => Some(Self::Jeklik(JeklikAi::new())),
            "boss_jindo" => Some(Self::Jindo(JindoAi::new())),
            "boss_mandokir" => Some(Self::Mandokir(MandokirAi::new())),
            "boss_marli" => Some(Self::Marli(MarliAi::new())),
            "boss_renataki" => Some(Self::Renataki(RenatakiAi::new())),
            "boss_venoxis" => Some(Self::Venoxis(VenoxisAi::new())),
            "mob_assistant_kryll" => Some(Self::AssistantKryll(AssistantKryllAi::new())),
            "mob_batrider" => Some(Self::Batrider(BatriderAi::new())),
            "mob_brain_wash" => Some(Self::BrainWashTotem(BrainWashTotemAi::new())),
            "mob_chained_spirit" => Some(Self::ChainedSpirit(ChainedSpiritAi::new())),
            "mob_ohgan" => Some(Self::Ohgan(OhganAi::new())),
            "mob_prowler" => Some(Self::Prowler(ProwlerAi::new())),
            "mob_shade_of_jindo" => Some(Self::ShadeOfJindo(ShadeOfJindoAi::new())),
            "mob_vilebranche" => Some(Self::Vilebranche),
            "mob_yenniku" => Some(Self::Yenniku(YennikuAi::new())),
            "npc_esprit_vaudou" => Some(Self::EspritVaudou),
            "npc_fils_hakkar" => Some(Self::FilsHakkar(FilsHakkarAi::new())),
            "npc_guru_bat_rider" => Some(Self::GuruBatRider(GuruBatRiderAi::new())),
            "npc_gurubashi_axethrower" => {
                Some(Self::GurubashiAxeThrower(GurubashiAxeThrowerAi::new()))
            }
            "npc_gurubashi_berserker" => {
                Some(Self::GurubashiBerserker(GurubashiBerserkerAi::new()))
            }
            "npc_hakkari_doctor" => Some(Self::HakkariDoctor(HakkariDoctorAi::new())),
            "npc_jinxed_voodoo_pile" => Some(Self::JinxedVoodooPile(JinxedVoodooPileAi::new())),
            "npc_pats_hellfire_guy" => Some(Self::PatsHellfireGuy(PatsHellfireGuyAi::new())),
            "npc_witch_doctor_unbagwa" => {
                Some(Self::WitchDoctorUnbagwa(WitchDoctorUnbagwaAi::new()))
            }
            "boss_arcanist_doan" => Some(Self::ArcanistDoan(ArcanistDoanAi::new())),
            "boss_high_inquisitor_fairbanks" => Some(Self::HighInquisitorFairbanks(
                HighInquisitorFairbanksAi::new(),
            )),
            "boss_houndmaster_loksey" => Some(Self::HoundmasterLoksey(HoundmasterLokseyAi::new())),
            "boss_interrogator_vishas" => {
                Some(Self::InterrogatorVishas(InterrogatorVishasAi::new()))
            }
            "boss_archaedas" => Some(Self::Archaedas(ArchaedasAi::new())),
            "boss_ironaya" => Some(Self::Ironaya(IronayaAi::new())),
            "boss_thermaplugg" => Some(Self::Thermaplugg(ThermapluggAi::new())),
            "mob_annora" => Some(Self::Annora(AnnoraAi::new())),
            "mob_archaedas_minions" => Some(Self::ArchaedasMinion(ArchaedasMinionAi::new())),
            "mob_jadespine_basilisk" => Some(Self::JadespineBasilisk(JadespineAi::new())),
            "mob_stone_keeper" => Some(Self::StoneKeeper(StoneKeeperAi::new())),
            "npc_bartleby" => Some(Self::Bartleby(BartlebyAi::new())),
            "npc_dashel_stonefist" => Some(Self::DashelStonefist(DashelAi::new())),
            "npc_malfurion_stormrage" => Some(Self::Malfurion(MalfurionAi::new())),
            "npc_narm_faulk" => Some(Self::NarmFaulk(NarmFaulkAi::new())),
            "npc_reginald_windsor" => Some(Self::ReginaldWindsor(WindsorAi::new())),
            "npc_squire_rowe" => Some(Self::SquireRowe(RoweAi::new())),
            "commander_felstrom" => Some(Self::CommanderFelstrom(CommanderFelstromAi::new())),
            "npc_demetria" => Some(Self::Demetria(DemetriaAi::new())),
            "npc_eris_havenfire" => Some(Self::ErisHavenfire(ErisHavenfireAi::new())),
            "npc_eris_havenfire_peasant" => {
                Some(Self::ErisHavenfirePeasant(ErisHavenfirePeasantAi::new()))
            }
            "npc_guard_didier" => Some(Self::GuardDidier(GuardDidierAi::new())),
            "npc_henze_faulk" => Some(Self::HenzeFaulk(HenzeFaulkAi::new())),
            "npc_joseph_redpath" => Some(Self::JosephRedpath(JosephRedpathAi::new())),
            "npc_lady_sylvanas_windrunner" => Some(Self::Sylvanas(SylvanasAi::new())),
            "npc_obsidion" => Some(Self::Obsidion(ObsidionAi::new())),
            "npc_sirra_vonindi" => Some(Self::SirraVonindi(SirraVonindiAi::new())),
            "npc_slims_friend" => Some(Self::SlimsFriend(SlimsFriendAi::new())),
            "npc_twilight_corrupter" => Some(Self::TwilightCorrupter(TwilightCorrupterAi::new())),
            "watcher_blomberg" => Some(Self::WatcherBlomberg(WatcherBlombergAi::new())),
            "boss_ayamiss" => Some(Self::Ayamiss(AyamissAi::new())),
            "mob_zara_larva" => Some(Self::ZaraLarva(ZaraLarvaAi::new())),
            "boss_buru" => Some(Self::Buru(BuruAi::new())),
            "mob_buru_egg" => Some(Self::BuruEgg),
            "boss_kurinnaxx" => Some(Self::Kurinnaxx(KurinnaxxAi::new())),
            "boss_moam" => Some(Self::Moam(MoamAi::new())),
            "boss_ossirian" => Some(Self::Ossirian(OssirianAi::new())),
            "generic_random_move" => Some(Self::GenericRandomMove(GenericRandomMoveAi::new())),
            "npc_sandstalker" => Some(Self::Sandstalker(SandstalkerAi::new())),
            "mob_anubisath_guardian" => Some(Self::AnubisathGuardian(AnubisathGuardianAi::new())),
            "mob_tornado_ossirian" => Some(Self::OssirianTornado),
            "mob_flesh_hunter" => Some(Self::FleshHunter(FleshHunterAi::new())),
            "mob_obsidian_destroyer" => Some(Self::ObsidianDestroyer(ObsidianDestroyerAi::new())),
            "mob_hive_zara_soldier" => Some(Self::HiveZaraSoldier(HiveZaraSoldierAi::new())),
            "mob_silicate_feeder" => Some(Self::SilicateFeeder(SilicateFeederAi::new())),
            "mob_qiraji_swarmguard" => Some(Self::QirajiSwarmguard(QirajiSwarmguardAi::new())),
            "mob_qiraji_gladiator" => Some(Self::QirajiGladiator(QirajiGladiatorAi::new())),
            "mob_hive_zara_stinger" => Some(Self::HiveZaraStinger(HiveZaraStingerAi::new())),
            "boss_tuubid" => Some(Self::Tuubid(TuubidAi::new())),
            "mob_qiraji_warrior" => Some(Self::QirajiWarrior(QirajiWarriorAi::new())),
            "mob_swarmguard_needler" => Some(Self::SwarmguardNeedler(SwarmguardNeedlerAi::new())),
            "boss_huhuran" => Some(Self::Huhuran(HuhuranAi::new())),
            "boss_skeram" => Some(Self::Skeram(SkeramAi::new())),
            "creature_spawn_fankriss" => Some(Self::SpawnFankriss(SpawnFankrissAi::new())),
            "creature_vekniss_hatchling" => Some(Self::VeknissHatchling(VeknissHatchlingAi::new())),
            "boss_fankriss" => Some(Self::Fankriss(FankrissAi::new())),
            "boss_kri" => Some(Self::Kri(KriAi::new())),
            "boss_yauj" => Some(Self::Yauj(YaujAi::new())),
            "boss_vem" => Some(Self::Vem(VemAi::new())),
            "boss_sartura" => Some(Self::Sartura(SarturaAi::new())),
            "mob_sartura_royal_guard" => Some(Self::SarturaRoyalGuard(SarturaRoyalGuardAi::new())),
            "mob_vekniss_guardian" => Some(Self::VeknissGuardian(VeknissGuardianAi::new())),
            "boss_ouro" => Some(Self::Ouro(OuroAi::new())),
            "npc_ouro_spawner" => Some(Self::OuroSpawner(OuroSpawnerAi::new())),
            "npc_dirt_mound" => Some(Self::DirtMound(DirtMoundAi::new())),
            "npc_ouro_scarab" => Some(Self::OuroScarab(OuroScarabAi::new())),
            "mob_viscidus_glob" => Some(Self::ViscidusGlob(ViscidusGlobAi::new())),
            "mob_viscidus_trigger" => Some(Self::ViscidusTrigger(ViscidusTriggerAi::new())),
            "boss_viscidus" => Some(Self::Viscidus(ViscidusAi::new())),
            "mob_twins_bug" => Some(Self::TwinsBug(TwinsBugAi::new())),
            "boss_veklor" => Some(Self::Veklor(VeklorAi::new())),
            "boss_veknilash" => Some(Self::Veknilash(VeknilashAi::new())),
            "mob_eye_tentacle" => Some(Self::EyeTentacle(EyeTentacleAi::new())),
            "mob_claw_tentacle" => Some(Self::ClawTentacle(ClawTentacleAi::new())),
            "mob_giant_claw_tentacle" => Some(Self::GiantClawTentacle(GiantClawTentacleAi::new())),
            "mob_giant_eye_tentacle" => Some(Self::GiantEyeTentacle(GiantEyeTentacleAi::new())),
            "mob_giant_flesh_tentacle" => Some(Self::FleshTentacle(FleshTentacleAi::new())),
            "boss_eye_of_cthun" => Some(Self::EyeOfCthun(EyeOfCthunAi::new())),
            "boss_cthun" => Some(Self::Cthun(CthunAi::new())),
            "mob_qiraji_mindslayer" => Some(Self::QirajiMindslayer(QirajiMindslayerAi::new())),
            "mob_anubisath_sentinel" => Some(Self::AnubisathSentinel(AnubisathSentinelAi::new())),
            "boss_king_gordok" => Some(Self::KingGordok(KingGordokAi::new())),
            "boss_chorush" => Some(Self::Chorush(ChoRushAi::new())),
            "boss_immol_thar" => Some(Self::ImmolThar(ImmolTharAi::new())),
            "boss_tendris_warpwood" => Some(Self::TendrisWarpwood(TendrisWarpwoodAi::new())),
            "boss_zevrim" => Some(Self::Zevrim(ZevrimAi::new())),
            "boss_lord_hel_nurath" => Some(Self::LordHelNurath(LordHelNurathAi::new())),
            "boss_xorothian_dreadsteed" => {
                Some(Self::XorothianDreadsteed(XorothianDreadsteedAi::new()))
            }
            "npc_reste_mana" => Some(Self::ResteMana(ResteManaAi::new())),
            "npc_arcane_aberration" => Some(Self::ArcaneAberration(ArcaneAberrationAi::new())),
            "npc_residual_montruosity" => {
                Some(Self::ResidualMontruosity(ResidualMontruosityAi::new()))
            }
            "npc_mizzle_the_crafty" => Some(Self::MizzleTheCrafty(MizzleTheCraftyAi::new())),
            "npc_knot_thimblejack" => Some(Self::KnotThimblejack),
            "npc_gordok_brute" => Some(Self::GordokBrute(GordokBruteAi::new())),
            "boss_guards" => Some(Self::Guards(GuardsAi::new())),
            "boss_kromcrush" => Some(Self::Kromcrush(KromcrushAi::new())),
            "boss_prince_tortheldrin" => Some(Self::PrinceTortheldrin(PrinceTortheldrinAi::new())),
            "boss_alzzin_the_wildshaper" => {
                Some(Self::AlzzinTheWildshaper(AlzzinTheWildshaperAi::new()))
            }
            "npc_alzzins_minion" => Some(Self::AlzzinsMinion),
            "boss_ferra" => Some(Self::Ferra(FerraAi::new())),
            "boss_magister_kalendris" => Some(Self::MagisterKalendris(MagisterKalendrisAi::new())),
            "boss_mushgog" => Some(Self::Mushgog(MushgogAi::new())),
            "boss_therazza" => Some(Self::TheRazza(TheRazzaAi::new())),
            "boss_skarrtheunbreakable" => {
                Some(Self::SkarrTheUnbreakable(SkarrTheUnbreakableAi::new()))
            }
            "npc_captured_sprite_darter" => {
                Some(Self::CapturedSpriteDarter(CapturedSpriteDarterAi::new()))
            }
            "celebras_the_cursed" => Some(Self::CelebrasTheCursed(CelebrasTheCursedAi::new())),
            "boss_landslide" => Some(Self::Landslide(LandslideAi::new())),
            "boss_noxxion" => Some(Self::Noxxion(NoxxionAi::new())),
            "boss_onyxia" => Some(Self::Onyxia(OnyxiaAi::new())),
            "npc_onyxian_whelp" => Some(Self::OnyxianWhelp),
            "npc_sergeant_bly" => Some(Self::SergeantBly(SergeantBlyAi::new())),
            "npc_weegli_blastfuse" => Some(Self::WeegliBlastfuse(WeegliBlastfuseAi::new())),
            "ward_zumrah" => Some(Self::WardZumrah(WardZumrahAi::new())),
            "npc_evolving_ectoplasm" => Some(Self::EvolvingEctoplasm(EvolvingEctoplasmAi::new())),
            "npc_enraged_foulweald" => Some(Self::EnragedFoulweald(EnragedFoulwealdAi::new())),
            "mob_maws" => Some(Self::Maws(MawsAi::new())),
            "LazyPeons" => Some(Self::LazyPeon(LazyPeonAi::new())),
            "npc_daphne_stilwell" => Some(Self::DaphneStilwell(DaphneStilwellAi::new())),
            "npc_piznik" => Some(Self::Piznik(PiznikAi::new())),
            "npc_murkdeep" => Some(Self::Murkdeep(MurkdeepAi::new())),
            "npc_magrami_spetre" => Some(Self::MagramiSpectre(MagramiSpectreAi::new())),
            "npc_archmage_tervosh" => Some(Self::ArchmageTervosh(ArchmageTervoshAi::new())),
            "npc_lady_jaina_proudmoore" => Some(Self::LadyJaina(LadyJainaAi::new())),
            "npc_emberstrife" => Some(Self::Emberstrife(EmberstrifeAi::new())),
            "npc_cursed_ooze" => Some(Self::CursedOoze(CursedOozeAi::new())),
            "npc_tainted_ooze" => Some(Self::TaintedOoze(TaintedOozeAi::new())),
            "boss_omen" => Some(Self::Omen),
            "boss_eranikus" => Some(Self::Eranikus(EranikusAi::new())),
            "npc_creeping_doom" => Some(Self::CreepingDoom),
            "npc_colossus" => Some(Self::Colossus(ColossusAi::new())),
            "npc_Geologist_Larksbane" => {
                Some(Self::GeologistLarksbane(GeologistLarksbaneAi::new()))
            }
            "npc_Emissary_Romankhan" => Some(Self::EmissaryRomankhan(EmissaryRomankhanAi::new())),
            "npc_anachronos_the_ancient" => Some(Self::Anachronos(AnachronosAi::new())),
            "mob_HiveRegal_HunterKiller" => {
                Some(Self::HiveRegalHunterKiller(HiveRegalHunterKillerAi::new()))
            }
            "npc_Krug_SkullSplit" => Some(Self::KrugSkullSplit(KrugSkullSplitAi::new())),
            "mob_captured_felwood_ooze" => {
                Some(Self::CapturedFelwoodOoze(CapturedFelwoodOozeAi::new()))
            }
            "npc_precious_the_devourer" => Some(Self::PreciousDevourer(PreciousDevourerAi::new())),
            "npc_simone_seductress" => Some(Self::SimoneSeductress(SimoneSeductressAi::new())),
            "npc_simone_the_inconspicuous" => {
                Some(Self::SimoneInconspicuous(SimoneInconspicuousAi::new()))
            }
            "npc_umi_yeti" => Some(Self::UmiYeti),
            "npc_polly" => Some(Self::Polly(PollyAi::new())),
            "npc_twiggy_flathead" => Some(Self::TwiggyFlathead(TwiggyFlatheadAi::new())),
            "npc_mission_possible_but_not_probable" => Some(Self::MissionPossible),
            "npc_sarilus_foulborne" => Some(Self::SarilusFoulborne(SarilusFoulborneAi::new())),
            "npc_plucky_johnson" => Some(Self::PluckyJohnson(PluckyJohnsonAi::new())),
            "npc_grenka_bloodscreech" => {
                Some(Self::GrenkaBloodscreech(GrenkaBloodscreechAi::new()))
            }
            "npc_solenor" => Some(Self::Solenor(SolenorAi::new())),
            "npc_artorius" => Some(Self::Artorius(ArtoriusAi::new())),
            "npc_Merok" => Some(Self::Merok(MerokAi::new())),
            "npc_Shai" => Some(Self::Shai(ShaiAi::new())),
            "npc_spirit_guide" => Some(Self::SpiritGuide(SpiritGuideAi::new())),
            "npc_etendard" => Some(Self::Etendard(EtendardAi::new())),
            "npc_Vanndar" => Some(Self::Vanndar(VanndarAi::new())),
            "npc_DrekThar" => Some(Self::Drekthar(DrektharAi::new())),
            "npc_Balinda" => Some(Self::Balinda(BalindaAi::new())),
            "npc_Galvangar" => Some(Self::Galvangar(GalvangarAi::new())),
            "npc_WarMaster" => Some(Self::WarMaster(WarMasterAi::new())),
            "npc_AlteracBowman" => Some(Self::AlteracBowman(AlteracBowmanAi::new())),
            "npc_korrak_the_bloodrager" => Some(Self::Korrak(KorrakAi::new())),
            "av_warrider" => Some(Self::AvWarRider(AvWarRiderAi::new())),
            "AV_commander" => Some(Self::AvCommander(AvCommanderAi::new())),
            "AV_dismount" => Some(Self::AvDismount(AvDismountAi::new())),
            "npc_frostwolf_shaman" => Some(Self::FrostwolfShaman(FrostwolfShamanAi::new())),
            "npc_druid_of_the_grove" => Some(Self::DruidOfGrove(DruidOfGroveAi::new())),
            "AV_landmine" => Some(Self::AvMineNpc(AvMineNpcAi::new())),
            "AV_mines" => Some(Self::AvMines(AvMinesAi::new())),
            "npc_av_trigger_for_quest" => Some(Self::AvTriggerQuest),
            "custom_npc_training_dummy" => Some(Self::TrainingDummy(TrainingDummyAi::new())),
            "custom_npc_summon_debugAI" => Some(Self::SummonDebug(SummonDebugAi::new())),
            "npc_dream_fog" => Some(Self::DreamFog(DreamFogAi::new())),
            "npc_spirit_shade" => Some(Self::SpiritShade(SpiritShadeAi::new())),
            "npc_shade_of_taerar" => Some(Self::ShadeOfTaerar(ShadeOfTaerarAi::new())),
            "npc_demented_druid" => Some(Self::DementedDruid(DementedDruidAi::new())),
            "npc_watery_invader" => Some(Self::WateryInvader(InvaderAi::new_water())),
            "npc_whirling_invader" => Some(Self::WhirlingInvader(InvaderAi::new_air())),
            "npc_blazing_invader" => Some(Self::BlazingInvader(InvaderAi::new_fire())),
            "npc_thundering_invader" => Some(Self::ThunderingInvader(InvaderAi::new_earth())),
            "npc_chicken_cluck" => Some(Self::ChickenCluck(ChickenCluckAi::new())),
            "npc_doctor" => Some(Self::Doctor(DoctorAi::new())),
            "npc_injured_patient" => Some(Self::InjuredPatient(InjuredPatientAi::new())),
            "npc_tonk_mine" => Some(Self::TonkMine(TonkMineAi::new())),
            "npc_tonk_mortar" => Some(Self::TonkMortar(TonkMortarAi::new())),
            "npc_steam_tonk" => Some(Self::SteamTonk(SteamTonkAi::new())),
            "npc_felhound_minion" => Some(Self::FelhoundMinion(FelhoundMinionAi::new())),
            "npc_gnomish_battle_chicken" => Some(Self::BattleChicken(BattleChickenAi::new())),
            "npc_arcanite_dragonling" => {
                Some(Self::ArcaniteDragonling(ArcaniteDragonlingAi::new()))
            }
            "npc_emerald_dragon_whelp" => Some(Self::EmeraldWhelp(EmeraldWhelpAi::new())),
            "npc_cannonball_runner" => Some(Self::CannonballRunner),
            "npc_the_cleaner" => Some(Self::Cleaner(CleanerAi::new())),
            "npc_pats_firework_guy" => Some(Self::FireworkGuy(FireworkGuyAi::new())),
            "npc_summon_possessed" => Some(Self::SummonPossessed),
            "npc_riggle_bassbait" => Some(Self::RiggleBassbait(RiggleBassbaitAi::new())),
            "npc_target_dummy" => Some(Self::TargetDummy(TargetDummyAi::new())),
            "npc_shahram" => Some(Self::Shahram(ShahramAi::new())),
            "npc_goblin_land_mine" => Some(Self::GoblinLandMine(GoblinLandMineAi::new())),
            "npc_sickly_critter" => Some(Self::SicklyCritter(SicklyCritterAi::new())),
            "npc_goblin_bomb_dispenser" => Some(Self::BombDispenser(BombDispenserAi::new())),
            "npc_explosive_sheep" => Some(Self::ExplosiveSheep(ExplosiveSheepAi::new())),
            "npc_kwee_peddlefeet" => Some(Self::KweePeddlefeet),
            "npc_oozeling_jubjub" => Some(Self::OozelingJubjub(OozelingJubjubAi::new())),
            "scourge_invasion_mouth" => Some(Self::MouthOfKelthuzad(MouthAi::new())),
            "scourge_invasion_necropolis" => Some(Self::Necropolis),
            "scourge_invasion_necropolis_health" => {
                Some(Self::NecropolisHealth(NecropolisHealthAi::new()))
            }
            "scourge_invasion_necropolis_proxy" => Some(Self::NecropolisProxy),
            "scourge_invasion_necropolis_relay" => Some(Self::NecropolisRelay),
            "scourge_invasion_necrotic_shard" => Some(Self::NecroticShard(NecroticShardAi::new())),
            "scourge_invasion_minion_spawner" => Some(Self::MinionSpawner(MinionSpawnerAi::new())),
            "scourge_invasion_cultist_engineer" => {
                Some(Self::CultistEngineer(CultistEngineerAi::new()))
            }
            "scourge_invasion_minion" => Some(Self::ScourgeMinion(ScourgeMinionAi::new())),
            "npc_pallid_horror" => Some(Self::PallidHorror(PallidHorrorAi::new())),
            "npc_AQwar_collector" => Some(Self::AqCollector(AqCollectorAi::new())),
            "npc_resonating_Crystal" => Some(Self::ResonatingCrystal(ResonatingCrystalAi::new())),
            "npc_ironforge_infantry" => {
                Some(Self::IronforgeInfantry(InfantrymanAi::new_ironforge()))
            }
            "npc_orgrimmar_infantry" => {
                Some(Self::OrgrimmarInfantry(InfantrymanAi::new_orgrimmar()))
            }
            "npc_orgrimmar_rifleman" => {
                Some(Self::OrgrimmarRifleman(InfantrymanAi::new_rifleman()))
            }
            "npc_priestess" => Some(Self::Priestess(InfantrymanAi::new_priestess())),
            "npc_aqwar_saurfang" => Some(Self::Saurfang(SaurfangAi::new())),
            "npc_aqwar_ch_attack" => Some(Self::CenarionAttack(CenarionAttackAi::new())),
            "TotemGlebe" => Some(Self::TotemGlebe),
            _ => None,
        }
    }
}

// ---- custom_creatures.cpp: training dummy / summon debug have no enums ----

const SUMMON_DEBUG_NPC_ENTRY: u32 = 12_458;
const SUMMON_DEBUG_TEMPSUMMON_MANUAL: u32 = 8;

// ===== `impl Map`: one `impl Map` block, accessors + hooks =====

// ===== integrator notes (mirror `unresolved` in the child result) =====
// NOTE-1 (dispatchers): add `CreatureScriptAi` variants + `for_script` arms +
//   `ai.rs` per-struct accessors + `creature_script_*` arms for every hook above.
//   `summoned_creature_despawn` for PallidHorror is a listed hook. NO-DISPATCHER-YET
//   (transcribed, flagged): `spirit_guide_corpse_removed/get_data`,
//   `mouth_on_script_event`, `chicken_on_combat_stop/receive_emote`,
//   `firework_is_usable` (bind helper), `doctor_begin_event` (quest entry),
//   `kwee_set_variables/reset_variables/on_remove_from_world/receive_emote`,
//   `necrotic_shard_healed_by`, `cultist_engineer_on_script_event`,
//   `scourge_minion_on_script_event`, `pallid_horror_on_remove_from_world`,
//   `jeevee_dreadsteed_set_player/shout_freedom`,
//   `aq_collector_objective_quest_done` (quest helper).
// NOTE-2 (escort framework, NOT transcribed): battleground_alterac.cpp
//   `AV_NpcEventTroopsAI` (1534+, escort+healer escort), `AV_NpcEventAI` (1761+),
//   `AV_npc_troops_chief_EventAI` (3061+, escort commander), `av_world_boss_baseai`
//   (3304+) + `AV_NpcEventWorldBoss_A/H_AI`. npcs_special.cpp has no escort classes
//   (all 23 GetAI classes there are transcribed).
// NOTE-3 (other kinds, census only): battleground.cpp GO `go_spirit_guide_banner`;
//   alterac GO `AV_beacon`, `AV_landmine` (GO), spell `AV_landmine` (spell);
//   custom gossip-only (5): teleport/enchant/professions/premade-gear/premade-spec;
//   dragons GO `go_putrid_shroom` + spell `spell_dream_fog`; elemental GO
//   `go_elemental_invasion_rift_*` x4; jeevee gossip `npc_j_eevee`; npcs_special
//   quest/gossip (NOTE-10, no areatrigger); scourge GO `go_necropolis_*`/
//   `go_summoner_shield`/`go_necrotic_shard_circle` + gossip `npc_argent_emissary`;
//   wareffort gossip + QuestComplete `npc_AQwar_collector` handlers.
// NOTE-4 (bind-time entry/template reads): Etendard `auto_repeat_spell`
//   (spells[0]), AvDismount `mount_id` mapping (dropped field, see struct doc),
//   AvMines `original_entry`, Doctor `is_alliance` (12939), TargetDummy
//   `spawn_effect`/`passive_spell` (2673/2674/12426), ResonatingCrystal
//   `whisper_spell` (zone), Mouth yell schedule, Firework `IsUsable(entry)`,
//   Kwee event/flag setup, Mouth ctor schedule — `for_script`/`ensure_ai` must run
//   these after construction (field defaults noted per struct).
// NOTE-5 (motion/unit presents): Bowman/Etendard/TonkMine/LandMine combat-movement
//   + MLOS arming, Necropolis active/visibility, DreamFog react state, Jeevee/Dreadsteed
//   walk, Saurfang faction 777, TargetDummy motion clear/idle, Cleaner corpse delay,
//   Patient/Doctor/Sickly/Kwee/Chicken flag+stand+health+questgiver writes,
//   Shaman/Druid/WarRider/Rider mount+fly+walk+channel, Jubjub/Jeevee facing,
//   Shahram level stats/spawning flag, Omen `InitStatsForLevel` n/a.
// NOTE-6 (world state): TrainingDummy 10s clock, Riggle day-reset, Kwee/collector/
//   scourge/invader `VAR_*` saved vars, Mouth/game-event + weather, WarEffort
//   `GAME_EVENT_*` (15/23/24/27-66/110-115/...) + worldstates + `GroupEventHappens`.
// NOTE-7 (tables): `TEXTEMOTE_*` ids, `EMOTE_STATE_*` (infantry/saurfang), `EMOTE_ONESHOT_*`
//   (jeevee/scholomance), `UNIT_FLAG_*`/`UNIT_NPC_FLAGS_*`/`UNIT_FIELD_BYTES_*`,
//   `PLAYER_FLAGS`, `FACTION_*` (12/55/80/875/31/35/777), `VISIBILITY_*`, GO loot states.
// NOTE-8 (cast flags): `CF_TRIGGERED`/`CF_AURA_NOT_PRESENT`/`CF_FORCE_CAST`/
//   `CF_INTERRUPT_PREVIOUS` dropped at every marked site (base drakes, spirit guide,
//   shamans, druids, invaders, shahram, chicken, mine, firework, scarabs).
// NOTE-9 (base classes): `ScriptedPetAI` (dream fog, shade, felhounds, chicken,
//   dragonling, whelp, runner, shahram, dispenser, sheep, jubjub), `TotemAI` (glebe),
//   `CritterAI` (chicken, sickly), `NullCreatureAI` (etendard) have no Rust equivalents;
//   pet follow/attack-owner-owner-victim arms are NEEDS.
// NOTE-10 (quest/gossip census, handlers stay fork-side): triage QuestAccept
//   (doctor), chicken emote-quest, riggle QuestRewarded, kwee GossipHello +
//   QuestRewarded, res_fixer GossipHello/Select, jeevee GossipHello, collector
//   GossipHello + QuestComplete, argent-emissary gossip.
// NOTE-11 (jeevee map gate): `GetAI_npc_j_eevee` picks dreadsteed (map 429) vs
//   scholomance (map 289); needs the map-id read at bind (same helper as NOTE-4).
// NOTE-12 (shared const reuse): Warmaster enrage reuses `TIMMY_SPELL_ENRAGE` (8599)
//   from content.rs instead of redefining.
// NOTE-13 (unregistered): `npc_AlteracDardosh` registration is commented out
//   (4971-4976); skip its `for_script` arm.
// NOTE-14 (EnterCombat): saurfang overrides `EnterCombat`, transcribed as `aggro`.

const CATFIG_SPELL_SUMMON_GHOST_SABER: u32 = 5_968;

// `go_field_repair_bot_74A` (cpp 56-61): 22704 is the engineering spell
// taught, 22864 is the cast that teaches it.
const REPAIRBOT_SPELL_TAUGHT: u32 = 22_704;
const REPAIRBOT_SPELL_TEACH: u32 = 22_864;

// `go_resonite_cask` (cpp 67-70, 74): `GAMEOBJECT_TYPE_GOOBER`.
const RESONITE_NPC_GOGGEROC: u32 = 11_920;
const RESONITE_GOOBER_TYPE: u32 = 10;

// `go_silithyste` (cpp 81-101).
const SILITHYSTE_SPELL_SILITHYST: u32 = 29_519;
const SILITHYSTE_GO_TEMP_MOUND: u32 = 181_597;

const DKP_NPC_DARK_KEEPER_VORFALK: u32 = 9_437;
const DKP_NPC_DARK_KEEPER_BETHEK: u32 = 9_438;
const DKP_NPC_DARK_KEEPER_UGGEL: u32 = 9_439;
const DKP_NPC_DARK_KEEPER_ZIMREL: u32 = 9_441;
const DKP_NPC_DARK_KEEPER_OFGUT: u32 = 9_442;
const DKP_NPC_DARK_KEEPER_PELVER: u32 = 9_443;
// Portrait-summon nameplate entries are 164_820-164_825
// (blackrock_depths.cpp:1133-1138); the `SummonGameObject`
// calls are unmodeled (see `go_hello_dark_keeper_portrait`).
// `NPC_HURLEY` / `NPC_HURLEY_CRONY` (blackrock_depths.cpp:1193-1194), read
// by `go_hello_thunderbrew_laguer_keg`.
const TB_NPC_HURLEY: u32 = 9_537;
const TB_NPC_HURLEY_CRONY: u32 = 9_541;
// `RUINEPOIGNE_ENTRY` (blackrock_depths.cpp:1242), read by
// `go_hello_relic_coffer_door`.
const RC_RUINEPOIGNE_ENTRY: u32 = 9_476;
// `SAY_CREST_KILLER` (blackrock_depths.cpp:1751), read by
// `go_ai_cell_door_on_use`.
const CELL_SAY_CREST_KILLER: i32 = 5_258;

const STRAT_SPELL_SUMMON_POSTMASTER: u32 = 24_627;
// `NPC_UNDEAD_POSTMAN` (stratholme.h:38), read by
// `go_open_stratholme_postbox`.
const STRAT_NPC_UNDEAD_POSTMAN: u32 = 11_142;

const BRAZIER_SOUND_SCREECH: u32 = 557;

// `zulfarrak.h` `zfPyramidPhases::PYRAMID_CAGES_OPEN` (= 1; set only by
// `go_troll_cage`, which is why the ZF instance lane omits it).
const CAGE_PYRAMID_CAGES_OPEN: u32 = 1;

// `zulfarrak.cpp:30` (`blyAndCrewFactions::FACTION_FREED`).
const CAGE_FACTION_FREED: u32 = 250;

// `zulfarrak.cpp:477-483` shallow-grave spawns and roll bands.
const GRAVE_ZOMBIE: u32 = 7_286;
const GRAVE_DEAD_HERO: u32 = 7_276;
const GRAVE_ZOMBIE_CHANCE: u32 = 65;
const GRAVE_DEAD_HERO_CHANCE: u32 = 10;

// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h`); same kind value
// as `BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN`.
const GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;

// `GOBJ_PEDESTAL` (cpp:17), read by `go_hello_ritual_node`.
pub(crate) const DREADSTEED_GO_PEDESTAL: u32 = 179_701;
// `GO_FLAG_IN_USE` (`GameObjectDefines.h:75`); set/clear goes through the
// existing `GAMEOBJECT_FLAGS` field helpers (no flag helper on `Map`).
const DREADSTEED_GO_FLAG_IN_USE: u32 = 0x01;

/// GO 141812 summons servant 7668 (`blasted_lands.cpp:38-39`).
const SOB_GO_RAZELIKH: u32 = 141_812;
/// GO 141857 summons servant 7669 (`blasted_lands.cpp:41-42`).
const SOB_GO_GROL: u32 = 141_857;
/// GO 141858 summons servant 7670 (`blasted_lands.cpp:43-44`).
const SOB_GO_ALLISTARJ: u32 = 141_858;
/// GO 141859 summons servant 7671 (`blasted_lands.cpp:45-46`).
const SOB_GO_SEVINE: u32 = 141_859;
/// Servant of Razelikh (`blasted_lands.cpp:39`).
const SOB_NPC_RAZELIKH: u32 = 7_668;
/// Servant of Grol (`blasted_lands.cpp:42`).
const SOB_NPC_GROL: u32 = 7_669;
/// Servant of Allistarj (`blasted_lands.cpp:44`).
const SOB_NPC_ALLISTARJ: u32 = 7_670;
/// Servant of Sevine (`blasted_lands.cpp:46`).
const SOB_NPC_SEVINE: u32 = 7_671;
/// Self-cast by the servant on hello (`blasted_lands.cpp:52`).
const SOB_SPELL_SERVANT_VISUAL: u32 = 12_938;

// ---- `go_lards_picnic_basket` (`hinterlands.cpp:217-220`) ----
/// Kidnapper ambush entry (`hinterlands.cpp:219`).
const LARDS_NPC_KIDNAPPEUR: u32 = 14_748;
/// `GAMEOBJECT_TYPE_GOOBER` (`gameobject_template.rs:TYPE_GOOBER`).
const LARDS_GO_TYPE_GOOBER: u32 = 10;
/// Lockout after triggering the ambush (`hinterlands.cpp:254`).
const LARDS_LOCKOUT_MS: u32 = 300_000;

// ------------------------------------------------ state structs

// ------------------------------------------------ `impl Map`

const TP_REQUIRED_ITEM: u32 = 9_173;

// `instance_zulgurub.cpp:434-439` (tablet entries) and `:27-30` (boss ids).
const TM_TABLET_GRILEK: u32 = 180_358;
const TM_TABLET_HAZZARAH: u32 = 180_364;
const TM_TABLET_RENATAKI: u32 = 180_365;
const TM_TABLET_WUSHOOLAY: u32 = 180_393;
const TM_BOSS_GRILEK: u32 = 15_082;
const TM_BOSS_HAZZARAH: u32 = 15_083;
const TM_BOSS_RENATAKI: u32 = 15_084;
const TM_BOSS_WUSHOOLAY: u32 = 15_085;

// `boss_herod.cpp:25` (local enum; no instance header included).
const HL_GO_HEROD_DOOR: u32 = 101_854;

// Dropped (creature-side only): `GO_MOUND` 178_206 (`SpellHit`, cpp 616),
// `SPELL_CORRUPTED_STRENGTH` 6821, `SPELL_DESTROY_KARANG_S_BANNER_1/2`
// 20786/20783, `SAY_ATTACK_BANNER` 8398 (all `npc_enraged_foulwealdAI`).
// Dropped: `GO_KARANG_LIGHT` 178_207, only the `SummonGameObject` id
// (cpp 517, no helper; see unresolved).

// ---- `go_hand_of_iruxos_crystal` (`desolace.cpp:37-40`) ----
/// Demon spirit ambusher (`desolace.cpp:39`).
const IRUXOS_NPC_DEMON_SPIRIT: u32 = 11_876;
/// `GAMEOBJECT_TYPE_GOOBER` (`gameobject_template.rs:TYPE_GOOBER`).
const IRUXOS_GO_TYPE_GOOBER: u32 = 10;

// Dropped (creature-side only): `GO_GHOST_MAGNET` 177_746 (self),
// `SPELL_CURSE_OF_THE_FALLEN_MAGRAM` 18159, `SPELL_PLACE_GHOST_MAGNET`
// 19588, `SPELL_DESTROY_MAGNET` 19571, `SPELL_BLUE_AURA` 17327,
// `SPELL_GREEN_AURA` 18951, `FACTION_NEUTRAL` 634, `FACTION_ENNEMY` 16
// (all `npc_magrami_spetreAI`).

// ------------------------------------------------ state structs

/// `go_ghost_magnetAI` (`desolace.cpp:301-330`): `timer`, `bigTimer`,
/// `nbToSpawn`, `state` (ported as `spawning`: false = a functioning
/// magnet is already nearby, do not spawn spectres).
pub(crate) struct GhostMagnetGoAi {
    timer_ms: u32,
    big_timer_ms: u32,
    nb_to_spawn: u16,
    spawning: bool,
}

impl GhostMagnetGoAi {
    fn new() -> Self {
        Self {
            timer_ms: 5_000,
            big_timer_ms: 120_000,
            nb_to_spawn: 8,
            spawning: true,
        }
    }
}

/// `go_unforged_sealAI` (`dustwallow_marsh.cpp:673-677`): `m_uiDespawnTimer`
/// (`3 * MINUTE * IN_MILLISECONDS` = `180_000`).
pub(crate) struct UnforgedSealGoAi {
    despawn_timer_ms: u32,
}

impl UnforgedSealGoAi {
    fn new() -> Self {
        Self {
            despawn_timer_ms: 180_000,
        }
    }
}

/// `go_forged_sealAI` (`dustwallow_marsh.cpp:701-705`): same countdown.
pub(crate) struct ForgedSealGoAi {
    despawn_timer_ms: u32,
}

impl ForgedSealGoAi {
    fn new() -> Self {
        Self {
            despawn_timer_ms: 180_000,
        }
    }
}

// ------------------------------------------------ `impl Map`

// `tanaris.cpp:192-198` (`go_inconspicuous_landmark`).
const ILM_NPC_PIRATES_1: u32 = 7_899;
const ILM_NPC_PIRATES_2: u32 = 7_901;
const ILM_NPC_PIRATES_3: u32 = 7_902;
// `GAMEOBJECT_TYPE_GOOBER` (`GameObjectDefines.h`).
const ILM_GAMEOBJECT_TYPE_GOOBER: u32 = 10;
// `GO_FLAG_IN_USE` (`GameObjectDefines.h:75`); set/clear through
// `GAMEOBJECT_FLAGS` (no flag helper on `Map`).
const ILM_GO_FLAG_IN_USE: u32 = 0x01;
// `TEMPSUMMON_TIMED_OR_DEAD_DESPAWN` (`ObjectDefines.h:61`).
const ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN: u32 = 1;
// Rearm delay (`SetInUse`, cpp 231) and pirate despawn (cpp 256-281).
const ILM_REARM_DELAY_MS: u32 = 600_000;
const ILM_PIRATE_DESPAWN_MS: u32 = 310_000;

// `thousand_needles.cpp:307-310` (`go_panther_cage`).
const PC_ENRAGED_PANTHER: u32 = 10_992;
// `UNIT_FLAG_SPAWNING` / `UNIT_FLAG_IMMUNE_TO_PLAYER`
// (`UnitDefines.h:542/548`); read-modify-write through
// `UNIT_FIELD_FLAGS` (no flag helper on `Map`).
const PC_UNIT_FLAG_SPAWNING: u32 = 0x0000_0002;
const PC_UNIT_FLAG_IMMUNE_TO_PLAYER: u32 = 0x0000_0100;

impl Map {
    // ------------------------------------------------ shared helpers

    /// `LoadEquipment(equip_id, true)` over the stores.
    pub(crate) fn creature_load_equipment(&mut self, guid: ObjectGuid, equip_id: u32) {
        let items = |id: u32| {
            self.stores.items.get(id).map(|p| VirtualItemPrototype {
                display_id: p.display_id,
                class: p.class,
                subclass: p.subclass,
                material: p.material,
                inventory_type: p.inventory_type,
                sheath: p.sheath,
            })
        };
        // Split borrow: rng is a separate field.
        let equipment = &self.stores.equipment;
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.load_equipment(equip_id, equipment, &items, &mut self.rng);
        }
    }

    fn item_proto(&self, item_id: u32) -> Option<VirtualItemPrototype> {
        self.stores
            .items
            .get(item_id)
            .map(|p| VirtualItemPrototype {
                display_id: p.display_id,
                class: p.class,
                subclass: p.subclass,
                material: p.material,
                inventory_type: p.inventory_type,
                sheath: p.sheath,
            })
    }

    /// `SetVirtualItem(slot, itemId)` (0 clears).
    pub(crate) fn set_virtual_item_by_id(&mut self, guid: ObjectGuid, slot: u16, item_id: u32) {
        let proto = if item_id == 0 {
            None
        } else {
            self.item_proto(item_id)
        };
        if let Some(c) = self.creatures.get_mut(&guid) {
            c.apply_virtual_item(slot, proto);
        }
    }

    /// Find a live map gameobject by entry (optionally
    /// with an x-position window, as the instance
    /// script's door disambiguation does).
    fn find_gameobject(&self, entry: u32, x_window: Option<(f32, f32)>) -> Option<ObjectGuid> {
        self.gameobjects
            .iter()
            .find(|(_, go)| {
                go.world
                    .object
                    .values()
                    .get_u32(offsets::OBJECT_FIELD_ENTRY)
                    == entry
                    && x_window.is_none_or(|(lo, hi)| {
                        let x = go.world.position().x;
                        x > lo && x < hi
                    })
            })
            .map(|(g, _)| *g)
    }

    pub(crate) fn find_creature_by_entry(&self, entry: u32) -> Option<ObjectGuid> {
        self.creatures
            .values()
            .find(|c| c.info.entry == entry)
            .map(|c| c.unit.guid())
    }

    /// `instance_naxxramas::HandleEvadeOutOfHome`
    /// (`instance_naxxramas.cpp:105-197`, S-41G home-range model):
    /// entry-keyed leash distances from the home position (2D) with
    /// the Faerlina-Z, Heigan-room, Razuvious-Z and 4H-door special
    /// arms. Returns fork-`true` when the boss may continue,
    /// evading and returning `false` otherwise. Replaces the
    /// `should_leash_evade` approximation at the Naxx script gates.
    pub(crate) fn naxx_handle_evade_out_of_home(&mut self, guid: ObjectGuid) -> bool {
        if self.is_in_evade_mode(guid) {
            return false;
        }
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        let (Some(pos), Some(home)) = (
            self.unit_position(guid),
            self.creatures.get(&guid).map(|c| c.home_position),
        ) else {
            return true;
        };
        match entry {
            NAX_NPC_FAERLINA => {
                if pos.z > 266.0 {
                    self.enter_evade_mode(guid);
                    return false;
                }
                return true;
            }
            NAX_NPC_HEIGAN => {
                // Evade if brought out of the room towards the
                // bat/grub/beast gauntlet.
                if pos.x > 2825.0 || pos.y < -3737.0 {
                    self.enter_evade_mode(guid);
                    return false;
                }
            }
            NAX_NPC_RAZUVIOUS => {
                if pos.z > 285.0 {
                    self.enter_evade_mode(guid);
                    return false;
                }
                return true;
            }
            NAX_NPC_BLAUMEUX | NAX_NPC_MOGRAINE | NAX_NPC_ZELIEK | NAX_NPC_THANE => {
                // Death-knight door line (`DK_DOOR_A/B`,
                // `instance_naxxramas.cpp:102-103`): evade all four
                // alive horsemen when crossed.
                let cross = (2579.34 - 2600.15) * (pos.y - (-3008.61))
                    - ((-3029.44) - (-3008.61)) * (pos.x - 2600.15);
                if cross > 0.0 {
                    let riders: Vec<ObjectGuid> = self
                        .creatures
                        .iter()
                        .filter(|(_, c)| {
                            matches!(
                                c.info.entry,
                                NAX_NPC_BLAUMEUX
                                    | NAX_NPC_MOGRAINE
                                    | NAX_NPC_ZELIEK
                                    | NAX_NPC_THANE
                            )
                        })
                        .map(|(g, _)| *g)
                        .collect();
                    for rider in riders {
                        if self.unit_is_alive(rider) {
                            self.enter_evade_mode(rider);
                        }
                    }
                    return false;
                }
                return true;
            }
            _ => {}
        }
        let max = match entry {
            NAX_NPC_GROBBULUS => 180.0,
            NAX_NPC_ANUB_REKHAN | NAX_NPC_KELTHUZAD => 130.0,
            NAX_NPC_NOTH => 120.0,
            NAX_NPC_HEIGAN => 90.0,
            NAX_NPC_LOATHEB => 100.0,
            // Gluth is not in the fork table (default 9999 there);
            // its own 150 yd home arm (`boss_gluth.cpp:243-245`).
            NAX_NPC_GOTHIK | NAX_NPC_GLUTH => 150.0,
            // Fork logs and uses 9999.0 for unsupported entries.
            _ => 9999.0,
        };
        let dx = pos.x - home.x;
        let dy = pos.y - home.y;
        if dx * dx + dy * dy > max * max {
            self.enter_evade_mode(guid);
            return false;
        }
        true
    }

    /// Flat home-distance evade (`boss_gluth.cpp:243-245` shape):
    /// evade when farther than `max_2d` (2D) from home.
    /// Returns fork-`true`-style `true` when it evaded.
    pub(crate) fn evade_if_far_from_home(&mut self, guid: ObjectGuid, max_2d: f32) -> bool {
        let (Some(pos), Some(home)) = (
            self.unit_position(guid),
            self.creatures.get(&guid).map(|c| c.home_position),
        ) else {
            return false;
        };
        let dx = pos.x - home.x;
        let dy = pos.y - home.y;
        if dx * dx + dy * dy > max_2d * max_2d {
            self.enter_evade_mode(guid);
            return true;
        }
        false
    }

    /// `ScriptedAI::EnterEvadeIfOutOfCombatArea`
    /// (`ScriptedAI.cpp:191-230`) with the file-local entry table
    /// (broodlord stairs, viscidus pit, sylvanas/varimathras).
    /// The 2.5 s check cooldown (`m_uiEvadeCheckCooldown`, ctor
    /// 2500) rides on the generic Ai state. Returns `true` when it
    /// evaded. The sylvanas/varimathras arm compares the creature
    /// to its own position (always < 120), so it never evades —
    /// transcribed exactly as written.
    pub(crate) fn enter_evade_if_out_of_combat_area(
        &mut self,
        guid: ObjectGuid,
        diff_ms: u32,
    ) -> bool {
        let due = match self.ai.get_mut(&guid) {
            Some(ai) => {
                if ai.evade_check_cooldown_ms < diff_ms {
                    ai.evade_check_cooldown_ms = 2500;
                    true
                } else {
                    ai.evade_check_cooldown_ms = ai.evade_check_cooldown_ms.saturating_sub(diff_ms);
                    false
                }
            }
            None => false,
        };
        if !due {
            return false;
        }
        if self.is_in_evade_mode(guid) || self.unit_victim(guid).is_none() {
            return false;
        }
        let entry = self.creatures.get(&guid).map_or(0, |c| c.info.entry);
        let pos = self.unit_position(guid).unwrap_or_default();
        let keep = match entry {
            COMBAT_AREA_NPC_BROODLORD => pos.z > 448.60,
            COMBAT_AREA_NPC_VISCIDUS => pos.z < -30.0,
            COMBAT_AREA_NPC_SYLVANAS | COMBAT_AREA_NPC_VARIMATHRAS => true,
            // Fork logs an error for entries without a definition.
            _ => return false,
        };
        if keep {
            return false;
        }
        self.enter_evade_mode(guid);
        true
    }

    /// `ScriptedAI::EnterEvadeIfOutOfHomeArea`
    /// (`ScriptedAI.cpp:232-238`): evades when the spawn carries
    /// `SPAWN_FLAG_EVADE_OUT_HOME_AREA` and the current area
    /// differs from the home area (`m_uiHomeArea` is the spawn
    /// area in the fork; the home position only moves via
    /// `SetHomePosition`, which the dragon callers never use, so
    /// the live home position is equivalent here).
    pub(crate) fn enter_evade_if_out_of_home_area(&mut self, guid: ObjectGuid) {
        let flagged = self.creatures.get(&guid).is_some_and(|c| {
            c.data.as_ref().is_some_and(|d| {
                d.spawn_flags & mangos_world_data::spawns::SPAWN_FLAG_EVADE_OUT_HOME_AREA != 0
            })
        });
        if !flagged {
            return;
        }
        let (Some(home), Some(pos)) = (
            self.creatures.get(&guid).map(|c| c.home_position),
            self.unit_position(guid),
        ) else {
            return;
        };
        let (_, home_area) = self.zone_and_area_id(home);
        let (_, area) = self.zone_and_area_id(pos);
        if area != home_area {
            self.enter_evade_mode(guid);
        }
    }

    /// Kel'Thuzad `EvadeAllGuardians` (`boss_kelthuzad.cpp:342-350`):
    /// evade every live guardian. The fork iterates its `guardians`
    /// vector; all members share the summon entry, so an entry scan
    /// is equivalent (same shape as `kt_guardian_spell_hit`).
    pub(crate) fn evade_all_guardians(&mut self, entry: u32) {
        let guardians: Vec<ObjectGuid> = self
            .creatures
            .iter()
            .filter(|(_, c)| c.info.entry == entry)
            .map(|(g, _)| *g)
            .collect();
        for guardian in guardians {
            self.enter_evade_mode(guardian);
        }
    }
    // ------------------------------------------------ instance host

    fn instance_kind(&self) -> Option<InstanceKind> {
        self.instance.as_ref().map(InstanceState::kind)
    }

    /// `InstanceData::OnCreatureCreate` dispatch.
    pub(crate) fn instance_on_creature_create(&mut self, guid: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_creature_create(guid),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_creature_create(guid),
            Some(InstanceKind::WailingCaverns) => self.wc_on_creature_create(guid),
            Some(InstanceKind::RazorfenKraul) => self.rfk_on_creature_create(guid),
            Some(InstanceKind::Maraudon) => self.mar_on_creature_create(guid),
            Some(InstanceKind::Scholomance) => self.sch_on_creature_create(guid),
            Some(InstanceKind::Gnomeregan) => self.gno_on_creature_create(guid),
            Some(InstanceKind::ZulFarrak) => self.zf_on_creature_create(guid),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_creature_create(guid),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_creature_create(guid),
            Some(InstanceKind::ZulGurub) => self.zg_on_creature_create(guid),
            Some(InstanceKind::Uldaman) => self.uld_on_creature_create(guid),
            Some(InstanceKind::SunkenTemple) => self.st_on_creature_create(guid),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_create(guid),
            Some(InstanceKind::MoltenCore) => self.mc_on_creature_create(guid),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_create(guid),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_on_creature_create(guid),
            Some(InstanceKind::Stratholme) => self.strat_on_creature_create(guid),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_creature_create(guid),
            Some(InstanceKind::DireMaul) => self.dm_on_creature_create(guid),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_create(guid),
            Some(InstanceKind::Naxxramas) => self.naxx_on_creature_create(guid),
            Some(InstanceKind::RazorfenDowns | InstanceKind::OnyxiaLair) | None => {}
        }
    }

    /// `InstanceData::OnObjectCreate` dispatch.
    pub(crate) fn instance_on_object_create(&mut self, guid: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_object_create(guid),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_object_create(guid),
            Some(InstanceKind::WailingCaverns) => self.wc_on_object_create(guid),
            Some(InstanceKind::RazorfenKraul) => self.rfk_on_object_create(guid),
            Some(InstanceKind::RazorfenDowns) => self.rfd_on_object_create(guid),
            Some(InstanceKind::OnyxiaLair) => self.ony_on_object_create(guid),
            Some(InstanceKind::Maraudon) => self.mar_on_object_create(guid),
            Some(InstanceKind::Scholomance) => self.sch_on_object_create(guid),
            Some(InstanceKind::Gnomeregan) => self.gno_on_object_create(guid),
            Some(InstanceKind::ZulFarrak) => self.zf_on_object_create(guid),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_object_create(guid),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_object_create(guid),
            Some(InstanceKind::Uldaman) => self.uld_on_object_create(guid),
            Some(InstanceKind::SunkenTemple) => self.st_on_object_create(guid),
            Some(InstanceKind::MoltenCore) => self.mc_on_object_create(guid),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_object_create(guid),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_on_object_create(guid),
            Some(InstanceKind::Stratholme) => self.strat_on_object_create(guid),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_object_create(guid),
            Some(InstanceKind::DireMaul) => self.dm_on_object_create(guid),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_object_create(guid),
            Some(InstanceKind::Naxxramas) => self.naxx_on_object_create(guid),
            Some(InstanceKind::ZulGurub | InstanceKind::RuinsOfAhnqiraj) | None => {}
        }
    }

    /// `InstanceData::OnCreatureDeath` dispatch.
    pub(crate) fn instance_on_creature_death(&mut self, victim: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_on_creature_death(victim),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_on_creature_death(victim),
            Some(InstanceKind::Scholomance) => self.sch_on_creature_death(victim),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_on_creature_death(victim),
            Some(InstanceKind::ScarletMonastery) => self.sm_on_creature_death(victim),
            Some(InstanceKind::ZulGurub) => self.zg_on_creature_death(victim),
            Some(InstanceKind::SunkenTemple) => self.st_on_creature_death(victim),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_death(victim),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_death(victim),
            Some(InstanceKind::Stratholme) => self.strat_on_creature_death(victim),
            Some(InstanceKind::BlackrockDepths) => self.brd_on_creature_death(victim),
            Some(InstanceKind::DireMaul) => self.dm_on_creature_death(victim),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_death(victim),
            Some(InstanceKind::Naxxramas) => self.naxx_on_creature_death(victim),
            _ => {}
        }
    }

    /// `InstanceData::OnCreatureEnterCombat`
    /// dispatch (fork fires from `SetInCombatWith`
    /// on first combat entry).
    pub(crate) fn instance_on_creature_enter_combat(&mut self, creature: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => {
                self.sfk_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::SunkenTemple) => {
                self.st_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::RuinsOfAhnqiraj) => {
                self.aq20_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::MoltenCore) => {
                self.mc_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::BlackwingLair) => {
                self.bwl_on_creature_enter_combat(creature);
            }
            Some(InstanceKind::Naxxramas) => {
                self.naxx_on_creature_enter_combat(creature);
            }
            _ => {}
        }
    }

    /// `InstanceData::SetData` dispatch.
    /// `InstanceData::OnCreatureEvade` dispatch (fork
    /// `CreatureAI::EnterEvadeMode`).
    pub(crate) fn instance_on_creature_evade(&mut self, creature: ObjectGuid) {
        match self.instance_kind() {
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_on_creature_evade(creature),
            Some(InstanceKind::BlackrockSpire) => self.brs_on_creature_evade(creature),
            Some(InstanceKind::BlackwingLair) => self.bwl_on_creature_evade(creature),
            _ => {}
        }
    }

    pub fn instance_set_data(&mut self, field: u32, data: u32) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_set_data(field, data),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_set_data(field, data),
            Some(InstanceKind::WailingCaverns) => self.wc_set_data(field, data),
            Some(InstanceKind::RazorfenKraul) => self.rfk_set_data(field, data),
            Some(InstanceKind::RazorfenDowns) => self.rfd_set_data(field, data),
            Some(InstanceKind::OnyxiaLair) => self.ony_set_data(field, data),
            Some(InstanceKind::Maraudon) => self.mar_set_data(field, data),
            Some(InstanceKind::Scholomance) => self.sch_set_data(field, data),
            Some(InstanceKind::Gnomeregan) => self.gno_set_data(field, data),
            Some(InstanceKind::ZulFarrak) => self.zf_set_data(field, data),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_set_data(field, data),
            Some(InstanceKind::ScarletMonastery) => self.sm_set_data(field, data),
            Some(InstanceKind::ZulGurub) => self.zg_set_data(field, data),
            Some(InstanceKind::Uldaman) => self.uld_set_data(field, data),
            Some(InstanceKind::SunkenTemple) => self.st_set_data(field, data),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_set_data(field, data),
            Some(InstanceKind::MoltenCore) => self.mc_set_data(field, data),
            Some(InstanceKind::BlackrockSpire) => self.brs_set_data(field, data),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_set_data(field, data),
            Some(InstanceKind::Stratholme) => self.strat_set_data(field, data),
            Some(InstanceKind::BlackrockDepths) => self.brd_set_data(field, data),
            Some(InstanceKind::DireMaul) => self.dm_set_data(field, data),
            Some(InstanceKind::BlackwingLair) => self.bwl_set_data(field, data),
            Some(InstanceKind::Naxxramas) => self.naxx_set_data(field, data),
            None => false,
        }
    }

    /// `InstanceData::GetData` dispatch.
    #[must_use]
    pub fn instance_get_data(&self, field: u32) -> Option<u32> {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_get_data(field),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_get_data(field),
            Some(InstanceKind::WailingCaverns) => self.wc_get_data(field),
            Some(InstanceKind::RazorfenKraul) => self.rfk_get_data(field),
            Some(InstanceKind::RazorfenDowns) => self.rfd_get_data(field),
            Some(InstanceKind::OnyxiaLair) => self.ony_get_data(field),
            Some(InstanceKind::Maraudon) => self.mar_get_data(field),
            Some(InstanceKind::Scholomance) => self.sch_get_data(field),
            Some(InstanceKind::Gnomeregan) => self.gno_get_data(field),
            Some(InstanceKind::ZulFarrak) => self.zf_get_data(field),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_get_data(field),
            Some(InstanceKind::ScarletMonastery) => self.sm_get_data(field),
            Some(InstanceKind::ZulGurub) => self.zg_get_data(field),
            Some(InstanceKind::Uldaman) => self.uld_get_data(field),
            Some(InstanceKind::SunkenTemple) => self.st_get_data(field),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_get_data(field),
            Some(InstanceKind::MoltenCore) => self.mc_get_data(field),
            Some(InstanceKind::BlackrockSpire) => self.brs_get_data(field),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_get_data(field),
            Some(InstanceKind::Stratholme) => self.strat_get_data(field),
            Some(InstanceKind::BlackrockDepths) => self.brd_get_data(field),
            Some(InstanceKind::DireMaul) => self.dm_get_data(field),
            Some(InstanceKind::BlackwingLair) => self.bwl_get_data(field),
            Some(InstanceKind::Naxxramas) => self.naxx_get_data(field),
            None => None,
        }
    }

    /// `InstanceData::GetData64` dispatch.
    #[must_use]
    pub fn instance_get_data64(&self, field: u32) -> Option<ObjectGuid> {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_get_data64(field),
            Some(InstanceKind::WailingCaverns) => self.wc_get_data64(field),
            Some(InstanceKind::RazorfenDowns) => self.rfd_get_data64(field),
            Some(InstanceKind::Maraudon) => self.mar_get_data64(field),
            Some(InstanceKind::Scholomance) => self.sch_get_data64(field),
            Some(InstanceKind::Gnomeregan) => self.gno_get_data64(field),
            Some(InstanceKind::ZulFarrak) => self.zf_get_data64(field),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_get_data64(field),
            Some(InstanceKind::ScarletMonastery) => self.sm_get_data64(field),
            Some(InstanceKind::ZulGurub) => self.zg_get_data64(field),
            Some(InstanceKind::Uldaman) => self.uld_get_data64(field),
            Some(InstanceKind::SunkenTemple) => self.st_get_data64(field),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_get_data64(field),
            Some(InstanceKind::MoltenCore) => self.mc_get_data64(field),
            Some(InstanceKind::BlackrockSpire) => self.brs_get_data64(field),
            Some(InstanceKind::Stratholme) => self.strat_get_data64(field),
            Some(InstanceKind::BlackrockDepths) => self.brd_get_data64(field),
            Some(InstanceKind::DireMaul) => self.dm_get_data64(field),
            Some(InstanceKind::BlackwingLair) => self.bwl_get_data64(field),
            Some(InstanceKind::Naxxramas) => self.naxx_get_data64(field),
            _ => None,
        }
    }

    /// `InstanceData::Update` dispatch.
    pub(crate) fn instance_update(&mut self, diff_ms: u32) {
        match self.instance_kind() {
            Some(InstanceKind::Deadmines) => self.deadmines_update(diff_ms),
            Some(InstanceKind::ShadowfangKeep) => self.sfk_update(diff_ms),
            Some(InstanceKind::Maraudon) => self.mar_update(diff_ms),
            Some(InstanceKind::ZulFarrak) => self.zf_update(diff_ms),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_update(diff_ms),
            Some(InstanceKind::ScarletMonastery) => self.sm_update(diff_ms),
            Some(InstanceKind::ZulGurub) => self.zg_update(diff_ms),
            Some(InstanceKind::Uldaman) => self.uld_update(diff_ms),
            Some(InstanceKind::SunkenTemple) => self.st_update(diff_ms),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_update(diff_ms),
            Some(InstanceKind::MoltenCore) => self.mc_update(diff_ms),
            Some(InstanceKind::BlackrockSpire) => self.brs_update(diff_ms),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_update(diff_ms),
            Some(InstanceKind::Stratholme) => self.strat_update(diff_ms),
            Some(InstanceKind::BlackrockDepths) => self.brd_update(diff_ms),
            Some(InstanceKind::Naxxramas) => self.naxx_update(diff_ms),
            _ => {}
        }
    }

    /// `InstanceData::Save` dispatch.
    #[must_use]
    pub fn instance_save(&self) -> Option<String> {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => self.sfk_save(),
            Some(InstanceKind::WailingCaverns) => self.wc_save(),
            Some(InstanceKind::Maraudon) => self.mar_save(),
            Some(InstanceKind::Scholomance) => self.sch_save(),
            Some(InstanceKind::Gnomeregan) => self.gno_save(),
            Some(InstanceKind::ZulFarrak) => self.zf_save(),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_save(),
            Some(InstanceKind::ScarletMonastery) => self.sm_save(),
            Some(InstanceKind::ZulGurub) => self.zg_save(),
            Some(InstanceKind::Uldaman) => self.uld_save(),
            Some(InstanceKind::SunkenTemple) => self.st_save(),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_save(),
            Some(InstanceKind::MoltenCore) => self.mc_save(),
            Some(InstanceKind::BlackrockSpire) => self.brs_save(),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_save(),
            Some(InstanceKind::Stratholme) => self.strat_save(),
            Some(InstanceKind::BlackrockDepths) => self.brd_save(),
            Some(InstanceKind::DireMaul) => self.dm_save(),
            Some(InstanceKind::BlackwingLair) => self.bwl_save(),
            Some(InstanceKind::Naxxramas) => self.naxx_save(),
            _ => None,
        }
    }

    /// `InstanceData::Load` dispatch.
    pub fn instance_load(&mut self, data: &str) {
        match self.instance_kind() {
            Some(InstanceKind::ShadowfangKeep) => self.sfk_load(data),
            Some(InstanceKind::WailingCaverns) => self.wc_load(data),
            Some(InstanceKind::RazorfenKraul) => self.rfk_load(data),
            Some(InstanceKind::RazorfenDowns) => self.rfd_load(data),
            Some(InstanceKind::Maraudon) => self.mar_load(data),
            Some(InstanceKind::Scholomance) => self.sch_load(data),
            Some(InstanceKind::Gnomeregan) => self.gno_load(data),
            Some(InstanceKind::ZulFarrak) => self.zf_load(data),
            Some(InstanceKind::BlackfathomDeeps) => self.bfd_load(data),
            Some(InstanceKind::ScarletMonastery) => self.sm_load(data),
            Some(InstanceKind::ZulGurub) => self.zg_load(data),
            Some(InstanceKind::Uldaman) => self.uld_load(data),
            Some(InstanceKind::SunkenTemple) => self.st_load(data),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_load(data),
            Some(InstanceKind::MoltenCore) => self.mc_load(data),
            Some(InstanceKind::BlackrockSpire) => self.brs_load(data),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_load(data),
            Some(InstanceKind::Stratholme) => self.strat_load(data),
            Some(InstanceKind::BlackrockDepths) => self.brd_load(data),
            Some(InstanceKind::DireMaul) => self.dm_load(data),
            Some(InstanceKind::BlackwingLair) => self.bwl_load(data),
            Some(InstanceKind::Naxxramas) => self.naxx_load(data),
            _ => {}
        }
    }

    /// `InstanceData::SetData64` dispatch.
    pub fn instance_set_data64(&mut self, field: u32, data: ObjectGuid) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::Uldaman) => self.uld_set_data64(field, data),
            Some(InstanceKind::SunkenTemple) => self.st_set_data64(field, data),
            Some(InstanceKind::BlackrockSpire) => self.brs_set_data64(field, data),
            Some(InstanceKind::DireMaul) => self.dm_set_data64(field, data),
            _ => false,
        }
    }

    /// `InstanceData::IsEncounterInProgress` dispatch (fork
    /// base returns false; only overriding instances answer).
    #[must_use]
    pub fn instance_is_encounter_in_progress(&self) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::ZulGurub) => self.zg_is_encounter_in_progress(),
            Some(InstanceKind::Uldaman) => self.uld_is_encounter_in_progress(),
            Some(InstanceKind::RuinsOfAhnqiraj) => self.aq20_is_encounter_in_progress(),
            Some(InstanceKind::MoltenCore) => self.mc_is_encounter_in_progress(),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_is_encounter_in_progress(),
            Some(InstanceKind::Stratholme) => self.strat_is_encounter_in_progress(),
            Some(InstanceKind::BlackwingLair) => self.bwl_is_encounter_in_progress(),
            Some(InstanceKind::Naxxramas) => self.naxx_is_encounter_in_progress(),
            _ => false,
        }
    }

    /// `ZoneScript::CheckConditionCriteriaMeet` dispatch
    /// (player/source are unused by every ported override).
    #[must_use]
    pub fn instance_check_condition(&self, map_id: u32, condition_id: u32) -> bool {
        match self.instance_kind() {
            Some(InstanceKind::ZulGurub) => self.zg_check_condition(map_id, condition_id),
            Some(InstanceKind::TempleOfAhnqiraj) => self.aq40_check_condition(map_id, condition_id),
            Some(InstanceKind::BlackwingLair) => self.bwl_check_condition(map_id, condition_id),
            _ => false,
        }
    }

    /// `ZoneScript::OnCreatureSpellHit` dispatch
    /// (`Spell.cpp:1672`).
    pub(crate) fn instance_on_creature_spell_hit(
        &mut self,
        caster: ObjectGuid,
        receiver: ObjectGuid,
        spell_id: u32,
    ) {
        if self.instance_kind() == Some(InstanceKind::ScarletMonastery) {
            self.sm_on_creature_spell_hit(caster, receiver, spell_id);
        }
    }

    /// `ZoneScript::OnPlayerEnter` dispatch (fork fires on
    /// instance binding in `Map::Add(Player*)`).
    pub(crate) fn instance_on_player_enter(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::DireMaul) {
            self.dm_on_player_enter(player);
        }
    }

    /// `ZoneScript::OnPlayerLeave` dispatch (fork fires on
    /// `Map::Remove(Player*)` before removal).
    pub(crate) fn instance_on_player_leave(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::DireMaul) {
            self.dm_on_player_leave(player);
        }
    }

    /// `ZoneScript::OnPlayerDeath` dispatch.
    pub(crate) fn instance_on_player_death(&mut self, player: ObjectGuid) {
        if self.instance_kind() == Some(InstanceKind::Naxxramas) {
            self.naxx_on_player_death(player);
        }
    }

    /// `InstanceData::CustomSpellCasted` dispatch; the
    /// fork's only call site is the hardcoded spell 27517
    /// dummy arm (`SpellEffects.cpp:567`).
    pub(crate) fn instance_custom_spell_casted(&mut self, spell_id: u32, caster: ObjectGuid) {
        if self.instance_kind() != Some(InstanceKind::BlackrockDepths) || spell_id != 27_517 {
            return;
        }
        if !caster.is_player() {
            return;
        }
        let fresh = match self.blackrock_depths_mut() {
            Some(s) if !s.is_theldren_invocated => {
                s.is_theldren_invocated = true;
                true
            }
            _ => false,
        };
        if fresh {
            self.brd_begin_theldren_event(caster);
        }
    }

    /// `Player::DestroyItemCount(item, count, true)` over
    /// the live inventory rows (fork walk order from
    /// `quest_destroy_candidates`); persists through
    /// `SetItemCount` like cast-item consumption. The
    /// immediate DB write moves the save baseline in
    /// lockstep (Tier 4 step 4a inventory split).
    fn destroy_player_item_count(&mut self, player: ObjectGuid, item_id: u32, mut count: u32) {
        let events = {
            let Some(entry) = self.players.get_mut(&player) else {
                return;
            };
            let mut events = Vec::new();
            for (item_guid, stack) in entry.player.quest_destroy_candidates(item_id) {
                if count == 0 {
                    break;
                }
                let take = stack.min(count);
                let new_count = stack - take;
                count -= take;
                for rows in [
                    &mut entry.player.deferred.inventory,
                    &mut entry.player.saved.inventory,
                ] {
                    if let Some(inv) = rows.iter_mut().find(|inv| inv.item.item_guid == item_guid) {
                        inv.item.count = new_count;
                    }
                }
                events.push(crate::map::MapEvent::SetItemCount {
                    item_guid,
                    count: new_count,
                });
            }
            entry
                .player
                .deferred
                .inventory
                .retain(|inv| inv.item.count != 0);
            entry
                .player
                .saved
                .inventory
                .retain(|inv| inv.item.count != 0);
            events
        };
        self.events.extend(events);
    }

    /// `sGameEventMgr.IsActiveEvent`: game events are
    /// state pushed by the world actor (B0-8).
    fn game_event_active(&self, event_id: u32) -> bool {
        u16::try_from(event_id).is_ok_and(|id| self.active_game_events.contains(&id))
    }

    /// `Player::GetQuestStatus(quest) ==
    /// QUEST_STATUS_INCOMPLETE` (3).
    pub(crate) fn player_quest_incomplete(&self, player: ObjectGuid, quest_id: u32) -> bool {
        self.players
            .get(&player)
            .is_some_and(|e| e.player.quest_status(quest_id) == 3)
    }

    /// `ScriptMgr::OnGameObjectUse` (`pGOHello`)
    /// dispatch by template `script_name`. True =
    /// handled, default use skipped.
    fn go_hello(&mut self, player: ObjectGuid, go_guid: ObjectGuid) -> bool {
        let Some(script_name) = self
            .gameobjects
            .get(&go_guid)
            .map(|go| go.info.script_name.clone())
        else {
            return false;
        };
        match script_name.as_str() {
            "go_door_lever_dm" => self.go_hello_door_lever_dm(),
            "go_defias_cannon" => self.go_hello_defias_cannon(),
            "go_defias_gunpowder" => self.go_hello_defias_gunpowder(go_guid),
            "go_rune_MC" => self.go_hello_rune_mc(player, go_guid),
            "go_cat_figurine" => self.go_hello_cat_figurine(player, go_guid),
            "go_field_repair_bot_74A" => self.go_hello_field_repair_bot_74a(player, go_guid),
            "go_resonite_cask" => self.go_hello_resonite_cask(player, go_guid),
            "go_silithyste" => self.go_hello_silithyste(player, go_guid),
            "go_shadowforge_brazier" => self.go_hello_shadowforge_brazier(player, go_guid),
            "go_dark_keeper_portrait" => self.go_hello_dark_keeper_portrait(player, go_guid),
            "go_thunderbrew_laguer_keg" => self.go_hello_thunderbrew_laguer_keg(player, go_guid),
            "go_relic_coffer_door" => self.go_hello_relic_coffer_door(player, go_guid),
            "go_bar_ale_mug" => self.go_hello_bar_ale_mug(player, go_guid),
            "go_gauntlet_gate" => self.go_hello_gauntlet_gate(player, go_guid),
            "go_scarlet_cannon" => self.go_hello_scarlet_cannon(player, go_guid),
            "go_troll_cage" => self.go_hello_troll_cage(player, go_guid),
            "go_table_theka" => self.go_hello_table_theka(player, go_guid),
            "go_gong" => self.go_hello_gong(player, go_guid),
            "go_stone_of_binding" => self.go_hello_stone_of_binding(player, go_guid),
            "go_gong_of_bethekk" => self.go_hello_gong_of_bethekk(player, go_guid),
            "go_table_madness" => self.go_hello_table_madness(player, go_guid),
            "go_keystone_chamber" => self.go_hello_keystone_chamber(player, go_guid),
            "go_hand_of_iruxos_crystal" => self.go_hello_hand_of_iruxos_crystal(player, go_guid),
            "go_book_celebras" => self.go_hello_book_celebras(player, go_guid),
            "go_panther_cage" => self.go_hello_panther_cage(player, go_guid),
            "go_ritual_wheel" | "go_ritual_candle" | "go_ritual_bell" => {
                self.go_hello_ritual_node(player, go_guid)
            }
            "go_lards_picnic_basket" => {
                let Some(mut state) = self.go_ai.remove(&go_guid) else {
                    return false;
                };
                let handled = if let GoAiState::LardsPicnicBasket(s) = &mut state {
                    self.go_hello_lards_picnic_basket(player, go_guid, s)
                } else {
                    false
                };
                if self.gameobjects.contains_key(&go_guid) {
                    self.go_ai.insert(go_guid, state);
                }
                handled
            }
            "go_inconspicuous_landmark" => {
                let Some(mut state) = self.go_ai.remove(&go_guid) else {
                    return false;
                };
                let handled = if let GoAiState::InconspicuousLandmark(s) = &mut state {
                    self.go_hello_inconspicuous_landmark(player, go_guid, s)
                } else {
                    false
                };
                if self.gameobjects.contains_key(&go_guid) {
                    self.go_ai.insert(go_guid, state);
                }
                handled
            }
            _ => false,
        }
    }

    /// `ScriptMgr::OnGameObjectOpen` (`pGOOpen`)
    /// dispatch. The fork caller is the spell
    /// open-lock effect (`SpellEffects.cpp:2120`),
    /// unmodeled in Rust — no call site yet
    /// (recorded); kept public for that wiring.
    pub fn go_open(&mut self, player: ObjectGuid, go_guid: ObjectGuid) -> bool {
        let Some(script_name) = self
            .gameobjects
            .get(&go_guid)
            .map(|go| go.info.script_name.clone())
        else {
            return false;
        };
        match script_name.as_str() {
            "go_stratholme_postbox" => self.go_open_stratholme_postbox(player, go_guid),
            "go_brazier_herald" => self.go_open_brazier_herald(player, go_guid),
            "go_shallow_grave" => self.go_open_shallow_grave(player, go_guid),
            _ => false,
        }
    }

    /// `GOHello_go_door_lever_dm`: the default button
    /// use is blocked unless the foundry door is
    /// already open.
    fn go_hello_door_lever_dm(&mut self) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        let door = self.instance_get_data64(DATA_DEFIAS_DOOR);
        door.is_none_or(|d| self.go_state(d) != GO_STATE_ACTIVE)
    }

    /// `GOHello_go_defias_cannon`: starts the end-door
    /// event once; always falls through to the
    /// default use.
    fn go_hello_defias_cannon(&mut self) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        let state = self.instance_get_data(TYPE_DEFIAS_ENDDOOR).unwrap_or(0);
        if state != DONE && state != IN_PROGRESS {
            self.instance_set_data(TYPE_DEFIAS_ENDDOOR, IN_PROGRESS);
        }
        false
    }

    /// `GOHello_go_defias_gunpowder`: summon the
    /// overseer on first use (fork also calls
    /// `SetRespawnDelay(350)`; temp summons never
    /// take the DB respawn path here).
    fn go_hello_defias_gunpowder(&mut self, go_guid: ObjectGuid) -> bool {
        if self.deadmines().is_none() {
            return false;
        }
        if self.instance_get_data(GUN_POWDER_EVENT).unwrap_or(0) == 0 {
            let spawn = Position::new(-131.290_83, -591.243_1, 18.077_19, 4.792_192);
            if let Some(pirate) = self.summon_creature(
                634,
                spawn,
                go_guid,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                310_000,
            ) {
                let dest = Position::new(-128.925_98, -616.494_6, 13.532_34, 6.269_623);
                self.creature_move_point(pirate, 0, dest, 0, 0.0, 6.269_623);
            }
            self.instance_set_data(GUN_POWDER_EVENT, 1);
        }
        true
    }

    /// `UpdateRune` (MC instance cpp): a dead boss
    /// douses its rune and deletes the rune visual.
    fn mc_update_rune(
        &mut self,
        go: ObjectGuid,
        type_boss: u32,
        type_rune: u32,
        object_entry: u32,
    ) -> bool {
        if self.instance_get_data(type_boss) != Some(DONE) {
            return false;
        }
        if self.instance_get_data(type_rune) != Some(DONE) {
            self.instance_set_data(type_rune, DONE);
        }
        // `FindNearestGameObject(objectEntry, 20.f)` + `Delete`.
        if let Some(go_pos) = self.object_position(go) {
            let nearest = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == object_entry)
                .map(|(g, other)| {
                    (
                        *g,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 20.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(rune) = nearest {
                self.despawn_gameobject_now(rune);
            }
        }
        true
    }

    /// `GOHello_go_rune_MC` (MC instance cpp): douse
    /// this rune, then summon Majordomo once every
    /// rune is active.
    fn go_hello_rune_mc(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.molten_core().is_none() {
            return false;
        }
        let blocked = match self.object_entry(go) {
            Some(176_951) => {
                !self.mc_update_rune(go, MC_TYPE_SULFURON, MC_DATA_RUNE_ACTIVE_0, 178_187)
            }
            Some(176_952) => {
                !self.mc_update_rune(go, MC_TYPE_GEDDON, MC_DATA_RUNE_ACTIVE_1, 178_188)
            }
            Some(176_953) => {
                !self.mc_update_rune(go, MC_TYPE_SHAZZRAH, MC_DATA_RUNE_ACTIVE_2, 178_189)
            }
            Some(176_954) => {
                !self.mc_update_rune(go, MC_TYPE_GOLEMAGG, MC_DATA_RUNE_ACTIVE_3, 178_190)
            }
            Some(176_955) => !self.mc_update_rune(go, MC_TYPE_GARR, MC_DATA_RUNE_ACTIVE_4, 178_191),
            Some(176_956) => {
                !self.mc_update_rune(go, MC_TYPE_MAGMADAR, MC_DATA_RUNE_ACTIVE_5, 178_192)
            }
            Some(176_957) => {
                !self.mc_update_rune(go, MC_TYPE_GEHENNAS, MC_DATA_RUNE_ACTIVE_6, 178_193)
            }
            _ => false,
        };
        if blocked {
            return true;
        }
        if self.instance_get_data(MC_TYPE_RAGNAROS) == Some(DONE)
            || self.instance_get_data(MC_DATA_DOMO_SPAWNED) == Some(DONE)
        {
            return false;
        }
        let runes = [
            MC_DATA_RUNE_ACTIVE_0,
            MC_DATA_RUNE_ACTIVE_1,
            MC_DATA_RUNE_ACTIVE_2,
            MC_DATA_RUNE_ACTIVE_3,
            MC_DATA_RUNE_ACTIVE_4,
            MC_DATA_RUNE_ACTIVE_5,
            MC_DATA_RUNE_ACTIVE_6,
        ];
        if runes
            .iter()
            .any(|f| self.instance_get_data(*f) != Some(DONE))
        {
            return false;
        }
        self.instance_set_data(MC_DATA_DOMO_SPAWNED, DONE);
        if self.instance_get_data(MC_TYPE_MAJORDOMO) == Some(DONE) {
            // Server crash/shutdown during Ragnaros:
            // Majordomo waits in the chamber with the
            // resummon gossip.
            let at = Position::new(847.103, -816.153, -229.775, 4.344);
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                at,
                player,
                MC_TEMPSUMMON_TIMED_DESPAWN,
                7_200_000,
            ) {
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    MC_DOMO_RECOVERY_FLAGS,
                );
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
                    1080,
                );
                self.attack_stop(domo);
                let _ = self.object_set_field(
                    domo,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    MC_UNIT_NPC_FLAG_GOSSIP,
                );
            }
        } else {
            let at = Position::new(758.089, -1_176.71, -118.64, 3.124_14);
            if let Some(domo) = self.summon_creature(
                MC_NPC_MAJORDOMO,
                at,
                player,
                MC_TEMPSUMMON_MANUAL_DESPAWN,
                7_200_000,
            ) {
                self.do_script_text(MC_SAY_RUNES_DESTROYED, domo, None, -1);
            }
        }
        false
    }

    // ------------------------------------------------ go scripts: world scripts

    /// `GOHello_go_cat_figurine` (cpp 45-49): summon the ghost saber on
    /// the player (triggered); always falls through to the default use.
    fn go_hello_cat_figurine(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        let _ = self.cast_spell(
            player,
            CATFIG_SPELL_SUMMON_GHOST_SABER,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        false
    }

    /// `GOHello_go_field_repair_bot_74A` (cpp 56-61): teach spell 22704
    /// via cast 22864. Always consumes the use (`return true`).
    fn go_hello_field_repair_bot_74a(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        // Fork `HasSkill(SKILL_ENGINEERING)/GetSkillValueBase >= 300` gate
        // (cpp 58): no skill accessor on `Map` -- NEEDS-MAP-HELPER, see
        // unresolved. The `!HasSpell(22704)` arm is transcribed.
        if !self.player_knows_spell(player, REPAIRBOT_SPELL_TAUGHT) {
            let _ = self.cast_spell(
                player,
                REPAIRBOT_SPELL_TEACH,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: false,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
        }
        true
    }

    /// `GOHello_go_resonite_cask` (cpp 72-78): goober use summons
    /// Goggeroc at the fork's literal `(0, 0, 0, 0)`; falls through.
    fn go_hello_resonite_cask(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = player;
        if self
            .gameobjects
            .get(&go)
            .is_some_and(|g| g.info.go_type == RESONITE_GOOBER_TYPE)
        {
            // Fork passes explicit `0.0f` coords (cpp 75), kept literally.
            let at = Position::new(0.0, 0.0, 0.0, 0.0);
            let _ = self.summon_creature(
                RESONITE_NPC_GOGGEROC,
                at,
                go,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                300_000,
            );
        }
        false
    }

    /// `GOHello_go_silithyste` (cpp 81-101): buff unless present, then
    /// deactivate (despawn the temporary mound). Always consumes the use.
    fn go_hello_silithyste(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Fork `HasAura(29519, EFFECT_INDEX_0)` (cpp 84): effect-index
        // nuance dropped, spell-id presence only (uld precedent).
        if self
            .aura_holders(player)
            .iter()
            .any(|h| h.spell_id == SILITHYSTE_SPELL_SILITHYST)
        {
            return true;
        }
        let _ = self.cast_spell(
            player,
            SILITHYSTE_SPELL_SILITHYST,
            CastTarget::SelfCast,
            CastOptions {
                triggered: true,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        );
        // Fork `sLog` player/session log line (cpp 89): NEEDS-MAP-HELPER
        // (session layer), skipped -- see unresolved.
        if self.object_entry(go) == Some(SILITHYSTE_GO_TEMP_MOUND) {
            // `SetLootState(GO_JUST_DEACTIVATED)` (cpp 95): no loot-state
            // accessor on `Map` (recorded); `AddObjectToRemoveList`
            // (cpp 96) is immediate here, not end-of-tick.
            self.despawn_gameobject_now(go);
        }
        // Else arm (cpp 98-99) is loot-state-only; nothing transcribable.
        true
    }

    // ------------------------------------------------ go scripts: blackrock depths

    /// `GOHello_go_shadowforge_brazier` (blackrock_depths.cpp:47-57):
    /// toggles `TYPE_LYCEUM`; always falls through to default use.
    fn go_hello_shadowforge_brazier(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = (player, go);
        if self.blackrock_depths().is_none() {
            return false;
        }
        if self.instance_get_data(BRD_TYPE_LYCEUM) == Some(IN_PROGRESS) {
            self.instance_set_data(BRD_TYPE_LYCEUM, DONE);
        } else {
            self.instance_set_data(BRD_TYPE_LYCEUM, IN_PROGRESS);
        }
        false
    }

    /// `GOHello_go_dark_keeper_portrait` (blackrock_depths.cpp:1141-1185):
    /// first use summons one of six keepers and sets `TYPE_VAULT` DONE.
    fn go_hello_dark_keeper_portrait(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        if self.instance_get_data(BRD_TYPE_VAULT) != Some(DONE) {
            // `urand(0, 5)` (cpp 1150).
            match self.spell_rng().irand(0, 5) {
                0 => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_VORFALK,
                        Position::new(815.60, -168.54, -49.75, 5.97),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_VORFALK, 831.54, -339.529,
                    // -46.682, 0.802_851, ...)` (cpp 1154): no temp
                    // gameobject summon helper (NEEDS-MAP-HELPER, unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
                1 => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_BETHEK,
                        Position::new(846.66, -317.18, -50.29, 3.90),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_BETHEK, ...)` (cpp 1159): no
                    // temp gameobject summon helper (unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
                2 => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_UGGEL,
                        Position::new(963.27, -343.73, -71.74, 2.22),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_UGGEL, ...)` (cpp 1164): no temp
                    // gameobject summon helper (unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
                3 => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_ZIMREL,
                        Position::new(545.49, -162.49, -35.46, 5.86),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_ZIMREL, ...)` (cpp 1169): no
                    // temp gameobject summon helper (unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
                4 | 13 => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_OFGUT,
                        Position::new(681.52, -11.55, -60.06, 1.98),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_OFGUT, ...)` (cpp 1174): no temp
                    // gameobject summon helper (unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
                _ => {
                    self.summon_creature(
                        DKP_NPC_DARK_KEEPER_PELVER,
                        Position::new(803.64, -248.00, -43.30, 2.60),
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    );
                    // `SummonGameObject(GO_PELVER, ...)` (cpp 1179): no
                    // temp gameobject summon helper (unresolved).
                    self.instance_set_data(BRD_TYPE_VAULT, DONE);
                }
            }
        }
        false
    }

    /// `GOHello_go_thunderbrew_laguer_keg` (blackrock_depths.cpp:1197-1234):
    /// the third keg use completes `TYPE_THUNDERBREW` (counted in
    /// `brd_set_data`) and ambushes with Hurley + four cronies.
    #[allow(clippy::cast_precision_loss)] // fork urand jitter
    fn go_hello_thunderbrew_laguer_keg(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(DONE) {
            return false;
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(BRD_NOT_STARTED) {
            self.instance_set_data(BRD_TYPE_THUNDERBREW, IN_PROGRESS);
        }
        if self.instance_get_data(BRD_TYPE_THUNDERBREW) == Some(DONE) {
            // `SummonCreature(NPC_HURLEY, 856.087, -149.747, -49.672,
            // 0.059, TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, 300000)` (cpp 1213).
            let Some(hurley) = self.summon_creature(
                TB_NPC_HURLEY,
                Position::new(856.087, -149.747, -49.672, 0.059),
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                300_000,
            ) else {
                return true;
            };
            // `SetWalk(false)` runs; `GetMotionMaster()->Clear(false,
            // true)` (cpp 1218) has no helper. `MoveWaypoint(0, 0, 1000,
            // 0, 0, false)` (cpp 1219) has no waypoint-path helper; the
            // entry waypoint lookup approximates (brs precedent).
            self.set_walk(hurley, false);
            self.creature_move_waypoint(hurley, 0, true);
            // Four cronies around Hurley (cpp 1222-1230).
            for _ in 0..4 {
                // `GetRandomPoint(856.087, -149.747, -49.672, 2.0f)`
                // (cpp 1225): no random-point helper; `irand` jitter
                // approximates (strat precedent).
                let jx = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                let jy = self.spell_rng().irand(-20, 20) as f32 / 10.0;
                let at = Position::new(856.087 + jx, -149.747 + jy, -49.672, 0.059);
                if self
                    .summon_creature(
                        TB_NPC_HURLEY_CRONY,
                        at,
                        player,
                        BRD_TEMPSUMMON_DEAD_DESPAWN,
                        0,
                    )
                    .is_some()
                {
                    // `JoinCreatureGroup(pHurley, 3.0, i * (M_PI_F /
                    // 2.0f), OPTION_FORMATION_MOVE | OPTION_AGGRO_TOGETHER
                    // | OPTION_EVADE_TOGETHER)` (cpp 1228): no group helper
                    // (unresolved).
                }
            }
        }
        false
    }

    /// `GOHello_go_relic_coffer_door` (blackrock_depths.cpp:1245-1269):
    /// counts the coffer door toward `TYPE_RELIC_COFFER` (DONE at 12 in
    /// `brd_set_data`); when DONE, Ruinepoigne attacks the user.
    fn go_hello_relic_coffer_door(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return true;
        }
        // `GetData != IN_PROGRESS || GetData != DONE` (cpp 1252) is
        // always true; transcribed verbatim.
        if self.instance_get_data(BRD_TYPE_RELIC_COFFER) != Some(IN_PROGRESS)
            || self.instance_get_data(BRD_TYPE_RELIC_COFFER) != Some(DONE)
        {
            self.instance_set_data(BRD_TYPE_RELIC_COFFER, IN_PROGRESS);
        }
        self.instance_set_data(BRD_TYPE_RELIC_COFFER, BRD_SPECIAL);
        if self.instance_get_data(BRD_TYPE_RELIC_COFFER) == Some(DONE) {
            let at = Position::new(819.45, -348.96, -50.49, 0.35);
            if let Some(ruinepoigne) = self.summon_creature(
                RC_RUINEPOIGNE_ENTRY,
                at,
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                300_000,
            ) {
                // `MonsterYell("Don't let them take the moutain hearth!",
                // 0, pPlayer)` (cpp 1262): literal-text yell has no helper
                // (NEEDS-MAP-HELPER, unresolved).
                self.attack_start(ruinepoigne, player);
            }
        }
        false
    }

    /// `GOUse_go_bar_ale_mug` (registered as `pGOHello`,
    /// blackrock_depths.cpp:1685-1710, 2378-2381): stolen-mug accounting
    /// via `TYPE_PLUGGER`; Plugger warns or attacks the thief.
    fn go_hello_bar_ale_mug(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.blackrock_depths().is_none() {
            return false;
        }
        // GOs despawn on use, so this gate should never be true (cpp 1689).
        if matches!(
            self.instance_get_data(BRD_TYPE_PLUGGER),
            Some(IN_PROGRESS | DONE)
        ) {
            return false;
        }
        let plugger = self
            .instance_get_data64(BRD_DATA_PLUGGER)
            .unwrap_or(ObjectGuid::EMPTY);
        if plugger.is_empty() || !self.creatures.contains_key(&plugger) {
            return false;
        }
        // `SetData(TYPE_PLUGGER, SPECIAL)` counts the stolen mug (the
        // instance maps the third theft SPECIAL -> IN_PROGRESS, cpp
        // 1698-1700); `WarnThief` / `AttackThief`
        // (boss_plugger_spazzringAI, cpp 1578-1594, called at cpp
        // 1701-1704) keep yell ids 5053/5054/5055 + 5060/5267 and
        // `SetFactionTemporary(54)` unported — NEEDS-MAP-HELPER for
        // the yell/faction half. Their turns ported at
        // `plugger_warn_thief` / `plugger_attack_thief`; the
        // `AttackStart` below is the unresolved motion half (S-41G).
        self.instance_set_data(BRD_TYPE_PLUGGER, BRD_SPECIAL);
        if self.instance_get_data(BRD_TYPE_PLUGGER) == Some(IN_PROGRESS) {
            // `pPluggerAI->AttackThief(pPlayer)` (cpp 1702).
            self.attack_start(plugger, player);
        } else {
            // `pPluggerAI->WarnThief(pPlayer)` (cpp 1704): yell + facing
            // only, no combat; unmodeled (unresolved).
        }
        false
    }

    // ------------------------------------------------ go scripts: stratholme

    /// `GOHello_go_gauntlet_gate` (stratholme.cpp:21-33): arm the
    /// 45-minute Baron run once, then fall through to default use.
    fn go_hello_gauntlet_gate(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = (player, go);
        if self.stratholme().is_none() {
            return false;
        }
        // C++ `GetData != NOT_STARTED` (missing slot reads 0 there).
        if self
            .instance_get_data(STRAT_TYPE_BARON_RUN)
            .unwrap_or(STRAT_NOT_STARTED)
            != STRAT_NOT_STARTED
        {
            return false;
        }
        self.instance_set_data(STRAT_TYPE_BARON_RUN, IN_PROGRESS);
        false
    }

    /// `GOOpen_go_stratholme_postbox` (stratholme.cpp:39-67): SPECIAL
    /// summons the postmaster and closes the set; otherwise the set
    /// opens, then three postmen spawn at jittered points near the user.
    #[allow(clippy::cast_precision_loss)] // one fork override port
    fn go_open_stratholme_postbox(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = go;
        if self.stratholme().is_none() {
            return false;
        }
        if self.instance_get_data(STRAT_TYPE_POSTMASTER) == Some(DONE) {
            return false;
        }
        if self.instance_get_data(STRAT_TYPE_POSTMASTER) == Some(STRAT_SPECIAL) {
            // C++ `pPlayer->CastSpell(pPlayer, SPELL, true)`.
            self.cast_spell(
                player,
                STRAT_SPELL_SUMMON_POSTMASTER,
                CastTarget::Unit(player),
                CastOptions {
                    triggered: true,
                    triggered_by_aura: false,
                    skip_known: true,
                    cast_item: None,
                    custom_base_points: [None; 3],
                    triggered_by_aura_spell: 0,
                    triggered_by_spell: 0,
                },
            );
            self.instance_set_data(STRAT_TYPE_POSTMASTER, DONE);
        } else {
            self.instance_set_data(STRAT_TYPE_POSTMASTER, IN_PROGRESS);
        }
        // C++ `GetRandomPoint(..., 6.0f)` has no `Map` helper; the
        // reachable part uses `irand(0, 2)` square jitter (strat precedent:
        // `strat_spawn_plagued_critters`). C++ orientation is 0.0.
        if let Some(at) = self.object_position(player) {
            for _ in 0..3u8 {
                let jx = self.spell_rng().irand(0, 2) as f32;
                let jy = self.spell_rng().irand(0, 2) as f32;
                self.summon_creature(
                    STRAT_NPC_UNDEAD_POSTMAN,
                    Position::new(at.x + jx, at.y + jy, at.z, 0.0),
                    player,
                    STRAT_TEMPSUMMON_DEAD_DESPAWN,
                    0,
                );
            }
        }
        false
    }

    /// `GO_scarlet_cannon` (boss_cannon_master_willey.cpp:276-281):
    /// summon the cannonball trap GO and use it on
    /// the player (Tier 4 B0-5 exemplar).
    fn go_hello_scarlet_cannon(&mut self, player: ObjectGuid, _go: ObjectGuid) -> bool {
        /// `GO_CANNONBALL`.
        const GO_CANNONBALL: u32 = 176_211;
        let pos = Position::new(3534.3, -2966.74, 125.001, 0.279_252);
        if let Some(ball) = self.summon_gameobject(
            player,
            GO_CANNONBALL,
            pos,
            [0.0, 0.0, 0.139_173, 0.990_268],
            1,
            true,
        ) {
            self.go_use_direct(player, ball);
        }
        false
    }

    // ------------------------------------------------ go scripts: scholomance zf

    /// `GOOpen_brazier_herald` (`instance_scholomance.cpp:247-264`): fire
    /// the Kirtonos event once, then fall through to the default use.
    fn go_open_brazier_herald(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.scholomance().is_none() {
            return true;
        }
        let kirtonos = self
            .instance_get_data(SCH_TYPE_KIRTONOS)
            .unwrap_or(SCH_NOT_STARTED);
        if kirtonos == IN_PROGRESS || kirtonos == DONE {
            return false;
        }
        self.instance_set_data(SCH_TYPE_KIRTONOS, IN_PROGRESS);
        // `pGo->PlayDirectSound(SOUND_SCREECH, 0)` (cpp 259).
        self.play_direct_sound(go, BRAZIER_SOUND_SCREECH, None);
        // `pUser->SummonCreature(NPC_KIRTONOS, ..., TEMPSUMMON_DEAD_DESPAWN,
        // 900000)` (cpp 261).
        let at = Position::new(315.028, 70.538_45, 102.149_6, 0.385_971_5);
        let _ = self.summon_creature(
            SCH_NPC_KIRTONOS,
            at,
            player,
            SCH_TEMPSUMMON_DEAD_DESPAWN,
            900_000,
        );
        true
    }

    /// `OnGossipHello_go_shallow_grave` (registered as `pGOOpen`,
    /// `zulfarrak.cpp:485`): roll one grave spawn, then the default use.
    fn go_open_shallow_grave(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        // Fork `GetUseCount() == 0` gate + `AddUse()` (cpp
        // 488/496): the counter rides the GO AI state
        // (`GoAiState::ShallowGrave`); a missing state
        // counts as first use.
        let first_use = match self.go_ai.get_mut(&go) {
            Some(GoAiState::ShallowGrave { use_count }) => {
                let first = *use_count == 0;
                if first {
                    *use_count += 1;
                }
                first
            }
            _ => true,
        };
        if !first_use {
            return true;
        }
        let roll = self.spell_rng().irand(0, 100) as u32;
        if roll < GRAVE_ZOMBIE_CHANCE {
            if let Some(at) = self.object_position(go) {
                let spawn = Position::new(at.x, at.y, at.z, 0.0);
                let _ = self.summon_creature(
                    GRAVE_ZOMBIE,
                    spawn,
                    go,
                    GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    30_000,
                );
            }
        } else if roll.wrapping_sub(GRAVE_ZOMBIE_CHANCE) < GRAVE_DEAD_HERO_CHANCE {
            if let Some(at) = self.object_position(go) {
                let spawn = Position::new(at.x, at.y, at.z, 0.0);
                let _ = self.summon_creature(
                    GRAVE_DEAD_HERO,
                    spawn,
                    go,
                    GRAVE_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    30_000,
                );
            }
        }
        true
    }

    /// `initBlyCrewMember` (`zulfarrak.cpp:190`): send one freed crew
    /// member to its stair post. `SetCombatStartPosition` (cpp 198) has no
    /// helper (unresolved); home + `MovePoint` + faction are transcribed.
    fn troll_cage_move_crew(&mut self, entry: u32, x: f32, y: f32, z: f32) {
        let Some(crew) = self.instance_get_data64(entry) else {
            return;
        };
        if !self.creatures.contains_key(&crew) {
            return;
        }
        // `SetHomePosition(x, y, z, 4.7f)` (cpp 199): direct field write,
        // same as the `home_position` precedent in `content.rs`.
        let home = Position::new(x, y, z, 4.7);
        if let Some(c) = self.creatures.get_mut(&crew) {
            c.home_position = home;
        }
        // `MovePoint(1, x, y, z, MOVE_PATHFINDING | MOVE_WALK_MODE)`
        // (cpp 200).
        self.creature_move_point(
            crew,
            1,
            home,
            ZF_MOVE_PATHFINDING | ZF_MOVE_WALK_MODE,
            0.0,
            4.7,
        );
        // `SetFactionTemplateId(FACTION_FREED)` (cpp 201).
        let _ = self.object_set_field(
            crew,
            u32::from(offsets::UNIT_FIELD_FACTIONTEMPLATE),
            CAGE_FACTION_FREED,
        );
    }

    /// `OnGossipHello_go_troll_cage` (`zulfarrak.cpp:205`): open the
    /// pyramid event and release Bly's crew; default use continues.
    fn go_hello_troll_cage(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.zul_farrak().is_none() {
            return false;
        }
        self.instance_set_data(ZF_EVENT_PYRAMID, CAGE_PYRAMID_CAGES_OPEN);
        self.troll_cage_move_crew(ZF_ENTRY_BLY, 1_887.17, 1_263.72, 41.484);
        self.troll_cage_move_crew(ZF_ENTRY_RAVEN, 1_890.76, 1_265.82, 41.43);
        self.troll_cage_move_crew(ZF_ENTRY_ORO, 1_883.3, 1_272.53, 41.87);
        self.troll_cage_move_crew(ZF_ENTRY_WEEGLI, 1_883.87, 1_263.49, 41.55);
        self.troll_cage_move_crew(ZF_ENTRY_MURTA, 1_886.48, 1_272.76, 41.76);
        false
    }

    /// `OnGossipHello_go_table_theka` (`zulfarrak.cpp:504`): quest credit
    /// plus gossip menu; always handled.
    #[allow(clippy::unused_self)]
    fn go_hello_table_theka(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        // NEEDS-MAP-HELPER (cpp 506-509): `GetQuestStatus(2936) ==
        // QUEST_STATUS_INCOMPLETE` + `AreaExploredOrEventHappens(2936)`
        // (session/quest layer) and `SEND_GOSSIP_MENU(1653, ...)`
        // (PlayerTalkClass; no gossip helper, same gap as the AQ20
        // `SetDefaultGossipMenuId` precedent in `content.rs`).
        true
    }

    /// `GOHello_go_gong` (`razorfen_downs.cpp:293`): count a gong wave;
    /// always handled.
    fn go_hello_gong(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.razorfen_downs().is_none() {
            return false;
        }
        let waves = self.instance_get_data(RFD_DATA_GONG_WAVES).unwrap_or(0);
        self.instance_set_data(RFD_DATA_GONG_WAVES, waves.wrapping_add(1));
        true
    }

    // ------------------------------------------------ go scripts: dreadsteed

    /// `GOHello_go_ritual_node` (cpp 717-729): shared by `go_ritual_wheel`,
    /// `go_ritual_candle` and `go_ritual_bell`. Activates the node, flags it
    /// in use, and marks it up on the nearest pedestal AI.
    fn go_hello_ritual_node(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | DREADSTEED_GO_FLAG_IN_USE,
        );
        // `FindNearestGameObject(GOBJ_PEDESTAL, 30.0)` (cpp 721).
        if let Some(go_pos) = self.object_position(go) {
            let pedestal = self
                .gameobjects
                .iter()
                .filter(|(_, g)| g.info.id == DREADSTEED_GO_PEDESTAL)
                .map(|(guid, other)| {
                    (
                        *guid,
                        crate::visibility::dist3d(other.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(guid, _)| guid);
            if let Some(pedestal) = pedestal {
                self.go_ai_pedestal_node_upped(pedestal, go);
            }
            // Fork `sLog` when the pedestal is missing (cpp 727): no log
            // helper on `Map`.
        }
        true
    }

    /// `GOHello_go_stone_of_binding` (`blasted_lands.cpp:29-54`): by GO entry,
    /// the nearest live servant of that stone casts 12938 on itself; always
    /// falls through to default use. Stateless.
    fn go_hello_stone_of_binding(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        let entry = self.object_entry(go);
        let servant = match entry {
            Some(e) if e == SOB_GO_RAZELIKH => SOB_NPC_RAZELIKH,
            Some(e) if e == SOB_GO_GROL => SOB_NPC_GROL,
            Some(e) if e == SOB_GO_ALLISTARJ => SOB_NPC_ALLISTARJ,
            Some(e) if e == SOB_GO_SEVINE => SOB_NPC_SEVINE,
            _ => return false,
        };
        // `FindNearestCreature(entry, 30.0f, true)` (cpp 39-46).
        let go_pos = self.object_position(go);
        let nearest = go_pos.and_then(|p| {
            self.creatures
                .values()
                .filter(|c| c.info.entry == servant && c.unit.is_alive())
                .map(|c| {
                    (
                        c.unit.guid(),
                        crate::visibility::dist3d(c.unit.world.position(), p),
                    )
                })
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g)
        });
        if let Some(creature) = nearest {
            // `pCreature->CastSpell(pCreature, 12938, true)` (cpp 52).
            let _ = self.cast_spell(
                creature,
                SOB_SPELL_SERVANT_VISUAL,
                CastTarget::SelfCast,
                CastOptions {
                    triggered: true,
                    skip_known: true,
                    ..Default::default()
                },
            );
        }
        false
    }

    /// `GOHello_go_lards_picnic_basket` (`hinterlands.cpp:260-275`):
    /// `CheckCanStartEvent` / `SetInUse` (cpp 247-255), then three
    /// kidnappers spawn on the player. Always falls through to
    /// default use.
    fn go_hello_lards_picnic_basket(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        state: &mut LardsPicnicBasketGoAi,
    ) -> bool {
        // `pGO->GetGoType() == GAMEOBJECT_TYPE_GOOBER` (cpp 262).
        let is_goober = self
            .gameobjects
            .get(&go)
            .is_some_and(|g| g.info.go_type == LARDS_GO_TYPE_GOOBER);
        if !is_goober {
            return false;
        }
        if state.in_use {
            return false;
        }
        state.in_use = true;
        state.timer_ms = LARDS_LOCKOUT_MS;
        // `SetGoState(GO_STATE_ACTIVE)` + `SetFlag(IN_USE)` (cpp 251-252).
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | MC_GO_FLAG_IN_USE,
        );
        // `pPlayer->SummonCreature(..., TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
        // 30000)` x3 at the player (cpp 269-270).
        let Some(player_pos) = self.unit_position(player) else {
            return false;
        };
        for _ in 0..3 {
            self.summon_creature(
                LARDS_NPC_KIDNAPPEUR,
                player_pos,
                player,
                BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                30_000,
            );
        }
        false
    }

    /// `GOHello_go_gong_of_bethekk` (`boss_arlokk.cpp:28-39`).
    fn go_hello_gong_of_bethekk(&mut self, _player: ObjectGuid, _go: ObjectGuid) -> bool {
        if self.zul_gurub().is_none() {
            return false;
        }
        let state = self.instance_get_data(ZG_TYPE_ARLOKK).unwrap_or(0);
        if state == DONE || state == IN_PROGRESS {
            return true;
        }
        self.instance_set_data(ZG_TYPE_ARLOKK, IN_PROGRESS);
        false
    }

    /// `OnGossipHello_go_table_madness` (`instance_zulgurub.cpp:442-495`,
    /// hooked as `pGOHello`, cpp 534-536). Gossip sends need the session
    /// layer; only the guards and the menu selection are transcribed.
    fn go_hello_table_madness(&mut self, _player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.zul_gurub().is_none() {
            return false;
        }
        // `sGameEventMgr.IsActiveEvent(29-32)` override (cpp 450-457) is
        // unmodeled, so the stored random-boss id stands in.
        let random_boss = self.instance_get_data(ZG_TYPE_RANDOM_BOSS).unwrap_or(0);
        // C++ `randomBoss < 0` arm is dead (`uint32`); only the upper bound.
        if random_boss > 16_000 {
            return false;
        }
        let entry = self.object_entry(go).unwrap_or(0);
        match entry {
            TM_TABLET_GRILEK => {
                let _menu = if random_boss == TM_BOSS_GRILEK {
                    7_669
                } else {
                    7_643
                };
                // NEEDS-MAP-HELPER: `pPlayer->SEND_GOSSIP_MENU(_menu, go)`.
            }
            TM_TABLET_HAZZARAH => {
                let _menu = if random_boss == TM_BOSS_HAZZARAH {
                    7_671
                } else {
                    7_670
                };
                // NEEDS-MAP-HELPER: `pPlayer->SEND_GOSSIP_MENU(_menu, go)`.
            }
            TM_TABLET_RENATAKI => {
                let _menu = if random_boss == TM_BOSS_RENATAKI {
                    7_673
                } else {
                    7_672
                };
                // NEEDS-MAP-HELPER: `pPlayer->SEND_GOSSIP_MENU(_menu, go)`.
            }
            TM_TABLET_WUSHOOLAY => {
                let _menu = if random_boss == TM_BOSS_WUSHOOLAY {
                    7_675
                } else {
                    7_674
                };
                // NEEDS-MAP-HELPER: `pPlayer->SEND_GOSSIP_MENU(_menu, go)`.
            }
            _ => {}
        }
        true
    }

    /// `GOHello_go_keystone_chamber` (`uldaman.cpp:35-52`).
    fn go_hello_keystone_chamber(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        if self.uldaman().is_none() {
            return false;
        }
        // Field 0 = Ironaya's waker (`uld_set_data64`; no dispatcher yet).
        self.uld_set_data64(0, player);
        // C++ `SetUInt32Value` overwrites the flags word (not read-modify).
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            ULD_GO_FLAG_INTERACT_COND,
        );
        self.instance_set_data(ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR, DONE);
        false
    }

    /// `GOHello_go_hand_of_iruxos_crystal` (`desolace.cpp:42-51`): on a
    /// GOOBER use the player summons the demon spirit, which attacks the
    /// player. Always handled. Stateless.
    fn go_hello_hand_of_iruxos_crystal(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // `pGO->GetGoType() == GAMEOBJECT_TYPE_GOOBER` (cpp 44).
        let go_type = self
            .gameobjects
            .get(&go)
            .map_or(u32::MAX, |g| g.info.go_type);
        if go_type == IRUXOS_GO_TYPE_GOOBER {
            // `pPlayer->SummonCreature(...)` (cpp 46): summoner is the player.
            let at = Position::new(-346.84, 1_765.13, 138.39, 5.91);
            if let Some(demon) = self.summon_creature(
                IRUXOS_NPC_DEMON_SPIRIT,
                at,
                player,
                TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                15_000,
            ) {
                // `pCreature->AI()->AttackStart(pPlayer)` (cpp 47).
                self.attack_start(demon, player);
            }
        }
        true
    }

    /// `GOHello_go_book_celebras`
    /// (`boss_celebras_the_cursed.cpp:292-309`): read the tome to advance
    /// the redeemed spirit. Always handled. Stateless.
    fn go_hello_book_celebras(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Quest gate (cpp 294); `pPlayer->Say("Shal myrinan ishnu
        // daldorah...", 0)` (cpp 296) has no raw-say helper.
        if !self.player_quest_incomplete(player, 7_046) {
            return true;
        }
        // `pGo->Delete()` (cpp 297): DB-respawn cycling unmodeled.
        self.despawn_gameobject_now(go);
        // `GetCreatureListWithEntryInGrid(..., pPlayer, NPC_CELEBRAS_REDEEMED,
        // 40.0f)` (cpp 300). `MAR_NPC_CELEBRAS_REDEEMED` reused from content.rs.
        if let Some(player_pos) = self.object_position(player) {
            let celebras: Vec<ObjectGuid> = self
                .creatures
                .values()
                .filter(|c| c.info.entry == MAR_NPC_CELEBRAS_REDEEMED)
                .map(|c| {
                    (
                        c.unit.guid(),
                        crate::visibility::dist3d(c.unit.world.position(), player_pos),
                    )
                })
                .filter(|(_, d)| *d <= 40.0)
                .map(|(g, _)| g)
                .collect();
            for _spirit in celebras {
                // NEEDS-MAP-HELPER: `celebrasSpiritAI::BookRead()` (cpp 302-305);
                // no escort-phase dispatcher exists yet.
            }
        }
        true
    }

    /// `GOHello_go_inconspicuous_landmark` (`tanaris.cpp:235-287`).
    /// `CheckCanStartEvent` (cpp 224) / `SetInUse` (cpp 226-232) are
    /// folded in. Always true (default use blocked, cpp 286).
    fn go_hello_inconspicuous_landmark(
        &mut self,
        player: ObjectGuid,
        go: ObjectGuid,
        state: &mut InconspicuousLandmarkGoAi,
    ) -> bool {
        if state.in_use {
            return true;
        }
        // `SetInUse` (cpp 226-232).
        state.in_use = true;
        state.rearm_timer_ms = ILM_REARM_DELAY_MS;
        let _ = self.object_set_field(go, u32::from(offsets::GAMEOBJECT_STATE), GO_STATE_ACTIVE);
        let flags = self.object_get_field(go, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | ILM_GO_FLAG_IN_USE,
        );
        let go_type = self
            .gameobjects
            .get(&go)
            .map_or(u32::MAX, |g| g.info.go_type);
        // Quest gate (cpp 245).
        if go_type == ILM_GAMEOBJECT_TYPE_GOOBER && self.player_quest_incomplete(player, 2_882) {
            let pirate_spawns = [
                (
                    ILM_NPC_PIRATES_1,
                    Position::new(-10_119.85, -4_068.36, 4.55, 1.35),
                ),
                (
                    ILM_NPC_PIRATES_2,
                    Position::new(-10_109.8, -4_054.45, 5.64, 3.17),
                ),
                (
                    ILM_NPC_PIRATES_3,
                    Position::new(-10_127.8, -4_047.04, 4.50, 5.07),
                ),
            ];
            for (entry, at) in pirate_spawns {
                if let Some(pirate) = self.summon_creature(
                    entry,
                    at,
                    go,
                    ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    ILM_PIRATE_DESPAWN_MS,
                ) {
                    self.attack_start(pirate, player);
                }
            }
            // `extraPirateType` rolls (cpp 263-277).
            let mut extra = [ILM_NPC_PIRATES_1, ILM_NPC_PIRATES_2];
            for slot in &mut extra {
                *slot = match self.spell_rng().irand(0, 2) {
                    0 => ILM_NPC_PIRATES_1,
                    1 => ILM_NPC_PIRATES_2,
                    _ => ILM_NPC_PIRATES_3,
                };
            }
            let extra_spawns = [
                Position::new(-10_113.952, -4_040.484_4, 5.174_251, 4.300_828),
                Position::new(-10_136.779, -4_063.175, 4.787_039, 0.526_417),
            ];
            for (entry, at) in extra.iter().zip(extra_spawns) {
                if let Some(pirate) = self.summon_creature(
                    *entry,
                    at,
                    go,
                    ILM_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN,
                    ILM_PIRATE_DESPAWN_MS,
                ) {
                    self.attack_start(pirate, player);
                }
            }
        }
        true
    }

    /// `go_panther_cage` (`thousand_needles.cpp:312-326`). Stateless
    /// (no GOAI). False = the cage opens via default use (cpp 324-325).
    fn go_hello_panther_cage(&mut self, player: ObjectGuid, go: ObjectGuid) -> bool {
        // Quest gate (cpp 314).
        if self.player_quest_incomplete(player, 5_151)
            && let Some(go_pos) = self.object_position(go)
        {
            let panther = self
                .creatures
                .iter()
                .filter(|(_, c)| c.info.entry == PC_ENRAGED_PANTHER && c.unit.is_alive())
                .map(|(g, c)| {
                    (
                        *g,
                        crate::visibility::dist3d(c.unit.world.position(), go_pos),
                    )
                })
                .filter(|(_, d)| *d <= 5.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(g, _)| g);
            if let Some(panther) = panther {
                let flags = self.object_get_field(panther, offsets::UNIT_FIELD_FLAGS);
                let _ = self.object_set_field(
                    panther,
                    u32::from(offsets::UNIT_FIELD_FLAGS),
                    flags & !(PC_UNIT_FLAG_SPAWNING | PC_UNIT_FLAG_IMMUNE_TO_PLAYER),
                );
                self.attack_start(panther, player);
            }
        }
        false
    }

    // ------------------------------------------------ gameobject use

    /// `GameObject::Use` subset: GO AI `OnUse`, then
    /// `pGOHello` scripts, then the default
    /// door/button toggle. Called from
    /// `CMSG_GAMEOBJ_USE`.
    pub fn gameobject_use(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(go_pos) = self.object_position(go_guid) else {
            return;
        };
        let Some(player_pos) = self.unit_position(player) else {
            return;
        };
        if crate::visibility::dist2d(player_pos, go_pos) > 10.0 {
            return;
        }
        // BG flag click (`GAMEOBJECT_TYPE_FLAGSTAND` 24 /
        // `FLAGDROP` 26): the fork dispatches inside the
        // type switch after `CanUseBattleGroundObject`.
        // UNMODELED in the gate: mounted/total-immune
        // arms (no mounted/immunity runtime reads here).
        let go_type_pre = self
            .gameobjects
            .get(&go_guid)
            .map_or(u32::MAX, |g| g.info.go_type);
        if (go_type_pre == 24 || go_type_pre == 26) && self.bg.is_some() {
            let sor = self.player_has_spirit_of_redemption(player);
            if !sor {
                self.remove_spells_causing_aura(player, mangos_spells::defines::aura::MOD_STEALTH);
                self.remove_spells_causing_aura(
                    player,
                    mangos_spells::defines::aura::MOD_INVISIBILITY,
                );
                self.bg_event_clicked_on_flag(player, go_guid);
            }
            return;
        }
        if self.go_ai_on_use(player, go_guid) {
            return;
        }
        if self.go_hello(player, go_guid) {
            return;
        }
        // Default door/button toggle subset
        // (`UseDoorOrButton` without the auto-close
        // cooldown / linked-trap tail) + the
        // `sGameObjectScripts` start.
        let go_type = self
            .gameobjects
            .get(&go_guid)
            .map_or(u32::MAX, |g| g.info.go_type);
        if go_type == 0 || go_type == 1 {
            let state = self.go_state(go_guid);
            let next = if state == GO_STATE_READY {
                GO_STATE_ACTIVE
            } else {
                GO_STATE_READY
            };
            let _ = self.object_set_field(go_guid, u32::from(offsets::GAMEOBJECT_STATE), next);
            self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
            return;
        }
        if go_type == 2 {
            // `GAMEOBJECT_TYPE_QUESTGIVER` (`GameObject.cpp:1411`):
            // script hello first; the quest-list send is
            // actor-side in both fork paths (the scarab
            // gong script sends PreparedQuest itself).
            let _handled = self.gossip_script_on_hello_go(player, go_guid);
            self.events.push(crate::map::MapEvent::QuestGiverHello {
                player,
                object: go_guid,
            });
            return;
        }
        if go_type == 10 {
            self.go_use_goober(player, go_guid);
            return;
        }
        if go_type == 3 {
            self.go_use_chest(player, go_guid);
            return;
        }
        if go_type == mangos_world_data::gameobject_template::TYPE_FISHINGNODE {
            self.go_use_fishing_bobber(player, go_guid);
            return;
        }
        if go_type == mangos_world_data::gameobject_template::TYPE_FISHINGHOLE {
            self.go_use_fishing_hole(player, go_guid);
            return;
        }
        if go_type == 13 {
            self.go_use_camera(player, go_guid);
        }
    }

    /// `GAMEOBJECT_TYPE_CHEST` use subset (fork
    /// `HandleGameObjectUseOpcode` gates +
    /// `GameObject::Use` chest arm,
    /// `GameObject.cpp:1426-1433`): is-spawned
    /// exploit guard, `NO_INTERACT` gate (the
    /// `IsAtInteractDistance` band already gates at
    /// the top of `gameobject_use`; `PlayerCanUse`
    /// has no chest arm beyond
    /// `IsUseRequirementMet`, whose requirement
    /// table is unmodeled), looting-cancel aura
    /// strip, DB script start + linked trap, then
    /// the `GetSpellForLock` `OpenLock` indirection
    /// into the GO loot window (fork opens chests
    /// through the `OpenLock` spell's `SendLoot`; the
    /// cast pipeline has no GO target yet, so direct
    /// use validates the lock the same way).
    fn go_use_chest(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        // `GO_FLAG_NO_INTERACT` (`GameObjectDefines.h:79`).
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        const AURA_INTERRUPT_LOOTING_CANCELS: u32 = 0x0000_0800;
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // Additional exploit guard (fork
        // `SpellHandler.cpp:261`): despawned chests
        // never open.
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
        {
            return;
        }
        // Never expect this opcode for non-intractable
        // GOs (fork `:270`).
        if self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0 {
            return;
        }
        self.remove_auras_with_interrupt_flags(player, AURA_INTERRUPT_LOOTING_CANCELS, 0);
        // Fork `Use` chest arm: script start + linked
        // trap, then return (the window below is the
        // OpenLock-spell indirection).
        self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
        self.go_trigger_linked(player, go_guid);
        if !self.go_open_lock_known(player, info.data_u32(0)) {
            return;
        }
        self.open_go_loot_window(player, go_guid);
    }

    /// `GAMEOBJECT_TYPE_FISHINGNODE` use (fork
    /// `GameObject::Use`, `GameObject.cpp:1589-1686`):
    /// owner-only; at `GO_READY` the zone-skill roll
    /// (`skill - zone + 5` vs `irand(1, 100)`, subzone
    /// row else zone row, fork `:1603-1622`) decides
    /// the catch. A success near a pool redirects to
    /// that hole (`:1672-1678`); with the fork
    /// `SkillFail` defaults (loot/gain false,
    /// pool-rescue true) a failure escapes with no
    /// window and no gain (`:1680-1687`). Every arm
    /// but the owner reject ends the channel
    /// (`FinishSpell`, fork `:1690`); the bobber
    /// retires on escape, redirect, and (through the
    /// window release) on catch.
    fn go_use_fishing_bobber(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        use crate::gameobjects::{
            FISHING_HOLE_SEARCH_RANGE, GO_LOOT_JUST_DEACTIVATED, GO_LOOT_NOT_READY, GO_LOOT_READY,
        };
        use crate::loot::{LOOT_FISHING, LOOT_FISHING_FAIL, LOOT_FISHINGHOLE, SKILL_FISHING};
        use mangos_protocol::opcode_table::opcode_id;
        use mangos_protocol::world::WorldPacket;
        /// `SkillFail.Loot.Fishing` (`World.cpp:699`):
        /// fork default false. The junk window only
        /// opens under a non-default config, so the
        /// slice keeps the arm fork-shaped but never
        /// takes it (config plumbing is out of slice).
        const SKILL_FAIL_LOOT_FISHING: bool = false;
        // `HandleGameObjectUseOpcode` gates (fork
        // `SpellHandler.cpp:261-270`): despawned and
        // `NO_INTERACT` objects never reach `Use`
        // (`PlayerCanUse` has no fishing arm beyond
        // the unmodeled requirement table).
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
            || self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0
        {
            return;
        }
        // Fork `:1592-1596`: players only (the
        // dispatcher is player-only) and owner-only.
        if self.go_owner_guid(go_guid) != player {
            return;
        }
        let loot_state = self
            .go_runtime
            .get(&go_guid)
            .map_or(GO_LOOT_NOT_READY, |r| r.loot_state);
        // Fork `:1693-1694`: a spent bobber ignores
        // the use (the tick deletes it).
        if loot_state == GO_LOOT_JUST_DEACTIVATED {
            self.finish_channeled_spell(player);
            return;
        }
        if loot_state != GO_LOOT_READY {
            // Fork `:1696-1704`: pre-splash uses hook
            // the channel, notify, and retire.
            if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                r.loot_state = GO_LOOT_JUST_DEACTIVATED;
            }
            self.go_set_just_deactivated(go_guid);
            self.finish_channeled_spell(player);
            let packet = WorldPacket::with_body(opcode_id::SMSG_FISH_NOT_HOOKED, Vec::new());
            self.send_to_player(player, packet);
            return;
        }
        let Some(go_pos) = self.object_position(go_guid) else {
            self.finish_channeled_spell(player);
            return;
        };
        let (zone, subzone) = self.zone_and_area_id(go_pos);
        let mut zone_skill = self.stores.fishing_base_skills.get(subzone);
        if zone_skill == 0 {
            zone_skill = self.stores.fishing_base_skills.get(zone);
        }
        #[allow(clippy::cast_possible_wrap)]
        let skill = self
            .players
            .get(&player)
            .map_or(0, |e| Self::skill_value(&e.player, SKILL_FISHING)) as i32;
        let chance = skill - zone_skill + 5;
        let roll = self.spell_rng().irand(1, 100);
        // Fork `:1624`: the roll only matters past
        // the base skill.
        let success = skill >= zone_skill && chance >= roll;
        // Fork `:1628-1645`: with the
        // `SkillFail.Possible.FishingPool` default
        // (true) a failed roll stands — only a success
        // looks for a pool to redirect to.
        let hole = if success {
            self.lookup_fishing_hole_around(go_guid, FISHING_HOLE_SEARCH_RANGE)
        } else {
            None
        };
        // Fork `:1647` (`SkillFail.Gain.Fishing`
        // default false): gains on success only.
        if success {
            self.update_fishing_skill(player);
        }
        // Fork `:1650-1687`: the junk window only
        // opens under `SkillFail.Loot.Fishing`
        // (default false); otherwise a failure
        // escapes with no window.
        if success {
            self.unit_remove_gameobject_ref(player, go_guid);
            self.go_set_owner_guid(go_guid, player);
            if let Some(hole) = hole {
                self.open_fishing_loot_window(player, hole, LOOT_FISHINGHOLE);
                if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                    r.loot_state = GO_LOOT_JUST_DEACTIVATED;
                }
                self.go_set_just_deactivated(go_guid);
            } else {
                self.open_fishing_loot_window(player, go_guid, LOOT_FISHING);
            }
        } else if SKILL_FAIL_LOOT_FISHING {
            self.unit_remove_gameobject_ref(player, go_guid);
            self.go_set_owner_guid(go_guid, player);
            self.open_fishing_loot_window(player, go_guid, LOOT_FISHING_FAIL);
        } else {
            if let Some(r) = self.go_runtime.get_mut(&go_guid) {
                r.loot_state = GO_LOOT_JUST_DEACTIVATED;
            }
            self.go_set_just_deactivated(go_guid);
            let packet = WorldPacket::with_body(opcode_id::SMSG_FISH_ESCAPED, Vec::new());
            self.send_to_player(player, packet);
        }
        self.finish_channeled_spell(player);
    }

    /// `GAMEOBJECT_TYPE_FISHINGHOLE` use (fork
    /// `GameObject::Use`, `GameObject.cpp:1802-1811`):
    /// straight into the pool window.
    fn go_use_fishing_hole(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        use crate::loot::LOOT_FISHINGHOLE;
        // Same opcode gates as the bobber arm (fork
        // `SpellHandler.cpp:261-270`).
        const GO_FLAG_NO_INTERACT: u32 = 0x10;
        if !self
            .gameobjects
            .get(&go_guid)
            .is_some_and(mangos_entities::gameobject::GameObject::is_spawned)
            || self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS) & GO_FLAG_NO_INTERACT != 0
        {
            return;
        }
        self.open_fishing_loot_window(player, go_guid, LOOT_FISHINGHOLE);
    }

    /// `GAMEOBJECT_TYPE_GOOBER` use subset
    /// (`GameObject::Use`, `GameObject.cpp:1507`):
    /// page text, quest gate, process-event / DB
    /// script start, ACTIVE state. UNMODELED tails:
    /// GO gossip (`goober.gossipID`, no GO gossip
    /// session plumbing), `RewardPlayerAndGroupAtCast`
    /// GO-cast quest credit, linked trap, custom
    /// anim, auto-close/loot-state cooldown.
    fn go_use_goober(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // `goober.pageId` (data7) -> SMSG_GAMEOBJECT_PAGETEXT.
        if info.data_u32(7) != 0 {
            use mangos_protocol::buffer::PacketWriter;
            let mut writer = PacketWriter::new();
            writer.write_u64_le(go_guid.raw());
            let mut packet = mangos_protocol::world::WorldPacket::new(
                mangos_protocol::opcode_table::opcode_id::SMSG_GAMEOBJECT_PAGETEXT,
            );
            packet.take_writer(writer);
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
        }
        // Quest gate (`goober.questId`, data1): an
        // existing template with the player not on
        // INCOMPLETE aborts the whole use.
        let quest_id = info.data[1];
        if quest_id > 0 {
            #[allow(clippy::cast_sign_loss)]
            let quest_id = quest_id as u32;
            if self.stores.quest_templates.get(quest_id).is_some()
                && !self.player_quest_incomplete(player, quest_id)
            {
                return;
            }
        }
        // `goober.eventId` (data2): C++ process event,
        // else the DB `event_scripts` arm; no event id
        // runs the per-spawn `gameobject_scripts`.
        let event_id = info.data_u32(2);
        if event_id != 0 {
            if !self.process_event(event_id, Some(player), Some(go_guid), true) {
                self.scripts_start_event(event_id, player, go_guid);
            }
        } else {
            self.scripts_start_gameobject(go_guid.counter(), player, go_guid);
        }
        // IN_USE flag + ACTIVE state (loot-state /
        // auto-close subset as the door arm).
        let flags = self.object_get_field(go_guid, offsets::GAMEOBJECT_FLAGS);
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_FLAGS),
            flags | 0x0001,
        );
        let _ = self.object_set_field(
            go_guid,
            u32::from(offsets::GAMEOBJECT_STATE),
            GO_STATE_ACTIVE,
        );
        // `Use` tail (`GameObject.cpp:1923`): the
        // GO casts `goober.spellId` (data10) on the
        // user (Tier 4 B0-5 GO casting).
        let spell_id = info.data_u32(10);
        if spell_id != 0 {
            self.go_cast_spell(go_guid, spell_id, player);
        }
    }

    /// `GAMEOBJECT_TYPE_CAMERA` use subset
    /// (`GameObject.cpp:1569`): cinematic start +
    /// `camera.eventID` (data1) process event / DB arm.
    fn go_use_camera(&mut self, player: ObjectGuid, go_guid: ObjectGuid) {
        let Some(info) = self.gameobjects.get(&go_guid).map(|g| g.info.clone()) else {
            return;
        };
        // `camera.cinematicId` (data0).
        let cinematic_id = info.data_u32(0);
        if cinematic_id != 0 {
            use mangos_protocol::buffer::PacketWriter;
            let mut writer = PacketWriter::new();
            writer.write_u32_le(cinematic_id);
            let mut packet = mangos_protocol::world::WorldPacket::new(
                mangos_protocol::opcode_table::opcode_id::SMSG_TRIGGER_CINEMATIC,
            );
            packet.take_writer(writer);
            self.events
                .push(crate::map::MapEvent::Packet { to: player, packet });
        }
        let event_id = info.data_u32(1);
        if event_id != 0 && !self.process_event(event_id, Some(player), Some(go_guid), true) {
            self.scripts_start_event(event_id, player, go_guid);
        }
    }

    // ------------------------------------------------ Mr. Smite

    /// `boss_mr_smiteAI::Reset`.
    pub(crate) fn smite_reset(&mut self, guid: ObjectGuid) {
        let equip_id = self.creatures.get(&guid).map_or(0, |c| c.info.equipment_id);
        if let Some(ai) = self.ai.get_mut(&guid) {
            ai.script = Some(CreatureScriptAi::MrSmite(SmiteState::new()));
        }
        self.creature_load_equipment(guid, equip_id);
    }

    fn do_cast_spell_if_can(
        &mut self,
        guid: ObjectGuid,
        spell_id: u32,
        target: CastTarget,
    ) -> bool {
        self.cast_spell(
            guid,
            spell_id,
            target,
            CastOptions {
                triggered: false,
                triggered_by_aura: false,
                skip_known: true,
                cast_item: None,
                custom_base_points: [None; 3],
                triggered_by_aura_spell: 0,
                triggered_by_spell: 0,
            },
        ) == CastOutcome::Started
    }

    pub(crate) fn creature_health_percent(&self, guid: ObjectGuid) -> f32 {
        let cur = f64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_HEALTH));
        let max = f64::from(self.unit_value_u32(guid, offsets::UNIT_FIELD_MAXHEALTH));
        if max == 0.0 {
            return 100.0;
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            (cur * 100.0 / max) as f32
        }
    }

    /// The equip-phase branch of `UpdateAI` (also runs
    /// with no victim, as in C++).
    fn smite_equip_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let due = {
            let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) else {
                return;
            };
            if smite.equip_timer_ms > 0 {
                if smite.equip_timer_ms > diff_ms {
                    smite.equip_timer_ms -= diff_ms;
                    return;
                }
                smite.equip_timer_ms = 0;
            }
            smite.phase
        };
        match due {
            SmitePhase::EquipStart => self.smite_phase_equip_start(guid),
            SmitePhase::EquipProcess => self.smite_phase_equip_process(guid),
            SmitePhase::EquipEnd => self.smite_phase_equip_end(guid),
            _ => {}
        }
    }

    fn smite_phase_equip_start(&mut self, guid: ObjectGuid) {
        let Some(chest) = self
            .unit_position(guid)
            .and_then(|_| self.find_gameobject(GO_SMITE_CHEST, None))
        else {
            if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
                smite.phase = SmitePhase::EquipProcess;
            }
            return;
        };
        let chest_pos = self.object_position(chest).unwrap_or_default();
        let my_pos = self.unit_position(guid).unwrap_or_default();
        // `GetContactPoint(.., CONTACT_DISTANCE)`.
        let dx = my_pos.x - chest_pos.x;
        let dy = my_pos.y - chest_pos.y;
        let len = (dx * dx + dy * dy).sqrt().max(0.01);
        let contact = Position::new(
            chest_pos.x + dx / len * 1.5,
            chest_pos.y + dy / len * 1.5,
            chest_pos.z,
            0.0,
        );
        self.stop_moving(guid);
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.phase = SmitePhase::EquipNull;
            smite.in_spline = true;
        }
        self.creature_move_point(guid, 0, contact, 0, 0.0, -10.0);
    }

    /// `MovementInform`/`SplineFinished` while running
    /// to the chest.
    pub(crate) fn smite_spline_finished(&mut self, guid: ObjectGuid) {
        let equiping = self
            .ai
            .get(&guid)
            .and_then(|ai| ai.smite())
            .is_some_and(|s| s.equiping);
        if !equiping {
            return;
        }
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.in_spline = false;
        }
        self.creature_load_equipment(guid, 0);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_UNARMED);
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_KNEEL);
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.equip_timer_ms = 3000;
            smite.phase = SmitePhase::EquipProcess;
        }
    }

    fn smite_phase_equip_process(&mut self, guid: ObjectGuid) {
        if self.creature_health_percent(guid) < 33.0 {
            self.set_virtual_item_by_id(guid, 0, EQUIP_ID_HAMMER);
            self.set_virtual_item_by_id(guid, 1, 0);
            self.set_virtual_item_by_id(guid, 2, 0);
            self.do_cast_spell_if_can(guid, SPELL_SMITE_HAMMER, CastTarget::SelfCast);
        } else {
            self.set_virtual_item_by_id(guid, 0, EQUIP_ID_AXE);
            self.set_virtual_item_by_id(guid, 1, EQUIP_ID_AXE);
            self.set_virtual_item_by_id(guid, 2, 0);
        }
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_1, 0, STAND_STATE_STAND);
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.phase = SmitePhase::EquipEnd;
            smite.equip_timer_ms = 1000;
        }
    }

    fn smite_phase_equip_end(&mut self, guid: ObjectGuid) {
        let Some(victim) = self.threat_targets_sorted(guid).first().copied() else {
            self.enter_evade_mode(guid);
            return;
        };
        self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_MELEE);
        let phase = if self.creature_health_percent(guid) < 33.0 {
            SmitePhase::Phase3
        } else {
            SmitePhase::Phase2
        };
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.phase = phase;
            smite.equiping = false;
        }
        self.attack_start(guid, victim);
        self.creature_move_chase(guid, victim, 0.0, 0.0);
    }

    fn smite_start_equip(&mut self, guid: ObjectGuid, say: i32) {
        self.do_script_text(say, guid, None, -1);
        self.stop_moving(guid);
        self.attack_stop(guid);
        if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
            smite.phase = SmitePhase::EquipStart;
            smite.equip_timer_ms = 2500;
            smite.equiping = true;
        }
    }

    /// `boss_mr_smiteAI::UpdateAI` (called instead of
    /// the generic creature update for script-bound
    /// Smite).
    #[allow(clippy::too_many_lines)] // fork UpdateAI transcription
    pub(crate) fn update_smite(&mut self, guid: ObjectGuid, diff_ms: u32) {
        let phase = {
            let Some(smite) = self.ai.get(&guid).and_then(|ai| ai.smite()) else {
                return;
            };
            smite.phase
        };
        // Equip phases run with or without a victim
        // (AttackStop cleared it), mirroring C++.
        if matches!(
            phase,
            SmitePhase::EquipNull
                | SmitePhase::EquipStart
                | SmitePhase::EquipProcess
                | SmitePhase::EquipEnd
        ) {
            self.smite_equip_update(guid, diff_ms);
            return;
        }
        let Some(victim) = self.get_hostile_target(guid) else {
            if self.ai_in_combat(guid) {
                self.enter_evade_mode(guid);
            } else {
                // `MoveInLineOfSight` proximity aggro
                // (the ScriptedAI base behavior).
                self.try_proximity_aggro(guid);
            }
            return;
        };
        if self.should_leash_evade(guid) {
            self.enter_evade_mode(guid);
            return;
        }
        let current_victim = self.unit_victim(guid);
        if current_victim != Some(victim) {
            self.attack_start(guid, victim);
        }
        if self.motion_type_of(guid) != crate::motion::CHASE_MOTION_TYPE
            || self.chase_target_of(guid) != Some(victim)
        {
            self.creature_move_chase(guid, victim, 0.0, 0.0);
        }
        let health_pct = self.creature_health_percent(guid);
        match phase {
            SmitePhase::Phase1 => {
                if health_pct < 66.0
                    && self.do_cast_spell_if_can(guid, SPELL_SMITE_STOMP, CastTarget::SelfCast)
                {
                    let say = if health_pct < 33.0 {
                        SAY_PHASE_3
                    } else {
                        SAY_PHASE_2
                    };
                    self.smite_start_equip(guid, say);
                    self.cancel_aura(guid, SPELL_NIBLE_REFLEXES);
                }
            }
            SmitePhase::Phase2 => {
                let due = {
                    let smite = self
                        .ai
                        .get_mut(&guid)
                        .and_then(|ai| ai.smite_mut())
                        .expect("smite");
                    if smite.thrash_timer_ms < diff_ms {
                        true
                    } else {
                        smite.thrash_timer_ms -= diff_ms;
                        false
                    }
                };
                if due && self.do_cast_spell_if_can(guid, SPELL_THRASH, CastTarget::Unit(victim)) {
                    let next = self.rng.urand(1500, 4000);
                    if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
                        smite.thrash_timer_ms = next;
                    }
                }
                if health_pct < 33.0
                    && self.do_cast_spell_if_can(guid, SPELL_SMITE_STOMP, CastTarget::SelfCast)
                {
                    self.smite_start_equip(guid, SAY_PHASE_3);
                }
            }
            SmitePhase::Phase3 => {
                let due = {
                    let smite = self
                        .ai
                        .get_mut(&guid)
                        .and_then(|ai| ai.smite_mut())
                        .expect("smite");
                    if smite.slam_timer_ms < diff_ms {
                        true
                    } else {
                        smite.slam_timer_ms -= diff_ms;
                        false
                    }
                };
                if due
                    && self.do_cast_spell_if_can(guid, SPELL_SMITE_SLAM, CastTarget::Unit(victim))
                {
                    if let Some(smite) = self.ai.get_mut(&guid).and_then(|ai| ai.smite_mut()) {
                        smite.slam_timer_ms = 11_000;
                    }
                }
            }
            _ => {}
        }
    }

    // -- CreatureAI script dispatchers (Tier 3 Slice 2 step 3) --
    // Arm blocks between the exemplar arms and the catch-all are
    // generated from the lane manifest at splice time
    // (`@ARMS:<hook>` markers consumed by the prep script).

    /// `CreatureAI::Reset` dispatch (ctor + evade base).
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_reset(&mut self, guid: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::MrSmite(_)) => self.smite_reset(guid),
            Some(CreatureScriptAi::DaphneStilwell(_)) => self.daphne_reset(guid),
            Some(CreatureScriptAi::Herod(_)) => self.herod_reset(guid),
            Some(CreatureScriptAi::ScarletTrainee(_)) => self.trainee_reset(guid),
            Some(CreatureScriptAi::RottingMaggot(_)) => self.rotting_maggot_reset(guid),
            Some(CreatureScriptAi::Anubshiah(_)) => self.anubshiah_reset(guid),
            Some(CreatureScriptAi::Doomrel(_)) => self.doomrel_reset(guid),
            Some(CreatureScriptAi::EmperorThaurissan(_)) => self.emperor_thaurissan_reset(guid),
            Some(CreatureScriptAi::GeneralAngerforge(_)) => self.general_angerforge_reset(guid),
            Some(CreatureScriptAi::GoroshTheDervish(_)) => self.gorosh_the_dervish_reset(guid),
            Some(CreatureScriptAi::Grizzle(_)) => self.grizzle_reset(guid),
            Some(CreatureScriptAi::HighInterrogatorGerstahn(_)) => self.gerstahn_reset(guid),
            Some(CreatureScriptAi::Magmus(_)) => self.magmus_reset(guid),
            Some(CreatureScriptAi::MoiraBronzebeard(_)) => self.moira_bronzebeard_reset(guid),
            Some(CreatureScriptAi::PluggerSpazzring(_)) => self.plugger_spazzring_reset(guid),
            Some(CreatureScriptAi::Phalanx(_)) => self.phalanx_reset(guid),
            Some(CreatureScriptAi::GolemLordArgelmach(_)) => self.golem_lord_argelmach_reset(guid),
            Some(CreatureScriptAi::Korv(_)) => self.korv_reset(guid),
            Some(CreatureScriptAi::Lefty(_)) => self.lefty_reset(guid),
            Some(CreatureScriptAi::MalgenLongspear(_)) => self.malgen_longspear_reset(guid),
            Some(CreatureScriptAi::MistressNagmara(_)) => self.mistress_nagmara_reset(guid),
            Some(CreatureScriptAi::SnokhBlackspine(_)) => self.snokh_blackspine_reset(guid),
            Some(CreatureScriptAi::Theldren(_)) => self.theldren_reset(guid),
            Some(CreatureScriptAi::VaJashni(_)) => self.va_jashni_reset(guid),
            Some(CreatureScriptAi::Volida(_)) => self.volida_reset(guid),
            Some(CreatureScriptAi::WatchmanDoomgrip(_)) => self.watchman_doomgrip_reset(guid),
            Some(CreatureScriptAi::Broodlord(_)) => self.broodlord_reset(guid),
            Some(CreatureScriptAi::Chromaggus(_)) => self.chromaggus_reset(guid),
            Some(CreatureScriptAi::Ebonroc(_)) => self.ebonroc_reset(guid),
            Some(CreatureScriptAi::Firemaw(_)) => self.firemaw_reset(guid),
            Some(CreatureScriptAi::Flamegor(_)) => self.flamegor_reset(guid),
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_reset(guid),
            Some(CreatureScriptAi::Razorgore(_)) => self.razorgore_reset(guid),
            Some(CreatureScriptAi::Vaelastrasz(_)) => self.vaelastrasz_reset(guid),
            Some(CreatureScriptAi::VictorNefarius(_)) => self.victor_nefarius_reset(guid),
            Some(CreatureScriptAi::CorruptedTotem(_)) => self.corrupted_totem_reset(guid),
            Some(CreatureScriptAi::DeathTalonCaptain(_)) => self.death_talon_captain_reset(guid),
            Some(CreatureScriptAi::DeathTalonSeether(_)) => self.death_talon_seether_reset(guid),
            Some(CreatureScriptAi::TriggerOrbOfCommand(_)) => self.trigger_orb_reset(guid),
            Some(CreatureScriptAi::BaronGeddon(_)) => self.geddon_reset(guid),
            Some(CreatureScriptAi::Garr(_)) => self.garr_reset(guid),
            Some(CreatureScriptAi::Gehennas(_)) => self.gehennas_reset(guid),
            Some(CreatureScriptAi::Golemagg(_)) => self.golemagg_reset(guid),
            Some(CreatureScriptAi::Lucifron(_)) => self.lucifron_reset(guid),
            Some(CreatureScriptAi::Majordomo(_)) => self.majordomo_reset(guid),
            Some(CreatureScriptAi::Ragnaros(_)) => self.ragnaros_reset(guid),
            Some(CreatureScriptAi::Shazzrah(_)) => self.shazzrah_reset(guid),
            Some(CreatureScriptAi::Sulfuron(_)) => self.sulfuron_reset(guid),
            Some(CreatureScriptAi::AncientCoreHound(_)) => self.ancient_hound_reset(guid),
            Some(CreatureScriptAi::CoreHound(_)) => self.core_hound_reset(guid),
            Some(CreatureScriptAi::CoreRager(_)) => self.core_rager_reset(guid),
            Some(CreatureScriptAi::Firelord(_)) => self.firelord_reset(guid),
            Some(CreatureScriptAi::Firesworn(_)) => self.firesworn_reset(guid),
            Some(CreatureScriptAi::Firewalker(_)) => self.firewalker_reset(guid),
            Some(CreatureScriptAi::LavaSurger(_)) => self.lava_surger_reset(guid),
            Some(CreatureScriptAi::Halycon(_)) => self.halycon_reset(guid),
            Some(CreatureScriptAi::HighlordOmokk(_)) => self.highlord_omokk_reset(guid),
            Some(CreatureScriptAi::OverlordWyrmthalak(_)) => self.overlord_wyrmthalak_reset(guid),
            Some(CreatureScriptAi::ShadowVosh(_)) => self.shadow_vosh_reset(guid),
            Some(CreatureScriptAi::TheBeast(_)) => self.the_beast_reset(guid),
            Some(CreatureScriptAi::WarmasterVoone(_)) => self.warmaster_voone_reset(guid),
            Some(CreatureScriptAi::BlackhandVeteran(_)) => self.blackhand_veteran_reset(guid),
            Some(CreatureScriptAi::Klinfran(_)) => self.klinfran_reset(guid),
            Some(CreatureScriptAi::UrokEnforcer(_)) => self.urok_enforcer_reset(guid),
            Some(CreatureScriptAi::UrokOgreMagus(_)) => self.urok_ogre_magus_reset(guid),
            Some(CreatureScriptAi::BaronessAnastari(_)) => self.anastari_reset(guid),
            Some(CreatureScriptAi::CannonMasterWilley(_)) => self.willey_reset(guid),
            Some(CreatureScriptAi::DathrohanBalnazzar(_)) => self.dathrohan_reset(guid),
            Some(CreatureScriptAi::MagistrateBarthilas(_)) => self.barthilas_reset(guid),
            Some(CreatureScriptAi::MalekiThePallid(_)) => self.maleki_reset(guid),
            Some(CreatureScriptAi::Nerubenkan(_)) => self.nerubenkan_reset(guid),
            Some(CreatureScriptAi::PostmasterMalown(_)) => self.postmaster_reset(guid),
            Some(CreatureScriptAi::RamsteinTheGorger(_)) => self.ramstein_reset(guid),
            Some(CreatureScriptAi::SilverHandBosses(_)) => self.silver_hand_reset(guid),
            Some(CreatureScriptAi::TimmyTheCruel(_)) => self.timmy_reset(guid),
            Some(CreatureScriptAi::FreedSoul) => self.freed_soul_reset(guid),
            Some(CreatureScriptAi::RestlessSoul(_)) => self.restless_soul_reset(guid),
            Some(CreatureScriptAi::CristalZiggurat(_)) => self.cristal_reset(guid),
            Some(CreatureScriptAi::RatPestifere(_)) => self.rat_reset(guid),
            Some(CreatureScriptAi::SpectralGhostlyCitizen(_)) => self.spectral_reset(guid),
            Some(CreatureScriptAi::CrimsonGuardsman(_)) => self.guardsman_reset(guid),
            Some(CreatureScriptAi::Anubrekhan(_)) => self.anubrekhan_reset(guid),
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_reset(guid),
            Some(CreatureScriptAi::Feugen(_)) => self.feugen_reset(guid),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_reset(guid),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_reset(guid),
            Some(CreatureScriptAi::Grobbulus(_)) => self.grobbulus_reset(guid),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_reset(guid),
            Some(CreatureScriptAi::Mograine(_)) => self.mograine_reset(guid),
            Some(CreatureScriptAi::Kelthuzad(_)) => self.kelthuzad_reset(guid),
            Some(CreatureScriptAi::Blaumeux(_)) => self.blaumeux_reset(guid),
            Some(CreatureScriptAi::Loatheb(_)) => self.loatheb_reset(guid),
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_reset(guid),
            Some(CreatureScriptAi::Noth(_)) => self.noth_reset(guid),
            Some(CreatureScriptAi::Patchwerk(_)) => self.patchwerk_reset(guid),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_reset(guid),
            Some(CreatureScriptAi::Sapphiron(_)) => self.sapphiron_reset(guid),
            Some(CreatureScriptAi::Zeliek(_)) => self.zeliek_reset(guid),
            Some(CreatureScriptAi::Stalagg(_)) => self.stalagg_reset(guid),
            Some(CreatureScriptAi::Thaddius(_)) => self.thaddius_reset(guid),
            Some(CreatureScriptAi::Korthazz(_)) => self.korthazz_reset(guid),
            Some(CreatureScriptAi::DarkTouchedWarrior(_)) => self.dark_touched_warrior_reset(guid),
            Some(CreatureScriptAi::DkUnderstudy(_)) => self.dk_understudy_reset(guid),
            Some(CreatureScriptAi::Cryptguard(_)) => self.cryptguard_reset(guid),
            Some(CreatureScriptAi::DiseasedMaggot(_)) => self.diseased_maggot_reset(guid),
            Some(CreatureScriptAi::EyeStalk(_)) => self.eye_stalk_reset(guid),
            Some(CreatureScriptAi::KtGuardian(_)) => self.kt_guardian_reset(guid),
            Some(CreatureScriptAi::KtShadowFissure(_)) => self.kt_shadow_fissure_reset(guid),
            Some(CreatureScriptAi::Webwrap(_)) => self.webwrap_reset(guid),
            Some(CreatureScriptAi::ZombieChow(_)) => self.zombie_chow_reset(guid),
            Some(CreatureScriptAi::NaxxGargoyle(_)) => self.naxx_gargoyle_reset(guid),
            Some(CreatureScriptAi::NaxxPlagueSlime(_)) => self.naxx_plague_slime_reset(guid),
            Some(CreatureScriptAi::SapphironBlizzard(_)) => self.sapphiron_blizzard_reset(guid),
            Some(CreatureScriptAi::TeslaCoil(_)) => self.tesla_coil_reset(guid),
            Some(CreatureScriptAi::KtSoldier(_)) => self.kt_soldier_reset(guid),
            Some(CreatureScriptAi::KtSoulweaver(_)) => self.kt_soulweaver_reset(guid),
            Some(CreatureScriptAi::SpiritOfNaxxramas(_)) => self.spirit_of_naxxramas_reset(guid),
            Some(CreatureScriptAi::ToxicTunnel(_)) => self.toxic_tunnel_reset(guid),
            Some(CreatureScriptAi::KtAbom(_)) => self.kt_abom_reset(guid),
            Some(CreatureScriptAi::RasFrostwhisper(_)) => self.ras_reset(guid),
            Some(CreatureScriptAi::TheolenKrastinov(_)) => self.theolen_reset(guid),
            Some(CreatureScriptAi::IlluciaBarov(_)) => self.illucia_reset(guid),
            Some(CreatureScriptAi::InstructorMalicia(_)) => self.malicia_reset(guid),
            Some(CreatureScriptAi::JandiceBarov(_)) => self.jandice_reset(guid),
            Some(CreatureScriptAi::AlexeiBarov(_)) => self.alexei_reset(guid),
            Some(CreatureScriptAi::LorekeeperPolkelt(_)) => self.polkelt_reset(guid),
            Some(CreatureScriptAi::TheRavenian(_)) => self.ravenian_reset(guid),
            Some(CreatureScriptAi::Vectus(_)) => self.vectus_reset(guid),
            Some(CreatureScriptAi::JandiceIllusion(_)) => self.jandice_illusion_reset(guid),
            Some(CreatureScriptAi::AndorhalTower) => self.andorhal_tower_reset(guid),
            Some(CreatureScriptAi::HighprotectorLorik(_)) => self.lorik_reset(guid),
            Some(CreatureScriptAi::ScholomanceStudent(_)) => self.student_reset(guid),
            Some(CreatureScriptAi::ScourgeCauldron) => self.cauldron_reset(guid),
            Some(CreatureScriptAi::Arlokk(_)) => self.arlokk_reset(guid),
            Some(CreatureScriptAi::Gahzranka(_)) => self.gahzranka_reset(guid),
            Some(CreatureScriptAi::Hakkar(_)) => self.hakkar_reset(guid),
            Some(CreatureScriptAi::Jeklik(_)) => self.jeklik_reset(guid),
            Some(CreatureScriptAi::Jindo(_)) => self.jindo_reset(guid),
            Some(CreatureScriptAi::Mandokir(_)) => self.mandokir_reset(guid),
            Some(CreatureScriptAi::Marli(_)) => self.marli_reset(guid),
            Some(CreatureScriptAi::Renataki(_)) => self.renataki_reset(guid),
            Some(CreatureScriptAi::Venoxis(_)) => self.venoxis_reset(guid),
            Some(CreatureScriptAi::AssistantKryll(_)) => self.kryll_reset(guid),
            Some(CreatureScriptAi::Batrider(_)) => self.batrider_reset(guid),
            Some(CreatureScriptAi::BrainWashTotem(_)) => self.brain_wash_reset(guid),
            Some(CreatureScriptAi::ChainedSpirit(_)) => self.chained_spirit_reset(guid),
            Some(CreatureScriptAi::Ohgan(_)) => self.ohgan_reset(guid),
            Some(CreatureScriptAi::Prowler(_)) => self.prowler_reset(guid),
            Some(CreatureScriptAi::ShadeOfJindo(_)) => self.shade_reset(guid),
            Some(CreatureScriptAi::Yenniku(_)) => self.yenniku_reset(guid),
            Some(CreatureScriptAi::EspritVaudou) => self.vaudou_reset(guid),
            Some(CreatureScriptAi::FilsHakkar(_)) => self.fils_reset(guid),
            Some(CreatureScriptAi::GuruBatRider(_)) => self.guru_reset(guid),
            Some(CreatureScriptAi::GurubashiAxeThrower(_)) => self.axe_thrower_reset(guid),
            Some(CreatureScriptAi::GurubashiBerserker(_)) => self.berserker_reset(guid),
            Some(CreatureScriptAi::HakkariDoctor(_)) => self.hakkari_reset(guid),
            Some(CreatureScriptAi::JinxedVoodooPile(_)) => self.voodoo_pile_reset(guid),
            Some(CreatureScriptAi::PatsHellfireGuy(_)) => self.hellfire_guy_reset(guid),
            Some(CreatureScriptAi::WitchDoctorUnbagwa(_)) => self.unbagwa_reset(guid),
            Some(CreatureScriptAi::ArcanistDoan(_)) => self.arcanist_doan_reset(guid),
            Some(CreatureScriptAi::HighInquisitorFairbanks(_)) => {
                self.high_inquisitor_fairbanks_reset(guid);
            }
            Some(CreatureScriptAi::HoundmasterLoksey(_)) => self.houndmaster_loksey_reset(guid),
            Some(CreatureScriptAi::InterrogatorVishas(_)) => self.interrogator_vishas_reset(guid),
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_reset(guid),
            Some(CreatureScriptAi::Ironaya(_)) => self.ironaya_reset(guid),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_reset(guid),
            Some(CreatureScriptAi::Annora(_)) => self.annora_reset(guid),
            Some(CreatureScriptAi::ArchaedasMinion(_)) => self.archaedas_minion_reset(guid),
            Some(CreatureScriptAi::JadespineBasilisk(_)) => self.jadespine_reset(guid),
            Some(CreatureScriptAi::StoneKeeper(_)) => self.stone_keeper_reset(guid),
            Some(CreatureScriptAi::Bartleby(_)) => self.bartleby_reset(guid),
            Some(CreatureScriptAi::DashelStonefist(_)) => self.dashel_reset(guid),
            Some(CreatureScriptAi::Malfurion(_)) => self.malfurion_reset(guid),
            Some(CreatureScriptAi::NarmFaulk(_)) => self.narm_faulk_reset(guid),
            Some(CreatureScriptAi::ReginaldWindsor(_)) => self.windsor_reset(guid),
            Some(CreatureScriptAi::SquireRowe(_)) => self.rowe_reset(guid),
            Some(CreatureScriptAi::CommanderFelstrom(_)) => self.commander_felstrom_reset(guid),
            Some(CreatureScriptAi::Demetria(_)) => self.demetria_reset(guid),
            Some(CreatureScriptAi::ErisHavenfire(_)) => self.eris_havenfire_reset(guid),
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => self.eris_peasant_reset(guid),
            Some(CreatureScriptAi::GuardDidier(_)) => self.guard_didier_reset(guid),
            Some(CreatureScriptAi::HenzeFaulk(_)) => self.henze_faulk_reset(guid),
            Some(CreatureScriptAi::JosephRedpath(_)) => self.joseph_redpath_reset(guid),
            Some(CreatureScriptAi::Sylvanas(_)) => self.sylvanas_reset(guid),
            Some(CreatureScriptAi::Obsidion(_)) => self.obsidion_reset(guid),
            Some(CreatureScriptAi::SirraVonindi(_)) => self.sirra_vonindi_reset(guid),
            Some(CreatureScriptAi::SlimsFriend(_)) => self.slims_friend_reset(guid),
            Some(CreatureScriptAi::TwilightCorrupter(_)) => self.twilight_corrupter_reset(guid),
            Some(CreatureScriptAi::WatcherBlomberg(_)) => self.watcher_blomberg_reset(guid),
            Some(CreatureScriptAi::Ayamiss(_)) => self.ayamiss_reset(guid),
            Some(CreatureScriptAi::ZaraLarva(_)) => self.zara_larva_reset(guid),
            Some(CreatureScriptAi::Buru(_)) => self.buru_reset(guid),
            Some(CreatureScriptAi::Kurinnaxx(_)) => self.kurinnaxx_reset(guid),
            Some(CreatureScriptAi::Moam(_)) => self.moam_reset(guid),
            Some(CreatureScriptAi::Ossirian(_)) => self.ossirian_reset(guid),
            Some(CreatureScriptAi::GenericRandomMove(_)) => self.generic_random_move_reset(guid),
            Some(CreatureScriptAi::Sandstalker(_)) => self.sandstalker_reset(guid),
            Some(CreatureScriptAi::AnubisathGuardian(_)) => self.anubisath_guardian_reset(guid),
            Some(CreatureScriptAi::OssirianTornado) => self.ossirian_tornado_reset(guid),
            Some(CreatureScriptAi::FleshHunter(_)) => self.flesh_hunter_reset(guid),
            Some(CreatureScriptAi::ObsidianDestroyer(_)) => self.obsidian_destroyer_reset(guid),
            Some(CreatureScriptAi::HiveZaraSoldier(_)) => self.hive_zara_soldier_reset(guid),
            Some(CreatureScriptAi::SilicateFeeder(_)) => self.silicate_feeder_reset(guid),
            Some(CreatureScriptAi::QirajiSwarmguard(_)) => self.qiraji_swarmguard_reset(guid),
            Some(CreatureScriptAi::QirajiGladiator(_)) => self.qiraji_gladiator_reset(guid),
            Some(CreatureScriptAi::HiveZaraStinger(_)) => self.hive_zara_stinger_reset(guid),
            Some(CreatureScriptAi::Tuubid(_)) => self.tuubid_reset(guid),
            Some(CreatureScriptAi::QirajiWarrior(_)) => self.qiraji_warrior_reset(guid),
            Some(CreatureScriptAi::SwarmguardNeedler(_)) => self.swarmguard_needler_reset(guid),
            Some(CreatureScriptAi::Huhuran(_)) => self.huhuran_reset(guid),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_reset(guid),
            Some(CreatureScriptAi::SpawnFankriss(_)) => self.spawn_fankriss_reset(guid),
            Some(CreatureScriptAi::VeknissHatchling(_)) => self.vekniss_hatchling_reset(guid),
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_reset(guid),
            Some(CreatureScriptAi::Kri(_)) => self.kri_reset(guid),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_reset(guid),
            Some(CreatureScriptAi::Vem(_)) => self.vem_reset(guid),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_reset(guid),
            Some(CreatureScriptAi::SarturaRoyalGuard(_)) => self.sartura_royal_guard_reset(guid),
            Some(CreatureScriptAi::VeknissGuardian(_)) => self.vekniss_guardian_reset(guid),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_reset(guid),
            Some(CreatureScriptAi::OuroSpawner(_)) => self.ouro_spawner_reset(guid),
            Some(CreatureScriptAi::DirtMound(_)) => self.dirt_mound_reset(guid),
            Some(CreatureScriptAi::OuroScarab(_)) => self.ouro_scarab_reset(guid),
            Some(CreatureScriptAi::ViscidusGlob(_)) => self.viscidus_glob_reset(guid),
            Some(CreatureScriptAi::ViscidusTrigger(_)) => self.viscidus_trigger_reset(guid),
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_reset(guid),
            Some(CreatureScriptAi::TwinsBug(_)) => self.twins_bug_reset(guid),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_reset(guid),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_reset(guid),
            Some(CreatureScriptAi::EyeTentacle(_)) => self.eye_tentacle_reset(guid),
            Some(CreatureScriptAi::ClawTentacle(_)) => self.claw_tentacle_reset(guid),
            Some(CreatureScriptAi::GiantClawTentacle(_)) => self.giant_claw_tentacle_reset(guid),
            Some(CreatureScriptAi::GiantEyeTentacle(_)) => self.giant_eye_tentacle_reset(guid),
            Some(CreatureScriptAi::FleshTentacle(_)) => self.flesh_tentacle_reset(guid),
            Some(CreatureScriptAi::EyeOfCthun(_)) => self.eye_of_cthun_reset(guid),
            Some(CreatureScriptAi::Cthun(_)) => self.cthun_reset(guid),
            Some(CreatureScriptAi::QirajiMindslayer(_)) => self.qiraji_mindslayer_reset(guid),
            Some(CreatureScriptAi::AnubisathSentinel(_)) => self.anubisath_sentinel_reset(guid),
            Some(CreatureScriptAi::KingGordok(_)) => self.king_gordok_reset(guid),
            Some(CreatureScriptAi::Chorush(_)) => self.chorush_reset(guid),
            Some(CreatureScriptAi::ImmolThar(_)) => self.immol_thar_reset(guid),
            Some(CreatureScriptAi::TendrisWarpwood(_)) => self.tendris_warpwood_reset(guid),
            Some(CreatureScriptAi::Zevrim(_)) => self.zevrim_reset(guid),
            Some(CreatureScriptAi::LordHelNurath(_)) => self.lord_hel_nurath_reset(guid),
            Some(CreatureScriptAi::XorothianDreadsteed(_)) => self.xorothian_dreadsteed_reset(guid),
            Some(CreatureScriptAi::ResteMana(_)) => self.reste_mana_reset(guid),
            Some(CreatureScriptAi::ArcaneAberration(_)) => self.arcane_aberration_reset(guid),
            Some(CreatureScriptAi::ResidualMontruosity(_)) => self.residual_montruosity_reset(guid),
            Some(CreatureScriptAi::MizzleTheCrafty(_)) => self.mizzle_the_crafty_reset(guid),
            Some(CreatureScriptAi::KnotThimblejack) => self.knot_thimblejack_reset(guid),
            Some(CreatureScriptAi::GordokBrute(_)) => self.gordok_brute_reset(guid),
            Some(CreatureScriptAi::Guards(_)) => self.guards_reset(guid),
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_reset(guid),
            Some(CreatureScriptAi::PrinceTortheldrin(_)) => self.prince_tortheldrin_reset(guid),
            Some(CreatureScriptAi::AlzzinTheWildshaper(_)) => {
                self.alzzin_the_wildshaper_reset(guid);
            }
            Some(CreatureScriptAi::AlzzinsMinion) => self.alzzins_minion_reset(guid),
            Some(CreatureScriptAi::Ferra(_)) => self.ferra_reset(guid),
            Some(CreatureScriptAi::MagisterKalendris(_)) => self.magister_kalendris_reset(guid),
            Some(CreatureScriptAi::Mushgog(_)) => self.mushgog_reset(guid),
            Some(CreatureScriptAi::TheRazza(_)) => self.the_razza_reset(guid),
            Some(CreatureScriptAi::SkarrTheUnbreakable(_)) => {
                self.skarr_the_unbreakable_reset(guid);
            }
            Some(CreatureScriptAi::CapturedSpriteDarter(_)) => {
                self.captured_sprite_darter_reset(guid);
            }
            Some(CreatureScriptAi::CelebrasTheCursed(_)) => self.celebras_the_cursed_reset(guid),
            Some(CreatureScriptAi::Landslide(_)) => self.landslide_reset(guid),
            Some(CreatureScriptAi::Noxxion(_)) => self.noxxion_reset(guid),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_reset(guid),
            Some(CreatureScriptAi::SergeantBly(_)) => self.sergeant_bly_reset(guid),
            Some(CreatureScriptAi::WeegliBlastfuse(_)) => self.weegli_blastfuse_reset(guid),
            Some(CreatureScriptAi::WardZumrah(_)) => self.ward_zumrah_reset(guid),
            Some(CreatureScriptAi::EvolvingEctoplasm(_)) => self.evolving_ectoplasm_reset(guid),
            Some(CreatureScriptAi::EnragedFoulweald(_)) => self.enraged_foulweald_reset(guid),
            Some(CreatureScriptAi::Maws(_)) => self.maws_reset(guid),
            Some(CreatureScriptAi::Murkdeep(_)) => self.murkdeep_reset(guid),
            Some(CreatureScriptAi::MagramiSpectre(_)) => self.magrami_spetre_reset(guid),
            Some(CreatureScriptAi::ArchmageTervosh(_)) => self.tervosh_reset(guid),
            Some(CreatureScriptAi::LadyJaina(_)) => self.jaina_reset(guid),
            Some(CreatureScriptAi::Emberstrife(_)) => self.emberstrife_reset(guid),
            Some(CreatureScriptAi::CursedOoze(_)) => self.cursed_ooze_reset(guid),
            Some(CreatureScriptAi::TaintedOoze(_)) => self.tainted_ooze_reset(guid),
            Some(CreatureScriptAi::Eranikus(_)) => self.eranikus_reset(guid),
            Some(CreatureScriptAi::Colossus(_)) => self.colossus_reset(guid),
            Some(CreatureScriptAi::GeologistLarksbane(_)) => self.larksbane_reset(guid),
            Some(CreatureScriptAi::EmissaryRomankhan(_)) => self.romankhan_reset(guid),
            Some(CreatureScriptAi::Anachronos(_)) => self.anachronos_reset(guid),
            Some(CreatureScriptAi::HiveRegalHunterKiller(_)) => self.hunter_killer_reset(guid),
            Some(CreatureScriptAi::KrugSkullSplit(_)) => self.krug_reset(guid),
            Some(CreatureScriptAi::PreciousDevourer(_)) => self.precious_reset(guid),
            Some(CreatureScriptAi::SimoneSeductress(_)) => self.seductress_reset(guid),
            Some(CreatureScriptAi::SimoneInconspicuous(_)) => self.inconspicuous_reset(guid),
            Some(CreatureScriptAi::Polly(_)) => self.polly_reset(guid),
            Some(CreatureScriptAi::TwiggyFlathead(_)) => self.twiggy_reset(guid),
            Some(CreatureScriptAi::SarilusFoulborne(_)) => self.sarilus_reset(guid),
            Some(CreatureScriptAi::PluckyJohnson(_)) => self.plucky_reset(guid),
            Some(CreatureScriptAi::GrenkaBloodscreech(_)) => self.grenka_reset(guid),
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_reset(guid),
            Some(CreatureScriptAi::Artorius(_)) => self.artorius_reset(guid),
            Some(CreatureScriptAi::Merok(_)) => self.merok_reset(guid),
            Some(CreatureScriptAi::Shai(_)) => self.shai_reset(guid),
            Some(CreatureScriptAi::SpiritGuide(_)) => self.spirit_guide_reset(guid),
            Some(CreatureScriptAi::Vanndar(_)) => self.vanndar_reset(guid),
            Some(CreatureScriptAi::Drekthar(_)) => self.drekthar_reset(guid),
            Some(CreatureScriptAi::Balinda(_)) => self.balinda_reset(guid),
            Some(CreatureScriptAi::Galvangar(_)) => self.galvangar_reset(guid),
            Some(CreatureScriptAi::WarMaster(_)) => self.war_master_reset(guid),
            Some(CreatureScriptAi::AlteracBowman(_)) => self.bowman_reset(guid),
            Some(CreatureScriptAi::AlteracDardosh(_)) => self.dardosh_reset(guid),
            Some(CreatureScriptAi::Korrak(_)) => self.korrak_reset(guid),
            Some(CreatureScriptAi::AvWarRider(_)) => self.av_war_rider_reset(guid),
            Some(CreatureScriptAi::AvCommander(_)) => self.av_commander_reset(guid),
            Some(CreatureScriptAi::AvDismount(_)) => self.av_dismount_reset(guid),
            Some(CreatureScriptAi::FrostwolfShaman(_)) => self.frostwolf_shaman_reset(guid),
            Some(CreatureScriptAi::DruidOfGrove(_)) => self.druid_of_grove_reset(guid),
            Some(CreatureScriptAi::AvMineNpc(_)) => self.av_mine_npc_reset(guid),
            Some(CreatureScriptAi::AvMines(_)) => self.av_mines_reset(guid),
            Some(CreatureScriptAi::TrainingDummy(_)) => self.training_dummy_reset(guid),
            Some(CreatureScriptAi::SummonDebug(_)) => self.summon_debug_reset(guid),
            Some(CreatureScriptAi::DragonEmeriss(_)) => self.emeriss_reset(guid),
            Some(CreatureScriptAi::DragonLethon(_)) => self.lethon_reset(guid),
            Some(CreatureScriptAi::DragonTaerar(_)) => self.taerar_reset(guid),
            Some(CreatureScriptAi::DragonYsondre(_)) => self.ysondre_reset(guid),
            Some(CreatureScriptAi::DreamFog(_)) => self.dream_fog_reset(guid),
            Some(CreatureScriptAi::SpiritShade(_)) => self.spirit_shade_reset(guid),
            Some(CreatureScriptAi::ShadeOfTaerar(_)) => self.shade_of_taerar_reset(guid),
            Some(CreatureScriptAi::DementedDruid(_)) => self.demented_druid_reset(guid),
            Some(
                CreatureScriptAi::WateryInvader(_)
                | CreatureScriptAi::WhirlingInvader(_)
                | CreatureScriptAi::BlazingInvader(_)
                | CreatureScriptAi::ThunderingInvader(_),
            ) => self.invader_reset(guid),
            Some(CreatureScriptAi::JeeveeDreadsteed(_)) => self.jeevee_dreadsteed_reset(guid),
            Some(CreatureScriptAi::ChickenCluck(_)) => self.chicken_reset(guid),
            Some(CreatureScriptAi::Doctor(_)) => self.doctor_reset(guid),
            Some(CreatureScriptAi::InjuredPatient(_)) => self.patient_reset(guid),
            Some(CreatureScriptAi::TonkMine(_)) => self.tonk_mine_reset(guid),
            Some(CreatureScriptAi::TonkMortar(_)) => self.tonk_mortar_reset(guid),
            Some(CreatureScriptAi::SteamTonk(_)) => self.steam_tonk_reset(guid),
            Some(CreatureScriptAi::FelhoundMinion(_)) => self.felhounds_reset(guid),
            Some(CreatureScriptAi::BattleChicken(_)) => self.battle_chicken_reset(guid),
            Some(CreatureScriptAi::ArcaniteDragonling(_)) => self.dragonling_reset(guid),
            Some(CreatureScriptAi::EmeraldWhelp(_)) => self.emerald_whelp_reset(guid),
            Some(CreatureScriptAi::CannonballRunner) => self.cannonball_runner_reset(guid),
            Some(CreatureScriptAi::Cleaner(_)) => self.cleaner_reset(guid),
            Some(CreatureScriptAi::FireworkGuy(_)) => self.firework_reset(guid),
            Some(CreatureScriptAi::SummonPossessed) => self.summon_possessed_reset(guid),
            Some(CreatureScriptAi::RiggleBassbait(_)) => self.riggle_reset(guid),
            Some(CreatureScriptAi::TargetDummy(_)) => self.target_dummy_reset(guid),
            Some(CreatureScriptAi::Shahram(_)) => self.shahram_reset(guid),
            Some(CreatureScriptAi::GoblinLandMine(_)) => self.land_mine_reset(guid),
            Some(CreatureScriptAi::SicklyCritter(_)) => self.sickly_reset(guid),
            Some(CreatureScriptAi::BombDispenser(_)) => self.bomb_dispenser_reset(guid),
            Some(CreatureScriptAi::ExplosiveSheep(_)) => self.explosive_sheep_reset(guid),
            Some(CreatureScriptAi::KweePeddlefeet) => self.kwee_reset(guid),
            Some(CreatureScriptAi::OozelingJubjub(_)) => self.jubjub_reset(guid),
            Some(CreatureScriptAi::MouthOfKelthuzad(_)) => self.mouth_reset(guid),
            Some(CreatureScriptAi::NecropolisHealth(_)) => self.necropolis_health_reset(guid),
            Some(CreatureScriptAi::NecroticShard(_)) => self.necrotic_shard_reset(guid),
            Some(CreatureScriptAi::MinionSpawner(_)) => self.minion_spawner_reset(guid),
            Some(CreatureScriptAi::CultistEngineer(_)) => self.cultist_engineer_reset(guid),
            Some(CreatureScriptAi::ScourgeMinion(_)) => self.scourge_minion_reset(guid),
            Some(CreatureScriptAi::PallidHorror(_)) => self.pallid_horror_reset(guid),
            Some(CreatureScriptAi::ResonatingCrystal(_)) => self.resonating_reset(guid),
            Some(
                CreatureScriptAi::IronforgeInfantry(_)
                | CreatureScriptAi::OrgrimmarInfantry(_)
                | CreatureScriptAi::OrgrimmarRifleman(_)
                | CreatureScriptAi::Priestess(_),
            ) => self.infantryman_reset(guid),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_reset(guid),
            Some(CreatureScriptAi::CenarionAttack(_)) => self.cenarion_reset(guid),
            Some(CreatureScriptAi::JeeveeScholomance(_)) => self.jeevee_scholomance_reset(guid),
            _ => {}
        }
    }

    /// `CreatureAI::Aggro` dispatch (first combat entry).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Herod(_)) => self.herod_aggro(guid, who),
            Some(CreatureScriptAi::Razorgore(_)) => self.razorgore_enter_combat(guid),
            Some(CreatureScriptAi::ToxicTunnel(_)) => self.toxic_tunnel_enter_combat(guid),
            Some(CreatureScriptAi::Sylvanas(_)) => self.sylvanas_enter_combat(guid),
            Some(CreatureScriptAi::RottingMaggot(_)) => self.rotting_maggot_aggro(guid, who),
            Some(CreatureScriptAi::EmperorThaurissan(_)) => {
                self.emperor_thaurissan_aggro(guid, who);
            }
            Some(CreatureScriptAi::Magmus(_)) => self.magmus_aggro(guid, who),
            Some(CreatureScriptAi::PluggerSpazzring(_)) => self.plugger_spazzring_aggro(guid, who),
            Some(CreatureScriptAi::GolemLordArgelmach(_)) => {
                self.golem_lord_argelmach_aggro(guid, who);
            }
            Some(CreatureScriptAi::MalgenLongspear(_)) => self.malgen_longspear_aggro(guid, who),
            Some(CreatureScriptAi::WatchmanDoomgrip(_)) => self.watchman_doomgrip_aggro(guid, who),
            Some(CreatureScriptAi::Broodlord(_)) => self.broodlord_aggro(guid, who),
            Some(CreatureScriptAi::Chromaggus(_)) => self.chromaggus_aggro(guid, who),
            Some(CreatureScriptAi::Ebonroc(_)) => self.ebonroc_aggro(guid, who),
            Some(CreatureScriptAi::Firemaw(_)) => self.firemaw_aggro(guid, who),
            Some(CreatureScriptAi::Flamegor(_)) => self.flamegor_aggro(guid, who),
            Some(CreatureScriptAi::Vaelastrasz(_)) => self.vaelastrasz_aggro(guid, who),
            Some(CreatureScriptAi::VictorNefarius(_)) => self.victor_nefarius_aggro(guid, who),
            Some(CreatureScriptAi::CorruptedTotem(_)) => self.corrupted_totem_aggro(guid, who),
            Some(CreatureScriptAi::DeathTalonCaptain(_)) => {
                self.death_talon_captain_aggro(guid, who);
            }
            Some(CreatureScriptAi::BaronGeddon(_)) => self.geddon_aggro(guid, who),
            Some(CreatureScriptAi::Garr(_)) => self.garr_aggro(guid, who),
            Some(CreatureScriptAi::Gehennas(_)) => self.gehennas_aggro(guid, who),
            Some(CreatureScriptAi::Golemagg(_)) => self.golemagg_aggro(guid, who),
            Some(CreatureScriptAi::Lucifron(_)) => self.lucifron_aggro(guid, who),
            Some(CreatureScriptAi::Majordomo(_)) => self.majordomo_aggro(guid, who),
            Some(CreatureScriptAi::Ragnaros(_)) => self.ragnaros_aggro(guid, who),
            Some(CreatureScriptAi::Shazzrah(_)) => self.shazzrah_aggro(guid, who),
            Some(CreatureScriptAi::Sulfuron(_)) => self.sulfuron_aggro(guid, who),
            Some(CreatureScriptAi::CoreHound(_)) => self.core_hound_aggro(guid, who),
            Some(CreatureScriptAi::CoreRager(_)) => self.core_rager_aggro(guid, who),
            Some(CreatureScriptAi::Firelord(_)) => self.firelord_aggro(guid, who),
            Some(CreatureScriptAi::Firesworn(_)) => self.firesworn_aggro(guid, who),
            Some(CreatureScriptAi::Firewalker(_)) => self.firewalker_aggro(guid, who),
            Some(CreatureScriptAi::OverlordWyrmthalak(_)) => {
                self.overlord_wyrmthalak_aggro(guid, who);
            }
            Some(CreatureScriptAi::Klinfran(_)) => self.klinfran_aggro(guid, who),
            Some(CreatureScriptAi::CannonMasterWilley(_)) => self.willey_aggro(guid, who),
            Some(CreatureScriptAi::DathrohanBalnazzar(_)) => self.dathrohan_aggro(guid, who),
            Some(CreatureScriptAi::PostmasterMalown(_)) => self.postmaster_aggro(guid, who),
            Some(CreatureScriptAi::RamsteinTheGorger(_)) => self.ramstein_aggro(guid, who),
            Some(CreatureScriptAi::Anubrekhan(_)) => self.anubrekhan_aggro(guid, who),
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_aggro(guid, who),
            Some(CreatureScriptAi::Feugen(_)) => self.feugen_aggro(guid, who),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_aggro(guid, who),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_aggro(guid, who),
            Some(CreatureScriptAi::Grobbulus(_)) => self.grobbulus_aggro(guid, who),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_aggro(guid, who),
            Some(CreatureScriptAi::Mograine(_)) => self.mograine_aggro(guid, who),
            Some(CreatureScriptAi::Blaumeux(_)) => self.blaumeux_aggro(guid, who),
            Some(CreatureScriptAi::Loatheb(_)) => self.loatheb_aggro(guid, who),
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_aggro(guid, who),
            Some(CreatureScriptAi::Noth(_)) => self.noth_aggro(guid, who),
            Some(CreatureScriptAi::Patchwerk(_)) => self.patchwerk_aggro(guid, who),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_aggro(guid, who),
            Some(CreatureScriptAi::Sapphiron(_)) => self.sapphiron_aggro(guid, who),
            Some(CreatureScriptAi::Zeliek(_)) => self.zeliek_aggro(guid, who),
            Some(CreatureScriptAi::Stalagg(_)) => self.stalagg_aggro(guid, who),
            Some(CreatureScriptAi::Korthazz(_)) => self.korthazz_aggro(guid, who),
            Some(CreatureScriptAi::DkUnderstudy(_)) => self.dk_understudy_aggro(guid, who),
            Some(CreatureScriptAi::Cryptguard(_)) => self.cryptguard_aggro(guid, who),
            Some(CreatureScriptAi::DiseasedMaggot(_)) => self.diseased_maggot_aggro(guid, who),
            Some(CreatureScriptAi::NaxxGargoyle(_)) => self.naxx_gargoyle_aggro(guid, who),
            Some(CreatureScriptAi::NaxxPlagueSlime(_)) => self.naxx_plague_slime_aggro(guid, who),
            Some(CreatureScriptAi::LorekeeperPolkelt(_)) => self.polkelt_aggro(guid, who),
            Some(CreatureScriptAi::ScholomanceStudent(_)) => self.student_aggro(guid, who),
            Some(CreatureScriptAi::Arlokk(_)) => self.arlokk_aggro(guid, who),
            Some(CreatureScriptAi::Gahzranka(_)) => self.gahzranka_aggro(guid, who),
            Some(CreatureScriptAi::Hakkar(_)) => self.hakkar_aggro(guid, who),
            Some(CreatureScriptAi::Jeklik(_)) => self.jeklik_aggro(guid, who),
            Some(CreatureScriptAi::Jindo(_)) => self.jindo_aggro(guid, who),
            Some(CreatureScriptAi::Mandokir(_)) => self.mandokir_aggro(guid, who),
            Some(CreatureScriptAi::Marli(_)) => self.marli_aggro(guid, who),
            Some(CreatureScriptAi::Venoxis(_)) => self.venoxis_aggro(guid, who),
            Some(CreatureScriptAi::GuruBatRider(_)) => self.guru_aggro(guid, who),
            Some(CreatureScriptAi::GurubashiAxeThrower(_)) => self.axe_thrower_aggro(guid, who),
            Some(CreatureScriptAi::GurubashiBerserker(_)) => self.berserker_aggro(guid, who),
            Some(CreatureScriptAi::ArcanistDoan(_)) => self.arcanist_doan_aggro(guid, who),
            Some(CreatureScriptAi::HoundmasterLoksey(_)) => {
                self.houndmaster_loksey_aggro(guid, who);
            }
            Some(CreatureScriptAi::InterrogatorVishas(_)) => {
                self.interrogator_vishas_aggro(guid, who);
            }
            Some(CreatureScriptAi::Ironaya(_)) => self.ironaya_aggro(guid, who),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_aggro(guid, who),
            Some(CreatureScriptAi::Annora(_)) => self.annora_aggro(guid, who),
            Some(CreatureScriptAi::Obsidion(_)) => self.obsidion_aggro(guid, who),
            Some(CreatureScriptAi::TwilightCorrupter(_)) => {
                self.twilight_corrupter_aggro(guid, who);
            }
            Some(CreatureScriptAi::Ayamiss(_)) => self.ayamiss_aggro(guid, who),
            Some(CreatureScriptAi::Buru(_)) => self.buru_aggro(guid, who),
            Some(CreatureScriptAi::Kurinnaxx(_)) => self.kurinnaxx_aggro(guid, who),
            Some(CreatureScriptAi::Moam(_)) => self.moam_aggro(guid, who),
            Some(CreatureScriptAi::Ossirian(_)) => self.ossirian_aggro(guid, who),
            Some(CreatureScriptAi::GenericRandomMove(_)) => {
                self.generic_random_move_aggro(guid, who);
            }
            Some(CreatureScriptAi::Sandstalker(_)) => self.sandstalker_aggro(guid, who),
            Some(CreatureScriptAi::AnubisathGuardian(_)) => {
                self.anubisath_guardian_aggro(guid, who);
            }
            Some(CreatureScriptAi::OssirianTornado) => self.ossirian_tornado_aggro(guid, who),
            Some(CreatureScriptAi::FleshHunter(_)) => self.flesh_hunter_aggro(guid, who),
            Some(CreatureScriptAi::ObsidianDestroyer(_)) => {
                self.obsidian_destroyer_aggro(guid, who);
            }
            Some(CreatureScriptAi::HiveZaraSoldier(_)) => self.hive_zara_soldier_aggro(guid, who),
            Some(CreatureScriptAi::QirajiSwarmguard(_)) => self.qiraji_swarmguard_aggro(guid, who),
            Some(CreatureScriptAi::QirajiGladiator(_)) => self.qiraji_gladiator_aggro(guid, who),
            Some(CreatureScriptAi::QirajiWarrior(_)) => self.qiraji_warrior_aggro(guid, who),
            Some(CreatureScriptAi::SwarmguardNeedler(_)) => {
                self.swarmguard_needler_aggro(guid, who);
            }
            Some(CreatureScriptAi::Huhuran(_)) => self.huhuran_aggro(guid, who),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_aggro(guid, who),
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_aggro(guid, who),
            Some(CreatureScriptAi::Kri(_)) => self.kri_aggro(guid, who),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_aggro(guid, who),
            Some(CreatureScriptAi::Vem(_)) => self.vem_aggro(guid, who),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_aggro(guid, who),
            Some(CreatureScriptAi::SarturaRoyalGuard(_)) => {
                self.sartura_royal_guard_aggro(guid, who);
            }
            Some(CreatureScriptAi::VeknissGuardian(_)) => self.vekniss_guardian_aggro(guid, who),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_aggro(guid, who),
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_aggro(guid, who),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_aggro(guid, who),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_aggro(guid, who),
            Some(CreatureScriptAi::EyeOfCthun(_)) => self.eye_of_cthun_aggro(guid, who),
            Some(CreatureScriptAi::AnubisathSentinel(_)) => {
                self.anubisath_sentinel_aggro(guid, who);
            }
            Some(CreatureScriptAi::KingGordok(_)) => self.king_gordok_aggro(guid, who),
            Some(CreatureScriptAi::ImmolThar(_)) => self.immol_thar_aggro(guid, who),
            Some(CreatureScriptAi::TendrisWarpwood(_)) => self.tendris_warpwood_aggro(guid, who),
            Some(CreatureScriptAi::GordokBrute(_)) => self.gordok_brute_aggro(guid, who),
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_aggro(guid, who),
            Some(CreatureScriptAi::Mushgog(_)) => self.mushgog_aggro(guid, who),
            Some(CreatureScriptAi::TheRazza(_)) => self.the_razza_aggro(guid, who),
            Some(CreatureScriptAi::SkarrTheUnbreakable(_)) => {
                self.skarr_the_unbreakable_aggro(guid, who);
            }
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_aggro(guid, who),
            Some(CreatureScriptAi::OnyxianWhelp) => self.onyxian_whelp_aggro(guid, who),
            Some(CreatureScriptAi::LadyJaina(_)) => self.jaina_enter_combat(guid, who),
            Some(CreatureScriptAi::EmissaryRomankhan(_)) => self.romankhan_aggro(guid, who),
            Some(CreatureScriptAi::PreciousDevourer(_)) => self.precious_aggro(guid, who),
            Some(CreatureScriptAi::SimoneSeductress(_)) => self.seductress_aggro(guid, who),
            Some(CreatureScriptAi::Polly(_)) => self.polly_aggro(guid, who),
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_aggro(guid, who),
            Some(CreatureScriptAi::Artorius(_)) => self.artorius_aggro(guid, who),
            Some(CreatureScriptAi::Vanndar(_)) => self.vanndar_aggro(guid, who),
            Some(CreatureScriptAi::Drekthar(_)) => self.drekthar_aggro(guid, who),
            Some(CreatureScriptAi::Balinda(_)) => self.balinda_aggro(guid, who),
            Some(CreatureScriptAi::Galvangar(_)) => self.galvangar_aggro(guid, who),
            Some(CreatureScriptAi::AvDismount(_)) => self.av_dismount_aggro(guid, who),
            Some(CreatureScriptAi::FrostwolfShaman(_)) => self.frostwolf_shaman_aggro(guid, who),
            Some(CreatureScriptAi::DruidOfGrove(_)) => self.druid_of_grove_aggro(guid, who),
            Some(CreatureScriptAi::AvMineNpc(_)) => self.av_mine_npc_aggro(guid, who),
            Some(CreatureScriptAi::TrainingDummy(_)) => self.training_dummy_aggro(guid, who),
            Some(CreatureScriptAi::DragonEmeriss(_)) => self.emeriss_aggro(guid, who),
            Some(CreatureScriptAi::DragonLethon(_)) => self.lethon_aggro(guid, who),
            Some(CreatureScriptAi::DragonTaerar(_)) => self.taerar_aggro(guid, who),
            Some(CreatureScriptAi::DragonYsondre(_)) => self.ysondre_aggro(guid, who),
            Some(CreatureScriptAi::TonkMine(_)) => self.tonk_mine_aggro(guid, who),
            Some(CreatureScriptAi::Cleaner(_)) => self.cleaner_aggro(guid, who),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_aggro(guid, who),
            Some(CreatureScriptAi::Priestess(_)) => self.priestess_aggro(guid, who),
            _ => {}
        }
    }

    /// `CreatureAI::UpdateAI` dispatch. Returns false when the
    /// script has no `UpdateAI` override, so the generic combat
    /// loop still runs (fork `ScriptedAI` default).
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::too_many_lines)] // generated variant match
    #[allow(clippy::match_same_arms)]
    pub(crate) fn creature_script_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::MrSmite(_)) => {
                self.update_smite(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Herod(_)) => {
                self.herod_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ScarletTrainee(_)) => {
                self.trainee_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RottingMaggot(_)) => {
                self.rotting_maggot_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Anubshiah(_)) => {
                self.anubshiah_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Doomrel(_)) => {
                self.doomrel_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EmperorThaurissan(_)) => {
                self.emperor_thaurissan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GeneralAngerforge(_)) => {
                self.general_angerforge_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GoroshTheDervish(_)) => {
                self.gorosh_the_dervish_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Grizzle(_)) => {
                self.grizzle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HighInterrogatorGerstahn(_)) => {
                self.gerstahn_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Magmus(_)) => {
                self.magmus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MoiraBronzebeard(_)) => {
                self.moira_bronzebeard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PluggerSpazzring(_)) => {
                self.plugger_spazzring_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Phalanx(_)) => {
                self.phalanx_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GolemLordArgelmach(_)) => {
                self.golem_lord_argelmach_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Korv(_)) => {
                self.korv_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Lefty(_)) => {
                self.lefty_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MalgenLongspear(_)) => {
                self.malgen_longspear_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MistressNagmara(_)) => {
                self.mistress_nagmara_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SnokhBlackspine(_)) => {
                self.snokh_blackspine_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Theldren(_)) => {
                self.theldren_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::VaJashni(_)) => {
                self.va_jashni_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Volida(_)) => {
                self.volida_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WatchmanDoomgrip(_)) => {
                self.watchman_doomgrip_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Broodlord(_)) => {
                self.broodlord_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Chromaggus(_)) => {
                self.chromaggus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ebonroc(_)) => {
                self.ebonroc_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Firemaw(_)) => {
                self.firemaw_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Flamegor(_)) => {
                self.flamegor_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Nefarian(_)) => {
                self.nefarian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Razorgore(_)) => {
                self.razorgore_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Vaelastrasz(_)) => {
                self.vaelastrasz_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::VictorNefarius(_)) => {
                self.victor_nefarius_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CorruptedTotem(_)) => {
                self.corrupted_totem_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DeathTalonCaptain(_)) => {
                self.death_talon_captain_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DeathTalonSeether(_)) => {
                self.death_talon_seether_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TriggerOrbOfCommand(_)) => {
                self.trigger_orb_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BaronGeddon(_)) => {
                self.geddon_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Garr(_)) => {
                self.garr_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Gehennas(_)) => {
                self.gehennas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Golemagg(_)) => {
                self.golemagg_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Lucifron(_)) => {
                self.lucifron_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Majordomo(_)) => {
                self.majordomo_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ragnaros(_)) => {
                self.ragnaros_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Shazzrah(_)) => {
                self.shazzrah_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Sulfuron(_)) => {
                self.sulfuron_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AncientCoreHound(_)) => {
                self.ancient_hound_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CoreHound(_)) => {
                self.core_hound_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CoreRager(_)) => {
                self.core_rager_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Firelord(_)) => {
                self.firelord_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Firesworn(_)) => {
                self.firesworn_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Firewalker(_)) => {
                self.firewalker_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::LavaSurger(_)) => {
                self.lava_surger_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Halycon(_)) => {
                self.halycon_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HighlordOmokk(_)) => {
                self.highlord_omokk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OverlordWyrmthalak(_)) => {
                self.overlord_wyrmthalak_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ShadowVosh(_)) => {
                self.shadow_vosh_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TheBeast(_)) => {
                self.the_beast_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WarmasterVoone(_)) => {
                self.warmaster_voone_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BlackhandVeteran(_)) => {
                self.blackhand_veteran_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Klinfran(_)) => {
                self.klinfran_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::UrokEnforcer(_)) => {
                self.urok_enforcer_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::UrokOgreMagus(_)) => {
                self.urok_ogre_magus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BaronessAnastari(_)) => {
                self.anastari_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CannonMasterWilley(_)) => {
                self.willey_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DathrohanBalnazzar(_)) => {
                self.dathrohan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MagistrateBarthilas(_)) => {
                self.barthilas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MalekiThePallid(_)) => {
                self.maleki_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Nerubenkan(_)) => {
                self.nerubenkan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PostmasterMalown(_)) => {
                self.postmaster_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RamsteinTheGorger(_)) => {
                self.ramstein_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SilverHandBosses(_)) => {
                self.silver_hand_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TimmyTheCruel(_)) => {
                self.timmy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RestlessSoul(_)) => {
                self.restless_soul_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CristalZiggurat(_)) => {
                self.cristal_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RatPestifere(_)) => {
                self.rat_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SpectralGhostlyCitizen(_)) => {
                self.spectral_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CrimsonGuardsman(_)) => {
                self.guardsman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Anubrekhan(_)) => {
                self.anubrekhan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Faerlina(_)) => {
                self.faerlina_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Feugen(_)) => {
                self.feugen_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Gluth(_)) => {
                self.gluth_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Gothik(_)) => {
                self.gothik_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Grobbulus(_)) => {
                self.grobbulus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Heigan(_)) => {
                self.heigan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Mograine(_)) => {
                self.mograine_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kelthuzad(_)) => {
                self.kelthuzad_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Blaumeux(_)) => {
                self.blaumeux_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Loatheb(_)) => {
                self.loatheb_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Maexxna(_)) => {
                self.maexxna_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Noth(_)) => {
                self.noth_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Patchwerk(_)) => {
                self.patchwerk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Razuvious(_)) => {
                self.razuvious_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Sapphiron(_)) => {
                self.sapphiron_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Zeliek(_)) => {
                self.zeliek_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Stalagg(_)) => {
                self.stalagg_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Thaddius(_)) => {
                self.thaddius_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Korthazz(_)) => {
                self.korthazz_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DarkTouchedWarrior(_)) => {
                self.dark_touched_warrior_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DkUnderstudy(_)) => {
                self.dk_understudy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Cryptguard(_)) => {
                self.cryptguard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DiseasedMaggot(_)) => {
                self.diseased_maggot_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EyeStalk(_)) => {
                self.eye_stalk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KtGuardian(_)) => {
                self.kt_guardian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KtShadowFissure(_)) => {
                self.kt_shadow_fissure_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Webwrap(_)) => {
                self.webwrap_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ZombieChow(_)) => {
                self.zombie_chow_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::NaxxGargoyle(_)) => {
                self.naxx_gargoyle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::NaxxPlagueSlime(_)) => {
                self.naxx_plague_slime_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SapphironBlizzard(_)) => {
                self.sapphiron_blizzard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TeslaCoil(_)) => {
                self.tesla_coil_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KtSoldier(_)) => {
                self.kt_soldier_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KtSoulweaver(_)) => {
                self.kt_soulweaver_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SpiritOfNaxxramas(_)) => {
                self.spirit_of_naxxramas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ToxicTunnel(_)) => {
                self.toxic_tunnel_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KtAbom(_)) => {
                self.kt_abom_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RasFrostwhisper(_)) => {
                self.ras_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TheolenKrastinov(_)) => {
                self.theolen_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::IlluciaBarov(_)) => {
                self.illucia_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::InstructorMalicia(_)) => {
                self.malicia_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JandiceBarov(_)) => {
                self.jandice_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AlexeiBarov(_)) => {
                self.alexei_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::LorekeeperPolkelt(_)) => {
                self.polkelt_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TheRavenian(_)) => {
                self.ravenian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Vectus(_)) => {
                self.vectus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JandiceIllusion(_)) => {
                self.jandice_illusion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HighprotectorLorik(_)) => {
                self.lorik_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Arlokk(_)) => {
                self.arlokk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Gahzranka(_)) => {
                self.gahzranka_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Hakkar(_)) => {
                self.hakkar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Jeklik(_)) => {
                self.jeklik_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Jindo(_)) => {
                self.jindo_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Mandokir(_)) => {
                self.mandokir_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Marli(_)) => {
                self.marli_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Renataki(_)) => {
                self.renataki_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Venoxis(_)) => {
                self.venoxis_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AssistantKryll(_)) => {
                self.kryll_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Batrider(_)) => {
                self.batrider_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BrainWashTotem(_)) => {
                self.brain_wash_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ChainedSpirit(_)) => {
                self.chained_spirit_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ohgan(_)) => {
                self.ohgan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Prowler(_)) => {
                self.prowler_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ShadeOfJindo(_)) => {
                self.shade_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Vilebranche) => {
                self.vilebranche_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Yenniku(_)) => {
                self.yenniku_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EspritVaudou) => {
                self.vaudou_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FilsHakkar(_)) => {
                self.fils_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GuruBatRider(_)) => {
                self.guru_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GurubashiAxeThrower(_)) => {
                self.axe_thrower_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GurubashiBerserker(_)) => {
                self.berserker_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HakkariDoctor(_)) => {
                self.hakkari_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JinxedVoodooPile(_)) => {
                self.voodoo_pile_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PatsHellfireGuy(_)) => {
                self.hellfire_guy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WitchDoctorUnbagwa(_)) => {
                self.unbagwa_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ArcanistDoan(_)) => {
                self.arcanist_doan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HighInquisitorFairbanks(_)) => {
                self.high_inquisitor_fairbanks_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HoundmasterLoksey(_)) => {
                self.houndmaster_loksey_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::InterrogatorVishas(_)) => {
                self.interrogator_vishas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Archaedas(_)) => {
                self.archaedas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ironaya(_)) => {
                self.ironaya_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Thermaplugg(_)) => {
                self.thermaplugg_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Annora(_)) => {
                self.annora_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ArchaedasMinion(_)) => {
                self.archaedas_minion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JadespineBasilisk(_)) => {
                self.jadespine_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::StoneKeeper(_)) => {
                self.stone_keeper_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DashelStonefist(_)) => {
                self.dashel_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Malfurion(_)) => {
                self.malfurion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::NarmFaulk(_)) => {
                self.narm_faulk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ReginaldWindsor(_)) => {
                self.windsor_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SquireRowe(_)) => {
                self.rowe_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CommanderFelstrom(_)) => {
                self.commander_felstrom_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Demetria(_)) => {
                self.demetria_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ErisHavenfire(_)) => {
                self.eris_havenfire_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HenzeFaulk(_)) => {
                self.henze_faulk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JosephRedpath(_)) => {
                self.joseph_redpath_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Sylvanas(_)) => {
                self.sylvanas_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Obsidion(_)) => {
                self.obsidion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SirraVonindi(_)) => {
                self.sirra_vonindi_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SlimsFriend(_)) => {
                self.slims_friend_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TwilightCorrupter(_)) => {
                self.twilight_corrupter_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WatcherBlomberg(_)) => {
                self.watcher_blomberg_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ayamiss(_)) => {
                self.ayamiss_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ZaraLarva(_)) => {
                self.zara_larva_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Buru(_)) => {
                self.buru_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BuruEgg) => {
                self.buru_egg_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kurinnaxx(_)) => {
                self.kurinnaxx_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Moam(_)) => {
                self.moam_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ossirian(_)) => {
                self.ossirian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GenericRandomMove(_)) => {
                self.generic_random_move_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Sandstalker(_)) => {
                self.sandstalker_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AnubisathGuardian(_)) => {
                self.anubisath_guardian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OssirianTornado) => {
                self.ossirian_tornado_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FleshHunter(_)) => {
                self.flesh_hunter_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ObsidianDestroyer(_)) => {
                self.obsidian_destroyer_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HiveZaraSoldier(_)) => {
                self.hive_zara_soldier_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SilicateFeeder(_)) => {
                self.silicate_feeder_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::QirajiSwarmguard(_)) => {
                self.qiraji_swarmguard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::QirajiGladiator(_)) => {
                self.qiraji_gladiator_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HiveZaraStinger(_)) => {
                self.hive_zara_stinger_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Tuubid(_)) => {
                self.tuubid_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::QirajiWarrior(_)) => {
                self.qiraji_warrior_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SwarmguardNeedler(_)) => {
                self.swarmguard_needler_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Huhuran(_)) => {
                self.huhuran_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Skeram(_)) => {
                self.skeram_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SpawnFankriss(_)) => {
                self.spawn_fankriss_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::VeknissHatchling(_)) => {
                self.vekniss_hatchling_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Fankriss(_)) => {
                self.fankriss_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kri(_)) => {
                self.kri_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Yauj(_)) => {
                self.yauj_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Vem(_)) => {
                self.vem_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Sartura(_)) => {
                self.sartura_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SarturaRoyalGuard(_)) => {
                self.sartura_royal_guard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::VeknissGuardian(_)) => {
                self.vekniss_guardian_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ouro(_)) => {
                self.ouro_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DirtMound(_)) => {
                self.dirt_mound_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OuroScarab(_)) => {
                self.ouro_scarab_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ViscidusGlob(_)) => {
                self.viscidus_glob_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ViscidusTrigger(_)) => {
                self.viscidus_trigger_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Viscidus(_)) => {
                self.viscidus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TwinsBug(_)) => {
                self.twins_bug_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Veklor(_)) => {
                self.veklor_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Veknilash(_)) => {
                self.veknilash_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EyeTentacle(_)) => {
                self.eye_tentacle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ClawTentacle(_)) => {
                self.claw_tentacle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GiantClawTentacle(_)) => {
                self.giant_claw_tentacle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GiantEyeTentacle(_)) => {
                self.giant_eye_tentacle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FleshTentacle(_)) => {
                self.flesh_tentacle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EyeOfCthun(_)) => {
                self.eye_of_cthun_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Cthun(_)) => {
                self.cthun_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::QirajiMindslayer(_)) => {
                self.qiraji_mindslayer_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AnubisathSentinel(_)) => {
                self.anubisath_sentinel_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KingGordok(_)) => {
                self.king_gordok_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Chorush(_)) => {
                self.chorush_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ImmolThar(_)) => {
                self.immol_thar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TendrisWarpwood(_)) => {
                self.tendris_warpwood_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Zevrim(_)) => {
                self.zevrim_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::LordHelNurath(_)) => {
                self.lord_hel_nurath_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::XorothianDreadsteed(_)) => {
                self.xorothian_dreadsteed_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ResteMana(_)) => {
                self.reste_mana_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ArcaneAberration(_)) => {
                self.arcane_aberration_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ResidualMontruosity(_)) => {
                self.residual_montruosity_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GordokBrute(_)) => {
                self.gordok_brute_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Guards(_)) => {
                self.guards_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kromcrush(_)) => {
                self.kromcrush_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PrinceTortheldrin(_)) => {
                self.prince_tortheldrin_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AlzzinTheWildshaper(_)) => {
                self.alzzin_the_wildshaper_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ferra(_)) => {
                self.ferra_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MagisterKalendris(_)) => {
                self.magister_kalendris_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Mushgog(_)) => {
                self.mushgog_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TheRazza(_)) => {
                self.the_razza_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SkarrTheUnbreakable(_)) => {
                self.skarr_the_unbreakable_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CapturedSpriteDarter(_)) => {
                self.captured_sprite_darter_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CelebrasTheCursed(_)) => {
                self.celebras_the_cursed_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Landslide(_)) => {
                self.landslide_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Noxxion(_)) => {
                self.noxxion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Onyxia(_)) => {
                self.onyxia_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OnyxianWhelp) => {
                self.onyxian_whelp_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SergeantBly(_)) => {
                self.sergeant_bly_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WeegliBlastfuse(_)) => {
                self.weegli_blastfuse_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WardZumrah(_)) => {
                self.ward_zumrah_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EvolvingEctoplasm(_)) => {
                self.evolving_ectoplasm_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EnragedFoulweald(_)) => {
                self.enraged_foulweald_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Maws(_)) => {
                self.maws_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::LazyPeon(_)) => {
                self.lazy_peon_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Piznik(_)) => {
                self.piznik_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Murkdeep(_)) => {
                self.murkdeep_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MagramiSpectre(_)) => {
                self.magrami_spetre_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ArchmageTervosh(_)) => {
                self.tervosh_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::LadyJaina(_)) => {
                self.jaina_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Emberstrife(_)) => {
                self.emberstrife_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CursedOoze(_)) => {
                self.cursed_ooze_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TaintedOoze(_)) => {
                self.tainted_ooze_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Omen) => {
                self.omen_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Eranikus(_)) => {
                self.eranikus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Colossus(_)) => {
                self.colossus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GeologistLarksbane(_)) => {
                self.larksbane_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EmissaryRomankhan(_)) => {
                self.romankhan_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Anachronos(_)) => {
                self.anachronos_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::HiveRegalHunterKiller(_)) => {
                self.hunter_killer_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::KrugSkullSplit(_)) => {
                self.krug_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CapturedFelwoodOoze(_)) => {
                self.ooze_primal_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PreciousDevourer(_)) => {
                self.precious_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SimoneSeductress(_)) => {
                self.seductress_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SimoneInconspicuous(_)) => {
                self.inconspicuous_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TwiggyFlathead(_)) => {
                self.twiggy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SarilusFoulborne(_)) => {
                self.sarilus_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PluckyJohnson(_)) => {
                self.plucky_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GrenkaBloodscreech(_)) => {
                self.grenka_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Solenor(_)) => {
                self.solenor_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Artorius(_)) => {
                self.artorius_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Merok(_)) => {
                self.merok_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Shai(_)) => {
                self.shai_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SpiritGuide(_)) => {
                self.spirit_guide_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Etendard(_)) => {
                self.etendard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Vanndar(_)) => {
                self.vanndar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Drekthar(_)) => {
                self.drekthar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Balinda(_)) => {
                self.balinda_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Galvangar(_)) => {
                self.galvangar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WarMaster(_)) => {
                self.war_master_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AlteracBowman(_)) => {
                self.bowman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AlteracDardosh(_)) => {
                self.dardosh_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Korrak(_)) => {
                self.korrak_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AvWarRider(_)) => {
                self.av_war_rider_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AvCommander(_)) => {
                self.av_commander_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AvDismount(_)) => {
                self.av_dismount_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FrostwolfShaman(_)) => {
                self.frostwolf_shaman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DruidOfGrove(_)) => {
                self.druid_of_grove_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AvMineNpc(_)) => {
                self.av_mine_npc_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AvMines(_)) => {
                self.av_mines_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TrainingDummy(_)) => {
                self.training_dummy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SummonDebug(_)) => {
                self.summon_debug_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DragonEmeriss(_)) => {
                self.emeriss_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DragonLethon(_)) => {
                self.lethon_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DragonTaerar(_)) => {
                self.taerar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DragonYsondre(_)) => {
                self.ysondre_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DreamFog(_)) => {
                self.dream_fog_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SpiritShade(_)) => {
                self.spirit_shade_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ShadeOfTaerar(_)) => {
                self.shade_of_taerar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DementedDruid(_)) => {
                self.demented_druid_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WateryInvader(_)) => {
                self.invader_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::WhirlingInvader(_)) => {
                self.invader_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BlazingInvader(_)) => {
                self.invader_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ThunderingInvader(_)) => {
                self.invader_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JeeveeDreadsteed(_)) => {
                self.jeevee_dreadsteed_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ChickenCluck(_)) => {
                self.chicken_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Doctor(_)) => {
                self.doctor_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::InjuredPatient(_)) => {
                self.patient_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TonkMine(_)) => {
                self.tonk_mine_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TonkMortar(_)) => {
                self.tonk_mortar_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SteamTonk(_)) => {
                self.steam_tonk_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FelhoundMinion(_)) => {
                self.felhounds_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BattleChicken(_)) => {
                self.battle_chicken_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ArcaniteDragonling(_)) => {
                self.dragonling_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::EmeraldWhelp(_)) => {
                self.emerald_whelp_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CannonballRunner) => {
                self.cannonball_runner_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Cleaner(_)) => {
                self.cleaner_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::FireworkGuy(_)) => {
                self.firework_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RiggleBassbait(_)) => {
                self.riggle_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::TargetDummy(_)) => {
                self.target_dummy_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Shahram(_)) => {
                self.shahram_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GoblinLandMine(_)) => {
                self.land_mine_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SicklyCritter(_)) => {
                self.sickly_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BombDispenser(_)) => {
                self.bomb_dispenser_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ExplosiveSheep(_)) => {
                self.explosive_sheep_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OozelingJubjub(_)) => {
                self.jubjub_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MouthOfKelthuzad(_)) => {
                self.mouth_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::NecroticShard(_)) => {
                self.necrotic_shard_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::MinionSpawner(_)) => {
                self.minion_spawner_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CultistEngineer(_)) => {
                self.cultist_engineer_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ScourgeMinion(_)) => {
                self.scourge_minion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PallidHorror(_)) => {
                self.pallid_horror_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::AqCollector(_)) => {
                self.aq_collector_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::ResonatingCrystal(_)) => {
                self.resonating_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::IronforgeInfantry(_)) => {
                self.infantryman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OrgrimmarInfantry(_)) => {
                self.infantryman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::OrgrimmarRifleman(_)) => {
                self.infantryman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Priestess(_)) => {
                self.infantryman_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Saurfang(_)) => {
                self.saurfang_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CenarionAttack(_)) => {
                self.cenarion_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::JeeveeScholomance(_)) => {
                self.jeevee_scholomance_update(guid, diff_ms);
                true
            }
            _ => false,
        }
    }

    /// `CreatureAI::EnterEvadeMode` script pre-base + `Reset`.
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_enter_evade(&mut self, guid: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Herod(_)) => self.herod_enter_evade(guid),
            Some(CreatureScriptAi::MalgenLongspear(_)) => self.malgen_longspear_enter_evade(guid),
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_enter_evade(guid),
            Some(CreatureScriptAi::Golemagg(_)) => self.golemagg_enter_evade(guid),
            Some(CreatureScriptAi::CannonMasterWilley(_)) => self.willey_enter_evade(guid),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_enter_evade(guid),
            Some(CreatureScriptAi::Loatheb(_)) => self.loatheb_enter_evade(guid),
            Some(CreatureScriptAi::ScholomanceStudent(_)) => self.student_enter_evade(guid),
            Some(CreatureScriptAi::Jeklik(_)) => self.jeklik_enter_evade(guid),
            Some(CreatureScriptAi::Venoxis(_)) => self.venoxis_enter_evade(guid),
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_enter_evade(guid),
            Some(CreatureScriptAi::ArchaedasMinion(_)) => self.archaedas_minion_enter_evade(guid),
            Some(CreatureScriptAi::StoneKeeper(_)) => self.stone_keeper_enter_evade(guid),
            Some(CreatureScriptAi::Kri(_)) => self.kri_enter_evade(guid),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_enter_evade(guid),
            Some(CreatureScriptAi::Vem(_)) => self.vem_enter_evade(guid),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_enter_evade(guid),
            Some(CreatureScriptAi::VeknissGuardian(_)) => self.vekniss_guardian_enter_evade(guid),
            Some(CreatureScriptAi::ImmolThar(_)) => self.immol_thar_enter_evade(guid),
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_enter_evade(guid),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_enter_evade(guid),
            Some(CreatureScriptAi::Eranikus(_)) => self.eranikus_enter_evade(guid),
            Some(CreatureScriptAi::Colossus(_)) => self.colossus_enter_evade(guid),
            Some(CreatureScriptAi::PreciousDevourer(_)) => self.precious_enter_evade(guid),
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_enter_evade(guid),
            Some(CreatureScriptAi::Vanndar(_)) => self.vanndar_enter_evade(guid),
            Some(CreatureScriptAi::Drekthar(_)) => self.drekthar_enter_evade(guid),
            Some(CreatureScriptAi::DragonTaerar(_)) => self.taerar_enter_evade(guid),
            Some(CreatureScriptAi::InjuredPatient(_)) => self.patient_enter_evade(guid),
            Some(CreatureScriptAi::Cleaner(_)) => self.cleaner_enter_evade(guid),
            Some(
                CreatureScriptAi::IronforgeInfantry(_)
                | CreatureScriptAi::OrgrimmarInfantry(_)
                | CreatureScriptAi::OrgrimmarRifleman(_)
                | CreatureScriptAi::Priestess(_),
            ) => self.infantryman_enter_evade(guid),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_enter_evade(guid),
            Some(CreatureScriptAi::CapturedSpriteDarter(_)) => {
                self.captured_sprite_darter_enter_evade(guid);
            }
            _ => {}
        }
        self.creature_script_reset(guid);
    }

    /// `CreatureAI::JustDied` dispatch.
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_just_died(
        &mut self,
        guid: ObjectGuid,
        _killer: Option<ObjectGuid>,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Herod(_)) => self.herod_just_died(guid),
            Some(CreatureScriptAi::Doomrel(_)) => self.doomrel_just_died(guid),
            Some(CreatureScriptAi::EmperorThaurissan(_)) => self.emperor_thaurissan_just_died(guid),
            Some(CreatureScriptAi::Magmus(_)) => self.magmus_just_died(guid),
            Some(CreatureScriptAi::PluggerSpazzring(_)) => self.plugger_spazzring_just_died(guid),
            Some(CreatureScriptAi::GolemLordArgelmach(_)) => {
                self.golem_lord_argelmach_just_died(guid);
            }
            Some(CreatureScriptAi::WatchmanDoomgrip(_)) => self.watchman_doomgrip_just_died(guid),
            Some(CreatureScriptAi::Broodlord(_)) => self.broodlord_just_died(guid),
            Some(CreatureScriptAi::Chromaggus(_)) => self.chromaggus_just_died(guid),
            Some(CreatureScriptAi::Ebonroc(_)) => self.ebonroc_just_died(guid),
            Some(CreatureScriptAi::Firemaw(_)) => self.firemaw_just_died(guid),
            Some(CreatureScriptAi::Flamegor(_)) => self.flamegor_just_died(guid),
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_just_died(guid),
            Some(CreatureScriptAi::Razorgore(_)) => self.razorgore_just_died(guid),
            Some(CreatureScriptAi::Vaelastrasz(_)) => self.vaelastrasz_just_died(guid),
            Some(CreatureScriptAi::CorruptedTotem(_)) => self.corrupted_totem_just_died(guid),
            Some(CreatureScriptAi::DeathTalonCaptain(_)) => {
                self.death_talon_captain_just_died(guid);
            }
            Some(CreatureScriptAi::BaronGeddon(_)) => self.geddon_just_died(guid),
            Some(CreatureScriptAi::Garr(_)) => self.garr_just_died(guid),
            Some(CreatureScriptAi::Gehennas(_)) => self.gehennas_just_died(guid),
            Some(CreatureScriptAi::Golemagg(_)) => self.golemagg_just_died(guid),
            Some(CreatureScriptAi::Lucifron(_)) => self.lucifron_just_died(guid),
            Some(CreatureScriptAi::Ragnaros(_)) => self.ragnaros_just_died(guid),
            Some(CreatureScriptAi::Shazzrah(_)) => self.shazzrah_just_died(guid),
            Some(CreatureScriptAi::Sulfuron(_)) => self.sulfuron_just_died(guid),
            Some(CreatureScriptAi::AncientCoreHound(_)) => self.ancient_hound_just_died(guid),
            Some(CreatureScriptAi::Firesworn(_)) => self.firesworn_just_died(guid),
            Some(CreatureScriptAi::LavaSurger(_)) => self.lava_surger_just_died(guid),
            Some(CreatureScriptAi::Halycon(_)) => self.halycon_just_died(guid),
            Some(CreatureScriptAi::BlackhandVeteran(_)) => self.blackhand_veteran_just_died(guid),
            Some(CreatureScriptAi::Klinfran(_)) => self.klinfran_just_died(guid),
            Some(CreatureScriptAi::UrokEnforcer(_)) => self.urok_enforcer_just_died(guid),
            Some(CreatureScriptAi::UrokOgreMagus(_)) => self.urok_ogre_magus_just_died(guid),
            Some(CreatureScriptAi::BaronessAnastari(_)) => self.anastari_just_died(guid),
            Some(CreatureScriptAi::CannonMasterWilley(_)) => self.willey_just_died(guid),
            Some(CreatureScriptAi::DathrohanBalnazzar(_)) => self.dathrohan_just_died(guid),
            Some(CreatureScriptAi::MagistrateBarthilas(_)) => self.barthilas_just_died(guid),
            Some(CreatureScriptAi::MalekiThePallid(_)) => self.maleki_just_died(guid),
            Some(CreatureScriptAi::Nerubenkan(_)) => self.nerubenkan_just_died(guid),
            Some(CreatureScriptAi::RamsteinTheGorger(_)) => self.ramstein_just_died(guid),
            Some(CreatureScriptAi::SilverHandBosses(_)) => self.silver_hand_just_died(guid),
            Some(CreatureScriptAi::RestlessSoul(_)) => self.restless_soul_just_died(guid),
            Some(CreatureScriptAi::CristalZiggurat(_)) => self.cristal_just_died(guid),
            Some(CreatureScriptAi::SpectralGhostlyCitizen(_)) => self.spectral_just_died(guid),
            Some(CreatureScriptAi::CrimsonGuardsman(_)) => self.guardsman_just_died(guid),
            Some(CreatureScriptAi::Anubrekhan(_)) => self.anubrekhan_just_died(guid),
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_just_died(guid),
            Some(CreatureScriptAi::Feugen(_)) => self.feugen_just_died(guid),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_just_died(guid),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_just_died(guid),
            Some(CreatureScriptAi::Grobbulus(_)) => self.grobbulus_just_died(guid),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_just_died(guid),
            Some(CreatureScriptAi::Mograine(_)) => self.mograine_just_died(guid),
            Some(CreatureScriptAi::Kelthuzad(_)) => self.kelthuzad_just_died(guid),
            Some(CreatureScriptAi::Blaumeux(_)) => self.blaumeux_just_died(guid),
            Some(CreatureScriptAi::Loatheb(_)) => self.loatheb_just_died(guid),
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_just_died(guid),
            Some(CreatureScriptAi::Noth(_)) => self.noth_just_died(guid),
            Some(CreatureScriptAi::Patchwerk(_)) => self.patchwerk_just_died(guid),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_just_died(guid),
            Some(CreatureScriptAi::Sapphiron(_)) => self.sapphiron_just_died(guid),
            Some(CreatureScriptAi::Zeliek(_)) => self.zeliek_just_died(guid),
            Some(CreatureScriptAi::Stalagg(_)) => self.stalagg_just_died(guid),
            Some(CreatureScriptAi::Thaddius(_)) => self.thaddius_just_died(guid),
            Some(CreatureScriptAi::Korthazz(_)) => self.korthazz_just_died(guid),
            Some(CreatureScriptAi::Webwrap(_)) => self.webwrap_just_died(guid),
            Some(CreatureScriptAi::SpiritOfNaxxramas(_)) => {
                self.spirit_of_naxxramas_just_died(guid);
            }
            Some(CreatureScriptAi::TheolenKrastinov(_)) => self.theolen_just_died(guid),
            Some(CreatureScriptAi::IlluciaBarov(_)) => self.illucia_just_died(guid),
            Some(CreatureScriptAi::InstructorMalicia(_)) => self.malicia_just_died(guid),
            Some(CreatureScriptAi::JandiceBarov(_)) => self.jandice_just_died(guid),
            Some(CreatureScriptAi::AlexeiBarov(_)) => self.alexei_just_died(guid),
            Some(CreatureScriptAi::LorekeeperPolkelt(_)) => self.polkelt_just_died(guid),
            Some(CreatureScriptAi::TheRavenian(_)) => self.ravenian_just_died(guid),
            Some(CreatureScriptAi::ScholomanceStudent(_)) => self.student_just_died(guid),
            Some(CreatureScriptAi::Arlokk(_)) => self.arlokk_just_died(guid),
            Some(CreatureScriptAi::Gahzranka(_)) => self.gahzranka_just_died(guid),
            Some(CreatureScriptAi::Hakkar(_)) => self.hakkar_just_died(guid),
            Some(CreatureScriptAi::Jeklik(_)) => self.jeklik_just_died(guid),
            Some(CreatureScriptAi::Jindo(_)) => self.jindo_just_died(guid),
            Some(CreatureScriptAi::Marli(_)) => self.marli_just_died(guid),
            Some(CreatureScriptAi::Renataki(_)) => self.renataki_just_died(guid),
            Some(CreatureScriptAi::Venoxis(_)) => self.venoxis_just_died(guid),
            Some(CreatureScriptAi::Ohgan(_)) => self.ohgan_just_died(guid),
            Some(CreatureScriptAi::Prowler(_)) => self.prowler_just_died(guid),
            Some(CreatureScriptAi::FilsHakkar(_)) => self.fils_just_died(guid),
            Some(CreatureScriptAi::HakkariDoctor(_)) => self.hakkari_just_died(guid),
            Some(CreatureScriptAi::InterrogatorVishas(_)) => {
                self.interrogator_vishas_just_died(guid);
            }
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_just_died(guid),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_just_died(guid),
            Some(CreatureScriptAi::StoneKeeper(_)) => self.stone_keeper_just_died(guid),
            Some(CreatureScriptAi::DashelStonefist(_)) => self.dashel_just_died(guid),
            Some(CreatureScriptAi::ReginaldWindsor(_)) => self.windsor_just_died(guid),
            Some(CreatureScriptAi::CommanderFelstrom(_)) => self.commander_felstrom_just_died(guid),
            Some(CreatureScriptAi::Demetria(_)) => self.demetria_just_died(guid),
            Some(CreatureScriptAi::GuardDidier(_)) => self.guard_didier_just_died(guid),
            Some(CreatureScriptAi::Ayamiss(_)) => self.ayamiss_just_died(guid),
            Some(CreatureScriptAi::Buru(_)) => self.buru_just_died(guid),
            Some(CreatureScriptAi::BuruEgg) => self.buru_egg_just_died(guid),
            Some(CreatureScriptAi::Kurinnaxx(_)) => self.kurinnaxx_just_died(guid),
            Some(CreatureScriptAi::Moam(_)) => self.moam_just_died(guid),
            Some(CreatureScriptAi::Ossirian(_)) => self.ossirian_just_died(guid),
            Some(CreatureScriptAi::Sandstalker(_)) => self.sandstalker_just_died(guid),
            Some(CreatureScriptAi::AnubisathGuardian(_)) => self.anubisath_guardian_just_died(guid),
            Some(CreatureScriptAi::ObsidianDestroyer(_)) => self.obsidian_destroyer_just_died(guid),
            Some(CreatureScriptAi::SilicateFeeder(_)) => self.silicate_feeder_just_died(guid),
            Some(CreatureScriptAi::QirajiGladiator(_)) => self.qiraji_gladiator_just_died(guid),
            Some(CreatureScriptAi::Huhuran(_)) => self.huhuran_just_died(guid),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_just_died(guid),
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_just_died(guid),
            Some(CreatureScriptAi::Kri(_)) => self.kri_just_died(guid),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_just_died(guid),
            Some(CreatureScriptAi::Vem(_)) => self.vem_just_died(guid),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_just_died(guid),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_just_died(guid),
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_just_died(guid),
            Some(CreatureScriptAi::TwinsBug(_)) => self.twins_bug_just_died(guid),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_just_died(guid),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_just_died(guid),
            Some(CreatureScriptAi::Cthun(_)) => self.cthun_just_died(guid),
            Some(CreatureScriptAi::QirajiMindslayer(_)) => self.qiraji_mindslayer_just_died(guid),
            Some(CreatureScriptAi::AnubisathSentinel(_)) => self.anubisath_sentinel_just_died(guid),
            Some(CreatureScriptAi::ImmolThar(_)) => self.immol_thar_just_died(guid),
            Some(CreatureScriptAi::TendrisWarpwood(_)) => self.tendris_warpwood_just_died(guid),
            Some(CreatureScriptAi::Zevrim(_)) => self.zevrim_just_died(guid),
            Some(CreatureScriptAi::XorothianDreadsteed(_)) => {
                self.xorothian_dreadsteed_just_died(guid);
            }
            Some(CreatureScriptAi::ResteMana(_)) => self.reste_mana_just_died(guid),
            Some(CreatureScriptAi::ArcaneAberration(_)) => self.arcane_aberration_just_died(guid),
            Some(CreatureScriptAi::ResidualMontruosity(_)) => {
                self.residual_montruosity_just_died(guid);
            }
            Some(CreatureScriptAi::Guards(_)) => self.guards_just_died(guid),
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_just_died(guid),
            Some(CreatureScriptAi::Mushgog(_)) => self.mushgog_just_died(guid),
            Some(CreatureScriptAi::TheRazza(_)) => self.the_razza_just_died(guid),
            Some(CreatureScriptAi::CapturedSpriteDarter(_)) => {
                self.captured_sprite_darter_just_died(guid);
            }
            Some(CreatureScriptAi::CelebrasTheCursed(_)) => {
                self.celebras_the_cursed_just_died(guid);
            }
            Some(CreatureScriptAi::Noxxion(_)) => self.noxxion_just_died(guid),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_just_died(guid),
            Some(CreatureScriptAi::EnragedFoulweald(_)) => self.enraged_foulweald_just_died(guid),
            Some(CreatureScriptAi::Maws(_)) => self.maws_just_died(guid),
            Some(CreatureScriptAi::Piznik(_)) => self.piznik_just_died(guid),
            Some(CreatureScriptAi::Omen) => self.omen_just_died(guid),
            Some(CreatureScriptAi::Colossus(_)) => self.colossus_just_died(guid),
            Some(CreatureScriptAi::Anachronos(_)) => self.anachronos_just_died(guid),
            Some(CreatureScriptAi::KrugSkullSplit(_)) => self.krug_just_died(guid),
            Some(CreatureScriptAi::SimoneSeductress(_)) => self.seductress_just_died(guid),
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_just_died(guid),
            Some(CreatureScriptAi::Artorius(_)) => self.artorius_just_died(guid),
            Some(CreatureScriptAi::WarMaster(_)) => self.war_master_just_died(guid),
            Some(CreatureScriptAi::SummonDebug(_)) => self.summon_debug_just_died(guid),
            Some(
                CreatureScriptAi::WateryInvader(_)
                | CreatureScriptAi::WhirlingInvader(_)
                | CreatureScriptAi::BlazingInvader(_)
                | CreatureScriptAi::ThunderingInvader(_),
            ) => self.invader_just_died(guid),
            Some(CreatureScriptAi::SummonPossessed) => self.summon_possessed_just_died(guid),
            Some(CreatureScriptAi::BombDispenser(_)) => self.bomb_dispenser_just_died(guid),
            Some(CreatureScriptAi::ExplosiveSheep(_)) => self.explosive_sheep_just_died(guid),
            Some(CreatureScriptAi::NecropolisHealth(_)) => self.necropolis_health_just_died(guid),
            Some(CreatureScriptAi::NecroticShard(_)) => self.necrotic_shard_just_died(guid),
            Some(CreatureScriptAi::CultistEngineer(_)) => self.cultist_engineer_just_died(guid),
            Some(CreatureScriptAi::ScourgeMinion(_)) => self.scourge_minion_just_died(guid),
            Some(CreatureScriptAi::PallidHorror(_)) => self.pallid_horror_just_died(guid),
            Some(
                CreatureScriptAi::IronforgeInfantry(_)
                | CreatureScriptAi::OrgrimmarInfantry(_)
                | CreatureScriptAi::OrgrimmarRifleman(_)
                | CreatureScriptAi::Priestess(_),
            ) => self.infantryman_just_died(guid),
            _ => {}
        }
    }

    /// `CreatureAI::KilledUnit` dispatch.
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_killed_unit(&mut self, guid: ObjectGuid, victim: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Herod(_)) => self.herod_killed_unit(guid, victim),
            Some(CreatureScriptAi::EmperorThaurissan(_)) => {
                self.emperor_thaurissan_killed_unit(guid, victim);
            }
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_killed_unit(guid, victim),
            Some(CreatureScriptAi::Vaelastrasz(_)) => self.vaelastrasz_killed_unit(guid, victim),
            Some(CreatureScriptAi::Majordomo(_)) => self.majordomo_killed_unit(guid, victim),
            Some(CreatureScriptAi::Ragnaros(_)) => self.ragnaros_killed_unit(guid, victim),
            Some(CreatureScriptAi::PostmasterMalown(_)) => {
                self.postmaster_killed_unit(guid, victim);
            }
            Some(CreatureScriptAi::Anubrekhan(_)) => self.anubrekhan_killed_unit(guid, victim),
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_killed_unit(guid, victim),
            Some(CreatureScriptAi::Feugen(_)) => self.feugen_killed_unit(guid, victim),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_killed_unit(guid, victim),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_killed_unit(guid, victim),
            Some(CreatureScriptAi::Mograine(_)) => self.mograine_killed_unit(guid, victim),
            Some(CreatureScriptAi::Kelthuzad(_)) => self.kelthuzad_killed_unit(guid, victim),
            Some(CreatureScriptAi::Blaumeux(_)) => self.blaumeux_killed_unit(guid, victim),
            Some(CreatureScriptAi::Noth(_)) => self.noth_killed_unit(guid, victim),
            Some(CreatureScriptAi::Patchwerk(_)) => self.patchwerk_killed_unit(guid, victim),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_killed_unit(guid, victim),
            Some(CreatureScriptAi::Zeliek(_)) => self.zeliek_killed_unit(guid, victim),
            Some(CreatureScriptAi::Stalagg(_)) => self.stalagg_killed_unit(guid, victim),
            Some(CreatureScriptAi::Thaddius(_)) => self.thaddius_killed_unit(guid, victim),
            Some(CreatureScriptAi::Korthazz(_)) => self.korthazz_killed_unit(guid, victim),
            Some(CreatureScriptAi::Mandokir(_)) => self.mandokir_killed_unit(guid, victim),
            Some(CreatureScriptAi::Ohgan(_)) => self.ohgan_killed_unit(guid, victim),
            Some(CreatureScriptAi::InterrogatorVishas(_)) => {
                self.interrogator_vishas_killed_unit(guid, victim);
            }
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_killed_unit(guid, victim),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_killed_unit(guid, victim),
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_killed_unit(guid, victim);
            }
            Some(CreatureScriptAi::Ossirian(_)) => self.ossirian_killed_unit(guid, victim),
            Some(CreatureScriptAi::FleshHunter(_)) => self.flesh_hunter_killed_unit(guid, victim),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_killed_unit(guid, victim),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_killed_unit(guid, victim),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_killed_unit(guid, victim),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_killed_unit(guid, victim),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_killed_unit(guid, victim),
            Some(CreatureScriptAi::Eranikus(_)) => self.eranikus_killed_unit(guid, victim),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_killed_unit(guid, victim),
            _ => {}
        }
    }

    /// `CreatureAI::JustSummoned` dispatch (creature summoner).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_just_summoned(
        &mut self,
        summoner: ObjectGuid,
        created: ObjectGuid,
    ) {
        match self.ai.get(&summoner).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Herod(_)) => self.herod_just_summoned(summoner, created),
            Some(CreatureScriptAi::DaphneStilwell(_)) => {
                self.daphne_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Doomrel(_)) => self.doomrel_just_summoned(summoner, created),
            Some(CreatureScriptAi::GeneralAngerforge(_)) => {
                self.general_angerforge_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_just_summoned(summoner, created),
            Some(CreatureScriptAi::VictorNefarius(_)) => {
                self.victor_nefarius_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Firelord(_)) => self.firelord_just_summoned(summoner, created),
            Some(CreatureScriptAi::OverlordWyrmthalak(_)) => {
                self.overlord_wyrmthalak_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::CannonMasterWilley(_)) => {
                self.willey_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::RestlessSoul(_)) => {
                self.restless_soul_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_just_summoned(summoner, created),
            Some(CreatureScriptAi::Noth(_)) => self.noth_just_summoned(summoner, created),
            Some(CreatureScriptAi::Arlokk(_)) => self.arlokk_just_summoned(summoner, created),
            Some(CreatureScriptAi::Jindo(_)) => self.jindo_just_summoned(summoner, created),
            Some(CreatureScriptAi::Mandokir(_)) => self.mandokir_just_summoned(summoner, created),
            Some(CreatureScriptAi::Marli(_)) => self.marli_just_summoned(summoner, created),
            Some(CreatureScriptAi::WitchDoctorUnbagwa(_)) => {
                self.unbagwa_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Thermaplugg(_)) => {
                self.thermaplugg_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::ErisHavenfire(_)) => {
                self.eris_havenfire_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Ayamiss(_)) => self.ayamiss_just_summoned(summoner, created),
            Some(CreatureScriptAi::Moam(_)) => self.moam_just_summoned(summoner, created),
            Some(CreatureScriptAi::AnubisathGuardian(_)) => {
                self.anubisath_guardian_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_just_summoned(summoner, created),
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_just_summoned(summoner, created),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_just_summoned(summoner, created),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_just_summoned(summoner, created),
            Some(CreatureScriptAi::OuroSpawner(_)) => {
                self.ouro_spawner_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_just_summoned(summoner, created),
            Some(CreatureScriptAi::Cthun(_)) => self.cthun_just_summoned(summoner, created),
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_just_summoned(summoner, created),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_just_summoned(summoner, created),
            Some(CreatureScriptAi::Piznik(_)) => self.piznik_just_summoned(summoner, created),
            Some(CreatureScriptAi::Murkdeep(_)) => self.murkdeep_just_summoned(summoner, created),
            Some(CreatureScriptAi::Eranikus(_)) => self.eranikus_just_summoned(summoner, created),
            Some(CreatureScriptAi::Anachronos(_)) => {
                self.anachronos_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::SarilusFoulborne(_)) => {
                self.sarilus_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::GrenkaBloodscreech(_)) => {
                self.grenka_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_just_summoned(summoner, created),
            Some(CreatureScriptAi::DragonYsondre(_)) => {
                self.ysondre_just_summoned(summoner, created);
            }
            _ => {}
        }
    }

    /// `npc_escortAI::WaypointReached` dispatch
    /// (Tier 4 B0-6; called from
    /// `escort_movement_inform`).
    pub(crate) fn creature_script_escort_waypoint_reached(
        &mut self,
        guid: ObjectGuid,
        point_id: u32,
    ) {
        if let Some(CreatureScriptAi::DaphneStilwell(_)) =
            self.ai.get(&guid).and_then(|ai| ai.script.as_ref())
        {
            self.daphne_waypoint_reached(guid, point_id);
        }
    }

    /// `npc_escortAI::WaypointStart` dispatch.
    /// NO-CALLSITE-YET arms: no ported escort script
    /// overrides it yet.
    #[allow(clippy::unused_self)] // dispatcher shape; arms land with script ports
    pub(crate) fn creature_script_escort_waypoint_start(
        &mut self,
        guid: ObjectGuid,
        point_id: u32,
    ) {
        let _ = (guid, point_id);
    }

    /// `npc_escortAI::JustStartedEscort` dispatch.
    /// NO-CALLSITE-YET arms.
    #[allow(clippy::unused_self)] // dispatcher shape; arms land with script ports
    pub(crate) fn creature_script_just_started_escort(&mut self, guid: ObjectGuid) {
        let _ = guid;
    }

    /// `UpdateEscortAI` / `UpdateFollowerAI`
    /// override dispatch; returns true when a
    /// script override ran (the fork default body
    /// then does not).
    pub(crate) fn creature_script_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::DaphneStilwell(_)) => {
                self.daphne_escort_update(guid, diff_ms);
                true
            }
            _ => false,
        }
    }

    /// `FollowerAI::OnEscortFailed` dispatch.
    /// NO-CALLSITE-YET arms.
    #[allow(clippy::unused_self)] // dispatcher shape; arms land with script ports
    pub(crate) fn creature_script_escort_failed(&mut self, guid: ObjectGuid, died: bool) {
        let _ = (guid, died);
    }

    fn daphne_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut DaphneStilwellAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::DaphneStilwell(s)) => Some(s),
            _ => None,
        }
    }

    /// `npc_daphne_stilwellAI::Reset`
    /// (`westfall.cpp:64-82`).
    pub(crate) fn daphne_reset(&mut self, guid: ObjectGuid) {
        const SAY_DS_DOWN_1: i32 = 5269;
        const SAY_DS_DOWN_2: i32 = 2369;
        const SAY_DS_DOWN_3: i32 = 2358;
        let escorting = self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING);
        let holder = {
            let Some(s) = self.daphne_state_mut(guid) else {
                return;
            };
            if !escorting {
                s.wp_holder = 0;
            }
            s.shoot_timer = 0;
            s.wp_holder
        };
        if escorting {
            let text = match holder {
                7 => Some(SAY_DS_DOWN_1),
                8 => Some(SAY_DS_DOWN_2),
                9 => Some(SAY_DS_DOWN_3),
                _ => None,
            };
            if let Some(text) = text {
                self.do_script_text(text, guid, None, -1);
            }
        }
    }

    /// `npc_daphne_stilwellAI::WaypointReached`
    /// (`westfall.cpp:83-130`). UNMODELED: the
    /// `AttackStart` override (ranged chase at
    /// 30 yd) — the engine melee `attack_start`
    /// runs instead.
    pub(crate) fn daphne_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        const SAY_DS_PROLOGUE: i32 = 3090;
        const QUEST_TOME_VALOR: u32 = 1651;
        const NPC_DEFIAS_RAIDER: u32 = 6180;
        /// `EMOTE_STATE_USESTANDING_NOSHEATHE`
        /// (`SharedDefines.h:528`).
        const EMOTE_USESTANDING_NOSHEATHE: u32 = 133;
        const RAIDER_SPAWNS: [[f32; 4]; 5] = [
            [-11450.836, 1569.755, 54.267, 4.230],
            [-11449.697, 1569.124, 54.421, 4.206],
            [-11448.237, 1568.307, 54.620, 4.206],
            [-11448.037, 1570.213, 54.961, 4.283],
            [-11449.018, 1570.738, 54.828, 4.220],
        ];
        if let Some(s) = self.daphne_state_mut(guid) {
            s.wp_holder = point;
        }
        let summon_raiders = |this: &mut Self, count: usize| {
            for spawn in RAIDER_SPAWNS.iter().take(count) {
                this.summon_creature(
                    NPC_DEFIAS_RAIDER,
                    Position {
                        x: spawn[0],
                        y: spawn[1],
                        z: spawn[2],
                        o: spawn[3],
                    },
                    guid,
                    TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                    30_000,
                );
            }
        };
        match point {
            4 => {
                // Fork literal 6946 at BASE_ATTACK
                // (the `EQUIP_ID_RIFLE` enum is not
                // the value used at cpp 88).
                self.set_virtual_item_by_id(guid, 0, 6946);
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, 2);
                self.handle_emote_command(guid, EMOTE_USESTANDING_NOSHEATHE);
            }
            7 => summon_raiders(self, 3),
            8 => {
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, 2);
                summon_raiders(self, 4);
            }
            9 => {
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, 2);
                summon_raiders(self, 5);
            }
            10 => self.escort_set_run(guid, false),
            11 => self.do_script_text(SAY_DS_PROLOGUE, guid, None, -1),
            13 => {
                let equip_id = self.creatures.get(&guid).map_or(0, |c| c.info.equipment_id);
                self.creature_load_equipment(guid, equip_id);
                self.unit_set_byte(guid, offsets::UNIT_FIELD_BYTES_2, 0, SHEATH_UNARMED);
                self.handle_emote_command(guid, EMOTE_USESTANDING_NOSHEATHE);
            }
            17 => {
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, QUEST_TOME_VALOR, pos);
                }
            }
            _ => {}
        }
    }

    /// `npc_daphne_stilwellAI::JustSummoned`
    /// (`westfall.cpp:147`): raiders attack her.
    pub(crate) fn daphne_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }

    /// `npc_daphne_stilwellAI::UpdateEscortAI`
    /// (`westfall.cpp:149-166`): Shoot every
    /// second when the victim is out of melee
    /// reach (melee itself rides the generic AI).
    pub(crate) fn daphne_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        const SPELL_SHOOT: u32 = 6660;
        let Some(victim) = self.current_victim(guid) else {
            return;
        };
        let fire = {
            let Some(s) = self.daphne_state_mut(guid) else {
                return;
            };
            if s.shoot_timer < diff_ms {
                s.shoot_timer = 1000;
                true
            } else {
                s.shoot_timer -= diff_ms;
                false
            }
        };
        if fire && !self.can_reach_melee(guid, victim) {
            self.do_cast_spell_if_can(guid, SPELL_SHOOT, CastTarget::Unit(victim));
        }
    }

    /// `CreatureAI::MovementInform(POINT_MOTION_TYPE)` dispatch.
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_movement_inform(&mut self, guid: ObjectGuid, point_id: u32) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::MrSmite(s)) => {
                if s.in_spline {
                    self.smite_spline_finished(guid);
                }
            }
            Some(CreatureScriptAi::ScarletTrainee(_)) => {
                self.trainee_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Phalanx(_)) => self.phalanx_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Chromaggus(_)) => {
                self.chromaggus_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Nefarian(_)) => self.nefarian_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Majordomo(_)) => self.majordomo_movement_inform(guid, point_id),
            Some(CreatureScriptAi::UrokEnforcer(_)) => {
                self.urok_enforcer_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::UrokOgreMagus(_)) => {
                self.urok_ogre_magus_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Sapphiron(_)) => self.sapphiron_movement_inform(guid, point_id),
            Some(CreatureScriptAi::SapphironBlizzard(_)) => {
                self.sapphiron_blizzard_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Gahzranka(_)) => self.gahzranka_movement_inform(guid, point_id),
            Some(CreatureScriptAi::ChainedSpirit(_)) => {
                self.chained_spirit_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::SquireRowe(_)) => self.rowe_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Demetria(_)) => self.demetria_movement_inform(guid, point_id),
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::JosephRedpath(_)) => {
                self.joseph_redpath_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Kri(_)) => self.kri_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Vem(_)) => self.vem_movement_inform(guid, point_id),
            Some(CreatureScriptAi::VeknissGuardian(_)) => {
                self.vekniss_guardian_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::KnotThimblejack) => {
                self.knot_thimblejack_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Kromcrush(_)) => self.kromcrush_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Onyxia(_)) => self.onyxia_movement_inform(guid, point_id),
            Some(CreatureScriptAi::WeegliBlastfuse(_)) => {
                self.weegli_blastfuse_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::EnragedFoulweald(_)) => {
                self.enraged_foulweald_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Maws(_)) => self.maws_movement_inform(guid, point_id),
            Some(CreatureScriptAi::LazyPeon(_)) => self.lazy_peon_movement_inform(guid, point_id),
            Some(CreatureScriptAi::MagramiSpectre(_)) => {
                self.magrami_spetre_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Omen) => self.omen_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Eranikus(_)) => self.eranikus_movement_inform(guid, point_id),
            Some(CreatureScriptAi::Anachronos(_)) => {
                self.anachronos_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::CapturedFelwoodOoze(_)) => {
                self.ooze_primal_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::UmiYeti) => self.yeti_movement_inform(guid, point_id),
            Some(CreatureScriptAi::JeeveeDreadsteed(_)) => {
                self.jeevee_dreadsteed_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::OozelingJubjub(_)) => {
                self.jubjub_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_movement_inform(guid, point_id),
            Some(CreatureScriptAi::JeeveeScholomance(_)) => {
                self.jeevee_scholomance_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::AlzzinTheWildshaper(_)) => {
                self.alzzin_movement_inform(guid, point_id);
            }
            _ => {}
        }
    }

    /// `CreatureAI::SummonedCreatureJustDied` dispatch.
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_summoned_creature_just_died(&mut self, victim: ObjectGuid) {
        let Some(summoner) = self.summons.get(&victim).map(|st| st.summoner) else {
            return;
        };
        if !summoner.is_creature() {
            return;
        }
        match self.ai.get(&summoner).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::VictorNefarius(_)) => {
                self.victor_nefarius_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Majordomo(_)) => {
                self.majordomo_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Anubrekhan(_)) => {
                self.anubrekhan_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Gothik(_)) => {
                self.gothik_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Loatheb(_)) => {
                self.loatheb_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Noth(_)) => {
                self.noth_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::WitchDoctorUnbagwa(_)) => {
                self.unbagwa_summoned_creature_just_died(summoner);
            }
            Some(CreatureScriptAi::ErisHavenfire(_)) => {
                self.eris_havenfire_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Fankriss(_)) => {
                self.fankriss_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Viscidus(_)) => {
                self.viscidus_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Cthun(_)) => {
                self.cthun_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::KrugSkullSplit(_)) => {
                self.krug_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::GrenkaBloodscreech(_)) => {
                self.grenka_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::DragonTaerar(_)) => {
                self.taerar_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::PallidHorror(_)) => {
                self.pallid_horror_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::AlzzinTheWildshaper(_)) => {
                self.alzzin_summoned_creature_just_died(summoner, victim);
            }
            _ => {}
        }
    }

    /// `CreatureAI::SummonedMovementInform` dispatch
    /// (point arrival of a creature's summon).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_summoned_movement_inform(
        &mut self,
        created: ObjectGuid,
        point_id: u32,
    ) {
        let Some(summoner) = self.summons.get(&created).map(|st| st.summoner) else {
            return;
        };
        if !summoner.is_creature() {
            return;
        }
        match self.ai.get(&summoner).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Thermaplugg(_)) => {
                self.thermaplugg_summoned_movement_inform(summoner, created, point_id);
            }
            Some(CreatureScriptAi::ErisHavenfire(_)) => {
                self.eris_havenfire_summoned_movement_inform(summoner, created, point_id);
            }
            Some(CreatureScriptAi::Viscidus(_)) => {
                self.viscidus_summoned_movement_inform(summoner, created, point_id);
            }
            Some(CreatureScriptAi::Eranikus(_)) => {
                self.eranikus_summoned_movement_inform(summoner, created, point_id);
            }
            Some(CreatureScriptAi::Anachronos(_)) => {
                self.anachronos_summoned_movement_inform(summoner, created, point_id);
            }
            Some(CreatureScriptAi::DragonLethon(_)) => {
                self.lethon_summoned_movement_inform(summoner, created, point_id);
            }
            _ => {}
        }
    }

    /// `CreatureAI::SummonedCreatureDespawn` dispatch
    /// (from `despawn_creature_now`, summoner known).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_summoned_creature_despawn(
        &mut self,
        summoner: ObjectGuid,
        despawned: ObjectGuid,
    ) {
        match self.ai.get(&summoner).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Loatheb(_)) => {
                self.loatheb_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::Thaddius(_)) => {
                self.thaddius_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::WitchDoctorUnbagwa(_)) => {
                self.unbagwa_summoned_creature_despawn(summoner);
            }
            Some(CreatureScriptAi::Obsidion(_)) => {
                self.obsidion_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::Thermaplugg(_)) => {
                self.thermaplugg_summoned_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::DashelStonefist(_)) => {
                self.dashel_summoned_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::AnubisathGuardian(_)) => {
                self.anubisath_guardian_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::Cthun(_)) => {
                self.cthun_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::KrugSkullSplit(_)) => {
                self.krug_summoned_creature_despawn(summoner, despawned);
            }
            Some(CreatureScriptAi::PallidHorror(_)) => {
                self.pallid_horror_summoned_creature_despawn(summoner, despawned);
            }
            _ => {}
        }
    }

    /// `CreatureAI::JustRespawned` dispatch.
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_just_respawned(&mut self, guid: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::ScholomanceStudent(_)) => self.student_just_respawned(guid),
            Some(CreatureScriptAi::Gahzranka(_)) => self.gahzranka_just_respawned(guid),
            Some(CreatureScriptAi::GuardDidier(_)) => self.guard_didier_just_respawned(guid),
            Some(CreatureScriptAi::Obsidion(_)) => self.obsidion_just_respawned(guid),
            Some(CreatureScriptAi::Kurinnaxx(_)) => self.kurinnaxx_just_respawned(guid),
            Some(CreatureScriptAi::DirtMound(_)) => self.dirt_mound_just_respawned(guid),
            Some(CreatureScriptAi::Piznik(_)) => self.piznik_just_respawned(guid),
            Some(CreatureScriptAi::AvMineNpc(_)) => self.av_mine_npc_just_respawned(guid),
            Some(CreatureScriptAi::AvMines(_)) => self.av_mines_just_respawned(guid),
            Some(CreatureScriptAi::ChickenCluck(_)) => self.chicken_just_respawned(guid),
            Some(CreatureScriptAi::SicklyCritter(_)) => self.sickly_just_respawned(guid),
            Some(
                CreatureScriptAi::IronforgeInfantry(_)
                | CreatureScriptAi::OrgrimmarInfantry(_)
                | CreatureScriptAi::OrgrimmarRifleman(_)
                | CreatureScriptAi::Priestess(_),
            ) => self.infantryman_just_respawned(guid),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_just_respawned(guid),
            _ => {}
        }
    }

    /// `CreatureAI::DamageTaken` dispatch (damage mutable,
    /// fork `Unit::DealDamage`).
    pub(crate) fn creature_script_damage_taken(
        &mut self,
        guid: ObjectGuid,
        attacker: ObjectGuid,
        damage: &mut u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Golemagg(_)) => {
                self.golemagg_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::CoreRager(_)) => {
                self.core_rager_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::CoreHound(_)) => {
                self.core_hound_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::BaronessAnastari(_)) => {
                self.anastari_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::Noth(_)) => self.noth_damage_taken(guid, attacker, damage),
            Some(CreatureScriptAi::Sapphiron(_)) => {
                self.sapphiron_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::JandiceBarov(_)) => {
                self.jandice_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::ShadeOfJindo(_)) => {
                self.shade_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::Bartleby(_)) => {
                self.bartleby_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::DashelStonefist(_)) => {
                self.dashel_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::GuardDidier(_)) => {
                self.guard_didier_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::BuruEgg) => self.buru_egg_damage_taken(guid, attacker, damage),
            Some(CreatureScriptAi::AnubisathGuardian(_)) => {
                self.anubisath_guardian_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::QirajiWarrior(_)) => {
                self.qiraji_warrior_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::VeknissGuardian(_)) => {
                self.vekniss_guardian_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_damage_taken(guid, attacker, damage),
            Some(CreatureScriptAi::Veknilash(_)) => {
                self.veknilash_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::ArcaneAberration(_)) => {
                self.arcane_aberration_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::Maws(_)) => self.maws_damage_taken(guid, attacker, damage),
            Some(CreatureScriptAi::CreepingDoom) => {
                self.creeping_doom_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::PreciousDevourer(_)) => {
                self.precious_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::SimoneSeductress(_)) => {
                self.seductress_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::SpiritGuide(_)) => {
                self.spirit_guide_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::TrainingDummy(_)) => {
                self.training_dummy_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::BattleChicken(_)) => {
                self.battle_chicken_damage_taken(guid, attacker, damage);
            }
            Some(CreatureScriptAi::NecroticShard(_)) => {
                self.necrotic_shard_damage_taken(guid, attacker, damage);
            }
            _ => {}
        }
    }

    /// `CreatureAI::AttackedBy` dispatch.
    pub(crate) fn creature_script_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Bartleby(_)) => self.bartleby_attacked_by(guid, attacker),
            Some(CreatureScriptAi::DashelStonefist(_)) => self.dashel_attacked_by(guid, attacker),
            Some(CreatureScriptAi::ErisHavenfire(_)) => self.eris_havenfire_attacked_by(guid),
            Some(CreatureScriptAi::SlimsFriend(_)) => self.slims_friend_attacked_by(guid, attacker),
            Some(CreatureScriptAi::VeknissHatchling(_)) => {
                self.vekniss_hatchling_attacked_by(guid, attacker);
            }
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_attacked_by(guid, attacker),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_attacked_by(guid, attacker),
            Some(CreatureScriptAi::DreamFog(_)) => self.dream_fog_attacked_by(guid, attacker),
            _ => {}
        }
    }

    /// `CreatureAI::SpellHit` dispatch (fork
    /// `Spell::DoAllEffectOnTarget`, beside the `EventAI` hook).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn creature_script_spell_hit(
        &mut self,
        guid: ObjectGuid,
        caster: ObjectGuid,
        spell_id: u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::PluggerSpazzring(_)) => {
                self.plugger_spazzring_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Broodlord(_)) => {
                self.broodlord_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Ebonroc(_)) => self.ebonroc_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Firemaw(_)) => self.firemaw_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Flamegor(_)) => self.flamegor_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Razorgore(_)) => {
                self.razorgore_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Garr(_)) => self.garr_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Firesworn(_)) => {
                self.firesworn_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::TheBeast(_)) => self.the_beast_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Klinfran(_)) => self.klinfran_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::RestlessSoul(_)) => {
                self.restless_soul_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::SpectralGhostlyCitizen(_)) => {
                self.spectral_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::ZombieChow(_)) => {
                self.zombie_chow_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::KtAbom(_)) => self.kt_abom_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::KtSoldier(_)) => {
                self.kt_soldier_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::KtSoulweaver(_)) => {
                self.kt_soulweaver_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::KtGuardian(_)) => {
                self.kt_guardian_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::ScholomanceStudent(_)) => {
                self.student_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Yenniku(_)) => self.yenniku_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::HighInquisitorFairbanks(_)) => {
                self.high_inquisitor_fairbanks_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::NarmFaulk(_)) => {
                self.narm_faulk_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::ReginaldWindsor(_)) => {
                self.windsor_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Archaedas(_)) => {
                self.archaedas_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::ArchaedasMinion(_)) => {
                self.archaedas_minion_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::HenzeFaulk(_)) => {
                self.henze_faulk_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Ossirian(_)) => self.ossirian_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::EvolvingEctoplasm(_)) => {
                self.evolving_ectoplasm_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::EnragedFoulweald(_)) => {
                self.enraged_foulweald_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::LazyPeon(_)) => self.lazy_peon_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::CursedOoze(_)) => {
                self.cursed_ooze_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::TaintedOoze(_)) => {
                self.tainted_ooze_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Omen) => self.omen_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::SimoneSeductress(_)) => {
                self.seductress_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::UmiYeti) => self.yeti_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::MissionPossible) => {
                self.mission_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Solenor(_)) => self.solenor_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::Artorius(_)) => self.artorius_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::TrainingDummy(_)) => {
                self.training_dummy_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::InjuredPatient(_)) => {
                self.patient_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::SicklyCritter(_)) => {
                self.sickly_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::OozelingJubjub(_)) => {
                self.jubjub_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Necropolis) => self.necropolis_spell_hit(guid, caster, spell_id),
            Some(CreatureScriptAi::NecropolisHealth(_)) => {
                self.necropolis_health_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::NecropolisProxy) => {
                self.necropolis_proxy_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::NecropolisRelay) => {
                self.necropolis_relay_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::NecroticShard(_)) => {
                self.necrotic_shard_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::ScourgeMinion(_)) => {
                self.scourge_minion_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::TotemGlebe) => {
                self.totem_glebe_spell_hit(guid, caster, spell_id);
            }
            _ => {}
        }
    }

    /// `CreatureAI::SpellHitTarget` dispatch.
    pub(crate) fn creature_script_spell_hit_target(
        &mut self,
        guid: ObjectGuid,
        target: ObjectGuid,
        spell_id: u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Ragnaros(_)) => {
                self.ragnaros_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::WarmasterVoone(_)) => {
                self.warmaster_voone_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Blaumeux(_)) => {
                self.blaumeux_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Mograine(_)) => {
                self.mograine_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Korthazz(_)) => {
                self.korthazz_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Zeliek(_)) => {
                self.zeliek_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Grobbulus(_)) => {
                self.grobbulus_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Batrider(_)) => {
                self.batrider_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Jindo(_)) => self.jindo_spell_hit_target(guid, target, spell_id),
            Some(CreatureScriptAi::Mandokir(_)) => {
                self.mandokir_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::ChainedSpirit(_)) => {
                self.chained_spirit_spell_hit_target(guid, target, Some(spell_id));
            }
            Some(CreatureScriptAi::Marli(_)) => self.marli_spell_hit_target(guid, target, spell_id),
            Some(CreatureScriptAi::Ayamiss(_)) => {
                self.ayamiss_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Ossirian(_)) => {
                self.ossirian_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Vem(_)) => self.vem_spell_hit_target(guid, target, spell_id),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_spell_hit_target(guid, target, spell_id),
            Some(CreatureScriptAi::AnubisathSentinel(_)) => {
                self.anubisath_sentinel_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::MizzleTheCrafty(_)) => {
                self.mizzle_the_crafty_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::Guards(_)) => {
                self.guards_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::EmissaryRomankhan(_)) => {
                self.romankhan_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::DragonLethon(_)) => {
                self.lethon_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::SpiritShade(_)) => {
                self.spirit_shade_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::NecropolisHealth(_)) => {
                self.necropolis_health_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::NecropolisProxy) => {
                self.necropolis_proxy_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::NecropolisRelay) => {
                self.necropolis_relay_spell_hit_target(guid, target, spell_id);
            }
            Some(CreatureScriptAi::NecroticShard(_)) => {
                self.necrotic_shard_spell_hit_target(guid, target, spell_id);
            }
            _ => {}
        }
    }

    /// `CreatureAI::JustReachedHome` dispatch (home-arrival
    /// events in `process_home_arrivals`).
    #[allow(clippy::match_same_arms)]
    pub(crate) fn creature_script_just_reached_home(&mut self, guid: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Doomrel(_)) => self.doomrel_just_reached_home(guid),
            Some(CreatureScriptAi::Broodlord(_)) => self.broodlord_just_reached_home(guid),
            Some(CreatureScriptAi::Chromaggus(_)) => self.chromaggus_just_reached_home(guid),
            Some(CreatureScriptAi::Ebonroc(_)) => self.ebonroc_just_reached_home(guid),
            Some(CreatureScriptAi::Firemaw(_)) => self.firemaw_just_reached_home(guid),
            Some(CreatureScriptAi::Flamegor(_)) => self.flamegor_just_reached_home(guid),
            Some(CreatureScriptAi::Razorgore(_)) => self.razorgore_just_reached_home(guid),
            Some(CreatureScriptAi::Vaelastrasz(_)) => self.vaelastrasz_just_reached_home(guid),
            Some(CreatureScriptAi::VictorNefarius(_)) => {
                self.victor_nefarius_just_reached_home(guid);
            }
            Some(CreatureScriptAi::Majordomo(_)) => self.majordomo_just_reached_home(guid),
            Some(CreatureScriptAi::Anubrekhan(_)) => self.anubrekhan_just_reached_home(guid),
            Some(CreatureScriptAi::Faerlina(_)) => self.faerlina_just_reached_home(guid),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_just_reached_home(guid),
            Some(CreatureScriptAi::Gothik(_)) => self.gothik_just_reached_home(guid),
            Some(CreatureScriptAi::Grobbulus(_)) => self.grobbulus_just_reached_home(guid),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_just_reached_home(guid),
            Some(CreatureScriptAi::Kelthuzad(_)) => self.kelthuzad_just_reached_home(guid),
            Some(CreatureScriptAi::KtGuardian(_)) => self.kt_guardian_just_reached_home(guid),
            Some(CreatureScriptAi::Loatheb(_)) => self.loatheb_just_reached_home(guid),
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_just_reached_home(guid),
            Some(CreatureScriptAi::Noth(_)) => self.noth_just_reached_home(guid),
            Some(CreatureScriptAi::Patchwerk(_)) => self.patchwerk_just_reached_home(guid),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_just_reached_home(guid),
            Some(CreatureScriptAi::Thaddius(_)) => self.thaddius_just_reached_home(guid),
            Some(CreatureScriptAi::NaxxGargoyle(_)) => self.naxx_gargoyle_just_reached_home(guid),
            Some(CreatureScriptAi::Arlokk(_)) => self.arlokk_just_reached_home(guid),
            Some(CreatureScriptAi::Jeklik(_)) => self.jeklik_just_reached_home(guid),
            Some(CreatureScriptAi::Venoxis(_)) => self.venoxis_just_reached_home(guid),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_just_reached_home(guid),
            Some(CreatureScriptAi::DashelStonefist(_)) => self.dashel_just_reached_home(guid),
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_just_reached_home(guid),
            Some(CreatureScriptAi::GuardDidier(_)) => self.guard_didier_just_reached_home(guid),
            Some(CreatureScriptAi::Sandstalker(_)) => self.sandstalker_just_reached_home(guid),
            Some(CreatureScriptAi::Huhuran(_)) => self.huhuran_just_reached_home(guid),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_just_reached_home(guid),
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_just_reached_home(guid),
            Some(CreatureScriptAi::Kri(_)) => self.kri_just_reached_home(guid),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_just_reached_home(guid),
            Some(CreatureScriptAi::Vem(_)) => self.vem_just_reached_home(guid),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_just_reached_home(guid),
            Some(CreatureScriptAi::Ouro(_)) => self.ouro_just_reached_home(guid),
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_just_reached_home(guid),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_just_reached_home(guid),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_just_reached_home(guid),
            Some(CreatureScriptAi::Cthun(_)) => self.cthun_just_reached_home(guid),
            Some(CreatureScriptAi::MizzleTheCrafty(_)) => {
                self.mizzle_the_crafty_just_reached_home(guid);
            }
            Some(CreatureScriptAi::MagramiSpectre(_)) => {
                self.magrami_spetre_just_reached_home(guid);
            }
            Some(CreatureScriptAi::SimoneSeductress(_)) => self.seductress_just_reached_home(guid),
            Some(CreatureScriptAi::AlteracBowman(_)) => self.bowman_just_reached_home(guid),
            Some(CreatureScriptAi::AvWarRider(_)) => self.av_war_rider_just_reached_home(guid),
            Some(CreatureScriptAi::IronforgeInfantry(_)) => {
                self.infantryman_just_reached_home(guid);
            }
            Some(CreatureScriptAi::OrgrimmarInfantry(_)) => {
                self.infantryman_just_reached_home(guid);
            }
            Some(CreatureScriptAi::OrgrimmarRifleman(_)) => {
                self.infantryman_just_reached_home(guid);
            }
            Some(CreatureScriptAi::Priestess(_)) => self.infantryman_just_reached_home(guid),
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_just_reached_home(guid),
            _ => {}
        }
    }

    /// `CreatureAI::MoveInLineOfSight` dispatch (called from
    /// the script drive's OOC branch per in-range player;
    /// replaces proximity aggro for scripts that have it).
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::match_same_arms)]
    pub(crate) fn creature_script_move_in_line_of_sight(
        &mut self,
        guid: ObjectGuid,
        who: ObjectGuid,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Broodlord(_)) => self.broodlord_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Chromaggus(_)) => {
                self.chromaggus_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::DeathTalonCaptain(_)) => {
                self.death_talon_captain_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::MagistrateBarthilas(_)) => {
                self.barthilas_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Anubrekhan(_)) => {
                self.anubrekhan_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Blaumeux(_)) => self.blaumeux_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Mograine(_)) => self.mograine_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Korthazz(_)) => self.korthazz_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Zeliek(_)) => self.zeliek_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Gluth(_)) => self.gluth_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Heigan(_)) => self.heigan_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::KtAbom(_)) => self.kt_abom_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::KtSoldier(_)) => {
                self.kt_soldier_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::KtSoulweaver(_)) => {
                self.kt_soulweaver_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::RottingMaggot(_)) => {
                self.rotting_maggot_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::DiseasedMaggot(_)) => {
                self.diseased_maggot_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::EyeStalk(_)) => self.eye_stalk_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Maexxna(_)) => self.maexxna_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Razuvious(_)) => self.razuvious_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::NaxxGargoyle(_)) => {
                self.naxx_gargoyle_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Vectus(_)) => self.vectus_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::ScourgeCauldron) => {
                self.cauldron_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::AndorhalTower) => {
                self.andorhal_tower_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Mandokir(_)) => self.mandokir_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::NarmFaulk(_)) => self.narm_faulk_move_in_line_of_sight(guid),
            Some(CreatureScriptAi::ReginaldWindsor(_)) => {
                self.windsor_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ArchaedasMinion(_)) => {
                self.archaedas_minion_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ErisHavenfire(_)) => {
                self.eris_havenfire_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ErisHavenfirePeasant(_)) => {
                self.eris_peasant_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::HenzeFaulk(_)) => {
                self.henze_faulk_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Huhuran(_)) => self.huhuran_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Skeram(_)) => self.skeram_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::VeknissHatchling(_)) => {
                self.vekniss_hatchling_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Fankriss(_)) => self.fankriss_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Kri(_)) => self.kri_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Yauj(_)) => self.yauj_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Vem(_)) => self.vem_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Sartura(_)) => self.sartura_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::VeknissGuardian(_)) => {
                self.vekniss_guardian_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::OuroSpawner(_)) => {
                self.ouro_spawner_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::DirtMound(_)) => {
                self.dirt_mound_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::OuroScarab(_)) => {
                self.ouro_scarab_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ViscidusGlob(_)) => {
                self.viscidus_glob_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ViscidusTrigger(_)) => {
                self.viscidus_trigger_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Viscidus(_)) => self.viscidus_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Veklor(_)) => self.veklor_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Veknilash(_)) => self.veknilash_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::AnubisathSentinel(_)) => {
                self.anubisath_sentinel_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::AlzzinsMinion) => {
                self.alzzins_minion_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Ferra(_)) => self.ferra_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::UmiYeti) => self.yeti_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Vanndar(_)) => self.vanndar_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Drekthar(_)) => self.drekthar_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Balinda(_)) => self.balinda_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Galvangar(_)) => self.galvangar_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::WarMaster(_)) => {
                self.war_master_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::AlteracBowman(_)) => {
                self.bowman_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::AvTriggerQuest) => {
                self.av_trigger_quest_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::TonkMine(_)) => self.tonk_mine_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::CannonballRunner) => {
                self.cannonball_runner_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::GoblinLandMine(_)) => {
                self.land_mine_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ScourgeMinion(_)) => {
                self.scourge_minion_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::PallidHorror(_)) => {
                self.pallid_horror_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::ResonatingCrystal(_)) => {
                self.resonating_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::IronforgeInfantry(_)) => {
                self.infantryman_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::OrgrimmarInfantry(_)) => {
                self.infantryman_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::OrgrimmarRifleman(_)) => {
                self.infantryman_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Priestess(_)) => {
                self.infantryman_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Saurfang(_)) => self.saurfang_move_in_line_of_sight(guid, who),
            _ => {}
        }
    }

    /// Whether the script overrides `MoveInLineOfSight`.
    pub(crate) fn creature_script_has_move_in_line_of_sight(&self, guid: ObjectGuid) -> bool {
        matches!(
            self.ai.get(&guid).and_then(|ai| ai.script.as_ref()),
            Some(
                CreatureScriptAi::AndorhalTower
                    | CreatureScriptAi::Anubrekhan(_)
                    | CreatureScriptAi::ArchaedasMinion(_)
                    | CreatureScriptAi::Blaumeux(_)
                    | CreatureScriptAi::Broodlord(_)
                    | CreatureScriptAi::Chromaggus(_)
                    | CreatureScriptAi::DeathTalonCaptain(_)
                    | CreatureScriptAi::DiseasedMaggot(_)
                    | CreatureScriptAi::ErisHavenfire(_)
                    | CreatureScriptAi::ErisHavenfirePeasant(_)
                    | CreatureScriptAi::EyeStalk(_)
                    | CreatureScriptAi::Gluth(_)
                    | CreatureScriptAi::Heigan(_)
                    | CreatureScriptAi::HenzeFaulk(_)
                    | CreatureScriptAi::Korthazz(_)
                    | CreatureScriptAi::KtAbom(_)
                    | CreatureScriptAi::KtSoldier(_)
                    | CreatureScriptAi::KtSoulweaver(_)
                    | CreatureScriptAi::Maexxna(_)
                    | CreatureScriptAi::MagistrateBarthilas(_)
                    | CreatureScriptAi::Mandokir(_)
                    | CreatureScriptAi::Mograine(_)
                    | CreatureScriptAi::NarmFaulk(_)
                    | CreatureScriptAi::NaxxGargoyle(_)
                    | CreatureScriptAi::Razuvious(_)
                    | CreatureScriptAi::ReginaldWindsor(_)
                    | CreatureScriptAi::RottingMaggot(_)
                    | CreatureScriptAi::ScourgeCauldron
                    | CreatureScriptAi::Vectus(_)
                    | CreatureScriptAi::Zeliek(_)
                    | CreatureScriptAi::Huhuran(_)
                    | CreatureScriptAi::Skeram(_)
                    | CreatureScriptAi::VeknissHatchling(_)
                    | CreatureScriptAi::Fankriss(_)
                    | CreatureScriptAi::Kri(_)
                    | CreatureScriptAi::Yauj(_)
                    | CreatureScriptAi::Vem(_)
                    | CreatureScriptAi::Sartura(_)
                    | CreatureScriptAi::VeknissGuardian(_)
                    | CreatureScriptAi::OuroSpawner(_)
                    | CreatureScriptAi::DirtMound(_)
                    | CreatureScriptAi::OuroScarab(_)
                    | CreatureScriptAi::ViscidusGlob(_)
                    | CreatureScriptAi::ViscidusTrigger(_)
                    | CreatureScriptAi::Viscidus(_)
                    | CreatureScriptAi::Veklor(_)
                    | CreatureScriptAi::Veknilash(_)
                    | CreatureScriptAi::AnubisathSentinel(_)
                    | CreatureScriptAi::AlzzinsMinion
                    | CreatureScriptAi::Ferra(_)
                    | CreatureScriptAi::UmiYeti
                    | CreatureScriptAi::Vanndar(_)
                    | CreatureScriptAi::Drekthar(_)
                    | CreatureScriptAi::Balinda(_)
                    | CreatureScriptAi::Galvangar(_)
                    | CreatureScriptAi::WarMaster(_)
                    | CreatureScriptAi::AlteracBowman(_)
                    | CreatureScriptAi::AvTriggerQuest
                    | CreatureScriptAi::TonkMine(_)
                    | CreatureScriptAi::CannonballRunner
                    | CreatureScriptAi::GoblinLandMine(_)
                    | CreatureScriptAi::ScourgeMinion(_)
                    | CreatureScriptAi::PallidHorror(_)
                    | CreatureScriptAi::ResonatingCrystal(_)
                    | CreatureScriptAi::IronforgeInfantry(_)
                    | CreatureScriptAi::OrgrimmarInfantry(_)
                    | CreatureScriptAi::OrgrimmarRifleman(_)
                    | CreatureScriptAi::Priestess(_)
                    | CreatureScriptAi::Saurfang(_)
            )
        )
    }

    /// `CreatureAI::AttackStart` dispatch: true replaces the
    /// drive's chase sync (fork override semantics).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn creature_script_attack_start(
        &mut self,
        guid: ObjectGuid,
        victim: ObjectGuid,
    ) -> bool {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Razorgore(_)) => {
                self.razorgore_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::ZombieChow(_)) => {
                self.zombie_chow_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Gothik(_)) => {
                self.gothik_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Heigan(_)) => {
                self.heigan_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Kelthuzad(_)) => {
                self.kelthuzad_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::KtAbom(_)) => {
                self.kt_abom_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::KtSoldier(_)) => {
                self.kt_soldier_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::KtSoulweaver(_)) => {
                self.kt_soulweaver_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Noth(_)) => {
                self.noth_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Sapphiron(_)) => {
                self.sapphiron_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::GuardDidier(_)) => {
                self.guard_didier_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::SlimsFriend(_)) => {
                self.slims_friend_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Buru(_)) => {
                self.buru_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::VeknissHatchling(_)) => {
                self.vekniss_hatchling_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::ViscidusGlob(_)) => {
                self.viscidus_glob_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::ViscidusTrigger(_)) => {
                self.viscidus_trigger_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Veklor(_)) => {
                self.veklor_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Veknilash(_)) => {
                self.veknilash_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::EyeTentacle(_)) => {
                self.eye_tentacle_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::EyeOfCthun(_)) => {
                self.eye_of_cthun_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Cthun(_)) => {
                self.cthun_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::TendrisWarpwood(_)) => {
                self.tendris_warpwood_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::WeegliBlastfuse(_)) => {
                self.weegli_blastfuse_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::EnragedFoulweald(_)) => {
                self.enraged_foulweald_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::Piznik(_)) => {
                self.piznik_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::SpiritGuide(_)) => {
                self.spirit_guide_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::TrainingDummy(_)) => {
                self.training_dummy_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::SteamTonk(_)) => {
                self.steam_tonk_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::CannonballRunner) => {
                self.cannonball_runner_attack_start(guid, victim);
                true
            }
            Some(CreatureScriptAi::TargetDummy(_)) => {
                self.target_dummy_attack_start(guid, victim);
                true
            }
            _ => false,
        }
    }

    /// Shared head of scripted `UpdateAI` bodies (fork
    /// `SelectHostileTarget` + `AttackStart` + chase sync, in the
    /// `update_smite` arrangement): hostile target, or evade /
    /// proximity-aggro when targetless. `drive` false keeps the
    /// victim/chase untouched (rooted whirlwind).
    fn script_combat_drive(&mut self, guid: ObjectGuid, drive: bool) -> Option<ObjectGuid> {
        let Some(victim) = self.get_hostile_target(guid) else {
            if self.ai_in_combat(guid) {
                self.enter_evade_mode(guid);
            } else if self.creature_script_has_move_in_line_of_sight(guid) {
                // `MoveInLineOfSight` replaces proximity aggro
                // (players only; fork also fires for other units).
                // Candidate range is the visibility distance;
                // bodies gate on their own ranges (fork
                // `AIRelocationNotifier`).
                let players: Vec<ObjectGuid> = self.players.keys().copied().collect();
                for player in players {
                    let range = self.config.visibility_distance;
                    let near = match (self.unit_position(guid), self.unit_position(player)) {
                        (Some(a), Some(b)) => {
                            let dx = a.x - b.x;
                            let dy = a.y - b.y;
                            dx * dx + dy * dy <= range * range
                        }
                        _ => false,
                    };
                    if near && self.unit_is_alive(player) {
                        self.creature_script_move_in_line_of_sight(guid, player);
                    }
                }
            } else {
                self.try_proximity_aggro(guid);
            }
            return None;
        };
        if self.should_leash_evade(guid) {
            self.enter_evade_mode(guid);
            return None;
        }
        if drive {
            if self.unit_victim(guid) != Some(victim) {
                self.attack_start(guid, victim);
                if self.creature_script_attack_start(guid, victim) {
                    return Some(victim);
                }
            }
            // Fork `SetCombatMovement(false)` suppresses the
            // chase sync (script point/idle motion owns the
            // creature, e.g. Onyxia phase transitions).
            let combat_movement = self.ai.get(&guid).is_some_and(|ai| ai.combat_movement);
            if combat_movement
                && (self.motion_type_of(guid) != crate::motion::CHASE_MOTION_TYPE
                    || self.chase_target_of(guid) != Some(victim))
            {
                self.creature_move_chase(guid, victim, 0.0, 0.0);
            }
        }
        Some(victim)
    }
}

#[cfg(test)]
mod facing_windsor_tests {
    //! S-41B live-gate observation: the Windsor escort turns to face
    //! its targets (no DB; fixture stores only). Tick 1 faces the
    //! literal `0.659f` (fork cpp 354); tick 23 faces General to
    //! `WindsorEventMove[13].o` and Windsor to General (fork cpp
    //! 490-491).

    use std::sync::Arc;

    use mangos_guid::ObjectGuid;
    use mangos_movement::movement_info::Position;
    use mangos_world_data::creature_template::{CreatureInfo, CreatureTemplates};
    use mangos_world_data::spawn_support::{CreatureDisplayInfoAddon, DisplayInfoAddons};

    use crate::WorldRng;
    use crate::map::{Map, MapConfig};
    use crate::stores::WorldStores;

    use super::WINDSOR_EVENT_MOVE;
    use super::WINDSOR_NPC_MARCUS_JONATHAN;

    /// Stand-in Windsor entry (the tick never reads it).
    const WINDSOR_ENTRY: u32 = 11_001;

    fn windsor_stores() -> WorldStores {
        let mut stores = WorldStores::empty();
        for (entry, script) in [
            (WINDSOR_ENTRY, "npc_reginald_windsor"),
            (WINDSOR_NPC_MARCUS_JONATHAN, ""),
        ] {
            stores.creature_templates = CreatureTemplates::from_entries_for_tests(
                stores
                    .creature_templates
                    .iter()
                    .map(|(_, info)| info.clone())
                    .chain(std::iter::once(CreatureInfo {
                        entry,
                        display_id: [100, 0, 0, 0],
                        display_probability: [100, 0, 0, 0],
                        display_total_probability: 100,
                        script_name: script.to_string(),
                        ..Default::default()
                    }))
                    .collect(),
            );
        }
        stores.display_addons =
            DisplayInfoAddons::from_creature_addons_for_tests(vec![CreatureDisplayInfoAddon {
                display_id: 100,
                ..Default::default()
            }]);
        stores
    }

    fn windsor_fixture() -> (Map, ObjectGuid) {
        let stores = Arc::new(windsor_stores());
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(41),
        );
        let windsor = map
            .summon_creature(
                WINDSOR_ENTRY,
                Position::new(0.0, 0.0, 0.0, 3.0),
                ObjectGuid::EMPTY,
                0,
                0,
            )
            .expect("summon windsor");
        map.ensure_ai(windsor);
        assert!(map.windsor_state_mut(windsor).is_some());
        (map, windsor)
    }

    fn arm_tick(map: &mut Map, guid: ObjectGuid, tick: u32) {
        if let Some(s) = map.windsor_state_mut(guid) {
            s.timer_ms = 0;
            s.tick = tick;
        }
        map.windsor_update_tick(guid, 1);
    }

    #[test]
    fn windsor_tick_1_faces_literal() {
        let (mut map, windsor) = windsor_fixture();
        arm_tick(&mut map, windsor, 1);
        let o = map.unit_position(windsor).expect("positioned").o;
        assert!((o - 0.659).abs() < 1e-6, "tick 1 faces 0.659, got {o}");
    }

    #[test]
    fn windsor_tick_23_faces_general_and_windsor() {
        let (mut map, windsor) = windsor_fixture();
        let general = map
            .summon_creature(
                WINDSOR_NPC_MARCUS_JONATHAN,
                Position::new(10.0, 0.0, 0.0, 0.0),
                ObjectGuid::EMPTY,
                0,
                0,
            )
            .expect("summon general");
        arm_tick(&mut map, windsor, 23);
        let general_o = map.unit_position(general).expect("positioned").o;
        assert!(
            (general_o - WINDSOR_EVENT_MOVE[13].3).abs() < 1e-6,
            "general faces EventMove[13].o, got {general_o}"
        );
        let windsor_o = map.unit_position(windsor).expect("positioned").o;
        assert!(
            windsor_o.abs() < 1e-6,
            "windsor faces general (due east), got {windsor_o}"
        );
    }
}
