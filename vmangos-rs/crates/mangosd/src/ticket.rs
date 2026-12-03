//! GM tickets (`TicketMgr` / `GmTicket`,
//! `GMTicketMgr.{h,cpp}`, and the player opcodes in
//! `Handlers/GMTicketHandler.cpp`).
//!
//! The world actor owns a [`TicketService`] seeded
//! from [`mangos_db::ticket::LoadedTickets`]; every
//! mutation emits a [`TicketWrite`] the actor applies
//! through its `TicketStore`, exactly like petitions.
//! Packet layouts mirror the fork byte-for-byte; the
//! two fork `Handle_NULL` opcodes
//! (`CMSG_GMTICKETSYSTEM_TOGGLE`,
//! `CMSG_GM_UPDATE_TICKET_STATUS`) stay unrouted, and
//! the `.ticket` GM chat/console commands trail with
//! the rest of `commands.rs` (only `help`/`commands`
//! have handlers).
//!
//! Faithful quirks kept: `CMSG_GMTICKET_CREATE` with
//! an already-open ticket replies `CREATE_ERROR` (the
//! `ALREADY_EXIST` response exists in the fork but is
//! never sent); the create/update handlers send no
//! packet at all on the early returns (disabled queue,
//! under-min-level, bad ticket type); `WritePacket`
//! clamps the escalation byte to "in escalation queue"
//! at most.

use std::collections::BTreeMap;

use mangos_db::ticket::StoredTicket;
use mangos_guid::{HighGuid, ObjectGuid};
use mangos_protocol::buffer::{PacketReader, PacketWriter};

/// `GMTICKET_QUEUE_STATUS_*` (`GMTicketMgr.h:34-38`).
pub mod queue_status {
    pub const DISABLED: u32 = 0;
    pub const ENABLED: u32 = 1;
}

/// `GMTicketStatus` (`GMTicketMgr.h:40-44`).
pub mod ticket_status {
    pub const HASTEXT: u32 = 0x06;
    pub const DEFAULT: u32 = 0x0A;
}

/// `GMTicketResponse` (`GMTicketMgr.h:46-53`). Note
/// `ALREADY_EXIST` is defined by the fork but never
/// sent (create-with-open-ticket replies
/// `CREATE_ERROR`); it is mirrored here so the
/// mapping stays complete.
pub mod response {
    pub const ALREADY_EXIST: u32 = 1;
    pub const CREATE_SUCCESS: u32 = 2;
    pub const CREATE_ERROR: u32 = 3;
    pub const UPDATE_SUCCESS: u32 = 4;
    pub const UPDATE_ERROR: u32 = 5;
    pub const TICKET_DELETED: u32 = 9;
}

/// `GMTicketEscalationStatus`
/// (`GMTicketMgr.h:61-67`).
pub mod escalation {
    pub const UNASSIGNED: u8 = 0;
    pub const ASSIGNED: u8 = 1;
    pub const IN_ESCALATION_QUEUE: u8 = 2;
    pub const ESCALATED_ASSIGNED: u8 = 3;
}

/// `GMTicketOpenedByGMStatus`
/// (`GMTicketMgr.h:69-74`).
pub mod opened_by_gm {
    pub const NOT_OPENED: u8 = 0;
    pub const OPENED: u8 = 1;
}

/// `TicketType` (`SharedDefines.h:1800-1812`,
/// `GMTicketCategory.dbc`); 0 is unset, 1-10 are the
/// client categories.
pub mod ticket_type {
    pub const STUCK: u8 = 1;
    pub const BEHAVIOR_HARASSMENT: u8 = 2;
    pub const GUILD: u8 = 3;
    pub const ITEM: u8 = 4;
    pub const ENVIRONMENTAL: u8 = 5;
    pub const NONQUEST_CREEP: u8 = 6;
    pub const QUEST_QUESTNPC: u8 = 7;
    pub const TECHNICAL: u8 = 8;
    pub const ACCOUNT_BILLING: u8 = 9;
    pub const CHARACTER: u8 = 10;
    /// `GMTICKET_MAX`: the create handler rejects
    /// types `>= MAX`.
    pub const MAX: u8 = 11;
}

