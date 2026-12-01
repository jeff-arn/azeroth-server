//! Movement anticheat (`MovementAnticheat`) subset:
//! flag tests, position tests, botting turn-pattern
//! feed, explore/unreachable hooks, forbidden-area
//! position checks, cheat counting with the 4 s
//! finalize tick, and reject semantics, ported from
//! `Anticheat/MovementAnticheat/MovementAnticheat.cpp`
//! with config defaults from `World.cpp` (movement
//! anticheat block). Not ported (recorded):
//! pending-ack-delay (no pending-change timeout/resend
//! runtime exists, so the trigger cannot occur — the
//! config row is still read); packet log/sniff dump;
//! ban/IP-ban/mute action writes (kick and log are
//! wired; ban bits degrade to disconnect in
//! `world_actor::process_anticheat_action`, gated
//! fork-exactly on `SEC_PLAYER`); wall-climb mid-slope
//! vmap arm (no static-vs-vmap height split in the Rust
//! terrain layer); spline/transport extrapolation
//! arms (no player transport runtime yet); Warden
//! module loading (owner-held, still waived).

use mangos_config::Config;
use mangos_movement::movement_info::{JumpInfo, MovementFlags, MovementInfo};

/// `enum CheatType` bit positions.
pub mod cheat {
    pub const TIME_BACK: u32 = 1 << 0;
    pub const NULL_CLIENT_TIME: u32 = 1 << 1;
    pub const SKIPPED_HEARTBEATS: u32 = 1 << 2;
    pub const TIME_DESYNC: u32 = 1 << 3;
    pub const NUM_DESYNC: u32 = 1 << 4;
    pub const OVERSPEED_DIST: u32 = 1 << 5;
    pub const OVERSPEED_JUMP: u32 = 1 << 6;
    pub const JUMP_SPEED_CHANGE: u32 = 1 << 7;
    pub const MULTI_JUMP: u32 = 1 << 8;
    pub const WALL_CLIMB: u32 = 1 << 9;
    /// `CHEAT_TYPE_PVE_FLYHACK` (unreachable hook from chase AI).
    pub const PVE_FLYHACK: u32 = 1 << 10;
    pub const FLY_HACK_SWIM: u32 = 1 << 11;
    pub const NO_FALL_TIME: u32 = 1 << 12;
    pub const BAD_FALL_RESET: u32 = 1 << 13;
    pub const BAD_FALL_STOP: u32 = 1 << 14;
    pub const BAD_MOVE_START: u32 = 1 << 15;
    pub const TELEPORT: u32 = 1 << 16;
    pub const TELEPORT_TRANSPORT: u32 = 1 << 17;
    pub const FAKE_TRANSPORT: u32 = 1 << 18;
    pub const WATER_WALK: u32 = 1 << 19;
    pub const SLOW_FALL: u32 = 1 << 20;
    pub const HOVER: u32 = 1 << 21;
    pub const FIXED_Z: u32 = 1 << 22;
    pub const ROOT_MOVE: u32 = 1 << 23;
    pub const SELF_ROOT: u32 = 1 << 24;
    pub const WRONG_ACK_DATA: u32 = 1 << 25;
    /// `CHEAT_TYPE_PENDING_ACK_DELAY` (config row only:
    /// no pending-change timeout runtime exists, so the
    /// trigger cannot occur — see the module header).
    pub const PENDING_ACK_DELAY: u32 = 1 << 26;
    /// `CHEAT_TYPE_EXPLORE` (area-discovery hook).
    pub const EXPLORE: u32 = 1 << 27;
    /// `CHEAT_TYPE_EXPLORE_HIGH_LEVEL` (area-discovery hook).
    pub const EXPLORE_HIGH_LEVEL: u32 = 1 << 28;
    /// `CHEAT_TYPE_FORBIDDEN_AREA` (battleground-gated
    /// position checks).
    pub const FORBIDDEN_AREA: u32 = 1 << 29;
    /// `CHEAT_TYPE_BOTTING` (turn-pattern heuristic).
    pub const BOTTING: u32 = 1 << 30;
}

/// `CHEATS_COUNT` (occurrence array size).
const CHEATS_COUNT: usize = 31;
/// `CHEATS_UPDATE_INTERVAL`.
const UPDATE_INTERVAL_MS: u32 = 4000;
/// `JUMP_FLAG_THRESHOLD`.
const JUMP_FLAG_THRESHOLD: u32 = 3;
/// `MIN_FALLING_TIME`.
const MIN_FALLING_TIME: u32 = 1000;
/// `ALLOWED_TRANSPORT_DISTANCE`.
const ALLOWED_TRANSPORT_DISTANCE: f32 = 100.0;
/// Battleground map ids (`SharedDefines.h:1622-1658`)
/// for `CheckForbiddenArea`.
const MAP_ALTERAC_VALLEY: u32 = 30;
const MAP_WARSONG_GULCH: u32 = 489;
const MAP_ARATHI_BASIN: u32 = 529;

/// `CHEAT_ACTION_*` bits.
pub const ACTION_LOG: u32 = 0x01;
pub const ACTION_REPORT_GMS: u32 = 0x02;
pub const ACTION_GLOBAL_ANNOUNCE: u32 = 0x04;
pub const ACTION_KICK: u32 = 0x08;
pub const ACTION_BAN_ACCOUNT: u32 = 0x10;
pub const ACTION_BAN_IP_ACCOUNT: u32 = 0x20;

const PENALTY_KICK: u32 = ACTION_LOG | ACTION_REPORT_GMS | ACTION_KICK;
const PENALTY_LOG: u32 = ACTION_LOG | ACTION_REPORT_GMS;

/// Fork-exact enforcement decision
/// (`WorldSession::ProcessAnticheatAction`,
/// `WorldSession.cpp:1092`): kick/ban bits disconnect
/// `SEC_PLAYER` (0) sessions only; anything else only
/// logs. Ban bits degrade to a plain disconnect here —
/// no account/IP ban writer exists on this side (auth
/// only reads `account_banned` at login), so the
/// caller names the intended ban in its log line
/// instead of applying it. `CHEAT_ACTION_MUTE_PUB_CHANS`
/// (0x40) has no Rust counterpart: no movement-detector
/// penalty default sets it, and the antiflood sanction
/// that can set it is a separate chat system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enforcement {
    LogOnly,
    Disconnect,
}

/// See [`Enforcement`].
#[must_use]
pub fn enforcement_for(action: u32, security: u32) -> Enforcement {
    if action & (ACTION_KICK | ACTION_BAN_ACCOUNT | ACTION_BAN_IP_ACCOUNT) != 0 && security == 0 {
        Enforcement::Disconnect
    } else {
        Enforcement::LogOnly
    }
}

/// One cheat's config row. `threshold_tick`/`total`
/// of 0 = unused (fork only wires the listed side).
#[derive(Clone, Copy, Debug)]
struct CheatCfg {
    enable: bool,
    reject: bool,
    threshold_tick: u32,
    threshold_total: u32,
    penalty: u32,
}

/// `Anticheat.*` config family (fork defaults).
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // fork Anticheat.* key family
pub struct AnticheatConfig {
    pub enabled: bool,
    pub players_only: bool,
    pub notify_cheaters: bool,
    pub ban_duration: u32,
    pub botting_period_ms: u32,
    pub botting_min_packets: u32,
    pub botting_min_turns_mouse: u32,
    pub botting_min_turns_keyboard: u32,
    pub botting_min_turns_abnormal: u32,
    pub log_data: bool,
    pub max_allowed_desync: i32,
    pub teleport_distance: f32,
    pub wall_slope: f32,
    pub wall_slope_high: f32,
    speed_hack_enable: bool,
    cheats: [CheatCfg; CHEATS_COUNT],
}

