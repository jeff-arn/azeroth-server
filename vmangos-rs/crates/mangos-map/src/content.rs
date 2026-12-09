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

#[cfg(test)]
mod f6_appendix_tests;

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
    AnnoraAi, ArchaedasAi, ArchaedasMinionAi, BartlebyAi, BlastmasterEmiShortfuseAi, DashelAi,
    IronayaAi, JadespineAi, MalfurionAi, NarmFaulkAi, RoweAi, StoneKeeperAi, ThermapluggAi,
    WindsorAi,
};

#[cfg(test)]
pub(crate) use cai_ek_instances::{WINDSOR_EVENT_MOVE, WINDSOR_NPC_MARCUS_JONATHAN};

mod cai_ek_zones;

pub(crate) use cai_ek_zones::{
    CommanderFelstromAi, DemetriaAi, ErisHavenfireAi, ErisHavenfirePeasantAi, ErlandAi,
    GALEN_CAGE_RADIUS, GALEN_FACTION_ESCORT_ACTIVE, GALEN_GO_GALENS_CAGE,
    GALEN_QUEST_GALENS_ESCAPE, GalenGoodwardAi, GuardDidierAi, HenzeFaulkAi, JosephRedpathAi,
    KeeshanAi, KernobeeAi, KineloryAi, MiranAi, ObsidionAi, PhizzlethorpeAi, RinjiAi, SelkinAi,
    ShakesAi, SirraVonindiAi, SlimsFriendAi, StitchesAi, SylvanasAi, TapokeAi, TwilightCorrupterAi,
    WatcherBlombergAi,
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
    GordokBruteAi, GuardsAi, ImmolTharAi, KindalMoonweaverAi, KingGordokAi, KromcrushAi,
    LordHelNurathAi, MagisterKalendrisAi, MizzleTheCraftyAi, MushgogAi, PrinceTortheldrinAi,
    ResidualMontruosityAi, ResteManaAi, SkarrTheUnbreakableAi, TendrisWarpwoodAi, TheRazzaAi,
    XorothianDreadsteedAi, ZevrimAi,
};

mod cai_kal_instances;

pub(crate) use cai_kal_instances::{
    BelnistraszAi, CelebrasSpiritAi, CelebrasTheCursedAi, DISC_GOSSIP_MENU_SPECIAL,
    DaphneStilwellAi, DiscipleOfNaralexAi, EvolvingEctoplasmAi, LandslideAi, NoxxionAi, OnyxiaAi,
    SergeantBlyAi, SnufflenoseGopherAi, WILLIX_BOAR_SPAWNS, WILLIX_FACTION_ESCORT_PASSIVE,
    WILLIX_NPC_RAGING_AGAMAR, WILLIX_QUEST_IMPORTER, WardZumrahAi, WeegliBlastfuseAi,
    WillixImporterAi,
};

mod cai_kal_zones;