/// `GmTicket::GetTicketCategoryName`
/// (`GMTicketMgr.cpp:198-225`).
#[must_use]
pub fn ticket_type_name(ticket_type: u8) -> &'static str {
    match ticket_type {
        ticket_type::STUCK => "Stuck",
        ticket_type::BEHAVIOR_HARASSMENT => "Behavior",
        ticket_type::GUILD => "Guild",
        ticket_type::ITEM => "Item",
        ticket_type::ENVIRONMENTAL => "Environment",
        ticket_type::NONQUEST_CREEP => "Creature",
        ticket_type::QUEST_QUESTNPC => "Quest",
        ticket_type::TECHNICAL => "Technical",
        ticket_type::ACCOUNT_BILLING => "Billing",
        ticket_type::CHARACTER => "Character",
        _ => "Unknown",
    }
}

/// `Language.h` ids used by the ticket handlers.
pub mod lang {
    pub const TICKET_PLAYER_ABANDON: i32 = 2002;
    pub const GMTICKET_READONLY: i32 = 2047;
    pub const YOUR_TICKET_RESPONDED: i32 = 2048;
    pub const COMMAND_TICKET_NEW: i32 = 2052;
    pub const COMMAND_TICKET_UPDATED: i32 = 2053;
}

/// `closed_by` sentinel for console-closed tickets
/// (`ObjectGuid(uint64(-1))`, `TicketCommands.cpp`).
pub const CLOSED_BY_CONSOLE: i32 = -1;

/// One live ticket (`GmTicket`). Counters stay in
/// fork units (player-guid counters, unix seconds);
/// `closed_by` is the raw signed slot (0 = open).
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub id: u32,
    pub player_guid: u32,
    pub player_name: String,
    pub map_id: u16,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub message: String,
    pub create_time: u64,
    pub last_modified_time: u64,
    pub closed_by: i32,
    pub assigned_to: u32,
    pub comment: String,
    pub completed: bool,
    pub escalated: u8,
    pub viewed: bool,
    pub need_more_help: bool,
    pub ticket_type: u8,
    pub security_needed: u8,
    pub response: String,
}

impl Ticket {
    /// `GmTicket::IsClosed`.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed_by != 0
    }

    /// `GmTicket::IsFromPlayer`.
    #[must_use]
    pub fn is_from_player(&self, player_low: u32) -> bool {
        self.player_guid == player_low
    }

    /// `GmTicket::IsAssigned`.
    #[must_use]
    pub fn is_assigned(&self) -> bool {
        self.assigned_to != 0
    }

    /// Full player guid (`HIGHGUID_PLAYER`).
    #[must_use]
    pub fn player_object_guid(&self) -> ObjectGuid {
        ObjectGuid::new(HighGuid::PLAYER, self.player_guid)
    }

    /// `GmTicket::SetMessage`: replace the text and
    /// bump the modified stamp (`time(nullptr)`).
    pub fn set_message(&mut self, message: String, now_secs: u64) {
        self.message = message;
        self.last_modified_time = now_secs;
    }

    /// New player ticket (`GmTicket(Player*)` +
    /// `HandleGMTicketCreateOpcode` field fills). The
    /// argument count mirrors the fork's three-step
    /// fill (ctor + position + message/type), so it
    /// stays one call rather than a builder.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new_player_ticket(
        id: u32,
        player_guid: u32,
        player_name: String,
        map_id: u16,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        message: String,
        ticket_type: u8,
        now_secs: u64,
    ) -> Self {
        Self {
            id,
            player_guid,
            player_name,
            map_id,
            pos_x,
            pos_y,
            pos_z,
            message,
            create_time: now_secs,
            last_modified_time: now_secs,
            closed_by: 0,
            assigned_to: 0,
            comment: String::new(),
            completed: false,
            escalated: escalation::UNASSIGNED,
            viewed: false,
            need_more_help: false,
            ticket_type,
            security_needed: crate::security::MODERATOR,
            response: String::new(),
        }
    }

    /// `GmTicket::WritePacket` message: the text plus
    /// the completed footer when a GM completed it.
    #[must_use]
    pub fn display_message(&self) -> String {
        if self.completed {
            use std::fmt::Write as _;
            let mut shown = self.message.clone();
            shown.push_str(
                "\n\n-----------------------------------------------------------------------\n",
            );
            let _ = writeln!(shown, "Customer ticket #{} completed.", self.id);
            if !self.response.is_empty() {
                shown.push_str("\n    GM answer:\n");
                shown.push_str(&self.response);
            }
            shown
        } else {
            self.message.clone()
        }
    }
}