fn to_u32(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

#[allow(clippy::cast_possible_wrap)]
const fn d_as_i32(value: u32) -> i32 {
    value as i32
}

impl AnticheatConfig {
    #[must_use]
    #[allow(clippy::too_many_lines)] // config table transcription
    pub fn from_config(cfg: &Config) -> Self {
        let mut cheats = [CheatCfg {
            enable: true,
            reject: false,
            threshold_tick: 0,
            threshold_total: 0,
            penalty: PENALTY_KICK,
        }; CHEATS_COUNT];
        let mut row = |idx: usize,
                       key: &str,
                       def_enable: bool,
                       reject_key: Option<&str>,
                       tick: Option<(&str, u32)>,
                       total: Option<(&str, u32)>,
                       def_penalty: u32| {
            cheats[idx] = CheatCfg {
                enable: cfg.bool_default(&format!("Anticheat.{key}.Enable"), def_enable),
                reject: reject_key
                    .is_some_and(|k| cfg.bool_default(&format!("Anticheat.{k}.Reject"), true)),
                threshold_tick: tick.map_or(0, |(k, d)| {
                    to_u32(cfg.int_default(&format!("Anticheat.{k}"), d_as_i32(d)))
                }),
                threshold_total: total.map_or(0, |(k, d)| {
                    to_u32(cfg.int_default(&format!("Anticheat.{k}"), d_as_i32(d)))
                }),
                penalty: to_u32(
                    cfg.int_default(&format!("Anticheat.{key}.Penalty"), d_as_i32(def_penalty)),
                ),
            };
        };
        // Index = CheatType enum position.
        row(
            0,
            "ReverseTime",
            true,
            None,
            Some(("ReverseTime.Threshold", 1)),
            None,
            PENALTY_KICK,
        );
        row(
            1,
            "NullTime",
            true,
            None,
            Some(("NullTime.Threshold", 2)),
            None,
            PENALTY_KICK,
        );
        row(
            2,
            "SkippedHeartbeats",
            true,
            None,
            Some(("SkippedHeartbeats.Threshold.Tick", 2)),
            Some(("SkippedHeartbeats.Threshold.Total", 10)),
            PENALTY_KICK,
        );
        row(
            3,
            "TimeDesync",
            true,
            None,
            Some(("TimeDesync.Threshold", 5000)),
            None,
            PENALTY_KICK,
        );
        row(
            4,
            "NumDesyncs",
            true,
            None,
            None,
            Some(("NumDesyncs.Threshold", 5)),
            PENALTY_KICK,
        );
        row(
            5,
            "OverpspeedDistance",
            true,
            None,
            Some(("OverpspeedDistance.Threshold", 30)),
            None,
            PENALTY_KICK,
        );
        row(
            6,
            "OverspeedJump",
            true,
            Some("OverspeedJump"),
            None,
            Some(("OverspeedJump.Threshold", 3)),
            PENALTY_KICK,
        );
        row(
            7,
            "JumpSpeedChange",
            true,
            Some("JumpSpeedChange"),
            None,
            Some(("JumpSpeedChange.Threshold", 3)),
            PENALTY_KICK,
        );
        row(
            8,
            "MultiJump",
            true,
            Some("MultiJump"),
            Some(("MultiJump.Threshold.Tick", 2)),
            Some(("MultiJump.Threshold.Total", 10)),
            PENALTY_KICK,
        );
        row(
            9,
            "WallClimb",
            true,
            Some("WallClimb"),
            Some(("WallClimb.Threshold.Tick", 3)),
            Some(("WallClimb.Threshold.Total", 30)),
            PENALTY_KICK,
        );
        // 10 = PVE_FLYHACK (unreachable hook from chase AI).
        row(
            10,
            "Unreachable",
            true,
            None,
            None,
            Some(("Unreachable.Threshold", 40)),
            PENALTY_LOG,
        );
        row(
            11,
            "FlyHack",
            true,
            Some("FlyHack"),
            Some(("FlyHack.Threshold", 3)),
            None,
            PENALTY_KICK,
        );
        row(
            12,
            "NoFallTime",
            true,
            None,
            None,
            Some(("NoFallTime.Threshold", 1)),
            PENALTY_KICK,
        );
        row(
            13,
            "BadFallReset",
            true,
            None,
            None,
            Some(("BadFallReset.Threshold", 1)),
            PENALTY_KICK,
        );
        row(
            14,
            "BadFallStop",
            true,
            None,
            None,
            Some(("BadFallStop.Threshold", 1)),
            PENALTY_KICK,
        );
        row(
            15,
            "BadMoveStart",
            true,
            None,
            None,
            Some(("BadMoveStart.Threshold", 1)),
            PENALTY_KICK,
        );
        // Teleport penalty default carries BAN_ACCOUNT in the fork.
        row(
            16,
            "Teleport",
            true,
            Some("Teleport"),
            None,
            Some(("Teleport.Threshold", 3)),
            ACTION_LOG | ACTION_REPORT_GMS | ACTION_BAN_ACCOUNT,
        );
        row(
            17,
            "TeleportToTransport",
            true,
            Some("TeleportToTransport"),
            None,
            Some(("TeleportToTransport.Threshold", 2)),
            PENALTY_KICK,
        );
        row(
            18,
            "FakeTransport",
            true,
            Some("FakeTransport"),
            Some(("FakeTransport.Threshold", 1)),
            None,
            PENALTY_LOG,
        );
        row(
            19,
            "WaterWalk",
            true,
            Some("WaterWalk"),
            Some(("WaterWalk.Threshold", 5)),
            None,
            PENALTY_KICK,
        );
        row(
            20,
            "SlowFall",
            true,
            Some("SlowFall"),
            Some(("SlowFall.Threshold", 5)),
            None,
            PENALTY_KICK,
        );
        row(
            21,
            "Hover",
            true,
            Some("Hover"),
            Some(("Hover.Threshold", 5)),
            None,
            PENALTY_KICK,
        );
        row(
            22,
            "FixedZ",
            true,
            Some("FixedZ"),
            Some(("FixedZ.Threshold", 5)),
            None,
            PENALTY_KICK,
        );
        row(
            23,
            "RootMove",
            true,
            Some("RootMove"),
            Some(("RootMove.Threshold.Tick", 5)),
            Some(("RootMove.Threshold.Total", 30)),
            PENALTY_KICK,
        );
        row(
            24,
            "SelfRoot",
            true,
            Some("SelfRoot"),
            Some(("SelfRoot.Threshold", 1)),
            None,
            PENALTY_LOG,
        );
        row(
            25,
            "WrongAckData",
            true,
            None,
            None,
            Some(("WrongAckData.Threshold", 3)),
            PENALTY_KICK,
        );
        // 26 = pending-ack-delay (config row only; no
        // trigger runtime — see the module header).
        row(
            26,
            "PendingAckDelay",
            true,
            None,
            None,
            Some(("PendingAckDelay.Threshold", 3)),
            PENALTY_KICK,
        );
        row(
            27,
            "ExploreArea",
            true,
            None,
            None,
            Some(("ExploreArea.Threshold", 100)),
            PENALTY_KICK,
        );
        row(
            28,
            "ExploreHighLevelArea",
            true,
            None,
            None,
            Some(("ExploreHighLevelArea.Threshold", 50)),
            PENALTY_KICK,
        );
        row(
            29,
            "ForbiddenArea",
            true,
            None,
            Some(("ForbiddenArea.Threshold", 1)),
            None,
            PENALTY_LOG,
        );
        // 30 = botting (period-gated; the per-turn-type
        // minima below act as the total threshold and
        // are applied in `finalize`, mirroring
        // `ComputeCheatAction`).
        row(30, "Botting", true, None, None, None, PENALTY_LOG);
        let angle = cfg.float_default("Anticheat.WallClimb.Angle", 1.0);
        Self {
            enabled: cfg.bool_default("Anticheat.Enable", false),
            players_only: cfg.bool_default("Anticheat.PlayersOnly", true),
            notify_cheaters: cfg.bool_default("Anticheat.NotifyCheaters", false),
            ban_duration: to_u32(cfg.int_default("Anticheat.BanDuration", 86400)),
            botting_period_ms: to_u32(cfg.int_default("Anticheat.Botting.Period", 300_000)),
            botting_min_packets: to_u32(cfg.int_default("Anticheat.Botting.MinPackets", 160)),
            botting_min_turns_mouse: to_u32(cfg.int_default("Anticheat.Botting.MinTurnsMouse", 20)),
            botting_min_turns_keyboard: to_u32(
                cfg.int_default("Anticheat.Botting.MinTurnsKeyboard", 80),
            ),
            botting_min_turns_abnormal: to_u32(
                cfg.int_default("Anticheat.Botting.MinTurnsAbnormal", 5),
            ),
            log_data: cfg.bool_default("Anticheat.LogData", false),
            max_allowed_desync: cfg.int_default("Anticheat.MaxAllowedDesync", 0),
            teleport_distance: cfg.float_default("Anticheat.Teleport.Distance", 40.0),
            wall_slope: angle.tan(),
            wall_slope_high: (angle + 0.2).tan(),
            speed_hack_enable: cfg.bool_default("Anticheat.SpeedHack.Enable", true),
            cheats,
        }
    }

    fn cheat_cfg(&self, bit: u32) -> &CheatCfg {
        &self.cheats[bit.trailing_zeros() as usize]
    }

    /// `ShouldRejectMovement`: any flagged cheat whose
    /// per-cheat Reject config is on.
    fn should_reject(&self, cheat_flags: u32) -> bool {
        [
            cheat::OVERSPEED_JUMP,
            cheat::JUMP_SPEED_CHANGE,
            cheat::MULTI_JUMP,
            cheat::WALL_CLIMB,
            cheat::FLY_HACK_SWIM,
            cheat::TELEPORT,
            cheat::TELEPORT_TRANSPORT,
            cheat::FAKE_TRANSPORT,
            cheat::WATER_WALK,
            cheat::SLOW_FALL,
            cheat::HOVER,
            cheat::FIXED_Z,
            cheat::ROOT_MOVE,
            cheat::SELF_ROOT,
        ]
        .iter()
        .any(|&bit| cheat_flags & bit != 0 && self.cheat_cfg(bit).reject)
    }
}

/// Unit facts the tests read, gathered by the caller
/// from the map player (fork reads `me` directly).
#[allow(clippy::struct_excessive_bools)] // fork Unit fact bundle
pub struct MoveFacts {
    /// Session security (`SEC_PLAYER` = 0).
    pub security: u32,
    /// Server-side unit position (teleport distance).
    pub server_pos: (f32, f32, f32),
    /// `GetSpeed` per move type + `GetSpeedRate`.
    pub speeds: [f32; 6],
    pub speed_rates: [f32; 6],
    pub pending_root: bool,
    pub pending_water_walk: bool,
    pub pending_feather_fall: bool,
    pub pending_hover: bool,
    /// Root/stun unit states (holder-derived).
    pub rooted_or_stunned: bool,
    pub has_water_walk_aura: bool,
    pub has_ghost_aura: bool,
    pub has_feather_fall_aura: bool,
    pub has_hover_aura: bool,
    /// Server-side transport presence (`m_transport`).
    pub on_transport_server: bool,
    pub being_teleported: bool,
    /// `Player::IsLaunched` (knockback in flight).
    pub launched: bool,
    pub spline_finalized: bool,
    /// Undercity/Deeprun/Thousand Needles lift areas.
    pub in_transport_area: bool,
    /// Map the mover is on (`SharedDefines.h` map ids;
    /// only 30/489/529 matter).
    pub map_id: u32,
    /// In a battleground whose status is `WAIT_JOIN`.
    pub bg_wait_join: bool,
    /// Battleground team is Alliance (fork `GetTeam`).
    pub team_alliance: bool,
    /// Claimed transport exists, is a transport, and
    /// is within 70 yd (fake-transport check).
    pub claimed_transport_ok: bool,
    /// Extrapolated position from the last info over
    /// the client-time diff (speed-hack check);
    /// `None` mirrors fork `ExtrapolateMovement`
    /// returning false.
    pub extrapolated: Option<(f32, f32, f32)>,
}

/// `TurnType` (`MovementAnticheat.h:14-20`): how the
/// botting heuristic classifies recent turns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TurnType {
    #[default]
    None,
    Mouse,
    Keyboard,
    Abnormal,
}