pub(crate) use cai_kal_zones::{
    AmeAi, AnachronosAi, ArchmageTervoshAi, AreiAi, ArkonarinAi, ArtoriusAi, CapturedFelwoodOozeAi,
    ColossusAi, CursedOozeAi, DalindaAi, EmberstrifeAi, EmissaryRomankhanAi, EnragedFoulwealdAi,
    EranikusAi, FeeroAi, GeologistLarksbaneAi, GiltharesAi, GrenkaBloodscreechAi,
    HiveRegalHunterKillerAi, KRUG_EVENT_NOT_STARTED, KerlonianAi, KrugSkullSplitAi, LadyJainaAi,
    LakotaAi, LazyPeonAi, MagramiSpectreAi, MawsAi, MelizzaAi, MerokAi, MistAi, MurkdeepAi,
    PaokaAi, PiznikAi, PlainsVisionAi, PluckyJohnsonAi, PollyAi, PreciousDevourerAi,
    RabidThistleBearAi, RemtravelAi, RemulosAi, RingoAi, RuulAi, SarilusFoulborneAi, ShaiAi,
    ShayAi, SimoneInconspicuousAi, SimoneSeductressAi, SolenorAi, StinkyAi, SummonDebugAi,
    TaintedOozeAi, TheryluneAi, ToogaAi, TorekAi, TrainingDummyAi, TwiggyFlatheadAi, VolcorAi,
    WizzleAi, YehkinyaAi,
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
    AQ20_DATA_BURU, AQ20_FAIL, AQ20_GO_LARGE_OBSIDIAN_CHUNK, AQ20_GO_SMALL_OBSIDIAN_CHUNK,
    AQ20_NOT_STARTED, AQ20_NPC_CAPTAIN_TUUBID, AQ20_NPC_OSSIRIAN, AQ20_RESPAWN_FOUR_DAYS,
    AQ20_TYPE_AYAMISS, AQ20_TYPE_BURU, AQ20_TYPE_KURINNAXX, AQ20_TYPE_MOAM, AQ20_TYPE_OSSIRIAN,
    AQ20_TYPE_QIRAJI_GLADIATOR, AQ40_FAIL, AQ40_NPC_CTHUN, AQ40_NPC_OURO_SCARAB, AQ40_SPECIAL,
    AQ40_TYPE_BUG_TRIO, AQ40_TYPE_CTHUN, AQ40_TYPE_FANKRISS, AQ40_TYPE_HUHURAN, AQ40_TYPE_OURO,
    AQ40_TYPE_SARTURA, AQ40_TYPE_SKERAM, AQ40_TYPE_TWINS, AQ40_TYPE_VISCIDUS,
    BFD_GO_FLAG_NO_INTERACT, BFD_TYPE_KELRIS, BFD_TYPE_SHRINE, BRD_AURA_ROCKNOT_NAGMARA,
    BRD_DATA_ANGERREL, BRD_DATA_ARGELMACH_AGGRO, BRD_DATA_DOPEREL, BRD_DATA_EMPEROR,
    BRD_DATA_GLOOMREL, BRD_DATA_HATEREL, BRD_DATA_PHALANX, BRD_DATA_PLUGGER, BRD_DATA_PRINCESS,
    BRD_DATA_ROCKNOT, BRD_DATA_SEETHREL, BRD_DATA_VILEREL, BRD_EVENT_BAR_PATRONS,
    BRD_FACTION_DARK_IRON, BRD_FAIL, BRD_GO_JAIL_DOOR_CREST, BRD_NOT_STARTED,
    BRD_NPC_ANVILRAGE_MEDIC, BRD_NPC_CREST, BRD_PATRON_HOSTILE, BRD_SPECIAL,
    BRD_TEMPSUMMON_DEAD_DESPAWN, BRD_TEMPSUMMON_TIMED_OR_DEAD_DESPAWN, BRD_TYPE_DOOMGRIP,
    BRD_TYPE_IRON_HALL, BRD_TYPE_LYCEUM, BRD_TYPE_NAGMARA, BRD_TYPE_PATROL, BRD_TYPE_PLUGGER,
    BRD_TYPE_QUEST_JAIL_BREAK, BRD_TYPE_RELIC_COFFER, BRD_TYPE_ROCKNOT, BRD_TYPE_THUNDERBREW,
    BRD_TYPE_TOMB_OF_SEVEN, BRD_TYPE_VAULT, BRS_TEMPSUMMON_DEAD_DESPAWN, BRS_TYPE_ROOM_EVENT,
    BWL_DATA_DOOR_CHROMAGGUS_SIDE, BWL_DATA_NEFARIUS_GUID, BWL_DATA_ORB_DOMINATION_GUID,
    BWL_DATA_RAZORGORE_GUID, BWL_DATA_SCEPTER_CHAMPION, BWL_DATA_SCEPTER_RUN_TIME,
    BWL_DATA_TRIGGER_GUID, BWL_EGGS_COUNT, BWL_FAIL, BWL_MOVE_PATHFINDING,
    BWL_NPC_BLACKWING_GUARDSMAN, BWL_NPC_BLACKWING_SPELLBINDER, BWL_NPC_BLACKWING_TECHNICIAN,
    BWL_NPC_BLACKWING_WARLOCK, BWL_NPC_DEATH_TALON_FLAMESCALE, BWL_NPC_DEATH_TALON_OVERSEER,
    BWL_NPC_DEATH_TALON_SEETHER, BWL_NPC_DEATH_TALON_WYRMKIN, BWL_NPC_GRETHOK_THE_CONTROLLER,
    BWL_NPC_LORD_NEFARIAN, BWL_NPC_NEFARIAN, BWL_NPC_ORB_OF_DOMINATION, BWL_TYPE_CHROMAGGUS,
    BWL_TYPE_EBONROC, BWL_TYPE_FIREMAW, BWL_TYPE_FLAMEGOR, BWL_TYPE_LASHLAYER, BWL_TYPE_NEFARIAN,
    BWL_TYPE_RAZORGORE, BWL_TYPE_SCEPTER_RUN, BWL_TYPE_VAEL_EVENT, BWL_TYPE_VAELASTRASZ,
    BWL_UNIT_FLAG_IMMUNE_TO_NPC, BWL_UNIT_FLAG_NOT_SELECTABLE, BWL_UNIT_FLAG_SPAWNING,
    DATA_DEFIAS_DOOR, DATHROHAN_NPC_BALNAZZAR, DM_DATA_DREADSTEED_RITUAL_PLAYER,
    DM_DATA_TENDRIS_AGGRO, DM_GO_RITUAL_CANDLE_AURA, DM_NPC_CHORUSH, DM_NPC_GUARD_SLIPKIK,
    DM_NPC_KING_GORDOK, DM_SPECIAL, DM_TEMPSUMMON_DEAD_DESPAWN, DM_TYPE_ALZZIN,
    DM_TYPE_BOSS_ZEVRIM, DM_TYPE_CRISTAL_EVENT, DM_TYPE_GORDOK_OGRE_SUIT, DM_TYPE_GORDOK_TRIBUTE,
    DM_TYPE_IMMOL_THAR, DONE, GNO_DATA_EXPLOSIVE_CHARGE_1, GNO_DATA_EXPLOSIVE_CHARGE_2,
    GNO_DATA_EXPLOSIVE_CHARGE_3, GNO_DATA_EXPLOSIVE_CHARGE_4, GNO_DATA_EXPLOSIVE_CHARGE_USE,
    GNO_FAIL, GNO_GO_CAVE_IN_NORTH, GNO_GO_CAVE_IN_SOUTH, GNO_MAX_GNOME_FACES,
    GNO_TYPE_EXPLOSIVE_CHARGE, GNO_TYPE_GRUBBIS, GNO_TYPE_THERMAPLUGG, GUN_POWDER_EVENT,
    GothTriggerSpot, IN_PROGRESS, InstanceKind, InstanceState, MAR_NPC_CELEBRAS_REDEEMED,
    MAR_TYPE_CELEBRAS, MC_DATA_DOMO_SPAWNED, MC_DATA_GARR, MC_DATA_GOLEMAGG, MC_DATA_RUNE_ACTIVE_0,
    MC_DATA_RUNE_ACTIVE_1, MC_DATA_RUNE_ACTIVE_2, MC_DATA_RUNE_ACTIVE_3, MC_DATA_RUNE_ACTIVE_4,
    MC_DATA_RUNE_ACTIVE_5, MC_DATA_RUNE_ACTIVE_6, MC_DOMO_RECOVERY_FLAGS, MC_GO_FLAG_IN_USE,
    MC_NOT_STARTED, MC_NPC_CORE_HOUND, MC_NPC_CORE_RAGER, MC_NPC_FIRESWORN,
    MC_NPC_FLAMEWAKER_ELITE, MC_NPC_FLAMEWAKER_HEALER, MC_NPC_MAJORDOMO, MC_SAY_RUNES_DESTROYED,
    MC_TEMPSUMMON_MANUAL_DESPAWN, MC_TEMPSUMMON_TIMED_DESPAWN, MC_TYPE_GARR, MC_TYPE_GEDDON,
    MC_TYPE_GEHENNAS, MC_TYPE_GOLEMAGG, MC_TYPE_LUCIFRON, MC_TYPE_MAGMADAR, MC_TYPE_MAJORDOMO,
    MC_TYPE_RAGNAROS, MC_TYPE_SHAZZRAH, MC_TYPE_SULFURON, MC_UNIT_NPC_FLAG_GOSSIP,
    NAX_EVENT_DKWING_INTRO_2, NAX_FAIL, NAX_GREET_DK_WING_INTRO, NAX_GREET_FAERLINA,
    NAX_GREET_THADDIUS, NAX_NOT_STARTED, NAX_NPC_ANUB_REKHAN, NAX_NPC_BLAUMEUX, NAX_NPC_BLIZZARD,
    NAX_NPC_FAERLINA, NAX_NPC_GLUTH, NAX_NPC_GOTHIK, NAX_NPC_GROBBULUS, NAX_NPC_HEIGAN,
    NAX_NPC_KELTHUZAD, NAX_NPC_LOATHEB, NAX_NPC_MOGRAINE, NAX_NPC_NOTH, NAX_NPC_RAZUVIOUS,
    NAX_NPC_SAPPHIRON, NAX_NPC_SUB_BOSS_TRIGGER, NAX_NPC_THANE, NAX_NPC_VOID_ZONE, NAX_NPC_ZELIEK,
    NAX_SAY_KORT_TAUNT1, NAX_SPECIAL, NAX_TEMPSUMMON_TIMED_DESPAWN, NAX_TYPE_ANUB_REKHAN,
    NAX_TYPE_FAERLINA, NAX_TYPE_FOUR_HORSEMEN, NAX_TYPE_GLUTH, NAX_TYPE_GOTHIK, NAX_TYPE_GROBBULUS,
    NAX_TYPE_HEIGAN, NAX_TYPE_KELTHUZAD, NAX_TYPE_LOATHEB, NAX_TYPE_MAEXXNA, NAX_TYPE_NOTH,
    NAX_TYPE_PATCHWERK, NAX_TYPE_RAZUVIOUS, NAX_TYPE_SAPPHIRON, NAX_TYPE_THADDIUS,
    ONY_DATA_ONYXIA_EVENT, RFD_DATA_GONG_WAVES, RFD_EXTINGUISH_FIRES, RFD_TEMPSUMMON_DEAD_DESPAWN,
    SCH_DATA_MARDUKE, SCH_DATA_VECTUS, SCH_NOT_STARTED, SCH_NPC_KIRTONOS,
    SCH_TEMPSUMMON_DEAD_DESPAWN, SCH_TYPE_ALEXEIBAROV, SCH_TYPE_ILLUCIABAROV, SCH_TYPE_KIRTONOS,
    SCH_TYPE_MALICIA, SCH_TYPE_POLKELT, SCH_TYPE_RAVENIAN, SCH_TYPE_THEOLEN,
    SCH_TYPE_VIEWING_ROOM_DOOR, SM_DATA_VORREL, SM_SPELL_AB_EFFECT, STRAT_FAIL, STRAT_NOT_STARTED,
    STRAT_NPC_DATHROHAN, STRAT_NPC_PLAGUED_INSECT, STRAT_NPC_PLAGUED_MAGGOT, STRAT_NPC_PLAGUED_RAT,
    STRAT_SPECIAL, STRAT_TEMPSUMMON_DEAD_DESPAWN, STRAT_TYPE_BARON_RUN, STRAT_TYPE_BARONESS,
    STRAT_TYPE_CRISTAL_ALL_DIE, STRAT_TYPE_CRISTAL_DIE, STRAT_TYPE_NERUB, STRAT_TYPE_PALLID,
    STRAT_TYPE_POSTMASTER, STRAT_TYPE_RAMSTEIN, STRAT_TYPE_SH_AELMAR, STRAT_TYPE_SH_CATHELA,
    STRAT_TYPE_SH_GREGOR, STRAT_TYPE_SH_NEMAS, STRAT_TYPE_SH_QUEST, STRAT_TYPE_SH_VICAR,
    STRAT_UNIT_FLAG_NOT_SELECTABLE, STRAT_UNIT_FLAG_SPAWNING, TYPE_DEFIAS_ENDDOOR, ULD_FAIL,
    ULD_GO_FLAG_INTERACT_COND, ULD_NOT_STARTED, ULD_NPC_EARTHEN_CUSTODIAN, ULD_NPC_VAULT_WARDER,
    ULD_SPELL_ARCHAEDAS_AWAKEN, ULD_SPELL_AWAKEN_EARTHEN_DWARF, ULD_ULDAMAN_ENCOUNTER_ARCHAEDAS,
    ULD_ULDAMAN_ENCOUNTER_IRONAYA_DOOR, ULD_ULDAMAN_ENCOUNTER_STONE_KEEPERS,
    ULD_UNIT_FLAG_IMMUNE_TO_NPC, ULD_UNIT_FLAG_IMMUNE_TO_PLAYER, ULD_UNIT_FLAG_NOT_SELECTABLE,
    ZF_ENTRY_BLY, ZF_ENTRY_MURTA, ZF_ENTRY_ORO, ZF_ENTRY_RAVEN, ZF_ENTRY_UKORZ, ZF_ENTRY_WEEGLI,
    ZF_EVENT_END_DOOR, ZF_EVENT_PYRAMID, ZF_GO_END_DOOR, ZF_MOVE_PATHFINDING, ZF_MOVE_WALK_MODE,
    ZF_PYRAMID_ARRIVED_AT_STAIR, ZF_PYRAMID_KILLED_ALL_TROLLS, ZF_PYRAMID_NOT_STARTED,
    ZF_PYRAMID_WAVE_1, ZG_DATA_GAHZRANKA, ZG_DATA_JINDO, ZG_NPC_ARLOKK, ZG_NPC_JEKLIK,
    ZG_TYPE_ARLOKK, ZG_TYPE_GAHZRANKA, ZG_TYPE_HAKKAR, ZG_TYPE_JEKLIK, ZG_TYPE_JINDO,
    ZG_TYPE_MARLI, ZG_TYPE_OHGAN, ZG_TYPE_RANDOM_BOSS, ZG_TYPE_THEKAL, ZG_TYPE_VENOXIS,
};