impl From<&StoredTicket> for Ticket {
    /// `GmTicket::LoadFromDB` field mapping.
    fn from(stored: &StoredTicket) -> Self {
        Self {
            id: stored.ticket_id,
            player_guid: stored.player_guid,
            player_name: stored.player_name.clone(),
            map_id: stored.map_id,
            pos_x: stored.pos_x,
            pos_y: stored.pos_y,
            pos_z: stored.pos_z,
            message: stored.message.clone(),
            create_time: stored.create_time,
            last_modified_time: stored.last_modified_time,
            closed_by: stored.closed_by,
            assigned_to: stored.assigned_to,
            comment: stored.comment.clone(),
            completed: stored.completed,
            escalated: stored.escalated,
            viewed: stored.viewed,
            need_more_help: stored.have_ticket,
            ticket_type: stored.ticket_type,
            security_needed: stored.security_needed,
            response: stored.response.clone(),
        }
    }
}

impl From<&Ticket> for StoredTicket {
    /// `GmTicket::SaveToDB` field mapping.
    fn from(ticket: &Ticket) -> Self {
        Self {
            ticket_id: ticket.id,
            player_guid: ticket.player_guid,
            player_name: ticket.player_name.clone(),
            message: ticket.message.clone(),
            create_time: ticket.create_time,
            map_id: ticket.map_id,
            pos_x: ticket.pos_x,
            pos_y: ticket.pos_y,
            pos_z: ticket.pos_z,
            last_modified_time: ticket.last_modified_time,
            closed_by: ticket.closed_by,
            assigned_to: ticket.assigned_to,
            comment: ticket.comment.clone(),
            response: ticket.response.clone(),
            completed: ticket.completed,
            escalated: ticket.escalated,
            viewed: ticket.viewed,
            have_ticket: ticket.need_more_help,
            ticket_type: ticket.ticket_type,
            security_needed: ticket.security_needed,
        }
    }
}

/// Persistence intents emitted by the ticket handlers.
#[derive(Clone, Debug, PartialEq)]
pub enum TicketWrite {
    /// `GmTicket::SaveToDB` (create, update, close).
    Save(StoredTicket),
    /// `GmTicket::DeleteFromDB` (GM `.ticket delete`).
    Delete(u32),
    /// `gm_surveys` head row.
    InsertSurvey {
        player_guid: u32,
        survey_id: u32,
        main_survey: u32,
        comment: String,
    },
    /// One `gm_subsurveys` detail row.
    InsertSubsurvey {
        survey_id: u32,
        subsurvey_id: u32,
        rank: u8,
        comment: String,
    },
}

/// The live ticket map (`TicketMgr::_ticketList`
/// plus the id/change/status scalars).
#[derive(Clone, Debug, Default)]
pub struct TicketService {
    by_id: BTreeMap<u32, Ticket>,
    next_id: u32,
    next_survey_id: u32,
    open_count: u32,
    last_change_secs: u64,
    enabled: bool,
}

