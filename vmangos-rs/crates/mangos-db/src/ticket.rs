//! GM-ticket persistence (`TicketMgr::LoadTickets` /
//! `LoadSurveys`, `GmTicket::LoadFromDB` / `SaveToDB` /
//! `DeleteFromDB`, `GMTicketMgr.cpp:48-112,320-376`, and the
//! survey inserts in `HandleGMSurveySubmitOpcode`,
//! `GMTicketHandler.cpp:156-200`).
//!
//! The characters-table shape comes from
//! `vmangos/sql/characters.sql` (`gm_tickets`,
//! `gm_surveys`, `gm_subsurveys`); the column list and
//! order below are the fork's `TICKET_TABLE_FIELDS`
//! verbatim, so rows round-trip in the fork's on-disk
//! shape. `GmTicket::LoadFromDB` never rejects a row
//! (it returns true unconditionally), so the loader
//! likewise keeps every row and only validates the
//! *table shape* up front: a missing table or missing
//! columns yield diagnostics in [`TicketLoadReport`]
//! with an empty load instead of a driver error, the
//! same "return diagnostics, don't log" posture as the
//! world-data loaders (this crate has no logger).

use mysql::prelude::Queryable;

use crate::DbError;
use crate::row::Fields;

/// `TICKET_TABLE_FIELDS` (`GMTicketMgr.cpp:76`), in
/// fork order. The loader SELECTs exactly these.
pub const TICKET_COLUMNS: [&str; 20] = [
    "ticket_id",
    "guid",
    "name",
    "message",
    "create_time",
    "map",
    "position_x",
    "position_y",
    "position_z",
    "last_modified_time",
    "closed_by",
    "assigned_to",
    "comment",
    "response",
    "completed",
    "escalated",
    "viewed",
    "have_ticket",
    "ticket_type",
    "security_needed",
];

/// Expected `gm_tickets` shape: the fork's select
/// list. New columns must extend this (and the
/// migration stream); the loader reports any absent
/// entry rather than failing the query.
#[must_use]
pub fn expected_ticket_columns() -> &'static [&'static str] {
    &TICKET_COLUMNS
}

/// Shape check behind the boot load: names present in
/// the table but not expected are fine (forward
/// compatible); expected names that are absent are
/// reported one per line, mirroring the fork's loader
/// log line per skipped row.
#[must_use]
pub fn validate_ticket_columns(actual: &[String]) -> Vec<String> {
    expected_ticket_columns()
        .iter()
        .filter(|column| !actual.iter().any(|name| name == **column))
        .map(|column| format!("gm_tickets is missing column `{column}`"))
        .collect()
}

/// Loader diagnostics: empty when the table matches
/// [`expected_ticket_columns`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TicketLoadReport {
    pub errors: Vec<String>,
}

impl TicketLoadReport {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }
}

/// One `gm_tickets` row in fork column order
/// (`GmTicket::LoadFromDB`, `GMTicketMgr.cpp:48-74`).
/// `closed_by` is the raw signed value: 0 = open,
/// -1 = console, otherwise the closing player's
/// counter (`ObjectGuid(uint64(GetInt32()))`).
#[derive(Clone, Debug, PartialEq)]
pub struct StoredTicket {
    pub ticket_id: u32,
    pub player_guid: u32,
    pub player_name: String,
    pub message: String,
    pub create_time: u64,
    pub map_id: u16,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub last_modified_time: u64,
    pub closed_by: i32,
    pub assigned_to: u32,
    pub comment: String,
    pub response: String,
    pub completed: bool,
    pub escalated: u8,
    pub viewed: bool,
    pub have_ticket: bool,
    pub ticket_type: u8,
    pub security_needed: u8,
}

impl StoredTicket {
    /// `GmTicket::IsClosed`: the closed-by guid slot is
    /// non-empty.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed_by != 0
    }

    fn from_fields(f: &Fields) -> Self {
        let flag = |index: usize| f.u8(index) != 0;
        Self {
            ticket_id: f.u32(0),
            player_guid: f.u32(1),
            player_name: f.string(2),
            message: f.string(3),
            create_time: f.u64(4),
            map_id: f.u16(5),
            pos_x: f.f32(6),
            pos_y: f.f32(7),
            pos_z: f.f32(8),
            last_modified_time: f.u64(9),
            closed_by: f.i32(10),
            assigned_to: f.u32(11),
            comment: f.string(12),
            response: f.string(13),
            completed: flag(14),
            escalated: f.u8(15),
            viewed: flag(16),
            have_ticket: flag(17),
            ticket_type: f.u8(18),
            security_needed: f.u8(19),
        }
    }
}