/// Per-session anticheat state (`MovementAnticheat`
/// member subset). `last` mirrors `me->m_movementInfo`
/// as the tests see it: the caller passes the unit's
/// stored info (updated only by accepted packets).
#[derive(Default)]
pub struct MovementAnticheat {
    /// `m_jumpInitialSpeed` latch (fork sets it on
    /// jump/land in the movement handler).
    pub jump_initial_speed: f32,
    knock_back: bool,
    /// `Player::m_launched` (session-side mirror):
    /// set by `on_knock_back`, cleared on fall-end
    /// opcodes by the movement handler.
    pub launched: bool,
    jump_count: u32,
    jump_flag_count: u32,
    jump_flag_time: u32,
    client_desync: i32,
    overspeed_distance: f32,
    update_timer_ms: u32,
    tick_counts: [u32; CHEATS_COUNT],
    total_counts: [u32; CHEATS_COUNT],
    /// Botting heuristic (`m_bottingCheckStartTime` as
    /// elapsed ms accumulated in `update`, since there
    /// is no wall clock here).
    botting_elapsed_ms: u32,
    /// Botting heuristic (`m_movementPacketsCount`).
    botting_packets: u32,
    /// Botting heuristic (`m_turnType`).
    botting_turn: TurnType,
}

/// Test outcome: fork returns a reject-until
/// timestamp (0 = accept).
pub enum MoveVerdict {
    Accept,
    Reject,
}

fn was_sent_by_session(info: &MovementInfo, session_guid: u32) -> bool {
    info.client_time != 0 && info.source_session_guid == session_guid
}

/// `GetMoveTypeForMovementInfo`.
fn move_type_for(info: &MovementInfo) -> usize {
    // MOVE_WALK 0, RUN 1, RUN_BACK 2, SWIM 3, SWIM_BACK 4, TURN_RATE 5.
    if info.flags.has(MovementFlags::SWIMMING) {
        if info.flags.has(MovementFlags::BACKWARD) {
            4
        } else {
            3
        }
    } else if info.flags.has(MovementFlags::WALK_MODE) {
        0
    } else if info.flags.has(MovementFlags::MASK_MOVING) {
        if info.flags.has(MovementFlags::BACKWARD) {
            2
        } else {
            1
        }
    } else {
        1
    }
}

fn dist2d(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl MovementAnticheat {
    fn store(&mut self, cheat_flags: u32) {
        for i in 0..CHEATS_COUNT {
            if cheat_flags & (1 << i) != 0 {
                self.tick_counts[i] += 1;
                self.total_counts[i] += 1;
            }
        }
    }

    /// `OnWrongAckData` counting hook.
    pub fn on_wrong_ack_data(&mut self, cfg: &AnticheatConfig, security: u32) {
        if !cfg.enabled || (cfg.players_only && security != 0) {
            return;
        }
        if cfg.cheat_cfg(cheat::WRONG_ACK_DATA).enable {
            self.store(cheat::WRONG_ACK_DATA);
        }
    }

    /// `OnUnreachable` (`MovementAnticheat.cpp:463`):
    /// a chasing creature reports a target floating
    /// above its spline destination. Only the
    /// target-player + config gates apply here: the
    /// fork's attacker-knockback, charmer, transport,
    /// and water-level exemptions have no equivalent at
    /// the event call site (no water-level query in the
    /// Rust terrain layer; attacker state is not
    /// plumbed through the map event). Default penalty
    /// is log-only.
    pub fn on_unreachable(&mut self, cfg: &AnticheatConfig, security: u32) {
        if !cfg.enabled || (cfg.players_only && security != 0) {
            return;
        }
        if cfg.cheat_cfg(cheat::PVE_FLYHACK).enable {
            self.store(cheat::PVE_FLYHACK);
        }
    }

    /// `OnExplore` (`Player.cpp:6266`): every area
    /// discovery stores Exploration, plus
    /// `ExploreHighLevelArea` when the area outlevels
    /// the player by more than 10 (`GetLevel() + 10 <
    /// AreaLevel`, `MovementAnticheat.cpp:488`).
    pub fn on_explore(
        &mut self,
        cfg: &AnticheatConfig,
        security: u32,
        player_level: u32,
        area_level: i32,
    ) {
        if !cfg.enabled || (cfg.players_only && security != 0) {
            return;
        }
        if cfg.cheat_cfg(cheat::EXPLORE).enable {
            self.store(cheat::EXPLORE);
        }
        #[allow(clippy::cast_possible_wrap)]
        let overleveled = (player_level as i32) + 10 < area_level;
        if overleveled && cfg.cheat_cfg(cheat::EXPLORE_HIGH_LEVEL).enable {
            self.store(cheat::EXPLORE_HIGH_LEVEL);
        }
    }

    /// `CheckBotting` turn-pattern feed, called on every
    /// position packet (`HandlePositionTests` tail).
    /// DEVIATION (recorded): the fork skips the turn
    /// count while already facing a stationary victim in
    /// combat, and resets on non-melee casts — neither
    /// victim combat state nor casting state is visible
    /// at this feed site, so those exemptions are
    /// omitted. ACK opcodes never reach this feed (they
    /// are dispatched to the ACK family), which covers
    /// the fork's `IsAnyMoveAckOpcode` exemption
    /// structurally. Default penalty is log-only.
    #[allow(clippy::too_many_arguments)] // one CheckBotting feed port
    pub fn check_botting(
        &mut self,
        cfg: &AnticheatConfig,
        security: u32,
        opcode: u16,
        backward: bool,
        facing_o: f32,
        last_o: f32,
        last_client_time: u32,
    ) {
        use mangos_protocol::opcode_table::opcode_id as op;
        if !cfg.enabled || (cfg.players_only && security != 0) {
            return;
        }
        if !cfg.cheat_cfg(cheat::BOTTING).enable {
            return;
        }
        // `!GetLastMovementInfo().ctime` (fork skips
        // packets until the server moved the unit once).
        if last_client_time == 0 {
            return;
        }
        let botting_idx = cheat::BOTTING.trailing_zeros() as usize;
        let mut turning = false;
        match opcode {
            op::MSG_MOVE_START_STRAFE_LEFT | op::MSG_MOVE_START_STRAFE_RIGHT => {
                // Bots don't strafe.
                self.reset_botting_stats();
                return;
            }
            op::MSG_MOVE_JUMP => {
                // Bots don't jump backwards.
                if backward {
                    self.reset_botting_stats();
                    return;
                }
            }
            op::MSG_MOVE_SET_FACING => {
                if self.botting_turn != TurnType::Mouse && self.total_counts[botting_idx] != 0 {
                    self.reset_botting_stats();
                    self.botting_turn = TurnType::Mouse;
                }
                turning = true;
            }
            op::MSG_MOVE_START_TURN_LEFT | op::MSG_MOVE_START_TURN_RIGHT => {
                if self.botting_turn != TurnType::Keyboard && self.total_counts[botting_idx] != 0 {
                    self.reset_botting_stats();
                    self.botting_turn = TurnType::Keyboard;
                }
                turning = true;
            }
            op::MSG_MOVE_START_FORWARD | op::MSG_MOVE_START_BACKWARD => {
                if (facing_o - last_o).abs() < 0.1 {
                    // No turn: plain start.
                } else {
                    // Consistently turning this way.
                    if self.botting_turn != TurnType::Abnormal
                        && self.total_counts[botting_idx] != 0
                    {
                        self.reset_botting_stats();
                        self.botting_turn = TurnType::Abnormal;
                    }
                    turning = true;
                }
            }
            _ => {}
        }
        if turning {
            self.total_counts[botting_idx] += 1;
        }
        self.botting_packets += 1;
    }

    /// `HasEnoughBottingData` (`MovementAnticheat.cpp:1254`).
    fn has_enough_botting_data(&self, cfg: &AnticheatConfig) -> bool {
        let botting_idx = cheat::BOTTING.trailing_zeros() as usize;
        // Player is mostly AFK: start over in this case.
        let active = u64::from(
            self.botting_packets
                .saturating_sub(self.total_counts[botting_idx]),
        ) * 5000;
        if u64::from(self.botting_elapsed_ms) > active {
            return false;
        }
        if self.botting_packets < cfg.botting_min_packets {
            return false;
        }
        let turns = self.total_counts[botting_idx];
        // Bots don't move the camera this much.
        if self.botting_turn == TurnType::Mouse && turns > self.botting_packets / 4 {
            return false;
        }
        if self.botting_turn == TurnType::Keyboard && turns > self.botting_packets / 2 {
            return false;
        }
        true
    }

    /// `ResetBottingStats` (`MovementAnticheat.cpp:1274`).
    fn reset_botting_stats(&mut self) {
        let botting_idx = cheat::BOTTING.trailing_zeros() as usize;
        self.botting_elapsed_ms = 0;
        self.botting_packets = 0;
        self.botting_turn = TurnType::None;
        self.total_counts[botting_idx] = 0;
    }

    /// Reset jump counters (reject path).
    fn reset_jump_counters(&mut self) {
        self.jump_count = 0;
        self.jump_flag_count = 0;
        self.jump_flag_time = 0;
    }

    /// `MovementAnticheat::OnKnockBack` +
    /// `Player::SetLaunched(true)` +
    /// `Unit::SetJumpInitialSpeed`: launched state
    /// with jump counters reset.
    pub fn on_knock_back(&mut self, vertical_speed: f32) {
        self.knock_back = true;
        self.launched = true;
        self.jump_flag_count = 0;
        self.jump_flag_time = 0;
        self.jump_initial_speed = vertical_speed;
    }

    #[must_use]
    pub fn jump_counters_active(&self) -> bool {
        self.jump_count > 0
    }

    /// `Update` 4 s tick: returns (action, reason)
    /// when the finalize fires.
    pub fn update(
        &mut self,
        cfg: &AnticheatConfig,
        diff_ms: u32,
    ) -> Option<(u32, String, i32, f32)> {
        if !cfg.enabled {
            return None;
        }
        // Botting period clock (fork reads
        // `m_bottingCheckStartTime` against the wall
        // clock at finalize; here the tick diffs
        // accumulate instead).
        self.botting_elapsed_ms = self.botting_elapsed_ms.saturating_add(diff_ms);
        if self.update_timer_ms >= diff_ms {
            self.update_timer_ms -= diff_ms;
            return None;
        }
        Some(self.finalize(cfg))
    }

    /// `Finalize` + `ComputeCheatAction`.
    pub fn finalize(&mut self, cfg: &AnticheatConfig) -> (u32, String, i32, f32) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        if self.overspeed_distance > 0.0 {
            self.tick_counts[cheat::OVERSPEED_DIST.trailing_zeros() as usize] =
                self.overspeed_distance as u32;
        }
        if self.client_desync > 0 {
            #[allow(clippy::cast_sign_loss)]
            {
                self.tick_counts[cheat::TIME_DESYNC.trailing_zeros() as usize] =
                    self.client_desync as u32;
            }
        }
        self.update_timer_ms = UPDATE_INTERVAL_MS;
        let mut action = 0u32;
        let mut reason = String::new();
        for i in 0..CHEATS_COUNT {
            let row = cfg.cheats[i];
            if !row.enable {
                continue;
            }
            for (total, threshold, count) in [
                (false, row.threshold_tick, self.tick_counts[i]),
                (true, row.threshold_total, self.total_counts[i]),
            ] {
                if threshold != 0 && count >= threshold {
                    if !reason.is_empty() {
                        reason.push('/');
                    }
                    {
                        use std::fmt::Write as _;
                        let _ = write!(
                            reason,
                            "{}({}:{})",
                            cheat_name(i),
                            if total { "Total" } else { "Tick" },
                            count
                        );
                    }
                    action |= row.penalty;
                    if total {
                        self.total_counts[i] = 0;
                    }
                }
            }
        }
        // Botting period arm (`ComputeCheatAction`
        // tail): evaluated on elapsed period, then the
        // stats reset whether or not enough data was
        // present. The per-turn-type minimum acts as the
        // total threshold; no turn type yet means no
        // fire (`CONFIG_UINT32_VALUE_COUNT` skip).
        if self.botting_elapsed_ms >= cfg.botting_period_ms {
            let threshold = match self.botting_turn {
                TurnType::Mouse => Some(cfg.botting_min_turns_mouse),
                TurnType::Keyboard => Some(cfg.botting_min_turns_keyboard),
                TurnType::Abnormal => Some(cfg.botting_min_turns_abnormal),
                TurnType::None => None,
            };
            if let Some(threshold) = threshold {
                let botting_idx = cheat::BOTTING.trailing_zeros() as usize;
                let row = cfg.cheats[botting_idx];
                let count = self.total_counts[botting_idx];
                if row.enable
                    && threshold != 0
                    && count >= threshold
                    && self.has_enough_botting_data(cfg)
                {
                    if !reason.is_empty() {
                        reason.push('/');
                    }
                    {
                        use std::fmt::Write as _;
                        let _ = write!(reason, "{}(Total:{count})", cheat_name(botting_idx));
                    }
                    action |= row.penalty;
                    self.total_counts[botting_idx] = 0;
                }
            }
            self.reset_botting_stats();
        }
        let desync = self.client_desync;
        let dist = self.overspeed_distance;
        self.tick_counts = [0; CHEATS_COUNT];
        self.client_desync = 0;
        self.overspeed_distance = 0.0;
        (action, reason, desync, dist)
    }
}