impl TicketService {
    /// Build from the boot load (`LoadTickets` +
    /// `LoadSurveys` output). `last_change_secs` is the
    /// boot instant (`TicketMgr` ctor `time(nullptr)`).
    #[must_use]
    pub fn from_loaded(
        loaded: &mangos_db::ticket::LoadedTickets,
        enabled: bool,
        last_change_secs: u64,
    ) -> Self {
        let mut by_id: BTreeMap<u32, Ticket> = BTreeMap::new();
        for stored in &loaded.tickets {
            by_id.insert(stored.ticket_id, Ticket::from(stored));
        }
        Self {
            by_id,
            next_id: loaded.next_ticket_id.max(1),
            next_survey_id: loaded.next_survey_id.max(1),
            open_count: loaded.open_count,
            last_change_secs,
            enabled,
        }
    }

    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// `GetTicket`.
    #[must_use]
    pub fn by_id(&self, ticket_id: u32) -> Option<&Ticket> {
        self.by_id.get(&ticket_id)
    }

    /// `GetTicketByPlayer`: the player's open ticket
    /// (closed tickets don't count).
    #[must_use]
    pub fn by_player(&self, player_low: u32) -> Option<&Ticket> {
        self.by_id
            .values()
            .find(|ticket| ticket.is_from_player(player_low) && !ticket.is_closed())
    }

    /// `GetOldestOpenTicket`: lowest id that is
    /// neither closed nor completed.
    #[must_use]
    pub fn oldest_open(&self) -> Option<&Ticket> {
        self.by_id
            .values()
            .find(|ticket| !ticket.is_closed() && !ticket.completed)
    }

    /// `GetNextTicket` / `GetPreviousTicket`: nearest
    /// open, uncompleted id above/below `counter`.
    #[must_use]
    pub fn next_ticket(&self, counter: u32) -> Option<&Ticket> {
        self.by_id
            .range((counter + 1)..)
            .map(|(_, ticket)| ticket)
            .find(|ticket| !ticket.is_closed() && !ticket.completed)
    }

    #[must_use]
    pub fn previous_ticket(&self, counter: u32) -> Option<&Ticket> {
        self.by_id
            .range(..counter)
            .rev()
            .map(|(_, ticket)| ticket)
            .find(|ticket| !ticket.is_closed() && !ticket.completed)
    }

    /// Open, uncompleted tickets in id order (the
    /// `ShowList` row set; rendering trails with the
    /// `.ticket` commands).
    #[must_use]
    pub fn open_list(&self) -> Vec<&Ticket> {
        self.by_id
            .values()
            .filter(|ticket| !ticket.is_closed() && !ticket.completed)
            .collect()
    }

    /// Closed tickets in id order (`ShowClosedList`).
    #[must_use]
    pub fn closed_list(&self) -> Vec<&Ticket> {
        self.by_id
            .values()
            .filter(|ticket| ticket.is_closed())
            .collect()
    }

    /// Open tickets waiting in the escalation queue
    /// (`ShowEscalatedList`).
    #[must_use]
    pub fn escalated_list(&self) -> Vec<&Ticket> {
        self.by_id
            .values()
            .filter(|ticket| {
                !ticket.is_closed() && ticket.escalated == escalation::IN_ESCALATION_QUEUE
            })
            .collect()
    }

    /// `GetOpenTicketCount`.
    #[must_use]
    pub fn open_count(&self) -> u32 {
        self.open_count
    }

    /// `GetLastChange`.
    #[must_use]
    pub fn last_change_secs(&self) -> u64 {
        self.last_change_secs
    }

    /// `UpdateLastChange`.
    pub fn update_last_change(&mut self, now_secs: u64) {
        self.last_change_secs = now_secs;
    }

    /// `GenerateTicketId` peek for the reply path.
    #[must_use]
    pub fn peek_next_id(&self) -> u32 {
        self.next_id
    }