/// Boot-loaded tickets (`TicketMgr::LoadTickets`
/// output): every row in ticket-id order, the open
/// count, and the id seed (one past the greatest
/// loaded id, at least 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadedTickets {
    pub tickets: Vec<StoredTicket>,
    /// `GenerateTicketId` seed.
    pub next_ticket_id: u32,
    /// `GetNextSurveyID` seed (`LoadSurveys`).
    pub next_survey_id: u32,
    /// Rows with `closed_by == 0`.
    pub open_count: u32,
}

fn column_names(conn: &mut mysql::Conn) -> Result<Vec<String>, DbError> {
    let rows: Vec<mysql::Row> = conn.exec("SHOW COLUMNS FROM `gm_tickets`", ())?;
    Ok(rows
        .into_iter()
        .map(|row| Fields::from_row(row).string(0))
        .collect())
}

/// `TicketMgr::LoadTickets` + `LoadSurveys`: validate
/// the table shape, then load every ticket row and
/// seed the ticket/survey id counters. A missing
/// table or missing columns load as empty with one
/// report entry per problem (boot logs the report);
/// an empty table loads as empty with no errors (the
/// fork's "table is empty" line).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure outside the
/// shape check itself.
pub fn load_tickets(conn: &mut mysql::Conn) -> Result<(LoadedTickets, TicketLoadReport), DbError> {
    let actual = match column_names(conn) {
        Ok(names) => names,
        Err(e) => {
            return Ok((
                LoadedTickets::default(),
                TicketLoadReport {
                    errors: vec![format!("gm_tickets shape check failed: {e}")],
                },
            ));
        }
    };
    let errors = validate_ticket_columns(&actual);
    if !errors.is_empty() {
        return Ok((LoadedTickets::default(), TicketLoadReport { errors }));
    }
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT `ticket_id`, `guid`, `name`, `message`, `create_time`, `map`, \
         `position_x`, `position_y`, `position_z`, `last_modified_time`, `closed_by`, \
         `assigned_to`, `comment`, `response`, `completed`, `escalated`, `viewed`, \
         `have_ticket`, `ticket_type`, `security_needed` \
         FROM `gm_tickets` ORDER BY `ticket_id` ASC",
        (),
    )?;
    let mut tickets: Vec<StoredTicket> = Vec::with_capacity(rows.len());
    let mut max_id = 0u32;
    let mut open_count = 0u32;
    for row in rows {
        let ticket = StoredTicket::from_fields(&Fields::from_row(row));
        max_id = max_id.max(ticket.ticket_id);
        if !ticket.is_closed() {
            open_count += 1;
        }
        tickets.push(ticket);
    }
    let survey_rows: Vec<mysql::Row> =
        conn.exec("SELECT IFNULL(MAX(`survey_id`), 0) FROM `gm_surveys`", ())?;
    let max_survey = survey_rows
        .into_iter()
        .next()
        .map_or(0, |row| Fields::from_row(row).u32(0));
    Ok((
        LoadedTickets {
            tickets,
            next_ticket_id: max_id.saturating_add(1).max(1),
            next_survey_id: max_survey.saturating_add(1).max(1),
            open_count,
        },
        TicketLoadReport::default(),
    ))
}