/// `GetMovementCheatName` (subset used in reasons).
fn cheat_name(idx: usize) -> &'static str {
    [
        "ReverseTime",
        "NullTime",
        "SkippedHeartbeats",
        "TimeDesync",
        "NumDesyncs",
        "OverspeedDistance",
        "OverspeedJump",
        "JumpSpeedChange",
        "MultiJump",
        "WallClimb",
        "Unreachable",
        "FlyHack",
        "NoFallTime",
        "BadFallReset",
        "BadFallStop",
        "BadMoveStart",
        "Teleport",
        "TeleportToTransport",
        "FakeTransport",
        "WaterWalk",
        "SlowFall",
        "Hover",
        "FixedZ",
        "RootMove",
        "SelfRoot",
        "WrongAckData",
        "PendingAckDelay",
        "ExploreArea",
        "ExploreHighLevelArea",
        "ForbiddenArea",
        "Botting",
    ][idx]
}

/// Jump/fall extrapolation helper inputs the caller
/// resolves against the map (ground height).
#[must_use]
pub fn compute_fall_elevation(t: f32, safe_fall: bool, start_velocity: f32) -> f32 {
    // `Movement::computeFallElevation` (util.cpp):
    // gravity 19.29110527038574, terminalVelocity
    // 60.148003, terminalSavefallVelocity 7.
    const GRAVITY: f32 = 19.291_105;
    const TERMINAL_VELOCITY: f32 = 60.148_003;
    let term_vel = if safe_fall { 7.0 } else { TERMINAL_VELOCITY };
    let start_velocity = start_velocity.min(term_vel);
    #[allow(clippy::cast_possible_truncation)]
    let terminal_time =
        (TERMINAL_VELOCITY as f64 / 19.291_105_270_385_74) as f32 - start_velocity / GRAVITY;
    if t > terminal_time {
        TERMINAL_VELOCITY * (t - terminal_time)
            + start_velocity * terminal_time
            + GRAVITY * terminal_time * terminal_time * 0.5
    } else {
        start_velocity * t + GRAVITY * t * t * 0.5
    }
}

impl MovementAnticheat {
    /// `HandleFlagTests`. Mutates `info` flags on the
    /// strip path; `Reject` asks the caller to drop
    /// the packet, force a heartbeat, and open the
    /// reject window.
    pub fn flag_tests(
        &mut self,
        cfg: &AnticheatConfig,
        facts: &MoveFacts,
        last: &MovementInfo,
        info: &mut MovementInfo,
        opcode: u16,
    ) -> (MoveVerdict, u32) {
        use mangos_protocol::opcode_table::opcode_id as op;
        if !cfg.enabled || (cfg.players_only && facts.security != 0) {
            return (MoveVerdict::Accept, 0);
        }
        let flags = info.flags;
        let mut remove: u32 = MovementFlags::NONE;
        let mut cheats = 0u32;
        // Client rooted without server root.
        if flags.has(MovementFlags::ROOT)
            && !last.flags.has(MovementFlags::ROOT)
            && !facts.pending_root
            && !facts.rooted_or_stunned
            && opcode != op::CMSG_FORCE_MOVE_ROOT_ACK
        {
            cheats |= cheat::SELF_ROOT;
            remove |= MovementFlags::ROOT;
        }
        // Moving while rooted.
        if flags.has(MovementFlags::MASK_MOVING)
            && (flags.has(MovementFlags::ROOT) || last.flags.has(MovementFlags::ROOT))
            && !facts.pending_root
            && opcode != op::CMSG_FORCE_MOVE_UNROOT_ACK
        {
            cheats |= cheat::ROOT_MOVE;
            remove |= MovementFlags::MASK_MOVING;
            info.flags.add(MovementFlags::ROOT);
        }
        // Creature-only flags.
        if flags.has(MovementFlags::FIXED_Z) {
            cheats |= cheat::FIXED_Z;
            remove |= MovementFlags::FIXED_Z;
        }
        if flags.has(MovementFlags::LEVITATING) {
            cheats |= cheat::FLY_HACK_SWIM;
            remove |= MovementFlags::LEVITATING;
        }
        if flags.has(MovementFlags::SWIMMING) && flags.has(MovementFlags::FLYING) {
            cheats |= cheat::FLY_HACK_SWIM;
            remove |= MovementFlags::SWIMMING | MovementFlags::FLYING;
        }
        if flags.has(MovementFlags::WATER_WALKING)
            && !last.flags.has(MovementFlags::WATER_WALKING)
            && !facts.has_water_walk_aura
            && !facts.has_ghost_aura
            && !facts.pending_water_walk
            && opcode != op::CMSG_MOVE_WATER_WALK_ACK
        {
            cheats |= cheat::WATER_WALK;
            remove |= MovementFlags::WATER_WALKING;
        }
        if flags.has(MovementFlags::SAFE_FALL)
            && !last.flags.has(MovementFlags::SAFE_FALL)
            && !facts.has_feather_fall_aura
            && !facts.pending_feather_fall
            && opcode != op::CMSG_MOVE_FEATHER_FALL_ACK
        {
            cheats |= cheat::SLOW_FALL;
            remove |= MovementFlags::SAFE_FALL;
        }
        if flags.has(MovementFlags::HOVER)
            && !last.flags.has(MovementFlags::HOVER)
            && !facts.has_hover_aura
            && !facts.pending_hover
            && opcode != op::CMSG_MOVE_HOVER_ACK
        {
            cheats |= cheat::HOVER;
            remove |= MovementFlags::HOVER;
        }
        // Per-cheat Enable gates counting (fork gates
        // in ComputeCheatAction; detection still strips).
        if cheats == 0 {
            return (MoveVerdict::Accept, 0);
        }
        if opcode == op::CMSG_MOVE_SPLINE_DONE {
            // Ignore packet, no forced update.
            return (MoveVerdict::Reject, 0);
        }
        self.store(cheats);
        if cfg.should_reject(cheats) && facts.spline_finalized && !facts.being_teleported {
            return (MoveVerdict::Reject, remove);
        }
        if remove != 0 {
            info.flags.remove(remove);
        }
        (MoveVerdict::Accept, cheats)
    }