mod go_ai;

pub(crate) use go_ai::{
    CAGE_PYRAMID_CAGES_OPEN, DREADSTEED_GO_PEDESTAL, GoAiState, HL_GO_HEROD_DOOR,
};

/// `instance_razorfen_downs` state (`m_auiEncounter` + GUID registry).
/// `GO_STATE_ACTIVE` (open).
const GO_STATE_ACTIVE: u32 = 0;
/// `GO_STATE_READY` (closed).
const GO_STATE_READY: u32 = 1;
/// `TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT`.
const TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT: u32 = 4;

// Mr. Smite.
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
// CreatureAI script framework: one enum variant per
// hand-written `CreatureAI` script, bound by
// `creature_template.script_name` at AI creation (AI factory).
// Dispatchers on `Map` mirror the original virtuals: `creature_script_reset`
// (ctor + evade `Reset`), `creature_script_aggro` (`Aggro`),
// `creature_script_update` (`UpdateAI`, replaces the generic combat loop —
// bodies drive victim/chase via `script_combat_drive`; melee swings are
// ticked globally, so `DoMeleeAttackIfReady` maps to
// nothing), `creature_script_enter_evade` (`EnterEvadeMode` pre-base),
// `creature_script_just_died` / `creature_script_killed_unit`,
// `creature_script_just_summoned` (creature summoner),
// `creature_script_movement_inform` (point motion). Hook surfaces no
// script reaches yet (`DamageTaken`, `SpellHit`, `SummonedCreatureJustDied`
// creature-side, `MoveInLineOfSight` override) get dispatchers when a script
// lands, per the unmodeled-runtime rule.
// ---------------------------------------------------------------------------

/// Hand-written `CreatureAI` state, one variant per script.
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
    BlastmasterEmiShortfuse(BlastmasterEmiShortfuseAi),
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
    // F6 (JEF-290 S19e appendix): `npc_caravan_mule`, stateless
    // (`eastern_plaguelands.cpp:1852-1908`).
    CaravanMule,
    HenzeFaulk(HenzeFaulkAi),
    JosephRedpath(JosephRedpathAi),
    GalenGoodward(GalenGoodwardAi),
    Rinji(RinjiAi),
    Miran(MiranAi),
    Keeshan(KeeshanAi),
    Erland(ErlandAi),
    Selkin(SelkinAi),
    Phizzlethorpe(PhizzlethorpeAi),
    Shakes(ShakesAi),
    Kinelory(KineloryAi),
    Tapoke(TapokeAi),
    Stitches(StitchesAi),
    Kernobee(KernobeeAi),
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
    KindalMoonweaver(KindalMoonweaverAi),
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
    CelebrasSpirit(CelebrasSpiritAi),
    Belnistrasz(BelnistraszAi),
    DiscipleOfNaralex(DiscipleOfNaralexAi),
    WillixImporter(WillixImporterAi),
    Piznik(PiznikAi),
    Mist(MistAi),
    Kerlonian(KerlonianAi),
    Threshwackonator,
    RabidThistleBear(RabidThistleBearAi),
    Tooga(ToogaAi),
    Ringo(RingoAi),
    SnufflenoseGopher(SnufflenoseGopherAi),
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
    Ruul(RuulAi),
    Torek(TorekAi),
    FeeroIronhand(FeeroAi),
    ProspectorRemtravel(RemtravelAi),
    Therylune(TheryluneAi),
    Volcor(VolcorAi),
    Melizza(MelizzaAi),
    Dalinda(DalindaAi),
    Stinky(StinkyAi),
    Arei(AreiAi),
    Arkonarin(ArkonarinAi),
    Remulos(RemulosAi),
    PlainsVision(PlainsVisionAi),
    Yehkinya(YehkinyaAi),
    Gilthares(GiltharesAi),
    Wizzle(WizzleAi),
    Lakota(LakotaAi),
    Paoka(PaokaAi),
    Ame(AmeAi),
    Shay(ShayAi),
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
    /// `for_script` gates that pick the class by map/entry
    /// instead of the script name alone: `npc_j_eevee`
    /// (Dire Maul 429 vs Scholomance 289) and
    /// `boss_dragon_of_nightmare` (entry switch; the
    /// saved-variable entry permutation above the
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
            "npc_blastmaster_emi_shortfuse" => Some(Self::BlastmasterEmiShortfuse(
                BlastmasterEmiShortfuseAi::new(),
            )),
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
            "npc_caravan_mule" => Some(Self::CaravanMule),
            "npc_henze_faulk" => Some(Self::HenzeFaulk(HenzeFaulkAi::new())),
            "npc_joseph_redpath" => Some(Self::JosephRedpath(JosephRedpathAi::new())),
            "npc_galen_goodward" => Some(Self::GalenGoodward(GalenGoodwardAi::new())),
            "npc_rinji" => Some(Self::Rinji(RinjiAi::new())),
            "npc_miran" => Some(Self::Miran(MiranAi::new())),
            "npc_corporal_keeshan" => Some(Self::Keeshan(KeeshanAi::new())),
            "npc_deathstalker_erland" => Some(Self::Erland(ErlandAi::new())),
            "npc_watcher_selkin" => Some(Self::Selkin(SelkinAi::new())),
            "npc_professor_phizzlethorpe" => Some(Self::Phizzlethorpe(PhizzlethorpeAi::new())),
            "npc_shakes_o_breen" => Some(Self::Shakes(ShakesAi::new())),
            "npc_kinelory" => Some(Self::Kinelory(KineloryAi::new())),
            "npc_tapoke_slim_jahn" => Some(Self::Tapoke(TapokeAi::new())),
            "npc_stitches" => Some(Self::Stitches(StitchesAi::new())),
            "npc_kernobee" => Some(Self::Kernobee(KernobeeAi::new())),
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
            "npc_kindal_moonweaver" => Some(Self::KindalMoonweaver(KindalMoonweaverAi::new())),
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
            "celebras_spirit" => Some(Self::CelebrasSpirit(CelebrasSpiritAi::new())),
            "npc_belnistrasz" => Some(Self::Belnistrasz(BelnistraszAi::new())),
            "npc_disciple_of_naralex" => Some(Self::DiscipleOfNaralex(DiscipleOfNaralexAi::new())),
            "npc_willix_the_importer" => Some(Self::WillixImporter(WillixImporterAi::new())),
            "npc_piznik" => Some(Self::Piznik(PiznikAi::new())),
            "npc_mist" => Some(Self::Mist(MistAi::new())),
            "npc_kerlonian" => Some(Self::Kerlonian(KerlonianAi::new())),
            "npc_threshwackonator" => Some(Self::Threshwackonator),
            "npc_rabid_thistle_bear" => Some(Self::RabidThistleBear(RabidThistleBearAi::new())),
            "npc_tooga" => Some(Self::Tooga(ToogaAi::new())),
            "npc_ringo" => Some(Self::Ringo(RingoAi::new())),
            "npc_ruul_snowhoof" => Some(Self::Ruul(RuulAi::new())),
            "npc_torek" => Some(Self::Torek(TorekAi::new())),
            "npc_feero_ironhand" => Some(Self::FeeroIronhand(FeeroAi::new())),
            "npc_prospector_remtravel" => Some(Self::ProspectorRemtravel(RemtravelAi::new())),
            "npc_therylune" => Some(Self::Therylune(TheryluneAi::new())),
            "npc_volcor" => Some(Self::Volcor(VolcorAi::new())),
            "npc_melizza_brimbuzzle" => Some(Self::Melizza(MelizzaAi::new())),
            "npc_dalinda_malem" => Some(Self::Dalinda(DalindaAi::new())),
            "npc_stinky_ignatz" => Some(Self::Stinky(StinkyAi::new())),
            "npc_arei" => Some(Self::Arei(AreiAi::new())),
            "npc_captured_arkonarin" => Some(Self::Arkonarin(ArkonarinAi::new())),
            "npc_keeper_remulos" => Some(Self::Remulos(RemulosAi::new())),
            "npc_plains_vision" => Some(Self::PlainsVision(PlainsVisionAi::new())),
            "npc_yehkinya" => Some(Self::Yehkinya(YehkinyaAi::new())),
            "npc_gilthares" => Some(Self::Gilthares(GiltharesAi::new())),
            "npc_wizzlecranks_shredder" => Some(Self::Wizzle(WizzleAi::new())),
            "npc_lakota_windsong" => Some(Self::Lakota(LakotaAi::new())),
            "npc_paoka_swiftmountain" => Some(Self::Paoka(PaokaAi::new())),
            "npc_ame01" => Some(Self::Ame(AmeAi::new())),
            "npc_shay_leafrunner" => Some(Self::Shay(ShayAi::new())),
            "npc_snufflenose_gopher" => Some(Self::SnufflenoseGopher(SnufflenoseGopherAi::new())),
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

