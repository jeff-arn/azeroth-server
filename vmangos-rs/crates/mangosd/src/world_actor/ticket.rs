//! GM-ticket + survey handlers (`GMTicketHandler.cpp`; S-57A).
//! Behavior-neutral S-57A move from `world_actor.rs`: `impl World`
//! blocks, same owner; dispatch order unchanged.

#[allow(clippy::wildcard_imports)]
use super::*;

impl World {
    /// Ticket opcodes (`Handlers/GMTicketHandler.cpp`).
    /// `CMSG_GMTICKETSYSTEM_TOGGLE` and
    /// `CMSG_GM_UPDATE_TICKET_STATUS` are fork
    /// `Handle_NULL` no-ops and stay unrouted.
    pub(super) fn on_ticket_packet(&mut self, id: SessionId, packet: &WorldPacket) {
        let Some(actor_low) = self.actor_low(id) else {
            return;
        };
        match packet.opcode() {
            opcode_id::CMSG_GMTICKET_CREATE => self.on_ticket_create(id, actor_low, packet),
            opcode_id::CMSG_GMTICKET_UPDATETEXT => {
                self.on_ticket_updatetext(id, actor_low, packet);
            }
            opcode_id::CMSG_GMTICKET_GETTICKET => self.on_ticket_getticket(id, actor_low),
            opcode_id::CMSG_GMTICKET_DELETETICKET => self.on_ticket_deleteticket(id, actor_low),
            opcode_id::CMSG_GMTICKET_SYSTEMSTATUS => self.on_ticket_systemstatus(id),
            opcode_id::CMSG_GMSURVEY_SUBMIT => self.on_survey_submit(actor_low, packet),
            _ => {}
        }
    }

    /// Applies one ticket persistence intent.
    fn apply_ticket_write(&mut self, write: TicketWrite) {
        if let Err(e) = self.deps.ticket.apply_ticket_write(write) {
            self.log
                .out(Level::Error, &format!("ticket write failed: {e}"));
        }
    }

    /// Online name + level for the actor (`GetName`
    /// / `GetLevel`).
    fn actor_name_level(&self, actor_low: u32) -> Option<(String, u32)> {
        let map = self.maps.get(self.player_map.get(&actor_low)?)?;
        let player = map.player(player_guid(actor_low))?;
        Some((player.unit.world.name.clone(), player.unit.level()))
    }

    /// `World::SendGMTicketText`: system text to every
    /// in-world session whose account accepts tickets
    /// (`IsAcceptTickets`: security at least GAMEMASTER
    /// plus `PLAYER_EXTRA_GM_ACCEPT_TICKETS`).
    fn send_gm_ticket_lang(&mut self, lang_id: i32, args: &[&str]) {
        let recipients: Vec<(SessionId, u8)> = self
            .sessions
            .iter()
            .filter_map(|(id, entry)| {
                if entry.auth.security < crate::security::GAMEMASTER {
                    return None;
                }
                let low = entry.player_guid?;
                let map = self.maps.get(self.player_map.get(&low)?)?;
                let player = map.player(player_guid(low))?;
                if player.extra_flags & 0x0002 == 0 {
                    return None;
                }
                Some((*id, entry.auth.locale))
            })
            .collect();
        for (id, locale) in recipients {
            let text = self.strings.get(lang_id).map_or(String::new(), |entry| {
                crate::ticket::format_lang(entry.text(locale), args)
            });
            self.send_sys_text(id, &text);
        }
    }