    /// `HandlePositionTests`.
    #[allow(clippy::too_many_lines)] // one HandlePositionTests port
    pub fn position_tests(
        &mut self,
        cfg: &AnticheatConfig,
        facts: &MoveFacts,
        last: &MovementInfo,
        info: &MovementInfo,
        opcode: u16,
        session_guid: u32,
    ) -> (MoveVerdict, u32) {
        use mangos_protocol::opcode_table::opcode_id as op;
        if !cfg.enabled || (cfg.players_only && facts.security != 0) || !facts.spline_finalized {
            return (MoveVerdict::Accept, 0);
        }
        let mut cheats = 0u32;
        if cfg.cheat_cfg(cheat::NULL_CLIENT_TIME).enable && info.client_time == 0 {
            cheats |= cheat::NULL_CLIENT_TIME;
        }
        let jumping = MovementFlags::JUMPING | MovementFlags::FALLING_FAR;
        // Jump speed change mid-jump (build > 1.9.4 arm).
        if cfg.cheat_cfg(cheat::JUMP_SPEED_CHANGE).enable
            && info.flags.has(jumping)
            && last.flags.has(jumping)
            && info.jump.xy_speed > last.jump.xy_speed + 0.0001
            && last.jump.xy_speed > 0.0001
            && !self.knock_back
        {
            cheats |= cheat::JUMP_SPEED_CHANGE;
        }
        if cfg.cheat_cfg(cheat::OVERSPEED_JUMP).enable
            && opcode == op::MSG_MOVE_JUMP
            && info.jump.xy_speed > facts.speeds[move_type_for(last)] + 0.0001
        {
            cheats |= cheat::OVERSPEED_JUMP;
        }
        // Multi-jump.
        if cfg.cheat_cfg(cheat::MULTI_JUMP).enable {
            match opcode {
                op::MSG_MOVE_JUMP => {
                    self.jump_count += 1;
                    if self.jump_count > 1 {
                        cheats |= cheat::MULTI_JUMP;
                    }
                }
                op::MSG_MOVE_FALL_LAND | op::MSG_MOVE_START_SWIM => {
                    self.jump_count = 0;
                }
                _ => {}
            }
        }
        if opcode == op::MSG_MOVE_STOP_SWIM && info.flags.has(MovementFlags::SWIMMING) {
            cheats |= cheat::FLY_HACK_SWIM;
        }
        // Time desync / reverse time.
        if was_sent_by_session(last, session_guid) {
            if last.flags.has(MovementFlags::MASK_MOVING) {
                #[allow(clippy::cast_possible_wrap)]
                let current = (info.client_time.wrapping_sub(last.client_time) as i32)
                    - (info.server_time.wrapping_sub(last.server_time) as i32);
                self.client_desync += current;
                if cfg.cheat_cfg(cheat::NUM_DESYNC).enable && current > 1000 {
                    cheats |= cheat::NUM_DESYNC;
                }
            }
            if cfg.cheat_cfg(cheat::TIME_BACK).enable && info.client_time < last.client_time {
                cheats |= cheat::TIME_BACK;
            }
        }
        // Teleport (distance from server position +
        // axis movement without flags).
        let mut teleport = false;
        if cfg.cheat_cfg(cheat::TELEPORT).enable && !facts.being_teleported {
            teleport = Self::check_teleport(cfg, facts, last, info);
            if teleport {
                cheats |= cheat::TELEPORT;
            }
        }
        // Fake transport / teleport to transport.
        let transport_rise = info.flags.has(MovementFlags::ON_TRANSPORT)
            && last.client_time != 0
            && !last.flags.has(MovementFlags::ON_TRANSPORT);
        if cfg.cheat_cfg(cheat::FAKE_TRANSPORT).enable
            && transport_rise
            && !facts.claimed_transport_ok
        {
            cheats |= cheat::FAKE_TRANSPORT;
        }
        if cfg.cheat_cfg(cheat::TELEPORT_TRANSPORT).enable && transport_rise {
            let d2 = dist2d((last.pos.x, last.pos.y), (info.pos.x, info.pos.y));
            if d2 > 100.0 {
                cheats |= cheat::TELEPORT_TRANSPORT;
            }
        }
        // Forbidden area (battleground-gated position
        // checks; fork calls it between teleport and
        // fake-transport — order is irrelevant here
        // since flags only OR together).
        if Self::check_forbidden_area(cfg, facts, info) {
            cheats |= cheat::FORBIDDEN_AREA;
        }
        // Wall climb (high-slope arm; mid arm needs a
        // vmap/static height split the Rust terrain
        // layer does not expose).
        if cfg.cheat_cfg(cheat::WALL_CLIMB).enable && self.check_wall_climb(cfg, facts, last, info)
        {
            cheats |= cheat::WALL_CLIMB;
        }
        // Fall-time family.
        if cfg.cheat_cfg(cheat::NO_FALL_TIME).enable
            && self.check_no_fall_time(last, info, opcode, session_guid)
        {
            cheats |= cheat::NO_FALL_TIME;
        }
        if cfg.cheat_cfg(cheat::BAD_FALL_RESET).enable
            && opcode == op::CMSG_MOVE_FALL_RESET
            && !info.flags.has(MovementFlags::FIXED_Z)
            && ((was_sent_by_session(last, session_guid) && !last.flags.has(jumping))
                || info.fall_time != 0
                || info.jump.z_speed != 0.0)
        {
            cheats |= cheat::BAD_FALL_RESET;
        }
        if cfg.cheat_cfg(cheat::BAD_FALL_STOP).enable
            && was_sent_by_session(last, session_guid)
            && opcode != op::MSG_MOVE_FALL_LAND
            && opcode != op::MSG_MOVE_START_SWIM
            && opcode != op::CMSG_FORCE_MOVE_ROOT_ACK
            && opcode != op::CMSG_MOVE_NOT_ACTIVE_MOVER
            && !info.flags.has(MovementFlags::ROOT)
            && !info.flags.has(jumping)
            && last.flags.has(jumping)
        {
            cheats |= cheat::BAD_FALL_STOP;
        }
        if cfg.cheat_cfg(cheat::BAD_MOVE_START).enable
            && Self::check_move_start(last, info, opcode, session_guid)
        {
            cheats |= cheat::BAD_MOVE_START;
        }
        // Speed hack (skipped on teleport, fork order).
        if !teleport {
            cheats |= self.check_speed_hack(cfg, facts, last, info, opcode);
        }
        if opcode == op::MSG_MOVE_FALL_LAND
            || opcode == op::MSG_MOVE_START_SWIM
            || info.flags.has(MovementFlags::ROOT)
        {
            self.knock_back = false;
        }
        self.store(cheats);
        if cfg.should_reject(cheats) {
            if !last.flags.has(jumping) {
                self.reset_jump_counters();
            }
            return (MoveVerdict::Reject, cheats);
        }
        (MoveVerdict::Accept, cheats)
    }