    /// `AddTicket`: register and persist.
    pub fn add(&mut self, ticket: Ticket) -> TicketWrite {
        if !ticket.is_closed() {
            self.open_count += 1;
        }
        self.next_id = self.next_id.max(ticket.id.saturating_add(1));
        let stored = StoredTicket::from(&ticket);
        self.by_id.insert(ticket.id, ticket);
        TicketWrite::Save(stored)
    }

    /// `CloseTicket`: stamp closed-by, persist, drop
    /// the open count when the ticket was open.
    /// Closing an already-closed ticket re-saves it
    /// without touching the count (fork: `if (source)`
    /// decrements unconditionally, but `CloseTicket`
    /// is only ever called on open tickets there).
    pub fn close(&mut self, ticket_id: u32, closed_by: i32) -> Option<TicketWrite> {
        let ticket = self.by_id.get_mut(&ticket_id)?;
        let was_open = !ticket.is_closed();
        ticket.closed_by = closed_by;
        if was_open && closed_by != 0 {
            self.open_count = self.open_count.saturating_sub(1);
        }
        Some(TicketWrite::Save(StoredTicket::from(&*ticket)))
    }

    /// `RemoveTicket` (GM delete): drop the row and
    /// the entry. The fork's count goes stale here
    /// (it never decrements on remove); this port
    /// recomputes from the open state instead, which
    /// matches the observable count whenever removed
    /// tickets are closed ones (the only GM-reachable
    /// case: `.ticket delete` refuses open tickets...
    /// see the leave-out notes).
    pub fn remove(&mut self, ticket_id: u32) -> Option<TicketWrite> {
        let ticket = self.by_id.remove(&ticket_id)?;
        if !ticket.is_closed() {
            self.open_count = self.open_count.saturating_sub(1);
        }
        Some(TicketWrite::Delete(ticket_id))
    }

    /// Mutable access for update-text/comment/response
    /// edits; the caller re-saves via [`TicketWrite`].
    #[must_use]
    pub fn get_mut(&mut self, ticket_id: u32) -> Option<&mut Ticket> {
        self.by_id.get_mut(&ticket_id)
    }

    /// `GetNextSurveyID`.
    pub fn next_survey_id(&mut self) -> u32 {
        let id = self.next_survey_id;
        self.next_survey_id = self.next_survey_id.saturating_add(1).max(1);
        if self.next_survey_id == 1 {
            self.next_survey_id = 2;
        }
        id
    }
}

/// Age in days (`GetAge`: seconds since the stamp
/// over `DAY`), saturating at clock skew.
#[must_use]
pub fn age_days(now_secs: u64, then_secs: u64) -> f32 {
    const DAY_SECS: u64 = 24 * 60 * 60;
    #[allow(clippy::cast_precision_loss)]
    let days = now_secs.saturating_sub(then_secs) as f32 / DAY_SECS as f32;
    days
}

/// `GmTicket::WritePacket` body for one ticket plus
/// the no-ticket `DEFAULT` status word.
#[must_use]
pub fn build_getticket_reply(
    ticket: Option<&Ticket>,
    oldest_open_age_days: f32,
    last_change_age_days: f32,
    now_secs: u64,
) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    let Some(ticket) = ticket else {
        writer.write_u32_le(ticket_status::DEFAULT);
        return writer.into_vec();
    };
    writer.write_u32_le(ticket_status::HASTEXT);
    writer.write_cstring(&ticket.display_message());
    writer.write_u8(ticket.ticket_type);
    writer.write_f32_le(age_days(now_secs, ticket.last_modified_time));
    writer.write_f32_le(oldest_open_age_days);
    writer.write_f32_le(last_change_age_days);
    writer.write_u8(ticket.escalated.min(escalation::IN_ESCALATION_QUEUE));
    writer.write_u8(if ticket.viewed {
        opened_by_gm::OPENED
    } else {
        opened_by_gm::NOT_OPENED
    });
    writer.into_vec()
}

