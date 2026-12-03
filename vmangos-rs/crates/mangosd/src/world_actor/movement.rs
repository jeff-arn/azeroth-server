//! Movement + movement-ACK packet handlers
//! (`MovementHandler.cpp`; S-57B). Behavior-neutral S-57B
//! move from `world_actor.rs`: `impl World` blocks, same
//! owner; dispatch order unchanged. Anticheat verdict
//! and sanction logic stays with its owner (this seam
//! moves the call, not the policy).

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// `HandleMovementOpcodes` relay half: parse with the
    /// player's seeded movement info (jump latch), forward
    /// to the map. Anticheat/ack opcodes are Slice 4.
    #[allow(clippy::too_many_lines)] // one HandleMovementOpcodes port
    pub(super) fn on_movement_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        use crate::anticheat::{MoveFacts, MoveVerdict};
        use mangos_entities::unit::{
            MOVEMENT_CHANGE_FEATHER_FALL, MOVEMENT_CHANGE_ROOT, MOVEMENT_CHANGE_SET_HOVER,
            MOVEMENT_CHANGE_WATER_WALK,
        };
        use mangos_movement::movement_info::MovementFlags;
        use mangos_spells::defines::aura as aura_type;

        let opcode = packet.opcode();
        let server_ms = self.server_ms();
        {
            let Some(entry) = self.sessions.get_mut(&id) else {
                return;
            };
            let Some(guid_low) = entry.player_guid else {
                return;
            };
            let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low);
            if opcode == opcode_id::CMSG_SET_ACTIVE_MOVER {
                // `HandleSetActiveMoverOpcode`: the only
                // mover in this slice is the player (no
                // possession runtime), so a non-empty
                // mismatch logs and snaps back to self.
                // Fork `recvData >> guid` reads a raw u64
                // (`ObjectGuid.cpp:176-182`), not a packed
                // GUID; the packed parse turned real-client
                // guid 1 into empty and froze movement.
                let Some(mover) = packet.body().get(..8).map(|b| {
                    ObjectGuid::from_wire_raw(u64::from_le_bytes(b.try_into().expect("8 bytes")))
                }) else {
                    self.bad_packet(id, opcode);
                    return;
                };
                if !mover.is_empty() && mover != guid {
                    self.log.out(
                        Level::Error,
                        &format!(
                            "HandleSetActiveMover: Incorrect mover guid {mover:?}, should be {guid:?}"
                        ),
                    );
                    entry.client_mover_guid = Some(guid);
                    return;
                }
                entry.client_mover_guid = (!mover.is_empty()).then_some(mover);
                return;
            }
            // Reject window + confirmed-mover gate
            // (`HandleMovementOpcodes` head). Packet
            // time is the actor server-ms at intake.
            if server_ms <= entry.move_reject_until_ms {
                return;
            }
            if entry.client_mover_guid != Some(guid) {
                return;
            }
            let Some(&map_key) = self.player_map.get(&guid_low) else {
                return;
            };
            let security = u32::from(entry.auth.security);
            let latency = entry.latency;
            let account_id = entry.account_id;
            let being_teleported = self.pending_teleports.contains_key(&id);
            let Some(map) = self.maps.get_mut(&map_key) else {
                return;
            };
            // Extract unit facts, then release the
            // player borrow for map-level queries.
            let Some(unit_facts) = map.player_mut(guid).map(|player| {
                (
                    player.unit.pending_spline_done || !player.unit.spline.finalized(),
                    player.unit.world.movement_info,
                    player.unit.world.position(),
                    player.unit.speeds(),
                    player.unit.speed_rate,
                    player
                        .unit
                        .has_pending_movement_change(Some(MOVEMENT_CHANGE_ROOT)),
                    player
                        .unit
                        .has_pending_movement_change(Some(MOVEMENT_CHANGE_WATER_WALK)),
                    player
                        .unit
                        .has_pending_movement_change(Some(MOVEMENT_CHANGE_FEATHER_FALL)),
                    player
                        .unit
                        .has_pending_movement_change(Some(MOVEMENT_CHANGE_SET_HOVER)),
                )
            }) else {
                return;
            };
            let (
                spline_blocked,
                last,
                server_pos,
                speeds,
                speed_rates,
                pending_root,
                pending_water_walk,
                pending_feather_fall,
                pending_hover,
            ) = unit_facts;
            // Server is moving the unit: client movement is
            // dropped until the spline completes
            // (`HasPendingSplineDone` / not-finalized gates).
            if spline_blocked {
                return;
            }
            let mut info: MovementInfo = last;
            let mut reader = packet.reader();
            if info.read(&mut reader, server_ms).is_err() {
                self.bad_packet(id, opcode);
                return;
            }
            if !info.verify() {
                return;
            }
            info.source_session_guid = account_id;
            if self.config.anticheat.enabled {
                let cfg = &self.config.anticheat;
                let holders = map.aura_holders(guid);
                let has_aura = |t: u32| {
                    holders
                        .iter()
                        .any(|h| h.effects.iter().flatten().any(|e| e.aura_type == t))
                };
                #[allow(clippy::cast_possible_wrap)]
                let client_diff = info.client_time.wrapping_sub(last.client_time) as i32;
                let extrapolated = if client_diff >= 0 {
                    #[allow(clippy::cast_sign_loss)]
                    crate::anticheat::extrapolate(
                        &last,
                        client_diff as u32,
                        &speeds,
                        entry.anticheat.jump_initial_speed,
                        |x, y, z| map.ground_z(x, y, z),
                    )
                } else {
                    None
                };
                let (zone, area) = map.zone_area_at(server_pos);
                // Forbidden-area BG state (`CheckForbiddenArea`
                // + `GetBattleGround` + `STATUS_WAIT_JOIN`):
                // the BG arms only apply while the mover is
                // in a starting battleground.
                let (bg_wait_join, team_alliance) = map.bg.as_ref().map_or((false, false), |bg| {
                    let in_wait_join = bg.status == mangos_map::battlegrounds::bg_status::WAIT_JOIN;
                    match bg.players.get(&guid) {
                        Some(member) if in_wait_join => {
                            (true, member.team == mangos_entities::unit::Team::Alliance)
                        }
                        _ => (false, false),
                    }
                });
                let facts = MoveFacts {
                    security,
                    server_pos: (server_pos.x, server_pos.y, server_pos.z),
                    speeds,
                    speed_rates,
                    pending_root,
                    pending_water_walk,
                    pending_feather_fall,
                    pending_hover,
                    rooted_or_stunned: has_aura(aura_type::MOD_ROOT)
                        || has_aura(aura_type::MOD_STUN),
                    has_water_walk_aura: has_aura(aura_type::WATER_WALK),
                    has_ghost_aura: has_aura(aura_type::GHOST),
                    has_feather_fall_aura: has_aura(aura_type::FEATHER_FALL),
                    has_hover_aura: has_aura(aura_type::HOVER),
                    on_transport_server: !last.transport_guid.is_empty(),
                    being_teleported,
                    launched: entry.anticheat.launched,
                    spline_finalized: true,
                    in_transport_area: (zone == 1497 && area == 1497)
                        || zone == 2257
                        || (zone == 400 && area == 485),
                    claimed_transport_ok: map.claimed_transport_ok(info.transport_guid, server_pos),
                    extrapolated,
                    map_id: map_key.map_id,
                    bg_wait_join,
                    team_alliance,
                };
                let (verdict, remove_flags) = entry
                    .anticheat
                    .flag_tests(cfg, &facts, &last, &mut info, opcode);
                let verdict = match verdict {
                    MoveVerdict::Reject => Some(remove_flags),
                    MoveVerdict::Accept => {
                        let (v, _) = entry
                            .anticheat
                            .position_tests(cfg, &facts, &last, &info, opcode, account_id);
                        match v {
                            MoveVerdict::Reject => Some(MovementFlags::MASK_XZ),
                            MoveVerdict::Accept => None,
                        }
                    }
                };
                // Botting turn-pattern feed (`CheckBotting`
                // runs on every position packet in the fork,
                // before the reject decision).
                entry.anticheat.check_botting(
                    cfg,
                    security,
                    opcode,
                    info.flags.has(MovementFlags::BACKWARD),
                    info.pos.o,
                    last.pos.o,
                    last.client_time,
                );
                if let Some(mask) = verdict {
                    entry.move_reject_until_ms = server_ms + 100 + latency.min(1000);
                    if let Some(map) = self.maps.get_mut(&map_key) {
                        map.send_forced_heartbeat(guid, mask);
                    }
                    self.drain_map_events();
                    return;
                }
                // Jump initial speed latch (post-test in fork).
                match opcode {
                    opcode_id::MSG_MOVE_JUMP => {
                        entry.anticheat.jump_initial_speed = 7.957_973_3;
                    }
                    opcode_id::MSG_MOVE_FALL_LAND => {
                        entry.anticheat.jump_initial_speed = -9.645;
                    }
                    _ => {}
                }
                // Fall-end opcodes clear the launched
                // state (`MovementHandler.cpp:341`).
                if opcode == opcode_id::MSG_MOVE_FALL_LAND
                    || opcode == opcode_id::MSG_MOVE_START_SWIM
                {
                    entry.anticheat.launched = false;
                }
            }
            map.apply_movement(guid, opcode, info, &self.deps.respawn_times);
        }
        self.drain_map_events();
    }

    /// The movement ACK family (`MovementHandler.cpp`):
    /// force-speed, flag-toggle, root, spline-done,
    /// knockback, teleport. Common shape at 1.12.1: raw
    /// u64 mover GUID, movement counter, seeded
    /// `MovementInfo`, then the change payload. Pending
    /// changes must match exactly (counter + type +
    /// value) or the packet is dropped (C++ also feeds
    /// the anticheat wrong-ack counter — no anticheat
    /// yet, recorded). Teleport has no sender yet, so
    /// its pending queue is always empty and packets
    /// drop; knockback landed in Tier 1 Slice 6.
    #[allow(clippy::too_many_lines)] // one handler family, mirrors MovementHandler.cpp
    pub(super) fn on_movement_ack(&mut self, id: SessionId, packet: &WorldPacket, kind: AckKind) {
        use mangos_entities::unit::{
            BASE_MOVE_SPEED, MOVEMENT_CHANGE_FEATHER_FALL, MOVEMENT_CHANGE_ROOT,
            MOVEMENT_CHANGE_SET_HOVER, MOVEMENT_CHANGE_WATER_WALK,
        };
        use mangos_movement::movement_info::MovementFlags;
        use mangos_protocol::opcode_table::opcode_id as op;

        let Some(entry) = self.sessions.get(&id) else {
            return;
        };
        let Some(guid_low) = entry.player_guid else {
            return;
        };
        let Some(&map_key) = self.player_map.get(&guid_low) else {
            return;
        };
        let guid = ObjectGuid::with_entry(mangos_guid::HighGuid::PLAYER, 0, guid_low);
        let server_ms = self.server_ms();
        let Some(map) = self.maps.get_mut(&map_key) else {
            return;
        };
        let opcode = packet.opcode();
        let mut reader = packet.reader();

        // Spline-done has no GUID/counter prefix.
        if kind == AckKind::SplineDone {
            let Some(player) = map.player_mut(guid) else {
                return;
            };
            let mut info: MovementInfo = player.unit.world.movement_info;
            let parsed = info
                .read(&mut reader, server_ms)
                .and_then(|()| reader.read_u32_le())
                .and_then(|spline_id| reader.read_f32_le().map(|_| spline_id));
            let Ok(spline_id) = parsed else {
                self.bad_packet(id, opcode);
                return;
            };
            if player.unit.spline.id() != spline_id || !player.unit.pending_spline_done {
                return;
            }
            player.unit.pending_spline_done = false;
            map.relocate_from_client(guid, info, &self.deps.respawn_times);
            self.drain_map_events();
            return;
        }

        let Some(player) = map.player_mut(guid) else {
            return;
        };
        let mut info: MovementInfo = player.unit.world.movement_info;
        let parsed: Result<(ObjectGuid, u32, f32, bool), mangos_protocol::buffer::ReadError> =
            (|| {
                let raw = reader.read_u64_le()?;
                let counter = reader.read_u32_le()?;
                let mover = ObjectGuid::from_wire_raw(raw);
                if kind == AckKind::Teleport {
                    // guid, counter, time — no MovementInfo.
                    let _time = reader.read_u32_le()?;
                    return Ok((mover, counter, 0.0f32, false));
                }
                info.read(&mut reader, server_ms)?;
                let (value, apply) = match kind {
                    AckKind::Speed => (reader.read_f32_le()?, false),
                    AckKind::FlagToggle => (0.0, reader.read_u32_le()? != 0),
                    _ => (0.0, false),
                };
                Ok((mover, counter, value, apply))
            })();
        let Ok((mover, counter, value, apply)) = parsed else {
            self.bad_packet(id, opcode);
            return;
        };
        // GetMoverFromGuid: only the session's own player
        // is a mover in this slice (no possession).
        if mover != guid {
            return;
        }

        let security = self
            .sessions
            .get(&id)
            .map_or(0, |e| u32::from(e.auth.security));
        let wrong_ack = |log: &Log, what: &str| {
            log.out(
                Level::Error,
                &format!("{what}: unexpected ack opcode {opcode} counter {counter}"),
            );
        };
        match kind {
            AckKind::Speed => {
                let move_type = match opcode {
                    op::CMSG_FORCE_WALK_SPEED_CHANGE_ACK => 0,
                    op::CMSG_FORCE_RUN_SPEED_CHANGE_ACK => 1,
                    op::CMSG_FORCE_RUN_BACK_SPEED_CHANGE_ACK => 2,
                    op::CMSG_FORCE_SWIM_SPEED_CHANGE_ACK => 3,
                    op::CMSG_FORCE_SWIM_BACK_SPEED_CHANGE_ACK => 4,
                    op::CMSG_FORCE_TURN_RATE_CHANGE_ACK => 5,
                    _ => return,
                };
                let Some(player) = map.player_mut(guid) else {
                    return;
                };
                if !player
                    .unit
                    .find_pending_speed_change(value, counter, move_type)
                {
                    wrong_ack(&self.log, "HandleForceSpeedChangeAck");
                    if let Some(e) = self.sessions.get_mut(&id) {
                        e.anticheat
                            .on_wrong_ack_data(&self.config.anticheat, security);
                    }
                    return;
                }
                // Speed applies before relocation.
                map.set_speed_rate_real(guid, move_type, value / BASE_MOVE_SPEED[move_type]);
                map.relocate_from_client(guid, info, &self.deps.respawn_times);
                map.send_speed_change_to_observers(guid, move_type, value);
            }
            AckKind::FlagToggle => {
                let (change_type, flag) = match opcode {
                    op::CMSG_MOVE_WATER_WALK_ACK => {
                        (MOVEMENT_CHANGE_WATER_WALK, MovementFlags::WATER_WALKING)
                    }
                    op::CMSG_MOVE_HOVER_ACK => (MOVEMENT_CHANGE_SET_HOVER, MovementFlags::HOVER),
                    op::CMSG_MOVE_FEATHER_FALL_ACK => {
                        (MOVEMENT_CHANGE_FEATHER_FALL, MovementFlags::SAFE_FALL)
                    }
                    _ => return,
                };
                let Some(player) = map.player_mut(guid) else {
                    return;
                };
                if !player
                    .unit
                    .find_pending_flag_change(change_type, counter, apply)
                {
                    wrong_ack(&self.log, "HandleMovementFlagChangeToggleAck");
                    if let Some(e) = self.sessions.get_mut(&id) {
                        e.anticheat
                            .on_wrong_ack_data(&self.config.anticheat, security);
                    }
                    return;
                }
                map.relocate_from_client(guid, info, &self.deps.respawn_times);
                map.set_movement_flag_real(guid, flag, apply);
                map.send_flag_change_to_observers(guid, flag, apply);
            }
            AckKind::Root => {
                let apply = opcode == op::CMSG_FORCE_MOVE_ROOT_ACK;
                let Some(player) = map.player_mut(guid) else {
                    return;
                };
                if !player
                    .unit
                    .find_pending_flag_change(MOVEMENT_CHANGE_ROOT, counter, apply)
                {
                    wrong_ack(&self.log, "HandleMoveRootAck");
                    if let Some(e) = self.sessions.get_mut(&id) {
                        e.anticheat
                            .on_wrong_ack_data(&self.config.anticheat, security);
                    }
                    return;
                }
                // 1.14-client root-on-landing workaround
                // (kick when the ack lacks ROOT and the
                // unit is not falling) is anticheat-side;
                // recorded as not reproduced.
                map.relocate_from_client(guid, info, &self.deps.respawn_times);
                map.set_movement_flag_real(guid, MovementFlags::ROOT, apply);
                map.send_flag_change_to_observers(guid, MovementFlags::ROOT, apply);
            }
            AckKind::KnockBack => {
                // `HandleMoveKnockBackAck`: pending
                // match on counter + jump fields, then
                // relocate and echo to observers. The
                // fork's flag/position anticheat tests
                // on the ack itself follow the sibling
                // arms' precedent (not run here).
                let (matched, spline_done) = {
                    let Some(player) = map.player_mut(guid) else {
                        return;
                    };
                    (
                        player
                            .unit
                            .find_pending_knockback_change(&info.jump, counter),
                        player.unit.pending_spline_done,
                    )
                };
                if !matched {
                    wrong_ack(&self.log, "HandleMoveKnockBackAck");
                    if let Some(e) = self.sessions.get_mut(&id) {
                        e.anticheat
                            .on_wrong_ack_data(&self.config.anticheat, security);
                    }
                    return;
                }
                if spline_done || self.pending_teleports.contains_key(&id) {
                    return;
                }
                map.relocate_from_client(guid, info, &self.deps.respawn_times);
                map.send_knock_back_to_observers(guid);
            }
            AckKind::Teleport => {
                // `HandleMoveTeleportAckOpcode`: consume the
                // pending teleport change pushed by
                // `teleport_player_in_map` and clear the
                // spline-done hold (`SetSplineDonePending
                // (false)` + `ExecuteTeleportNear`; the Rust
                // near teleport relocates and broadcasts at
                // send time, so the ack carries no movement
                // info to relocate from). A counter with no
                // pending entry is a fork log line only — no
                // anticheat strike in the fork handler.
                let Some(player) = map.player_mut(guid) else {
                    return;
                };
                if !player.unit.find_pending_teleport_change(counter) {
                    wrong_ack(&self.log, "HandleMoveTeleportAck");
                    return;
                }
                player.unit.pending_spline_done = false;
            }
            AckKind::SplineDone => unreachable!("handled above"),
        }
        self.drain_map_events();
    }
}