    fn check_teleport(
        cfg: &AnticheatConfig,
        facts: &MoveFacts,
        last: &MovementInfo,
        info: &MovementInfo,
    ) -> bool {
        // `CheckTeleport` head: launched or being
        // teleported players pass wholesale (the
        // taxi arm has no system behind it yet).
        if facts.launched || facts.being_teleported {
            return false;
        }
        // IsTeleportAllowed3D.
        if !facts.on_transport_server && !info.flags.has(MovementFlags::ON_TRANSPORT) {
            let d = ((facts.server_pos.0 - info.pos.x).powi(2)
                + (facts.server_pos.1 - info.pos.y).powi(2)
                + (facts.server_pos.2 - info.pos.z).powi(2))
            .sqrt();
            let max =
                cfg.teleport_distance * (facts.speed_rates[move_type_for(info)] * 0.2).max(1.0);
            if d > max {
                if facts.in_transport_area {
                    if d >= ALLOWED_TRANSPORT_DISTANCE {
                        return true;
                    }
                } else {
                    return true;
                }
            }
        }
        // Axis movement without the matching flags.
        let xz = MovementFlags::MASK_XZ | MovementFlags::JUMPING | MovementFlags::FALLING_FAR;
        if last.client_time != 0
            && !last.flags.has(xz)
            && !info.flags.has(xz)
            && last.flags.has(MovementFlags::ON_TRANSPORT)
                == info.flags.has(MovementFlags::ON_TRANSPORT)
        {
            let on_t = info.flags.has(MovementFlags::ON_TRANSPORT);
            let (a, b) = if on_t {
                (
                    (last.transport_pos.x, last.transport_pos.y),
                    (info.transport_pos.x, info.transport_pos.y),
                )
            } else {
                ((last.pos.x, last.pos.y), (info.pos.x, info.pos.y))
            };
            if dist2d(a, b) > 1.0 {
                return true;
            }
            if !last.flags.has(MovementFlags::SWIMMING) && !info.flags.has(MovementFlags::SWIMMING)
            {
                let dz = if on_t {
                    (last.transport_pos.z - info.transport_pos.z).abs()
                } else {
                    (last.pos.z - info.pos.z).abs()
                };
                if dz > 2.0 {
                    return true;
                }
            }
        }
        false
    }

    /// `CheckForbiddenArea`
    /// (`MovementAnticheat.cpp:1101`): battleground
    /// start-area and Warsong Gulch height checks. Map
    /// ids from `SharedDefines.h:1622-1658`. The BG
    /// arms require the mover to be in a `WAIT_JOIN`
    /// battleground (fork `GetBattleGround` +
    /// `STATUS_WAIT_JOIN`); the Warsong height arm
    /// applies to anyone on the map, as in the fork.
    fn check_forbidden_area(cfg: &AnticheatConfig, facts: &MoveFacts, info: &MovementInfo) -> bool {
        if !cfg.cheat_cfg(cheat::FORBIDDEN_AREA).enable {
            return false;
        }
        match facts.map_id {
            MAP_ALTERAC_VALLEY => {
                // Outside the starting area before the
                // battleground starts.
                if !facts.bg_wait_join {
                    return false;
                }
                if facts.team_alliance {
                    info.pos.x < 770.0
                } else {
                    info.pos.y > -540.0
                }
            }
            MAP_WARSONG_GULCH => {
                // Engineering-malfunction height with no
                // fall flags.
                let falling = MovementFlags::FALLING_FAR | MovementFlags::JUMPING;
                if !info.flags.has(falling) && info.pos.z > 380.0 {
                    return true;
                }
                if !facts.bg_wait_join {
                    return false;
                }
                if facts.team_alliance {
                    info.pos.x < 1490.0
                } else {
                    info.pos.x > 957.0
                }
            }
            MAP_ARATHI_BASIN => {
                if !facts.bg_wait_join {
                    return false;
                }
                if facts.team_alliance {
                    info.pos.x < 1270.0
                } else {
                    info.pos.x > 730.0
                }
            }
            _ => false,
        }
    }

    fn check_wall_climb(
        &self,
        cfg: &AnticheatConfig,
        facts: &MoveFacts,
        last: &MovementInfo,
        info: &MovementInfo,
    ) -> bool {
        let no_check = MovementFlags::JUMPING
            | MovementFlags::FALLING_FAR
            | MovementFlags::SWIMMING
            | MovementFlags::FLYING
            | MovementFlags::PITCH_UP
            | MovementFlags::PITCH_DOWN
            | MovementFlags::ON_TRANSPORT
            | MovementFlags::SPLINE_ELEVATION;
        if last.flags.has(no_check)
            || info.flags.has(no_check)
            || self.knock_back
            || facts.being_teleported
            || last.client_time == 0
        {
            return false;
        }
        let delta_xy = dist2d((last.pos.x, last.pos.y), (info.pos.x, info.pos.y));
        if delta_xy < 0.5 {
            return false;
        }
        let delta_z = info.pos.z - last.pos.z;
        if delta_z < 1.0 {
            return false;
        }
        delta_z > cfg.wall_slope_high * delta_xy
    }

    fn check_no_fall_time(
        &mut self,
        last: &MovementInfo,
        info: &MovementInfo,
        opcode: u16,
        session_guid: u32,
    ) -> bool {
        use mangos_protocol::opcode_table::opcode_id as op;
        let jumping = MovementFlags::JUMPING | MovementFlags::FALLING_FAR;
        if opcode == op::CMSG_MOVE_FALL_RESET || info.flags.has(MovementFlags::FIXED_Z) {
            self.jump_flag_count = 0;
            self.jump_flag_time = 0;
            return false;
        }
        if !was_sent_by_session(last, session_guid) || !last.flags.has(jumping) {
            self.jump_flag_count = 0;
            self.jump_flag_time = 0;
        }
        if info.flags.has(jumping) {
            self.jump_flag_count += 1;
            if self.jump_flag_time == 0 {
                self.jump_flag_time = info.client_time;
            }
        }
        if info.fall_time == 0
            && self.jump_flag_count >= JUMP_FLAG_THRESHOLD
            && self.jump_flag_time + MIN_FALLING_TIME < info.client_time
        {
            self.jump_flag_count = 0;
            self.jump_flag_time = 0;
            return true;
        }
        if !info.flags.has(jumping) {
            self.jump_flag_count = 0;
            self.jump_flag_time = 0;
        }
        false
    }

    fn check_move_start(
        last: &MovementInfo,
        info: &MovementInfo,
        opcode: u16,
        session_guid: u32,
    ) -> bool {
        use mangos_protocol::opcode_table::opcode_id as op;
        if !was_sent_by_session(last, session_guid) {
            return false;
        }
        if opcode == op::MSG_MOVE_FALL_LAND || opcode == op::MSG_MOVE_START_SWIM {
            return false;
        }
        // Any move-ack opcodes are dispatched to the
        // ACK family in this server, never reaching
        // here; the fork exemption is thus structural.
        let pairs: [(u16, u32); 8] = [
            (op::MSG_MOVE_START_FORWARD, MovementFlags::FORWARD),
            (op::MSG_MOVE_START_BACKWARD, MovementFlags::BACKWARD),
            (op::MSG_MOVE_START_PITCH_DOWN, MovementFlags::PITCH_DOWN),
            (op::MSG_MOVE_START_PITCH_UP, MovementFlags::PITCH_UP),
            (op::MSG_MOVE_START_STRAFE_LEFT, MovementFlags::STRAFE_LEFT),
            (op::MSG_MOVE_START_STRAFE_RIGHT, MovementFlags::STRAFE_RIGHT),
            (op::MSG_MOVE_START_SWIM, MovementFlags::SWIMMING),
            (op::MSG_MOVE_START_TURN_LEFT, MovementFlags::TURN_LEFT),
        ];
        for (start_op, flag) in pairs {
            if opcode == start_op {
                if !info.flags.has(flag) {
                    return true;
                }
            } else if info.flags.has(flag) && !last.flags.has(flag) {
                return true;
            }
        }
        // Turn-right pair (table capped at 8 for the
        // swimming special-case parity with fork).
        if opcode == op::MSG_MOVE_START_TURN_RIGHT {
            if !info.flags.has(MovementFlags::TURN_RIGHT) {
                return true;
            }
        } else if info.flags.has(MovementFlags::TURN_RIGHT)
            && !last.flags.has(MovementFlags::TURN_RIGHT)
        {
            return true;
        }
        false
    }

    fn check_speed_hack(
        &mut self,
        cfg: &AnticheatConfig,
        facts: &MoveFacts,
        last: &MovementInfo,
        info: &MovementInfo,
        opcode: u16,
    ) -> u32 {
        use mangos_protocol::opcode_table::opcode_id as op;
        if opcode == op::CMSG_MOVE_KNOCK_BACK_ACK
            || opcode == op::CMSG_MOVE_SPLINE_DONE
            || self.knock_back
            || last.client_time == 0
            || facts.being_teleported
        {
            return 0;
        }
        #[allow(clippy::cast_possible_wrap)]
        let mut client_diff = info.client_time.wrapping_sub(last.client_time) as i32;
        if cfg.max_allowed_desync != 0 && client_diff > cfg.max_allowed_desync {
            client_diff = cfg.max_allowed_desync;
        }
        if cfg.speed_hack_enable {
            if let Some((ix, iy, iz)) = facts.extrapolated {
                let dx = ix - last.pos.x;
                let dy = iy - last.pos.y;
                let allowed_sq = dx * dx + dy * dy;
                let real_sq = (info.pos.x - last.pos.x).powi(2) + (info.pos.y - last.pos.y).powi(2);
                if real_sq > allowed_sq * 1.1 {
                    self.overspeed_distance += real_sq.sqrt() - allowed_sq.sqrt();
                }
                let _ = (ix, iy, iz);
            } else if !info.transport_guid.is_empty()
                && info.flags.has(MovementFlags::ON_TRANSPORT)
                && !last.transport_guid.is_empty()
                && last.flags.has(MovementFlags::ON_TRANSPORT)
            {
                let traveled = dist2d(
                    (last.transport_pos.x, last.transport_pos.y),
                    (info.transport_pos.x, info.transport_pos.y),
                );
                #[allow(clippy::cast_precision_loss)]
                let time_factor = 1000.0f32 / i32_max1(client_diff) as f32;
                if traveled > 0.0 {
                    let allowed = (facts.speeds[move_type_for(info)] / time_factor)
                        .max(facts.speeds[move_type_for(last)] / time_factor);
                    if traveled > allowed * 2.0 {
                        self.overspeed_distance += traveled - allowed;
                    }
                }
            }
        }
        if client_diff > 1000 && last.flags.has(MovementFlags::MASK_MOVING) {
            return cheat::SKIPPED_HEARTBEATS;
        }
        0
    }
}