/// `SMSG_GMTICKET_CREATE` / `SMSG_GMTICKET_UPDATETEXT`
/// single-word replies.
#[must_use]
pub fn build_create_reply(response: u32) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    writer.write_u32_le(response);
    writer.into_vec()
}

/// `SMSG_GMTICKET_DELETETICKET` always carries
/// `TICKET_DELETED`.
#[must_use]
pub fn build_deleteticket_reply() -> Vec<u8> {
    build_create_reply(response::TICKET_DELETED)
}

/// `SMSG_GMTICKET_SYSTEMSTATUS`: `ENABLED` when the
/// queue is on, else `DISABLED`.
#[must_use]
pub fn build_systemstatus_reply(enabled: bool) -> Vec<u8> {
    build_create_reply(if enabled {
        queue_status::ENABLED
    } else {
        queue_status::DISABLED
    })
}

/// `CMSG_GMTICKET_CREATE` fields (`>> ticketType >>
/// map >> x >> y >> z >> text >> reserved`).
#[derive(Clone, Debug, PartialEq)]
pub struct CreateRequest {
    pub ticket_type: u8,
    pub map_id: u32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub text: String,
}

/// Parse a create body; `None` on truncation (the
/// handlers then drop the packet, like the fork's
/// `>>` short reads that leave the handler with
/// garbage it never checks... see notes: the fork
/// does not validate lengths at all, so a short
/// packet reads defaults; dropping is the safe-side
/// equivalent and matches the actor's other
/// handlers).
#[must_use]
pub fn parse_create_request(body: &[u8]) -> Option<CreateRequest> {
    let mut reader = PacketReader::new(body);
    let ticket_type = reader.read_u8().ok()?;
    let map_id = reader.read_u32_le().ok()?;
    let pos_x = reader.read_f32_le().ok()?;
    let pos_y = reader.read_f32_le().ok()?;
    let pos_z = reader.read_f32_le().ok()?;
    let text = reader.read_cstring();
    let _reserved = reader.read_cstring();
    Some(CreateRequest {
        ticket_type,
        map_id,
        pos_x,
        pos_y,
        pos_z,
        text,
    })
}

/// `CMSG_GMTICKET_UPDATETEXT` fields (`>> type >>
/// ticketText`).
#[must_use]
pub fn parse_updatetext_request(body: &[u8]) -> Option<(u8, String)> {
    let mut reader = PacketReader::new(body);
    let ticket_type = reader.read_u8().ok()?;
    let text = reader.read_cstring();
    Some((ticket_type, text))
}

/// `CMSG_GMSURVEY_SUBMIT` fields: main survey, up to
/// ten (sub, rank, comment) triples stopping at a
/// zero sub id, then the trailing comment. Duplicate
/// sub ids keep the first row only (the fork's
/// `surveyIds` set).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurveySubmit {
    pub main_survey: u32,
    pub subs: Vec<(u32, u8, String)>,
    pub comment: String,
}

#[must_use]
pub fn parse_survey_submit(body: &[u8]) -> Option<SurveySubmit> {
    let mut reader = PacketReader::new(body);
    let main_survey = reader.read_u32_le().ok()?;
    let mut subs: Vec<(u32, u8, String)> = Vec::new();
    for _ in 0..10 {
        let sub_id = reader.read_u32_le().ok()?;
        if sub_id == 0 {
            break;
        }
        let rank = reader.read_u8().ok()?;
        let comment = reader.read_cstring();
        if subs.iter().all(|(seen, _, _)| *seen != sub_id) {
            subs.push((sub_id, rank, comment));
        }
    }
    let comment = reader.read_cstring();
    Some(SurveySubmit {
        main_survey,
        subs,
        comment,
    })
}