    /// `HandleGMTicketGetTicketOpcode`. The fork's
    /// leading `SendQueryTimeResponse` clock sync has
    /// no Rust counterpart (the standalone
    /// `CMSG_QUERY_TIME` path, if any, owns clock
    /// sync), so the get-ticket reply stands alone.
    fn on_ticket_getticket(&mut self, id: SessionId, actor_low: u32) {
        use crate::ticket::{build_getticket_reply, lang};
        let now = unix_now();
        let ticket = self.tickets.by_player(actor_low).cloned();
        let oldest_age = self.tickets.oldest_open().map_or(0.0, |oldest| {
            crate::ticket::age_days(now, oldest.last_modified_time)
        });
        let change_age = crate::ticket::age_days(now, self.tickets.last_change_secs());
        let body = build_getticket_reply(ticket.as_ref(), oldest_age, change_age, now);
        let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_GETTICKET);
        reply.body_mut().extend_from_slice(&body);
        self.reply_packet(id, reply);
        if ticket.is_some_and(|ticket| ticket.completed) {
            self.send_sys_lang(id, lang::YOUR_TICKET_RESPONDED);
        }
    }

    /// `HandleGMTicketUpdateTextOpcode`.
    fn on_ticket_updatetext(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::ticket::{build_create_reply, lang, parse_updatetext_request, response};
        let Some((ticket_type, text)) = parse_updatetext_request(packet.body()) else {
            return;
        };
        let mut outcome = response::UPDATE_ERROR;
        if let Some(ticket_id) = self.tickets.by_player(actor_low).map(|ticket| ticket.id) {
            let completed = self
                .tickets
                .by_id(ticket_id)
                .is_some_and(|ticket| ticket.completed);
            if completed {
                self.send_sys_lang(id, lang::GMTICKET_READONLY);
                let now = unix_now();
                let ticket = self.tickets.by_id(ticket_id).cloned();
                let oldest_age = self.tickets.oldest_open().map_or(0.0, |oldest| {
                    crate::ticket::age_days(now, oldest.last_modified_time)
                });
                let change_age = crate::ticket::age_days(now, self.tickets.last_change_secs());
                let body = crate::ticket::build_getticket_reply(
                    ticket.as_ref(),
                    oldest_age,
                    change_age,
                    now,
                );
                let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_GETTICKET);
                reply.body_mut().extend_from_slice(&body);
                self.reply_packet(id, reply);
            } else {
                let write = self.tickets.get_mut(ticket_id).map(|ticket| {
                    ticket.set_message(text, unix_now());
                    ticket.ticket_type = ticket_type;
                    TicketWrite::Save(mangos_db::ticket::StoredTicket::from(&*ticket))
                });
                if let Some(write) = write {
                    self.apply_ticket_write(write);
                    outcome = response::UPDATE_SUCCESS;
                    if let Some(name) = self.actor_name_level(actor_low).map(|(name, _)| name) {
                        self.send_gm_ticket_lang(
                            lang::COMMAND_TICKET_UPDATED,
                            &[&name, &ticket_id.to_string()],
                        );
                    }
                }
            }
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_UPDATETEXT);
        reply
            .body_mut()
            .extend_from_slice(&build_create_reply(outcome));
        self.reply_packet(id, reply);
    }

    /// `HandleGMTicketDeleteTicketOpcode`: the player
    /// abandons their open ticket (close as the
    /// player, then report no ticket).
    fn on_ticket_deleteticket(&mut self, id: SessionId, actor_low: u32) {
        use crate::ticket::{build_deleteticket_reply, lang};
        let Some(ticket) = self.tickets.by_player(actor_low).cloned() else {
            return;
        };
        let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_DELETETICKET);
        reply
            .body_mut()
            .extend_from_slice(&build_deleteticket_reply());
        self.reply_packet(id, reply);
        self.send_gm_ticket_lang(
            lang::TICKET_PLAYER_ABANDON,
            &[&ticket.player_name, &ticket.id.to_string()],
        );
        #[allow(clippy::cast_possible_wrap)]
        let closed_by = actor_low as i32;
        if let Some(write) = self.tickets.close(ticket.id, closed_by) {
            self.apply_ticket_write(write);
        }
        let mut empty = WorldPacket::new(opcode_id::SMSG_GMTICKET_GETTICKET);
        empty
            .body_mut()
            .extend_from_slice(&crate::ticket::build_getticket_reply(None, 0.0, 0.0, 0));
        self.reply_packet(id, empty);
    }

    /// `HandleGMTicketCreateOpcode`.
    fn on_ticket_create(&mut self, id: SessionId, actor_low: u32, packet: &WorldPacket) {
        use crate::ticket::{
            build_create_reply, lang, parse_create_request, response, ticket_type, ticket_type_name,
        };
        if !self.tickets.is_enabled() {
            return;
        }
        let mut outcome = response::CREATE_ERROR;
        if let Some(open) = self.tickets.by_player(actor_low).cloned() {
            if open.completed {
                #[allow(clippy::cast_possible_wrap)]
                let closed_by = actor_low as i32;
                if let Some(write) = self.tickets.close(open.id, closed_by) {
                    self.apply_ticket_write(write);
                }
            }
        }
        if self.tickets.by_player(actor_low).is_none() {
            let Some(request) = parse_create_request(packet.body()) else {
                return;
            };
            let Some((name, level)) = self.actor_name_level(actor_low) else {
                return;
            };
            if level < self.config.gm_tickets_min_level {
                self.send_sys_text(
                    id,
                    &format!(
                        "You can't use the ticket system before level {}",
                        self.config.gm_tickets_min_level
                    ),
                );
                return;
            }
            if request.ticket_type >= ticket_type::MAX {
                return;
            }
            let now = unix_now();
            let ticket_id = self.tickets.peek_next_id();
            let ticket = crate::ticket::Ticket::new_player_ticket(
                ticket_id,
                actor_low,
                name.clone(),
                request.map_id as u16,
                request.pos_x,
                request.pos_y,
                request.pos_z,
                request.text,
                request.ticket_type,
                now,
            );
            let write = self.tickets.add(ticket);
            self.apply_ticket_write(write);
            self.tickets.update_last_change(now);
            self.send_gm_ticket_lang(
                lang::COMMAND_TICKET_NEW,
                &[
                    &name,
                    ticket_type_name(request.ticket_type),
                    &ticket_id.to_string(),
                ],
            );
            outcome = response::CREATE_SUCCESS;
        }
        let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_CREATE);
        reply
            .body_mut()
            .extend_from_slice(&build_create_reply(outcome));
        self.reply_packet(id, reply);
    }

    /// `HandleGMTicketSystemStatusOpcode`.
    fn on_ticket_systemstatus(&mut self, id: SessionId) {
        let mut reply = WorldPacket::new(opcode_id::SMSG_GMTICKET_SYSTEMSTATUS);
        reply
            .body_mut()
            .extend_from_slice(&crate::ticket::build_systemstatus_reply(
                self.tickets.is_enabled(),
            ));
        self.reply_packet(id, reply);
    }

    /// `HandleGMSurveySubmitOpcode`: persist the head
    /// row plus one row per distinct sub-survey.
    fn on_survey_submit(&mut self, actor_low: u32, packet: &WorldPacket) {
        let Some(submit) = crate::ticket::parse_survey_submit(packet.body()) else {
            return;
        };
        let survey_id = self.tickets.next_survey_id();
        for (sub_id, rank, comment) in &submit.subs {
            self.apply_ticket_write(TicketWrite::InsertSubsurvey {
                survey_id,
                subsurvey_id: *sub_id,
                rank: *rank,
                comment: comment.clone(),
            });
        }
        self.apply_ticket_write(TicketWrite::InsertSurvey {
            player_guid: actor_low,
            survey_id,
            main_survey: submit.main_survey,
            comment: submit.comment,
        });
    }
}