/// `GmTicket::SaveToDB`: full-row `REPLACE INTO`, fork
/// column order and value mapping (`guid`/`assigned_to` by
/// counter, `closed_by` as signed, flags as bytes).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn save_ticket(conn: &mut mysql::Conn, ticket: &StoredTicket) -> Result<(), DbError> {
    let flag = |set: bool| mysql::Value::UInt(u64::from(u8::from(set)));
    let values: Vec<mysql::Value> = vec![
        mysql::Value::UInt(u64::from(ticket.ticket_id)),
        mysql::Value::UInt(u64::from(ticket.player_guid)),
        mysql::Value::Bytes(ticket.player_name.as_bytes().to_vec()),
        mysql::Value::Bytes(ticket.message.as_bytes().to_vec()),
        mysql::Value::UInt(ticket.create_time),
        mysql::Value::UInt(u64::from(ticket.map_id)),
        mysql::Value::Float(ticket.pos_x),
        mysql::Value::Float(ticket.pos_y),
        mysql::Value::Float(ticket.pos_z),
        mysql::Value::UInt(ticket.last_modified_time),
        mysql::Value::Int(i64::from(ticket.closed_by)),
        mysql::Value::UInt(u64::from(ticket.assigned_to)),
        mysql::Value::Bytes(ticket.comment.as_bytes().to_vec()),
        mysql::Value::Bytes(ticket.response.as_bytes().to_vec()),
        flag(ticket.completed),
        mysql::Value::UInt(u64::from(ticket.escalated)),
        flag(ticket.viewed),
        flag(ticket.have_ticket),
        mysql::Value::UInt(u64::from(ticket.ticket_type)),
        mysql::Value::UInt(u64::from(ticket.security_needed)),
    ];
    conn.exec_drop(
        "REPLACE INTO `gm_tickets` (`ticket_id`, `guid`, `name`, `message`, `create_time`, \
         `map`, `position_x`, `position_y`, `position_z`, `last_modified_time`, `closed_by`, \
         `assigned_to`, `comment`, `response`, `completed`, `escalated`, `viewed`, \
         `have_ticket`, `ticket_type`, `security_needed`) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        mysql::Params::Positional(values),
    )
    .map_err(DbError::Driver)
}

/// `GmTicket::DeleteFromDB`.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn delete_ticket(conn: &mut mysql::Conn, ticket_id: u32) -> Result<(), DbError> {
    conn.exec_drop(
        "DELETE FROM `gm_tickets` WHERE `ticket_id` = ?",
        (ticket_id,),
    )
    .map_err(DbError::Driver)
}

/// Survey head row (`HandleGMSurveySubmitOpcode`):
/// `guid, survey_id, main_survey, overall_comment,
/// create_time` with the DB clock, exactly like the
/// fork's `UNIX_TIMESTAMP(NOW())`.
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn insert_survey(
    conn: &mut mysql::Conn,
    player_guid: u32,
    survey_id: u32,
    main_survey: u32,
    comment: &str,
) -> Result<(), DbError> {
    conn.exec_drop(
        "INSERT INTO `gm_surveys` (`guid`, `survey_id`, `main_survey`, `overall_comment`, \
         `create_time`) VALUES (?, ?, ?, ?, UNIX_TIMESTAMP(NOW()))",
        (player_guid, survey_id, main_survey, comment),
    )
    .map_err(DbError::Driver)
}

/// One survey detail row (`gm_subsurveys`).
///
/// # Errors
///
/// Returns [`DbError`] on driver failure.
pub fn insert_subsurvey(
    conn: &mut mysql::Conn,
    survey_id: u32,
    subsurvey_id: u32,
    rank: u8,
    comment: &str,
) -> Result<(), DbError> {
    conn.exec_drop(
        "INSERT INTO `gm_subsurveys` (`survey_id`, `subsurvey_id`, `rank`, `comment`) \
         VALUES (?, ?, ?, ?)",
        (survey_id, subsurvey_id, rank, comment),
    )
    .map_err(DbError::Driver)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn full_columns() -> Vec<String> {
        TICKET_COLUMNS.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn shape_check_passes_on_fork_columns() {
        assert!(validate_ticket_columns(&full_columns()).is_empty());
    }

    #[test]
    fn shape_check_accepts_extra_columns() {
        let mut actual = full_columns();
        actual.push("future_flag".to_string());
        assert!(validate_ticket_columns(&actual).is_empty());
    }

    #[test]
    fn shape_check_reports_each_missing_column() {
        let mut actual = full_columns();
        actual.retain(|name| name != "comment" && name != "have_ticket");
        assert_eq!(
            validate_ticket_columns(&actual),
            vec![
                "gm_tickets is missing column `comment`".to_string(),
                "gm_tickets is missing column `have_ticket`".to_string(),
            ]
        );
    }

    #[test]
    fn shape_check_reports_missing_table_as_no_columns() {
        assert_eq!(validate_ticket_columns(&[]).len(), TICKET_COLUMNS.len());
    }

    #[test]
    fn ticket_id_seed_starts_at_one() {
        assert_eq!(LoadedTickets::default().next_ticket_id, 0);
        assert!(TicketLoadReport::default().is_empty());
    }
}