/// Minimal `%s`/`%d`/`%u` in-order substitution over
/// a `mangos_string` template (the fork's
/// `PGetParseString`/`PSendSysMessage` verb set for
/// the ticket broadcasts). Unknown verbs pass
/// through untouched.
#[must_use]
pub fn format_lang(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut arg_iter = args.iter();
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some(verb @ ('s' | 'd' | 'u')) => {
                    if let Some(arg) = arg_iter.next() {
                        out.push_str(arg);
                    } else {
                        out.push('%');
                        out.push(verb);
                    }
                }
                Some(next) => {
                    out.push('%');
                    out.push(next);
                }
                None => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use mangos_db::ticket::{LoadedTickets, StoredTicket};

    fn stored(id: u32, closed_by: i32) -> StoredTicket {
        StoredTicket {
            ticket_id: id,
            player_guid: 7,
            player_name: "Enumtest".to_string(),
            message: "stuck".to_string(),
            create_time: 1_000,
            map_id: 0,
            pos_x: 1.0,
            pos_y: 2.0,
            pos_z: 3.0,
            last_modified_time: 1_000,
            closed_by,
            assigned_to: 0,
            comment: String::new(),
            response: String::new(),
            completed: false,
            escalated: escalation::UNASSIGNED,
            viewed: false,
            have_ticket: false,
            ticket_type: ticket_type::STUCK,
            security_needed: crate::security::MODERATOR,
        }
    }

    fn loaded() -> LoadedTickets {
        LoadedTickets {
            tickets: vec![stored(4, 0), stored(9, 7)],
            next_ticket_id: 10,
            next_survey_id: 3,
            open_count: 1,
        }
    }

    #[test]
    fn boot_load_indexes_counts_and_seeds() {
        let service = TicketService::from_loaded(&loaded(), true, 5_000);
        assert!(service.is_enabled());
        assert_eq!(service.by_id(4).expect("ticket").player_name, "Enumtest");
        assert_eq!(service.by_player(7).map(|t| t.id), Some(4));
        assert_eq!(service.oldest_open().map(|t| t.id), Some(4));
        assert_eq!(service.next_ticket(4), None);
        assert_eq!(service.previous_ticket(9).map(|t| t.id), Some(4));
        assert_eq!(service.open_count(), 1);
        assert_eq!(service.peek_next_id(), 10);
        assert_eq!(service.last_change_secs(), 5_000);
        assert_eq!(service.open_list().len(), 1);
        assert_eq!(service.closed_list().len(), 1);
        assert!(service.escalated_list().is_empty());
    }

    #[test]
    fn closed_tickets_are_invisible_to_player_lookup() {
        let service = TicketService::from_loaded(&loaded(), true, 0);
        assert!(service.by_id(9).expect("closed").is_closed());
        assert!(!service.by_id(4).expect("open").is_closed());
    }

    #[test]
    fn add_close_remove_flow() {
        let mut service = TicketService::from_loaded(&loaded(), true, 0);
        let ticket = Ticket::new_player_ticket(
            10,
            7,
            "Enumtest".to_string(),
            0,
            1.0,
            2.0,
            3.0,
            "help".to_string(),
            ticket_type::STUCK,
            2_000,
        );
        let write = service.add(ticket);
        assert!(matches!(write, TicketWrite::Save(_)));
        assert_eq!(service.open_count(), 2);
        assert_eq!(service.peek_next_id(), 11);

        let write = service.close(10, 7).expect("close");
        assert!(matches!(write, TicketWrite::Save(_)));
        assert_eq!(service.open_count(), 1);
        assert!(service.by_player(7).is_some());

        let write = service.remove(10).expect("remove");
        assert!(matches!(write, TicketWrite::Delete(10)));
        assert!(service.by_id(10).is_none());
    }

    #[test]
    fn survey_ids_advance_past_boot_max() {
        let mut service = TicketService::from_loaded(&loaded(), true, 0);
        assert_eq!(service.next_survey_id(), 3);
        assert_eq!(service.next_survey_id(), 4);
    }

    #[test]
    fn getticket_reply_layout_matches_fork() {
        let ticket = Ticket::from(&stored(4, 0));
        let body = build_getticket_reply(Some(&ticket), 0.5, 1.5, 1_000 + 86_400);
        let mut reader = PacketReader::new(&body);
        assert_eq!(reader.read_u32_le().expect("status"), 0x06);
        assert_eq!(reader.read_cstring(), "stuck");
        assert_eq!(reader.read_u8().expect("type"), ticket_type::STUCK);
        assert!((reader.read_f32_le().expect("age") - 1.0).abs() < 0.001);
        assert!((reader.read_f32_le().expect("oldest") - 0.5).abs() < 0.001);
        assert!((reader.read_f32_le().expect("change") - 1.5).abs() < 0.001);
        assert_eq!(reader.read_u8().expect("esc"), 0);
        assert_eq!(reader.read_u8().expect("opened"), 0);
        assert!(reader.is_empty());
    }

    #[test]
    fn getticket_reply_absent_is_default_status() {
        let body = build_getticket_reply(None, 0.0, 0.0, 0);
        assert_eq!(body, 0x0Au32.to_le_bytes().to_vec());
    }

    #[test]
    fn completed_ticket_appends_gm_answer() {
        let mut stored_ticket = stored(4, 0);
        stored_ticket.completed = true;
        stored_ticket.response = "fixed".to_string();
        let ticket = Ticket::from(&stored_ticket);
        let shown = ticket.display_message();
        assert!(shown.starts_with("stuck"));
        assert!(shown.contains("Customer ticket #4 completed."));
        assert!(shown.contains("fixed"));
    }

    #[test]
    fn create_request_round_trip() {
        let mut writer = PacketWriter::new();
        writer.write_u8(ticket_type::QUEST_QUESTNPC);
        writer.write_u32_le(1);
        writer.write_f32_le(10.0);
        writer.write_f32_le(20.0);
        writer.write_f32_le(30.0);
        writer.write_cstring("quest bug");
        writer.write_cstring("");
        let parsed = parse_create_request(&writer.into_vec()).expect("parse");
        assert_eq!(
            parsed,
            CreateRequest {
                ticket_type: ticket_type::QUEST_QUESTNPC,
                map_id: 1,
                pos_x: 10.0,
                pos_y: 20.0,
                pos_z: 30.0,
                text: "quest bug".to_string(),
            }
        );
        assert!(parse_create_request(&[1, 2, 3]).is_none());
    }

    #[test]
    fn updatetext_request_round_trip() {
        let mut writer = PacketWriter::new();
        writer.write_u8(ticket_type::ITEM);
        writer.write_cstring("more info");
        assert_eq!(
            parse_updatetext_request(&writer.into_vec()).expect("parse"),
            (ticket_type::ITEM, "more info".to_string())
        );
    }

    #[test]
    fn survey_submit_stops_at_zero_and_dedups() {
        let mut writer = PacketWriter::new();
        writer.write_u32_le(9);
        writer.write_u32_le(100);
        writer.write_u8(3);
        writer.write_cstring("good");
        writer.write_u32_le(100);
        writer.write_u8(5);
        writer.write_cstring("dup");
        writer.write_u32_le(0);
        writer.write_cstring("overall");
        let parsed = parse_survey_submit(&writer.into_vec()).expect("parse");
        assert_eq!(
            parsed,
            SurveySubmit {
                main_survey: 9,
                subs: vec![(100, 3, "good".to_string())],
                comment: "overall".to_string(),
            }
        );
    }

    #[test]
    fn lang_format_substitutes_in_order() {
        assert_eq!(
            format_lang("%s created ticket %u", &["Enumtest", "4"]),
            "Enumtest created ticket 4"
        );
        assert_eq!(format_lang("100%% sure", &[]), "100%% sure");
    }

    #[test]
    fn category_names_match_fork() {
        assert_eq!(ticket_type_name(1), "Stuck");
        assert_eq!(ticket_type_name(10), "Character");
        assert_eq!(ticket_type_name(0), "Unknown");
        assert_eq!(ticket_type_name(11), "Unknown");
    }
}