fn i32_max1(v: i32) -> i32 {
    v.max(1)
}

/// Extrapolate `last` over `diff_ms` of client time
/// (`Unit::ExtrapolateMovement` non-spline arm; the
/// caller applies ground snapping/LOS policy — here
/// ground snap via `ground_z`, LOS unported).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    clippy::similar_names,
    clippy::many_single_char_names
)] // fork ExtrapolateMovement math
pub fn extrapolate(
    last: &MovementInfo,
    diff_ms: u32,
    speeds: &[f32; 6],
    jump_initial_speed: f32,
    mut ground_z: impl FnMut(f32, f32, f32) -> f32,
) -> Option<(f32, f32, f32)> {
    let flags = last.flags;
    if flags.has(
        MovementFlags::PITCH_UP
            | MovementFlags::PITCH_DOWN
            | MovementFlags::FALLING_FAR
            | MovementFlags::ON_TRANSPORT,
    ) || last.client_time == 0
    {
        return None;
    }
    let (mut x, mut y, mut z) = (last.pos.x, last.pos.y, last.pos.z);
    let mut o = last.pos.o;
    if flags.has(MovementFlags::ROOT) {
        return Some((x, y, z));
    }
    let speed = speeds[move_type_for(last)];
    if flags.has(MovementFlags::BACKWARD) {
        o += std::f32::consts::PI;
    } else if flags.has(MovementFlags::STRAFE_LEFT) {
        o += if flags.has(MovementFlags::FORWARD) {
            std::f32::consts::FRAC_PI_4
        } else {
            std::f32::consts::FRAC_PI_2
        };
    } else if flags.has(MovementFlags::STRAFE_RIGHT) {
        o -= if flags.has(MovementFlags::FORWARD) {
            std::f32::consts::FRAC_PI_4
        } else {
            std::f32::consts::FRAC_PI_2
        };
    }
    #[allow(clippy::cast_precision_loss)]
    let diff_s = diff_ms as f32 / 1000.0;
    if flags.has(MovementFlags::JUMPING) {
        let jump: JumpInfo = last.jump;
        #[allow(clippy::cast_precision_loss)]
        let diff_t =
            (last.client_time + diff_ms).wrapping_sub(jump.start_client_time) as f32 / 1000.0;
        x = jump.start.x;
        y = jump.start.y;
        z = jump.start.z;
        if x == 0.0 || y == 0.0 || z == 0.0 || diff_t > 10000.0 {
            return None;
        }
        x += jump.cos_angle * jump.xy_speed * diff_t;
        y += jump.sin_angle * jump.xy_speed * diff_t;
        z -= compute_fall_elevation(
            diff_t,
            flags.has(MovementFlags::SAFE_FALL),
            -jump_initial_speed,
        );
    } else if flags.has(MovementFlags::TURN_LEFT | MovementFlags::TURN_RIGHT)
        && flags.has(MovementFlags::MASK_MOVING)
    {
        let turn_rate = speeds[5];
        let mut t = 0.75 * turn_rate * diff_s;
        let r = 1.295 * speed / std::f32::consts::PI * last.swim_pitch.cos();
        z += diff_s * speed * last.swim_pitch.sin();
        if flags.has(MovementFlags::TURN_LEFT) {
            x += r * (o + std::f32::consts::FRAC_PI_2).cos();
            y += r * (o + std::f32::consts::FRAC_PI_2).sin();
            t -= std::f32::consts::FRAC_PI_2;
        } else {
            x += r * (o - std::f32::consts::FRAC_PI_2).cos();
            y += r * (o - std::f32::consts::FRAC_PI_2).sin();
            t = -t + std::f32::consts::FRAC_PI_2;
        }
        x += r * (o + t).cos();
        y += r * (o + t).sin();
    } else if flags.has(MovementFlags::MASK_MOVING) {
        let dist = speed * diff_s;
        x += dist * o.cos() * last.swim_pitch.cos();
        y += dist * o.sin() * last.swim_pitch.cos();
        z += dist * last.swim_pitch.sin();
    } else {
        return Some((x, y, z));
    }
    if !mangos_movement::movement_info::is_valid_map_coord(x, y, z, o) {
        return None;
    }
    if !flags.has(MovementFlags::JUMPING | MovementFlags::FALLING_FAR | MovementFlags::SWIMMING) {
        z = ground_z(x, y, z);
    }
    Some((x, y, z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mangos_config::Config;
    use mangos_movement::movement_info::Position;
    use mangos_protocol::opcode_table::opcode_id as op;

    fn parse_cfg(text: &str) -> Config {
        Config::parse(text.as_bytes())
    }

    fn default_cfg() -> AnticheatConfig {
        AnticheatConfig::from_config(&parse_cfg("RealmID = 1\nAnticheat.Enable = 1\n"))
    }

    fn total(ac: &MovementAnticheat, bit: u32) -> u32 {
        ac.total_counts[bit.trailing_zeros() as usize]
    }

    fn benign_facts() -> MoveFacts {
        MoveFacts {
            security: 0,
            server_pos: (700.0, 0.0, 0.0),
            speeds: [7.0; 6],
            speed_rates: [1.0; 6],
            pending_root: false,
            pending_water_walk: false,
            pending_feather_fall: false,
            pending_hover: false,
            rooted_or_stunned: false,
            has_water_walk_aura: false,
            has_ghost_aura: false,
            has_feather_fall_aura: false,
            has_hover_aura: false,
            on_transport_server: false,
            being_teleported: false,
            launched: false,
            spline_finalized: true,
            in_transport_area: false,
            claimed_transport_ok: false,
            extrapolated: None,
            map_id: 30,
            bg_wait_join: true,
            team_alliance: true,
        }
    }

    fn info_at(x: f32, y: f32, z: f32, flags: u32) -> MovementInfo {
        MovementInfo {
            flags: MovementFlags(flags),
            server_time: 2000,
            client_time: 2000,
            pos: Position { x, y, z, o: 0.0 },
            source_session_guid: 7,
            ..MovementInfo::default()
        }
    }

    #[test]
    fn teleport_penalty_carries_ban_bit() {
        let cfg = default_cfg();
        let row = cfg.cheat_cfg(cheat::TELEPORT);
        assert!(row.enable);
        assert_eq!(row.threshold_total, 3);
        assert!(row.penalty & ACTION_BAN_ACCOUNT != 0);
        // Ban degrades to a disconnect for players.
        assert_eq!(enforcement_for(row.penalty, 0), Enforcement::Disconnect);
    }

    #[test]
    fn log_only_penalties_never_disconnect() {
        let cfg = default_cfg();
        for bit in [
            cheat::PVE_FLYHACK,
            cheat::FORBIDDEN_AREA,
            cheat::BOTTING,
            cheat::SELF_ROOT,
            cheat::FAKE_TRANSPORT,
        ] {
            let row = cfg.cheat_cfg(bit);
            assert!(row.enable, "bit {bit:#x} enabled");
            assert_eq!(
                row.penalty & (ACTION_KICK | ACTION_BAN_ACCOUNT | ACTION_BAN_IP_ACCOUNT),
                0,
                "bit {bit:#x} log-only"
            );
            assert_eq!(enforcement_for(row.penalty, 0), Enforcement::LogOnly);
        }
        // Fork thresholds (`World.cpp:1133-1211`).
        assert_eq!(cfg.cheat_cfg(cheat::PVE_FLYHACK).threshold_total, 40);
        assert_eq!(cfg.cheat_cfg(cheat::FORBIDDEN_AREA).threshold_tick, 1);
    }

    #[test]
    fn pending_ack_and_explore_penalties_kick() {
        let cfg = default_cfg();
        assert_eq!(cfg.cheat_cfg(cheat::PENDING_ACK_DELAY).threshold_total, 3);
        assert_eq!(cfg.cheat_cfg(cheat::EXPLORE).threshold_total, 100);
        assert_eq!(cfg.cheat_cfg(cheat::EXPLORE_HIGH_LEVEL).threshold_total, 50);
        for bit in [
            cheat::PENDING_ACK_DELAY,
            cheat::EXPLORE,
            cheat::EXPLORE_HIGH_LEVEL,
        ] {
            let row = cfg.cheat_cfg(bit);
            assert!(row.penalty & ACTION_KICK != 0, "bit {bit:#x} kicks");
            assert_eq!(enforcement_for(row.penalty, 0), Enforcement::Disconnect);
        }
    }

    #[test]
    fn enforcement_gates_on_player_security() {
        // Fork `ProcessAnticheatAction` only kicks/bans
        // `SEC_PLAYER` (`WorldSession.cpp:1099-1116`).
        assert_eq!(
            enforcement_for(ACTION_LOG | ACTION_REPORT_GMS | ACTION_KICK, 0),
            Enforcement::Disconnect
        );
        assert_eq!(
            enforcement_for(ACTION_LOG | ACTION_REPORT_GMS | ACTION_KICK, 1),
            Enforcement::LogOnly
        );
        assert_eq!(
            enforcement_for(ACTION_LOG | ACTION_REPORT_GMS | ACTION_BAN_ACCOUNT, 1),
            Enforcement::LogOnly
        );
        assert_eq!(
            enforcement_for(ACTION_LOG | ACTION_REPORT_GMS, 0),
            Enforcement::LogOnly
        );
        assert_eq!(enforcement_for(0, 0), Enforcement::LogOnly);
    }

    #[test]
    fn botting_config_defaults_match_fork() {
        let cfg = default_cfg();
        assert_eq!(cfg.botting_period_ms, 300_000);
        assert_eq!(cfg.botting_min_packets, 160);
        assert_eq!(cfg.botting_min_turns_mouse, 20);
        assert_eq!(cfg.botting_min_turns_keyboard, 80);
        assert_eq!(cfg.botting_min_turns_abnormal, 5);
    }

    #[test]
    fn explore_plain_and_high_level() {
        let cfg = default_cfg();
        let mut ac = MovementAnticheat::default();
        // Level 10 in a level-30 area: both arms.
        ac.on_explore(&cfg, 0, 10, 30);
        assert_eq!(total(&ac, cheat::EXPLORE), 1);
        assert_eq!(total(&ac, cheat::EXPLORE_HIGH_LEVEL), 1);
        // Level 60 in the same area: plain only.
        ac.on_explore(&cfg, 0, 60, 30);
        assert_eq!(total(&ac, cheat::EXPLORE), 2);
        assert_eq!(total(&ac, cheat::EXPLORE_HIGH_LEVEL), 1);
    }

    #[test]
    fn explore_gates_on_security_and_enable() {
        let cfg = default_cfg();
        let mut ac = MovementAnticheat::default();
        ac.on_explore(&cfg, 1, 10, 30);
        assert_eq!(total(&ac, cheat::EXPLORE), 0);
        assert_eq!(total(&ac, cheat::EXPLORE_HIGH_LEVEL), 0);
        let off = AnticheatConfig::from_config(&parse_cfg(
            "RealmID = 1\nAnticheat.Enable = 1\nAnticheat.ExploreArea.Enable = 0\n",
        ));
        ac.on_explore(&off, 0, 10, 30);
        assert_eq!(total(&ac, cheat::EXPLORE), 0);
        assert_eq!(total(&ac, cheat::EXPLORE_HIGH_LEVEL), 1);
    }

    #[test]
    fn unreachable_stores_and_gates_security() {
        let cfg = default_cfg();
        let mut ac = MovementAnticheat::default();
        ac.on_unreachable(&cfg, 0);
        assert_eq!(total(&ac, cheat::PVE_FLYHACK), 1);
        ac.on_unreachable(&cfg, 1);
        assert_eq!(total(&ac, cheat::PVE_FLYHACK), 1);
    }

    #[test]
    fn forbidden_area_triggers() {
        let cfg = default_cfg();
        let facts = benign_facts();
        // Alterac Valley alliance inside the start area.
        assert!(MovementAnticheat::check_forbidden_area(
            &cfg,
            &facts,
            &info_at(700.0, 0.0, 0.0, 0)
        ));
        // Horde side of the same map is fine for alliance.
        assert!(!MovementAnticheat::check_forbidden_area(
            &cfg,
            &facts,
            &info_at(800.0, 0.0, 0.0, 0)
        ));
        // Battleground already started: no trigger.
        let mut started = benign_facts();
        started.bg_wait_join = false;
        assert!(!MovementAnticheat::check_forbidden_area(
            &cfg,
            &started,
            &info_at(700.0, 0.0, 0.0, 0)
        ));
        // Warsong height arm fires without fall flags.
        let mut wsg = benign_facts();
        wsg.map_id = 489;
        wsg.bg_wait_join = false;
        assert!(MovementAnticheat::check_forbidden_area(
            &cfg,
            &wsg,
            &info_at(1000.0, 1000.0, 400.0, 0)
        ));
        // Falling through the same height is legitimate.
        assert!(!MovementAnticheat::check_forbidden_area(
            &cfg,
            &wsg,
            &info_at(1000.0, 1000.0, 400.0, MovementFlags::FALLING_FAR)
        ));
        // Non-battleground map never triggers.
        let mut azeroth = benign_facts();
        azeroth.map_id = 0;
        assert!(!MovementAnticheat::check_forbidden_area(
            &cfg,
            &azeroth,
            &info_at(700.0, 0.0, 0.0, 0)
        ));
        // Disabled flag never triggers.
        let off = AnticheatConfig::from_config(&parse_cfg("Anticheat.ForbiddenArea.Enable = 0\n"));
        assert!(!MovementAnticheat::check_forbidden_area(
            &off,
            &facts,
            &info_at(700.0, 0.0, 0.0, 0)
        ));
    }

    #[test]
    fn botting_feed_counts_turns_and_resets() {
        let cfg = default_cfg();
        let mut ac = MovementAnticheat::default();
        // No stored movement yet: skipped.
        ac.check_botting(&cfg, 0, op::MSG_MOVE_SET_FACING, false, 1.0, 0.0, 0);
        assert_eq!(ac.botting_packets, 0);
        // Mouse turns count. The first same-type turn is
        // consumed establishing the turn latch (fork
        // `CheckBotting`: `TURN_NONE != TURN_MOUSE` with
        // a nonzero total resets before latching).
        for _ in 0..3 {
            ac.check_botting(&cfg, 0, op::MSG_MOVE_SET_FACING, false, 1.0, 0.0, 1000);
        }
        assert_eq!(total(&ac, cheat::BOTTING), 2);
        assert_eq!(ac.botting_packets, 2);
        // Strafing resets (bots don't strafe).
        ac.check_botting(
            &cfg,
            0,
            op::MSG_MOVE_START_STRAFE_LEFT,
            false,
            0.0,
            0.0,
            1000,
        );
        assert_eq!(total(&ac, cheat::BOTTING), 0);
        assert_eq!(ac.botting_packets, 0);
        // Backward jumps reset.
        ac.check_botting(&cfg, 0, op::MSG_MOVE_SET_FACING, false, 1.0, 0.0, 1000);
        ac.check_botting(&cfg, 0, op::MSG_MOVE_JUMP, true, 0.0, 0.0, 1000);
        assert_eq!(total(&ac, cheat::BOTTING), 0);
        // Plain heartbeats are packets, not turns.
        ac.check_botting(&cfg, 0, op::MSG_MOVE_HEARTBEAT, false, 0.0, 0.0, 1000);
        assert_eq!(total(&ac, cheat::BOTTING), 0);
        assert_eq!(ac.botting_packets, 1);
    }

    #[test]
    fn botting_finalize_fires_after_period() {
        let mut cfg = default_cfg();
        cfg.botting_period_ms = 300_000;
        cfg.botting_min_packets = 160;
        let mut ac = MovementAnticheat::default();
        // 21 feeds net 20 counted turns (first feed is
        // consumed by the turn latch, see above).
        for _ in 0..21 {
            ac.check_botting(&cfg, 0, op::MSG_MOVE_SET_FACING, false, 1.0, 0.0, 1000);
        }
        for _ in 0..140 {
            ac.check_botting(&cfg, 0, op::MSG_MOVE_HEARTBEAT, false, 0.0, 0.0, 1000);
        }
        // Period not elapsed: no action, stats kept.
        let (action, reason, _, _) = ac.finalize(&cfg);
        assert_eq!(action, 0);
        assert!(reason.is_empty());
        // Period elapsed: mouse arm (20 >= 20) with
        // enough packets (160) and no AFK skew fires.
        ac.botting_elapsed_ms = 300_000;
        let (action, reason, _, _) = ac.finalize(&cfg);
        assert_eq!(action, ACTION_LOG | ACTION_REPORT_GMS);
        assert!(reason.contains("Botting(Total:20)"), "{reason}");
        // Stats reset by the period arm.
        assert_eq!(total(&ac, cheat::BOTTING), 0);
        assert_eq!(ac.botting_packets, 0);
    }

    #[test]
    fn position_tests_forbidden_area_integration() {
        let cfg = default_cfg();
        let facts = benign_facts();
        let mut ac = MovementAnticheat::default();
        let last = info_at(700.0, 0.0, 0.0, 0);
        let info = info_at(700.0, 0.0, 0.0, 0);
        let (verdict, cheats) =
            ac.position_tests(&cfg, &facts, &last, &info, op::MSG_MOVE_HEARTBEAT, 7);
        assert!(matches!(verdict, MoveVerdict::Accept));
        assert_eq!(cheats, cheat::FORBIDDEN_AREA);
        // Same packet on a non-battleground map is clean.
        let mut azeroth = benign_facts();
        azeroth.map_id = 0;
        azeroth.server_pos = (100.0, 0.0, 0.0);
        let last = info_at(100.0, 0.0, 0.0, 0);
        let info = info_at(100.0, 0.0, 0.0, 0);
        let (_, cheats) =
            ac.position_tests(&cfg, &azeroth, &last, &info, op::MSG_MOVE_HEARTBEAT, 7);
        assert_eq!(cheats, 0);
    }
}