// ---- training dummy / summon debug have no enums ----

const SUMMON_DEBUG_NPC_ENTRY: u32 = 12_458;
const SUMMON_DEBUG_TEMPSUMMON_MANUAL: u32 = 8;

// ===== `impl Map`: one `impl Map` block, accessors + hooks =====

// ===== integrator notes (mirror `unresolved` in the child result) =====
// NOTE-1 (dispatchers): add `CreatureScriptAi` variants + `for_script` arms +
//   `ai.rs` per-struct accessors + `creature_script_*` arms for every hook above.
//   `summoned_creature_despawn` for PallidHorror is a listed hook.
//   NO-DISPATCHER-YET (S19f: recorded — written + flagged set enumerated
//   below; JEF-290 owns the dispatcher arms): `spirit_guide_corpse_removed/get_data`,
//   `mouth_on_script_event`, `chicken_on_combat_stop/receive_emote`,
//   `firework_is_usable` (bind helper), `doctor_begin_event` (quest entry),
//   `kwee_reset_variables/on_remove_from_world/receive_emote`,
//   `necrotic_shard_healed_by`, `cultist_engineer_on_script_event`,
//   `scourge_minion_on_script_event`, `pallid_horror_on_remove_from_world`,
//   `jeevee_dreadsteed_set_player/shout_freedom`,
//   `aq_collector_objective_quest_done` (quest helper).
// NOTE-2 (escort framework, NOT written):
//   `AV_NpcEventTroopsAI` (1534+, escort+healer escort), `AV_NpcEventAI` (1761+),
//   `AV_npc_troops_chief_EventAI` (3061+, escort commander), `av_world_boss_baseai`
//   (3304+) + `AV_NpcEventWorldBoss_A/H_AI`. npcs_special has no escort classes
//   (all 23 GetAI classes there are written).
// NOTE-3 (other kinds, census only): battleground GO `go_spirit_guide_banner`;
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
// NOTE-10 (quest/gossip census, handlers not yet moved): triage QuestAccept
//   (doctor), chicken emote-quest, riggle QuestRewarded, kwee GossipHello +
//   QuestRewarded, res_fixer GossipHello/Select, jeevee GossipHello, collector
//   GossipHello + QuestComplete, argent-emissary gossip.
// NOTE-11 (jeevee map gate): `GetAI_npc_j_eevee` picks dreadsteed (map 429) vs
//   scholomance (map 289); needs the map-id read at bind (same helper as NOTE-4).
// NOTE-12 (shared const reuse): Warmaster enrage reuses `TIMMY_SPELL_ENRAGE` (8599)
//   from content.rs instead of redefining.
// NOTE-13 (unregistered): `npc_AlteracDardosh` registration is commented out
//   (4971-4976); skip its `for_script` arm.
// NOTE-14 (EnterCombat): saurfang overrides `EnterCombat`, written as `aggro`.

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

    /// `naxx_handle_evade_out_of_home`
    /// (S-41G home-range model):
    /// entry-keyed leash distances from the home position (2D) with
    /// the Faerlina-Z, Heigan-room, Razuvious-Z and 4H-door special
    /// arms. Returns `true` when the boss may continue,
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
                // Death-knight door line (`DK_DOOR_A/B`):
                // evade all four alive horsemen when crossed.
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
            // Gluth is not in the leash table (default 9999 there);
            // its own 150 yd home arm.
            NAX_NPC_GOTHIK | NAX_NPC_GLUTH => 150.0,
            // Logs and uses 9999.0 for unsupported entries.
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

    /// Flat home-distance evade (gluth shape):
    /// evade when farther than `max_2d` (2D) from home.
    /// Returns `true` when it evaded.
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

    /// `enter_evade_if_out_of_combat_area`
    /// with the file-local entry table
    /// (broodlord stairs, viscidus pit, sylvanas/varimathras).
    /// The 2.5 s check cooldown (evade-check cooldown, ctor
    /// 2500) rides on the generic Ai state. Returns `true` when it
    /// evaded. The sylvanas/varimathras arm compares the creature
    /// to its own position (always < 120), so it never evades —
    /// written exactly as designed.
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
            // Logs an error for entries without a definition.
            _ => return false,
        };
        if keep {
            return false;
        }
        self.enter_evade_mode(guid);
        true
    }

    /// `enter_evade_if_out_of_home_area`: evades when the spawn
    /// carries `SPAWN_FLAG_EVADE_OUT_HOME_AREA` and the current area
    /// differs from the home area (home area is the spawn
    /// area here; the home position only moves via an explicit set,
    /// which the dragon callers never use, so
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

    /// Kel'Thuzad `evade_all_guardians`:
    /// evade every live guardian. The original iterates its `guardians`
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

    /// Destroy-item-count over
    /// the live inventory rows (walk order from
    /// `quest_destroy_candidates`); persists through
    /// set-item-count like cast-item consumption. The
    /// immediate DB write moves the save baseline in
    /// lockstep (inventory split).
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
    pub(crate) fn game_event_active(&self, event_id: u32) -> bool {
        u16::try_from(event_id).is_ok_and(|id| self.active_game_events.contains(&id))
    }

    /// `Player::GetQuestStatus(quest) ==
    /// QUEST_STATUS_INCOMPLETE` (3).
    pub(crate) fn player_quest_incomplete(&self, player: ObjectGuid, quest_id: u32) -> bool {
        self.players
            .get(&player)
            .is_some_and(|e| e.player.quest_status(quest_id) == 3)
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

    /// S16: crate-visible for the AV Vipore 5759 gossip pre-cast
    /// (the cast itself needs no script-AI lane).
    pub(crate) fn do_cast_spell_if_can(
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
    /// with no victim).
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
        // (attack-stop cleared it), the same order.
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

    // -- CreatureAI script dispatchers --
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
            Some(CreatureScriptAi::CelebrasSpirit(_)) => self.celebras_spirit_reset(guid),
            Some(CreatureScriptAi::Belnistrasz(_)) => self.belnistrasz_reset(guid),
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => self.disciple_reset(guid),
            Some(CreatureScriptAi::GalenGoodward(_)) => self.galen_reset(guid),
            Some(CreatureScriptAi::Rinji(_)) => self.rinji_reset(guid),
            Some(CreatureScriptAi::Miran(_)) => self.miran_reset(guid),
            Some(CreatureScriptAi::Keeshan(_)) => self.keeshan_reset(guid),
            Some(CreatureScriptAi::Erland(_)) => self.erland_reset(guid),
            Some(CreatureScriptAi::Selkin(_)) => self.selkin_reset(guid),
            Some(CreatureScriptAi::Shakes(_)) => self.shakes_reset(guid),
            Some(CreatureScriptAi::Kinelory(_)) => self.kinelory_reset(guid),
            Some(CreatureScriptAi::Tapoke(_)) => self.tapoke_reset(guid),
            Some(CreatureScriptAi::Stitches(_)) => self.stitches_reset(guid),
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
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => self.blastmaster_reset(guid),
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
            Some(CreatureScriptAi::CaravanMule) => self.caravan_mule_reset(guid),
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
            Some(CreatureScriptAi::KindalMoonweaver(_)) => self.kindal_reset(guid),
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
            Some(CreatureScriptAi::Kerlonian(_)) => self.kerlonian_reset(guid),
            Some(CreatureScriptAi::RabidThistleBear(_)) => self.rabid_thistle_bear_reset(guid),
            Some(CreatureScriptAi::Tooga(_)) => self.tooga_reset(guid),
            Some(CreatureScriptAi::Ruul(_)) => self.ruul_reset(guid),
            Some(CreatureScriptAi::Torek(_)) => self.torek_reset(guid),
            Some(CreatureScriptAi::FeeroIronhand(_)) => self.feero_reset(guid),
            Some(CreatureScriptAi::Volcor(_)) => self.volcor_reset(guid),
            Some(CreatureScriptAi::Melizza(_)) => self.melizza_reset(guid),
            Some(CreatureScriptAi::Arei(_)) => self.arei_reset(guid),
            Some(CreatureScriptAi::Arkonarin(_)) => self.arkonarin_reset(guid),
            Some(CreatureScriptAi::Remulos(_)) => self.remulos_reset(guid),
            Some(CreatureScriptAi::Yehkinya(_)) => self.yehkinya_reset(guid),
            Some(CreatureScriptAi::Wizzle(_)) => self.wizzle_reset(guid),
            Some(CreatureScriptAi::Ringo(_)) => self.ringo_reset(guid),
            Some(CreatureScriptAi::SnufflenoseGopher(_)) => self.snufflenose_reset(guid),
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
            Some(CreatureScriptAi::GalenGoodward(_)) => self.galen_aggro(guid, who),
            Some(CreatureScriptAi::WillixImporter(_)) => self.willix_aggro(guid, who),
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => self.disciple_aggro(guid),
            Some(CreatureScriptAi::Rinji(_)) => self.rinji_aggro(guid, who),
            Some(CreatureScriptAi::Erland(_)) => self.erland_aggro(guid, who),
            Some(CreatureScriptAi::Phizzlethorpe(_)) => self.phizzlethorpe_aggro(guid),
            Some(CreatureScriptAi::Kinelory(_)) => self.kinelory_aggro(guid, who),
            Some(CreatureScriptAi::Tapoke(_)) => self.tapoke_aggro(guid),
            Some(CreatureScriptAi::Stitches(_)) => self.stitches_aggro(guid),
            Some(CreatureScriptAi::ProspectorRemtravel(_)) => self.remtravel_aggro(guid, who),
            Some(CreatureScriptAi::Volcor(_)) => self.volcor_aggro(guid),
            Some(CreatureScriptAi::Stinky(_)) => self.stinky_aggro(guid, who),
            Some(CreatureScriptAi::Arei(_)) => self.arei_aggro(guid, who),
            Some(CreatureScriptAi::Arkonarin(_)) => self.arkonarin_aggro(guid, who),
            Some(CreatureScriptAi::Gilthares(_)) => self.gilthares_aggro(guid, who),
            Some(CreatureScriptAi::Ame(_)) => self.ame_aggro(guid, who),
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
            Some(CreatureScriptAi::KindalMoonweaver(_)) => self.kindal_aggro(guid, who),
            _ => {}
        }
    }

    /// `creature_script_update` dispatch. Returns false when the
    /// script has no `UpdateAI` override, so the generic combat
    /// loop still runs (scripted-AI default).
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

    /// `CreatureAI::EnterEvadeMode` script pre-base + `Reset`. Returns
    /// true when the hook re-acquired a target and the base reset must
    /// be skipped (D20: archaedas/minion/stone-keeper re-acquire).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_enter_evade(&mut self, guid: ObjectGuid) -> bool {
        let handled = match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_enter_evade(guid),
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => self.disciple_enter_evade(guid),
            Some(CreatureScriptAi::Remulos(_)) => {
                self.remulos_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::ArchaedasMinion(_)) => self.archaedas_minion_enter_evade(guid),
            Some(CreatureScriptAi::StoneKeeper(_)) => self.stone_keeper_enter_evade(guid),
            Some(CreatureScriptAi::Herod(_)) => {
                self.herod_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::MalgenLongspear(_)) => {
                self.malgen_longspear_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Nefarian(_)) => {
                self.nefarian_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Golemagg(_)) => {
                self.golemagg_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::CannonMasterWilley(_)) => {
                self.willey_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Gothik(_)) => {
                self.gothik_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Loatheb(_)) => {
                self.loatheb_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::ScholomanceStudent(_)) => {
                self.student_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Jeklik(_)) => {
                self.jeklik_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Venoxis(_)) => {
                self.venoxis_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Kri(_)) => {
                self.kri_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Yauj(_)) => {
                self.yauj_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Vem(_)) => {
                self.vem_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Sartura(_)) => {
                self.sartura_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::VeknissGuardian(_)) => {
                self.vekniss_guardian_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::ImmolThar(_)) => {
                self.immol_thar_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Kromcrush(_)) => {
                self.kromcrush_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Onyxia(_)) => {
                self.onyxia_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Eranikus(_)) => {
                self.eranikus_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Colossus(_)) => {
                self.colossus_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::PreciousDevourer(_)) => {
                self.precious_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Solenor(_)) => {
                self.solenor_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Vanndar(_)) => {
                self.vanndar_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Drekthar(_)) => {
                self.drekthar_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::DragonTaerar(_)) => {
                self.taerar_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::InjuredPatient(_)) => {
                self.patient_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Cleaner(_)) => {
                self.cleaner_enter_evade(guid);
                false
            }
            Some(
                CreatureScriptAi::IronforgeInfantry(_)
                | CreatureScriptAi::OrgrimmarInfantry(_)
                | CreatureScriptAi::OrgrimmarRifleman(_)
                | CreatureScriptAi::Priestess(_),
            ) => {
                self.infantryman_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::Saurfang(_)) => {
                self.saurfang_enter_evade(guid);
                false
            }
            Some(CreatureScriptAi::CapturedSpriteDarter(_)) => {
                self.captured_sprite_darter_enter_evade(guid);
                false
            }
            _ => false,
        };
        if !handled {
            self.creature_script_reset(guid);
        }
        handled
    }

    /// `CreatureAI::JustDied` dispatch.
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_just_died(
        &mut self,
        guid: ObjectGuid,
        killer: Option<ObjectGuid>,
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
            Some(CreatureScriptAi::SilverHandBosses(_)) => {
                self.silver_hand_just_died(guid, killer);
            }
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
            Some(CreatureScriptAi::HakkariDoctor(_)) => {
                self.hakkari_just_died(guid, killer);
            }
            Some(CreatureScriptAi::InterrogatorVishas(_)) => {
                self.interrogator_vishas_just_died(guid);
            }
            Some(CreatureScriptAi::Archaedas(_)) => self.archaedas_just_died(guid),
            Some(CreatureScriptAi::Thermaplugg(_)) => self.thermaplugg_just_died(guid),
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => self.blastmaster_just_died(guid),
            Some(CreatureScriptAi::Tapoke(_)) => self.tapoke_just_died(guid),
            Some(CreatureScriptAi::Stitches(_)) => self.stitches_just_died(guid),
            Some(CreatureScriptAi::Kernobee(_)) => self.kernobee_just_died(guid),
            Some(CreatureScriptAi::Torek(_)) => self.torek_just_died(guid),
            Some(CreatureScriptAi::Remulos(_)) => self.remulos_just_died(guid),
            Some(CreatureScriptAi::Ame(_)) => self.ame_just_died(guid),
            Some(CreatureScriptAi::Shay(_)) => self.shay_just_died(guid),
            Some(CreatureScriptAi::Belnistrasz(_)) => self.belnistrasz_just_died(guid),
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => self.disciple_just_died(guid),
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
            Some(CreatureScriptAi::TendrisWarpwood(_)) => {
                self.tendris_warpwood_just_died(guid, killer);
            }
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
            Some(CreatureScriptAi::KindalMoonweaver(_)) => self.kindal_just_died(guid),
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
        // Group death-inform dispatch (`CreatureGroup::OnMemberDied`,
        // `CreatureGroups.cpp:53-72`, S17): the dying creature's own
        // hook ran above; the leader/member `GroupMemberJustDied`
        // receivers fire here.
        self.notify_creature_group_member_died(guid);
    }

    /// `CreatureAI::GroupMemberJustDied` dispatch (receivers of the S17
    /// group death-inform; today only didier implements the hook,
    /// `eastern_plaguelands.cpp:1795`).
    pub(crate) fn creature_script_group_member_just_died(
        &mut self,
        receiver: ObjectGuid,
        dead: ObjectGuid,
        is_leader: bool,
    ) {
        if let Some(CreatureScriptAi::GuardDidier(_)) =
            self.ai.get(&receiver).and_then(|ai| ai.script.as_ref())
        {
            self.guard_didier_group_member_just_died(receiver, dead, is_leader);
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
            Some(CreatureScriptAi::Stitches(_)) => self.stitches_killed_unit(guid, victim),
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
            Some(CreatureScriptAi::WillixImporter(_)) => {
                self.willix_just_summoned(summoner, created);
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
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Rinji(_)) => {
                self.rinji_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Miran(_)) => {
                self.miran_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Phizzlethorpe(_)) => {
                self.phizzlethorpe_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Shakes(_)) => {
                self.shakes_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Stitches(_)) => {
                self.stitches_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Ruul(_)) => {
                self.ruul_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Torek(_)) => {
                self.torek_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::FeeroIronhand(_)) => {
                self.feero_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::ProspectorRemtravel(_)) => {
                self.remtravel_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Volcor(_)) => {
                self.volcor_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Arei(_)) => {
                self.arei_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Arkonarin(_)) => {
                self.arkonarin_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Remulos(_)) => {
                self.remulos_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Wizzle(_)) => {
                self.wizzle_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::Belnistrasz(_)) => {
                self.belnistrasz_just_summoned(summoner, created);
            }
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_just_summoned(summoner, created);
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

    /// `creature_script_escort_waypoint_reached` dispatch
    /// (called from `escort_movement_inform`).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_escort_waypoint_reached(
        &mut self,
        guid: ObjectGuid,
        point_id: u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::DaphneStilwell(_)) => {
                self.daphne_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::GalenGoodward(_)) => {
                self.galen_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Rinji(_)) => {
                self.rinji_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Ruul(_)) => {
                self.ruul_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Torek(_)) => {
                self.torek_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::FeeroIronhand(_)) => {
                self.feero_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::ProspectorRemtravel(_)) => {
                self.remtravel_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Therylune(_)) => {
                self.therylune_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Volcor(_)) => {
                self.volcor_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Melizza(_)) => {
                self.melizza_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Dalinda(_)) => {
                self.dalinda_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Stinky(_)) => {
                self.stinky_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Arei(_)) => {
                self.arei_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Arkonarin(_)) => {
                self.arkonarin_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Remulos(_)) => {
                self.remulos_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Yehkinya(_)) => {
                self.yehkinya_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Gilthares(_)) => {
                self.gilthares_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Wizzle(_)) => {
                self.wizzle_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Lakota(_)) => {
                self.lakota_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Paoka(_)) => {
                self.paoka_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Ame(_)) => {
                self.ame_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Miran(_)) => {
                self.miran_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Keeshan(_)) => {
                self.keeshan_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Erland(_)) => {
                self.erland_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Phizzlethorpe(_)) => {
                self.phizzlethorpe_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Kinelory(_)) => {
                self.kinelory_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Tapoke(_)) => {
                self.tapoke_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Stitches(_)) => {
                self.stitches_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::WillixImporter(_)) => {
                self.willix_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::CelebrasSpirit(_)) => {
                self.celebras_spirit_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::Belnistrasz(_)) => {
                self.belnistrasz_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_waypoint_reached(guid, point_id);
            }
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_waypoint_reached(guid, point_id);
            }
            _ => {}
        }
    }

    /// `creature_script_escort_waypoint_start` dispatch.
    pub(crate) fn creature_script_escort_waypoint_start(
        &mut self,
        guid: ObjectGuid,
        point_id: u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::GalenGoodward(_)) => {
                self.galen_waypoint_start(guid, point_id);
            }
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_waypoint_start(guid, point_id);
            }
            Some(CreatureScriptAi::Keeshan(_)) => {
                self.keeshan_waypoint_start(guid, point_id);
            }
            Some(CreatureScriptAi::Wizzle(_)) => {
                self.wizzle_waypoint_start(guid, point_id);
            }
            _ => {}
        }
    }

    /// `npc_escortAI::JustStartedEscort` dispatch.
    pub(crate) fn creature_script_just_started_escort(&mut self, guid: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::CelebrasSpirit(_)) => {
                self.celebras_spirit_just_started_escort(guid);
            }
            Some(CreatureScriptAi::Tapoke(_)) => {
                self.tapoke_just_started_escort(guid);
            }
            Some(CreatureScriptAi::Melizza(_)) => {
                self.melizza_just_started_escort(guid);
            }
            Some(CreatureScriptAi::Dalinda(_)) => {
                self.dalinda_just_started_escort(guid);
            }
            _ => {}
        }
    }

    /// escort-update / follower-update
    /// override dispatch; returns true when a
    /// script override ran (the default body
    /// then does not).
    #[allow(clippy::too_many_lines)] // generated variant match
    pub(crate) fn creature_script_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) -> bool {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::DaphneStilwell(_)) => {
                self.daphne_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::CelebrasSpirit(_)) => {
                self.celebras_spirit_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Belnistrasz(_)) => {
                self.belnistrasz_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::GalenGoodward(_)) => {
                self.galen_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Rinji(_)) => {
                self.rinji_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Keeshan(_)) => {
                self.keeshan_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Shakes(_)) => {
                self.shakes_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kinelory(_)) => {
                self.kinelory_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Tapoke(_)) => {
                self.tapoke_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kernobee(_)) => {
                self.kernobee_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Stitches(_)) => {
                self.stitches_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Torek(_)) => {
                self.torek_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Volcor(_)) => {
                self.volcor_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Melizza(_)) => {
                self.melizza_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Stinky(_)) => {
                self.stinky_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Arei(_)) => {
                self.arei_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Arkonarin(_)) => {
                self.arkonarin_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Remulos(_)) => {
                // Nightmare arm no-ops unless quest 8736 is active;
                // the WL arm no-ops unless quest 8447 is active.
                self.remulos_escort_update(guid, diff_ms);
                self.remulos_wl_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::PlainsVision(_)) => {
                self.plains_vision_escort_update(guid);
                true
            }
            Some(CreatureScriptAi::Yehkinya(_)) => {
                self.yehkinya_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Wizzle(_)) => {
                self.wizzle_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Shay(_)) => {
                self.shay_follower_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Kerlonian(_)) => {
                self.kerlonian_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Tooga(_)) => {
                self.tooga_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::Ringo(_)) => {
                self.ringo_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::SnufflenoseGopher(_)) => {
                self.snufflenose_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::RabidThistleBear(_)) => {
                self.rabid_thistle_bear_escort_update(guid, diff_ms);
                true
            }
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_escort_update(guid, diff_ms);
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

    /// `daphne_reset`.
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

    /// `daphne_waypoint_reached`. Recorded deviation S19g: no
    /// attack-start override (ranged chase at
    /// 30 yd) — the engine melee `attack_start`
    /// runs instead.
    pub(crate) fn daphne_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        const SAY_DS_PROLOGUE: i32 = 3090;
        const QUEST_TOME_VALOR: u32 = 1651;
        const NPC_DEFIAS_RAIDER: u32 = 6180;
        /// Standing-nosheathe emote state.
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
                // Literal 6946 at BASE_ATTACK
                // (the `EQUIP_ID_RIFLE` enum is not
                // the value used at 88).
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

    /// `daphne_just_summoned`: raiders attack her.
    pub(crate) fn daphne_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }

    /// `daphne_escort_update`: Shoot every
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

    fn galen_state_mut(&mut self, guid: ObjectGuid) -> Option<&mut GalenGoodwardAi> {
        match self.ai.get_mut(&guid).and_then(|ai| ai.script.as_mut()) {
            Some(CreatureScriptAi::GalenGoodward(s)) => Some(s),
            _ => None,
        }
    }

    /// `galen_reset`.
    pub(crate) fn galen_reset(&mut self, guid: ObjectGuid) {
        if let Some(s) = self.galen_state_mut(guid) {
            s.periodic_say_ms = 6_000;
        }
    }

    /// `galen_aggro`.
    pub(crate) fn galen_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        const SAY_ATTACKED_1: i32 = 1628;
        const SAY_ATTACKED_2: i32 = 1629;
        if !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            return;
        }
        let text = if self.rng.urand(0, 1) == 0 {
            SAY_ATTACKED_1
        } else {
            SAY_ATTACKED_2
        };
        self.do_script_text(text, guid, Some(who), -1);
    }

    /// `galen_waypoint_start`.
    pub(crate) fn galen_waypoint_start(&mut self, guid: ObjectGuid, point: u32) {
        const EMOTE_DISAPPEAR: i32 = 1856;
        match point {
            0 => {
                let cage = match self.galen_state_mut(guid).map(|s| s.cage_guid) {
                    Some(cage) if !cage.is_empty() => {
                        self.gameobjects.contains_key(&cage).then_some(cage)
                    }
                    _ => self.nearest_gameobject_with_entry(
                        guid,
                        GALEN_GO_GALENS_CAGE,
                        GALEN_CAGE_RADIUS,
                    ),
                };
                if let Some(cage) = cage {
                    self.go_use_direct(guid, cage);
                    if let Some(s) = self.galen_state_mut(guid) {
                        s.cage_guid = cage;
                    }
                }
            }
            21 => self.do_script_text(EMOTE_DISAPPEAR, guid, None, -1),
            _ => {}
        }
    }

    /// `galen_waypoint_reached`.
    pub(crate) fn galen_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        const SAY_QUEST_COMPLETE: i32 = 1855;
        const EMOTE_WHISPER: i32 = 2076;
        match point {
            0 => {
                if let Some(cage) = self.galen_state_mut(guid).map(|s| s.cage_guid)
                    && !cage.is_empty()
                {
                    // `ResetDoorOrButton`: the start arm toggled
                    // the cage open, so toggling again closes it.
                    self.go_use_direct(guid, cage);
                }
            }
            20 => {
                if let Some(player) = self.escort_player(guid) {
                    self.set_facing_to_object(guid, player);
                    self.do_script_text(SAY_QUEST_COMPLETE, guid, Some(player), -1);
                    self.do_script_text(EMOTE_WHISPER, guid, Some(player), -1);
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, GALEN_QUEST_GALENS_ESCAPE, pos);
                }
                self.escort_set_run(guid, true);
            }
            _ => {}
        }
    }

    /// `galen_escort_update`: the caged periodic say
    /// (melee itself rides the generic AI).
    pub(crate) fn galen_escort_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        const SAY_PERIODIC: i32 = 7124;
        let fire = match self.galen_state_mut(guid) {
            Some(s) => {
                if s.periodic_say_ms < diff_ms {
                    s.periodic_say_ms = 6_000;
                    true
                } else {
                    s.periodic_say_ms -= diff_ms;
                    false
                }
            }
            None => return,
        };
        if fire && !self.escort_has_state(guid, crate::escort::STATE_ESCORT_ESCORTING) {
            self.do_script_text(SAY_PERIODIC, guid, None, -1);
        }
    }

    /// `willix_waypoint_reached`.
    pub(crate) fn willix_waypoint_reached(&mut self, guid: ObjectGuid, point: u32) {
        // `UNIT_NPC_FLAG_QUESTGIVER`.
        const QUESTGIVER: u32 = 0x0000_0002;
        const SAY_WILLIX_1: i32 = 1483;
        const SAY_WILLIX_2: i32 = 1484;
        const SAY_WILLIX_3: i32 = 1485;
        const SAY_WILLIX_4: i32 = 1486;
        const SAY_WILLIX_5: i32 = 1487;
        const SAY_WILLIX_6: i32 = 1488;
        const SAY_WILLIX_7: i32 = 1490;
        const SAY_WILLIX_END: i32 = 1493;
        let summon_boars = |this: &mut Self, first: usize| {
            for spawn in WILLIX_BOAR_SPAWNS.iter().skip(first).take(2) {
                this.summon_creature(
                    WILLIX_NPC_RAGING_AGAMAR,
                    Position {
                        x: spawn[0],
                        y: spawn[1],
                        z: spawn[2],
                        o: spawn[3],
                    },
                    guid,
                    TEMPSUMMON_TIMED_DESPAWN_OUT_OF_COMBAT,
                    25_000,
                );
            }
        };
        match point {
            2 => self.do_script_text(SAY_WILLIX_1, guid, None, -1),
            6 => self.do_script_text(SAY_WILLIX_2, guid, None, -1),
            9 => self.do_script_text(SAY_WILLIX_3, guid, None, -1),
            14 => {
                self.do_script_text(SAY_WILLIX_4, guid, None, -1);
                summon_boars(self, 0);
            }
            25 => self.do_script_text(SAY_WILLIX_5, guid, None, -1),
            33 => self.do_script_text(SAY_WILLIX_6, guid, None, -1),
            44 => {
                self.do_script_text(SAY_WILLIX_7, guid, None, -1);
                summon_boars(self, 2);
            }
            45 => {
                self.do_script_text(SAY_WILLIX_END, guid, None, -1);
                let flags = self.object_get_field(guid, offsets::UNIT_NPC_FLAGS);
                let _ = self.object_set_field(
                    guid,
                    u32::from(offsets::UNIT_NPC_FLAGS),
                    flags | QUESTGIVER,
                );
                if let Some(player) = self.escort_player(guid) {
                    let pos = self.unit_position(guid).unwrap_or_default();
                    self.group_event_happens(player, WILLIX_QUEST_IMPORTER, pos);
                }
                self.escort_set_paused(guid, true);
            }
            _ => {}
        }
    }

    /// `willix_aggro`: one of four texts, said at most
    /// ~4/7 of the time.
    pub(crate) fn willix_aggro(&mut self, guid: ObjectGuid, who: ObjectGuid) {
        const SAY_WILLIX_AGGRO_1: i32 = 1546;
        const SAY_WILLIX_AGGRO_2: i32 = 1544;
        const SAY_WILLIX_AGGRO_3: i32 = 1545;
        const SAY_WILLIX_AGGRO_4: i32 = 1547;
        match self.rng.urand(0, 6) {
            0 => self.do_script_text(SAY_WILLIX_AGGRO_1, guid, Some(who), -1),
            1 => self.do_script_text(SAY_WILLIX_AGGRO_2, guid, Some(who), -1),
            2 => self.do_script_text(SAY_WILLIX_AGGRO_3, guid, Some(who), -1),
            3 => self.do_script_text(SAY_WILLIX_AGGRO_4, guid, Some(who), -1),
            _ => {}
        }
    }

    /// `willix_just_summoned`: ambush boars attack him.
    pub(crate) fn willix_just_summoned(&mut self, summoner: ObjectGuid, created: ObjectGuid) {
        self.attack_start(created, summoner);
    }

    /// `willix_just_respawned`: immune flag + base.
    pub(crate) fn willix_just_respawned(&mut self, guid: ObjectGuid) {
        const UNIT_FLAG_IMMUNE_TO_NPC: u32 = 0x0000_0200;
        self.object_add_flag(
            guid,
            u32::from(offsets::UNIT_FIELD_FLAGS),
            UNIT_FLAG_IMMUNE_TO_NPC,
        );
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
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_movement_inform(guid, point_id);
            }
            Some(CreatureScriptAi::Volcor(_)) => {
                self.volcor_movement_inform(guid, point_id);
            }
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
            Some(CreatureScriptAi::Tooga(_)) => self.tooga_movement_inform(guid, point_id),
            Some(CreatureScriptAi::SnufflenoseGopher(_)) => {
                self.snufflenose_movement_inform(guid, point_id);
            }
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
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_summoned_creature_just_died(summoner, victim);
            }
            // F6 (JEF-290 S19e appendix): thug-slot clear
            // (`stormwind_city.cpp`, S19e).
            Some(CreatureScriptAi::DashelStonefist(_)) => {
                self.dashel_summoned_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Miran(_)) => {
                self.miran_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Shakes(_)) => {
                self.shakes_summoned_creature_just_died(summoner);
            }
            Some(CreatureScriptAi::Stitches(_)) => {
                self.stitches_summoned_creature_just_died(summoner, victim);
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
            Some(CreatureScriptAi::FeeroIronhand(_)) => {
                self.feero_summoned_creature_just_died(summoner, victim);
            }
            Some(CreatureScriptAi::Arei(_)) => {
                self.arei_summoned_creature_just_died(summoner, victim);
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
            Some(CreatureScriptAi::Shakes(_)) => {
                self.shakes_summoned_movement_inform(summoner, created, point_id);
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
            Some(CreatureScriptAi::Remulos(_)) => {
                self.remulos_summoned_movement_inform(summoner, created, point_id);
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
            Some(CreatureScriptAi::WillixImporter(_)) => self.willix_just_respawned(guid),
            Some(CreatureScriptAi::Rinji(_)) => self.rinji_just_respawned(guid),
            Some(CreatureScriptAi::Kinelory(_)) => self.kinelory_just_respawned(guid),
            Some(CreatureScriptAi::Tapoke(_)) => self.tapoke_just_respawned(guid),
            Some(CreatureScriptAi::Kernobee(_)) => self.kernobee_just_respawned(guid),
            Some(CreatureScriptAi::FeeroIronhand(_)) => self.feero_just_respawned(guid),
            Some(CreatureScriptAi::ProspectorRemtravel(_)) => self.remtravel_just_respawned(guid),
            Some(CreatureScriptAi::Therylune(_)) => self.therylune_just_respawned(guid),
            Some(CreatureScriptAi::Volcor(_)) => self.volcor_just_respawned(guid),
            Some(CreatureScriptAi::Arkonarin(_)) => self.arkonarin_just_respawned(guid),
            Some(CreatureScriptAi::Stinky(_)) => self.stinky_just_respawned(guid),
            Some(CreatureScriptAi::Gilthares(_)) => self.gilthares_just_respawned(guid),
            Some(CreatureScriptAi::Lakota(_)) => self.lakota_just_respawned(guid),
            Some(CreatureScriptAi::Paoka(_)) => self.paoka_just_respawned(guid),
            Some(CreatureScriptAi::Ame(_)) => self.ame_just_respawned(guid),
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
            Some(CreatureScriptAi::Mist(_)) => self.mist_just_respawned(guid),
            Some(CreatureScriptAi::Kerlonian(_)) => self.kerlonian_just_respawned(guid),
            Some(CreatureScriptAi::Ringo(_)) => self.ringo_just_respawned(guid),
            Some(CreatureScriptAi::KindalMoonweaver(_)) => self.kindal_just_respawned(guid),
            Some(CreatureScriptAi::RabidThistleBear(_)) => {
                self.rabid_thistle_bear_just_respawned(guid);
            }
            _ => {}
        }
    }

    /// `creature_script_damage_taken` dispatch (damage mutable,
    /// at unit deal-damage).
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
            Some(CreatureScriptAi::Tapoke(_)) => {
                self.tapoke_damage_taken(guid, damage);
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
            Some(CreatureScriptAi::CaravanMule) => {
                self.caravan_mule_damage_taken(guid, attacker, damage);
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
            // Dispatched (S19d): Thaddius adds fake-death tableau.
            Some(CreatureScriptAi::Stalagg(_)) => {
                self.thaddius_adds_damage_taken(guid, attacker, damage, true);
            }
            Some(CreatureScriptAi::Feugen(_)) => {
                self.thaddius_adds_damage_taken(guid, attacker, damage, false);
            }
            _ => {}
        }
    }

    /// `CreatureAI::AttackedBy` dispatch.
    pub(crate) fn creature_script_attacked_by(&mut self, guid: ObjectGuid, attacker: ObjectGuid) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::Bartleby(_)) => self.bartleby_attacked_by(guid, attacker),
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_attacked_by(guid, attacker);
            }
            Some(CreatureScriptAi::Belnistrasz(_)) => self.belnistrasz_attacked_by(guid, attacker),
            Some(CreatureScriptAi::DiscipleOfNaralex(_)) => {
                self.disciple_attacked_by(guid, attacker);
            }
            Some(CreatureScriptAi::Tapoke(_)) => self.tapoke_attacked_by(guid, attacker),
            Some(CreatureScriptAi::DashelStonefist(_)) => self.dashel_attacked_by(guid, attacker),
            Some(CreatureScriptAi::FeeroIronhand(_)) => {
                self.feero_attacked_by(guid, attacker);
            }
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

    /// `creature_script_spell_hit` dispatch (do-all-effect-on-target,
    /// beside the `EventAI` hook).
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
            Some(CreatureScriptAi::Kerlonian(_)) => {
                self.kerlonian_spell_hit(guid, caster, spell_id);
            }
            Some(CreatureScriptAi::Ringo(_)) => self.ringo_spell_hit(guid, caster, spell_id),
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
            Some(CreatureScriptAi::Erland(_)) => self.erland_move_in_line_of_sight(guid, who),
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
            Some(CreatureScriptAi::Mist(_)) => self.mist_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Kerlonian(_)) => {
                self.kerlonian_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Threshwackonator) => {
                self.threshwackonator_move_in_line_of_sight(guid, who);
            }
            Some(CreatureScriptAi::Tooga(_)) => self.tooga_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Ringo(_)) => self.ringo_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Shay(_)) => self.shay_move_in_line_of_sight(guid, who),
            Some(CreatureScriptAi::Volcor(_)) => self.volcor_move_in_line_of_sight(guid, who),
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
                    | CreatureScriptAi::Mist(_)
                    | CreatureScriptAi::Kerlonian(_)
                    | CreatureScriptAi::Threshwackonator
                    | CreatureScriptAi::Tooga(_)
                    | CreatureScriptAi::Ringo(_)
                    | CreatureScriptAi::Shay(_)
                    | CreatureScriptAi::Volcor(_)
            )
        )
    }

    /// `creature_script_attack_start` dispatch: true replaces the
    /// drive's chase sync (override semantics).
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
            Some(CreatureScriptAi::CaravanMule) => {
                self.caravan_mule_attack_start(guid, victim);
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
            Some(CreatureScriptAi::BlastmasterEmiShortfuse(_)) => {
                self.blastmaster_attack_start(guid)
            }
            Some(CreatureScriptAi::Belnistrasz(_)) => self.belnistrasz_attack_start(guid),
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

    /// F6 (JEF-290 S19e appendix): `creature_script_aura_removed`
    /// dispatch. The oracle arm (`boss_alzzin_the_wildshaperAI::AuraRemoved`,
    /// `instance_dire_maul.cpp:1772`) has no base-class virtual and no
    /// in-tree caller — the method shadows nothing and never fires there.
    /// The funnel call below (`remove_aura_at_mode`) gives it the evident
    /// intent: re-arming Thorns when the aura leaves the boss, in every
    /// removal mode (the oracle arm ignores the mode too).
    pub(crate) fn creature_script_aura_removed(&mut self, victim: ObjectGuid, spell_id: u32) {
        if let Some(CreatureScriptAi::AlzzinTheWildshaper(_)) =
            self.ai.get(&victim).and_then(|ai| ai.script.as_ref())
        {
            self.alzzin_aura_removed(victim, spell_id);
        }
    }

    /// F6 (JEF-290 S19e appendix): `creature_script_corpse_update`
    /// dispatch. Mirrors the oracle `UpdateAI_corpse` tick
    /// (`Creature.cpp:843` calls `m_AI->UpdateAI_corpse(diff)` for dead
    /// creatures); called from `update_corpse_decay` for every
    /// `DeathState::Corpse` creature.
    pub(crate) fn creature_script_corpse_update(&mut self, guid: ObjectGuid, diff_ms: u32) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::ReginaldWindsor(_)) => {
                self.windsor_update_corpse(guid, diff_ms);
            }
            // F6 sweep (JEF-290 S19e appendix): the Desolace spectre arm
            // shares the `UpdateAI_corpse` seam (`desolace.cpp:436`); its
            // magnet hook stays narrowed (owner-GO glue, S12), so the arm
            // only re-arms its delay timer.
            Some(CreatureScriptAi::MagramiSpectre(_)) => {
                self.magrami_spetre_update_corpse(guid, diff_ms);
            }
            _ => {}
        }
    }

    /// F6 (JEF-290 S19e appendix): `creature_script_corpse_removed`
    /// dispatch. Mirrors the oracle `CorpseRemoved` virtual
    /// (`CreatureAI.h:147`, called from `Creature.cpp:278` when the
    /// corpse is removed); called from the `update_corpse_decay` expiry
    /// arm before the corpse promotes to `Dead`.
    pub(crate) fn creature_script_corpse_removed(&mut self, guid: ObjectGuid) {
        if let Some(CreatureScriptAi::TimmyTheCruel(_)) =
            self.ai.get(&guid).and_then(|ai| ai.script.as_ref())
        {
            self.timmy_corpse_removed(guid);
        }
    }

    /// F6 (JEF-290 S19e appendix): `creature_script_receive_emote`
    /// dispatch. Mirrors the oracle `ReceiveEmote` virtual
    /// (`CreatureAI.h:134`, called from `ChatHandler.cpp:831` for the
    /// targeted creature); called from `player_text_emote` alongside the
    /// `EventAI` hook.
    pub(crate) fn creature_script_receive_emote(
        &mut self,
        guid: ObjectGuid,
        player: ObjectGuid,
        emote: u32,
    ) {
        match self.ai.get(&guid).and_then(|ai| ai.script.as_ref()) {
            Some(CreatureScriptAi::SpectralGhostlyCitizen(_)) => {
                self.spectral_receive_emote(guid, player, emote);
            }
            Some(CreatureScriptAi::RatPestifere(_)) => {
                self.rat_receive_emote(guid, player, emote);
            }
            // F6 sweep (JEF-290 S19e appendix): Plucky shares the
            // `ReceiveEmote` seam (`ChatHandler.cpp:831`).
            Some(CreatureScriptAi::PluckyJohnson(_)) => {
                self.plucky_receive_emote(guid, player, emote);
            }
            _ => {}
        }
    }

    /// Shared head of scripted `UpdateAI` bodies (hostile-target
    /// select + attack-start + chase sync, in the
    /// `update_smite` arrangement): hostile target, or evade /
    /// proximity-aggro when targetless. `drive` false keeps the
    /// victim/chase untouched (rooted whirlwind).
    fn script_combat_drive(&mut self, guid: ObjectGuid, drive: bool) -> Option<ObjectGuid> {
        let Some(victim) = self.get_hostile_target(guid) else {
            if self.ai_in_combat(guid) {
                self.enter_evade_mode(guid);
            } else if self.creature_script_has_move_in_line_of_sight(guid) {
                // `MoveInLineOfSight` replaces proximity aggro
                // (players only; the original also fires for other units).
                // Candidate range is the visibility distance;
                // bodies gate on their own ranges (relocation
                // notifier).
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
            // `SetCombatMovement(false)` suppresses the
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
    //! literal `0.659f`; tick 23 faces General to
    //! `WindsorEventMove[13].o` and Windsor to General.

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

    /// S6b: tick 71 stages the combat faction on Bolvar — not on the
    /// dragons (`quest_stormwind_rendezvous.cpp:658`). The staged
    /// original lets the finale `ClearTemporaryFaction` restore it.
    #[test]
    fn windsor_tick_71_factions_bolvar_not_dragons() {
        const ONYXIA_ENTRY: u32 = 12_756;
        const BOLVAR_ENTRY: u32 = 1748;
        const DRAGON_ENTRY: u32 = 12_739;
        const BOLVAR_COMBAT_FACTION: u32 = 11;
        let stores = Arc::new({
            let mut stores = windsor_stores();
            for entry in [ONYXIA_ENTRY, BOLVAR_ENTRY, DRAGON_ENTRY] {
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
                            faction: 100,
                            ..Default::default()
                        }))
                        .collect(),
                );
            }
            stores
        });
        let mut map = Map::new(
            0,
            0,
            MapConfig::default(),
            Arc::clone(&stores),
            WorldRng::from_seed(42),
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
        let near = Position::new(10.0, 0.0, 0.0, 0.0);
        for entry in [ONYXIA_ENTRY, BOLVAR_ENTRY, DRAGON_ENTRY] {
            map.summon_creature(entry, near, ObjectGuid::EMPTY, 0, 0)
                .expect("summon case-71 actor");
        }
        let dragon = map
            .creatures
            .iter()
            .find(|(_, c)| c.info.entry == DRAGON_ENTRY)
            .map(|(g, _)| *g)
            .expect("dragon summoned");
        if let Some(s) = map.windsor_state_mut(windsor) {
            s.drag_guids[0] = dragon;
        }
        arm_tick(&mut map, windsor, 71);
        let bolvar = map
            .creatures
            .iter()
            .find(|(_, c)| c.info.entry == BOLVAR_ENTRY)
            .map(|(g, _)| *g)
            .expect("bolvar summoned");
        assert_eq!(
            map.unit_faction_template_id(bolvar),
            BOLVAR_COMBAT_FACTION,
            "tick 71 stages faction 11 on Bolvar"
        );
        assert_eq!(
            map.unit_faction_template_id(dragon),
            100,
            "tick 71 leaves the staged dragon on its template faction"
        );
    }
}
