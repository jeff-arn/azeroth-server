//! WNL text codec: the `HI` greeting, `.wnl` command parsing, and
//! chunked-payload encoding shared by every Open Vanilla hook family.
//!
//! Pure wire types only: no I/O, no session state. Mirrors the client
//! grammar in `WenillaCore.lua` (`HandlePayload`, `HandleHandshake`,
//! `SendCommand`) at the pinned UI revision, so the unit tests below
//! double as the byte contract S12 verifies against.
//!
//! Names and notes below cite the design sections they implement
//! (`docs/open-vanilla-hook/DESIGN.md`); where this file and the client
//! handler disagree, the handler wins and this file must be corrected
//! in the same diff that proves it.

/// `HI` protocol version the server advertises (design §13.7: stays `1`).
pub const HI_VERSION: &str = "1";

/// Budget for one carrier line's text in bytes, `WNL\t` prefix included
/// (design §3.2: 240 bytes so one encoder serves every carrier).
pub const MAX_CARRIER_TEXT: usize = 240;

/// Length of the `WNL\t` carrier prefix every line carries.
pub const CARRIER_PREFIX_LEN: usize = 4;

/// Budget for `<TAG> <payload>` in bytes once the carrier prefix is off.
pub const MAX_LINE_LEN: usize = MAX_CARRIER_TEXT - CARRIER_PREFIX_LEN;

/// Chunk-count guard from the client reassembly (`total > 64` falls
/// through as an unchunked body, design §3.3).
pub const MAX_CHUNKS: usize = 64;

/// `seq` wraps `1..=9999` per session (design §3.3).
pub const MAX_SEQ: u16 = 9999;

/// Builds the `HI` payload: `HI <version>` with no caps, or
/// `HI <version> <cap1,cap2,...>` once families land (design §3.1, §4).
/// S1 advertises no caps (transport only).
#[must_use]
pub fn hi_body(version: &str, caps: &[&str]) -> String {
    if caps.is_empty() {
        format!("HI {version}")
    } else {
        format!("HI {version} {}", caps.join(","))
    }
}

/// Parses an `HI` payload back into version + caps (test/server logging).
#[must_use]
pub fn parse_hi_body(payload: &str) -> (String, Vec<String>) {
    let mut words = payload.split(' ');
    let version = words.next().unwrap_or("").to_string();
    let caps = words
        .next()
        .map(|list| list.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    (version, caps)
}

/// Encodes one logical `<TAG> <body>` line into carrier payloads
/// (without the `WNL\t` prefix; the carrier builders add it).
///
/// Returns the single line when it fits [`MAX_LINE_LEN`]; otherwise `n`
/// chunked payloads `<TAG> <seq> <i>/<n> <part>` with a caller-supplied
/// `seq`. Parts split on UTF-8 char boundaries and count bytes, never
/// chars. Bodies needing `n > 64` are a family bug (design §3.3: paginate
/// at the record boundary instead); the encoder falls back to the single
/// unchunked line, which is exactly how the client reads an over-count
/// chunk header (falls through as a plain body).
#[must_use]
pub fn encode(tag: &str, body: &str, seq: u16) -> Vec<String> {
    let line = if body.is_empty() {
        tag.to_string()
    } else {
        format!("{tag} {body}")
    };
    if line.len() <= MAX_LINE_LEN {
        return vec![line];
    }
    let seq_text = seq.to_string();
    // First guess from the narrowest plausible header; the loop below
    // re-derives `n` from the actual greedy split until stable.
    let mut n = body
        .len()
        .div_ceil(
            MAX_LINE_LEN
                .saturating_sub(tag.len() + seq_text.len() + 8)
                .max(1),
        )
        .max(2);
    for _ in 0..8 {
        if n > MAX_CHUNKS {
            return vec![line];
        }
        let width = seq_text.len() + 1 + digits(n) + 1 + digits(n) + 1;
        let Some(avail) = MAX_LINE_LEN
            .checked_sub(tag.len() + 1 + width)
            .filter(|avail| *avail >= 8)
        else {
            return vec![line];
        };
        let parts = split_body(body, avail);
        if parts.len() == n {
            return parts
                .iter()
                .enumerate()
                .map(|(idx, part)| format!("{tag} {seq_text} {}/{n} {part}", idx + 1))
                .collect();
        }
        n = parts.len();
        if n < 2 {
            return vec![line];
        }
    }
    vec![line]
}

/// Decimal digit count for chunk headers.
const fn digits(mut n: usize) -> usize {
    let mut count = 1;
    while n >= 10 {
        n /= 10;
        count += 1;
    }
    count
}

/// Greedy byte-budget split on char boundaries; every part is non-empty
/// and at most `avail` bytes.
fn split_body(body: &str, avail: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    while start < body.len() {
        let mut end = (start + avail).min(body.len());
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            // `avail` smaller than one char: step a single char so the
            // split always makes progress (unreachable at real budgets).
            let next = body[start..].chars().next().map_or(1, char::len_utf8);
            end = start + next;
        }
        parts.push(&body[start..end]);
        start = end;
    }
    parts
}

/// Parses an inbound SAY text into `(cmd, args)` when it is a `.wnl`
/// protocol line (design §3.4): `.wnl` or `.wnl ...`, prefix matched
/// case-insensitively, command lower-cased, args preserved verbatim
/// (one leading space consumed, nothing else trimmed). Returns `None`
/// for ordinary speech, including `.wnlfoo` (no separator).
#[must_use]
pub fn parse_command(text: &str) -> Option<(String, String)> {
    if text.len() < 4 || !text[..4].eq_ignore_ascii_case(".wnl") {
        return None;
    }
    let rest = &text[4..];
    if rest.is_empty() {
        return Some((String::new(), String::new()));
    }
    let after = rest.strip_prefix(' ')?;
    match after.find(' ') {
        Some(idx) => Some((
            after[..idx].to_ascii_lowercase(),
            after[idx + 1..].to_string(),
        )),
        None => Some((after.to_ascii_lowercase(), String::new())),
    }
}

/// Upward command classes (design §3.4 inventory). Everything that is
/// not `Empty`/`Unknown` is consumed silently; only [`WnlCmd::Hi`] and
/// the known family verbs promote a greeted session (design §6).
pub enum WnlCmd<'a> {
    /// Bare `.wnl` with no verb.
    Empty,
    /// `.wnl hi <version>`: handshake answer (S1 records it, no reply).
    Hi,
    /// `.wnl tm ...`: Transmog suite hello / verbs (S1: silent, off).
    Tm(&'a str),
    /// `.wnl wf ...`: Warfront suite hello / verbs (S1: silent, off).
    Wf(&'a str),
    /// `.wnl gm ...`: console hello / verbs (S1: gate checked, silent).
    Gm(&'a str),
    /// A known family verb whose slice has not landed yet (silent-drop).
    Family(&'a str, &'a str),
    /// Anything else (silent-drop, never promotes).
    Unknown(&'a str, &'a str),
}

/// Classifies an already-parsed `(cmd, args)` pair.
#[must_use]
pub fn classify<'a>(cmd: &'a str, args: &'a str) -> WnlCmd<'a> {
    match cmd {
        "" => WnlCmd::Empty,
        "hi" => WnlCmd::Hi,
        "tm" => WnlCmd::Tm(args),
        "wf" => WnlCmd::Wf(args),
        "gm" => WnlCmd::Gm(args),
        _ if is_known_verb(cmd) => WnlCmd::Family(cmd, args),
        _ => WnlCmd::Unknown(cmd, args),
    }
}

/// Upward verbs the design inventory knows about (design §3.4 table):
/// promoting on these proves the suite as surely as `hi` does (§6),
/// while anything outside this list never promotes. Slices add their
/// verbs here only when their dispatch lands.
#[must_use]
pub fn is_known_verb(cmd: &str) -> bool {
    matches!(
        cmd,
        "np" | "qz"
            | "qm"
            | "qundo"
            | "lg"
            | "ac"
            | "respec"
            | "spec"
            | "specname"
            | "specs"
            | "ch"
            | "sc"
            | "armory"
            | "liveopt"
            | "worldon"
            | "worldoff"
            | "report"
            | "appeal"
    )
}

/// Splits `a,b,,c` keeping empty fields, mirroring the client's field
/// splits (design §7 convention: empty fields are significant).
#[must_use]
pub fn split_keep(text: &str, sep: char) -> Vec<&str> {
    text.split(sep).collect()
}

/// Sanitizes a non-trailing record field: `, ; | ~`, whitespace, and
/// control characters become spaces (design §7 field hygiene).
#[must_use]
pub fn sanitize_field(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == ',' || c == ';' || c == '|' || c == '~' || c.is_whitespace() || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// Sanitizes a trailing rest-of-record field: commas survive (the
/// handler rejoins them) but `; |` and line breaks must not
/// (design §7: a `;` would split the record).
#[must_use]
pub fn sanitize_rest(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == ';' || c == '|' || c == '\n' || c == '\r' || c == '\t' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect()
}

// --- S3 (JEF-214): CP quest pins + QZ/QM companions (design §7.1) ---
//
// Body grammars exactly as `Quests/Nodes.lua` splits them: `;`
// records, `,` fields, every title a rest-of-record field. The
// formatters sanitize defensively (`sanitize_field` for giver/npc
// names, `sanitize_rest` for titles) so a hostile template string
// can never break the record shape; resolution (`mangosd`) also
// sanitizes at the source.

/// Short deterministic zone fraction for the wire: 4 decimals with
/// trailing noise trimmed (`0.5`, not `0.5000`). Always parses back
/// via the client's `tonumber`.
#[must_use]
pub fn fmt_coord(value: f32) -> String {
    let text = format!("{value:.4}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// CP pin kinds (`Nodes.lua` header + `KIND_COLOR`; unknown kinds
/// render as `OBJ` client-side, so the server only emits these).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CpKind {
    Obj,
    Giver,
    TurnIn,
}

impl CpKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Obj => "OBJ",
            Self::Giver => "GIVER",
            Self::TurnIn => "TURNIN",
        }
    }
}

/// One CP pin: `questId,x,y,KIND[:t<id>...][,title rest]`.
/// `targets` are `(letter, id)` objective suffixes (`m` creature,
/// `i` item, `o` object, per the `Nodes.lua` header; the client
/// upper-cases the kind field before reading them). No targets
/// means no suffix at all, never a bare trailing colon.
pub struct CpPin {
    pub quest_id: u32,
    pub x: f32,
    pub y: f32,
    pub kind: CpKind,
    pub targets: Vec<(char, u32)>,
    pub title: Option<String>,
}

/// Formats a CP body. Empty input formats to the empty body, which
/// the client reads as "clear all CP pins".
#[must_use]
pub fn format_cp(pins: &[CpPin]) -> String {
    pins.iter()
        .map(|pin| {
            use std::fmt::Write as _;
            let mut kind = pin.kind.as_str().to_string();
            for (letter, id) in pin
                .targets
                .iter()
                .filter(|(letter, _)| letter.is_ascii_alphanumeric())
            {
                let _ = write!(kind, ":{letter}{id}");
            }
            let mut record = format!(
                "{},{},{},{}",
                pin.quest_id,
                fmt_coord(pin.x),
                fmt_coord(pin.y),
                kind
            );
            if let Some(title) = &pin.title {
                let clean = sanitize_rest(title);
                if !clean.is_empty() {
                    record.push(',');
                    record.push_str(&clean);
                }
            }
            record
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// One QZ record: `questId,x,y,level,minLevel,giverName,title rest`.
/// Records without a title are dropped: the client skips them.
pub struct QzRecord {
    pub quest_id: u32,
    pub x: f32,
    pub y: f32,
    pub level: u32,
    pub min_level: u32,
    pub giver: String,
    pub title: String,
}

/// Formats a QZ body: the bare `AreaTable` zone id first, then one
/// record per giver. Empty records format to the bare zone id, which
/// the client reads as "nothing nearby" (and clears QZ nodes).
#[must_use]
pub fn format_qz(zone_id: u32, records: &[QzRecord]) -> String {
    use std::fmt::Write as _;
    let mut body = zone_id.to_string();
    for record in records {
        let title = sanitize_rest(&record.title);
        if title.is_empty() {
            continue;
        }
        let _ = write!(
            body,
            ";{},{},{},{},{},{},{}",
            record.quest_id,
            fmt_coord(record.x),
            fmt_coord(record.y),
            record.level,
            record.min_level,
            sanitize_field(&record.giver),
            title
        );
    }
    body
}

/// QM turn-in block: `turnInX,turnInY,turnInZoneId,turnInNpc`.
/// All-unknown formats to empty fields (positional shape kept).
pub struct QmTurnIn {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub zone_id: Option<u32>,
    pub npc: String,
}

/// One QM record:
/// `questId,chainPos,chainLen,xp,turnInX,turnInY,turnInZoneId,turnInNpc,title rest`.
/// Records without a title are dropped: the client skips them.
pub struct QmRecord {
    pub quest_id: u32,
    pub chain_pos: u32,
    pub chain_len: u32,
    pub xp: u32,
    pub turn_in: Option<QmTurnIn>,
    pub title: String,
}

/// Formats a QM body. Empty input formats to the empty body, which
/// the client reads as "no facts" (a no-op).
#[must_use]
pub fn format_qm(records: &[QmRecord]) -> String {
    records
        .iter()
        .filter_map(|record| {
            let title = sanitize_rest(&record.title);
            if title.is_empty() {
                return None;
            }
            let (x, y, zone, npc) = match &record.turn_in {
                Some(turn_in) => (
                    turn_in.x.map_or_else(String::new, fmt_coord),
                    turn_in.y.map_or_else(String::new, fmt_coord),
                    turn_in
                        .zone_id
                        .map_or_else(String::new, |zone| zone.to_string()),
                    sanitize_field(&turn_in.npc),
                ),
                None => (String::new(), String::new(), String::new(), String::new()),
            };
            Some(format!(
                "{},{},{},{},{},{},{},{},{}",
                record.quest_id,
                record.chain_pos,
                record.chain_len,
                record.xp,
                x,
                y,
                zone,
                npc,
                title
            ))
        })
        .collect::<Vec<_>>()
        .join(";")
}

// --- S4 (JEF-215): VG threat feed (design §7.2) ---
//
// Body grammar exactly as `Threat/Threat.lua` `HandlePacket` splits
// it: `;` records, `,` fields. First record is the target's display
// name verbatim (an unsplit record: commas safe, `;` never). Entry
// records are `name,pct,isTank`; the trailing `S` record carries the
// recipient's own rank/pct plus the pull-at threshold (110 melee /
// 130 ranged). `VG -` (or an empty body) hides the window.

/// Body the server sends when there is no qualifying target: the
/// client hides the window (like the empty body).
pub const VG_HIDE: &str = "-";

/// Threat-table rows the recipient sees, in any order: the
/// formatter sorts descending by threat (stable), exactly the
/// order `HandlePacket` renders (`entries[1]` is the top bar).
pub struct VgRow {
    /// Display name (player, pet, or NPC name as the map knows it).
    pub name: String,
    /// Live server-side threat value (floats; the wire carries
    /// rounded ints as percent of the top entry).
    pub threat: f32,
    /// True when this row is the recipient's own row.
    pub is_self: bool,
    /// True when this row is the creature's current target
    /// (exactly one `1`, or zero when the victim is a pet/NPC
    /// outside the list — design §7.2).
    pub is_victim: bool,
}

/// Maximum entry rows per body: top 10 plus the recipient when
/// outside them (design §7.2 recommendation). The `S` record always
/// carries the true rank regardless of the cap.
pub const VG_MAX_ENTRIES: usize = 10;

// --- S5 (JEF-216): LG price medians + vendor prices (design §7.3) ---
//
// Body grammar exactly as `Prices/Prices.lua`
// `W:RegisterModule("LG")` splits it: `;` records, `,` fields, all
// four fields numeric ints. `median = 0` + `samples = 0` means "no
// market data" (the tooltip shows vendor only); `vendor = 0` means
// "no vendor data" (unknown item). All values are per single item,
// copper ints. Records are pure numbers with no spaces, so no
// separator hygiene is needed — and no record can start with the
// `<digits> <digits>/<digits>` chunk shape (design §3.3).

/// One LG record: `itemId,medianCopper,vendorCopper,samples`.
/// Median/samples are the 7-day market median; vendor is
/// `item_template.SellPrice` per unit. S5 ships vendor-only
/// (decision 13.1, option (c)): median and samples are always 0 and
/// the median history is a named follow-up — the grammar already
/// carries the full shape so that follow-up needs no wire change.
pub struct LgRecord {
    /// Asked item id (echoed so the client can match batched answers).
    pub item_id: u32,
    /// 7-day median buyout in copper, 0 = no market data.
    pub median: u32,
    /// `item_template.SellPrice` per unit, 0 = unknown item.
    pub vendor: u32,
    /// Observation count behind the median, 0 = no market data.
    pub samples: u32,
}

/// Formats an LG body: one `itemId,median,vendor,samples` record per
/// item, `;`-joined. Empty input formats to the empty body.
#[must_use]
pub fn format_lg(records: &[LgRecord]) -> String {
    records
        .iter()
        .map(|record| {
            format!(
                "{},{},{},{}",
                record.item_id, record.median, record.vendor, record.samples
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Strictly parses the upward `lg` argument to an item id (design
/// §10: reject, don't coerce `12abc`). Takes the first
/// whitespace-delimited token; it must be non-empty ASCII digits
/// fitting a `u32`. Returns `None` for empty, non-numeric, or
/// overflowing input — those lines drop silently.
#[must_use]
pub fn parse_lg_item_id(args: &str) -> Option<u32> {
    let token = args.split_whitespace().next()?;
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    token.parse::<u32>().ok()
}

/// Formats a VG body for one recipient. `self_in_melee` selects the
/// pull-at threshold the same way the threat manager switches
/// targets: 110 when the creature reaches the recipient with melee,
/// else 130 (design §7.2; the 110%/130% rule in
/// `mangos-threat` `select_next_victim`).
#[must_use]
pub fn format_vg(target: &str, rows: &[VgRow], self_in_melee: bool) -> String {
    use std::fmt::Write as _;
    let mut ordered: Vec<usize> = (0..rows.len()).collect();
    ordered.sort_by(|&a, &b| {
        rows[b]
            .threat
            .partial_cmp(&rows[a].threat)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let top = ordered.first().map_or(0.0, |&index| rows[index].threat);
    let pct_of_top = |threat: f32| -> u32 {
        if top <= 0.0 || threat <= 0.0 {
            0
        } else if threat >= top {
            100
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pct = (100.0 * threat / top).round() as u32;
            pct.min(100)
        }
    };
    let self_pos = ordered.iter().position(|&index| rows[index].is_self);
    let (rank, mine) = match self_pos {
        Some(pos) => {
            #[allow(clippy::cast_possible_truncation)]
            let rank = pos as u32 + 1;
            (rank, pct_of_top(rows[ordered[pos]].threat))
        }
        None => (0, 0),
    };
    let pull_at = if self_in_melee { 110 } else { 130 };
    let mut body = sanitize_rest(target);
    let capped: Vec<usize> = {
        let mut keep = ordered.clone();
        if keep.len() > VG_MAX_ENTRIES {
            keep.truncate(VG_MAX_ENTRIES);
            if let Some(pos) = self_pos
                && pos >= VG_MAX_ENTRIES
            {
                keep.push(ordered[pos]);
            }
        }
        keep
    };
    for index in capped {
        let row = &rows[index];
        let _ = write!(
            body,
            ";{},{},{}",
            sanitize_field(&row.name),
            pct_of_top(row.threat),
            u8::from(row.is_victim)
        );
    }
    let _ = write!(body, ";S,{rank},{mine},{pull_at}");
    body
}

// --- S6 (JEF-217): VS nameplate debuff timers (design §7.4) ---
//
// Body grammar exactly as `Plates/Plates.lua` `HandlePacket` splits
// it: `;` records, `,` fields. The first record is the unit name
// string verbatim (an unsplit record: commas safe, `;` never); every
// later record is `iconName,remainingMs`. The client keys timers by
// unit name and lower-cases icon names for lookup against the
// plate's debuff icons. `remainingMs` is milliseconds until expiry
// at send time — send remaining, never duration (the client starts
// its clock at receipt). Icon names are texture base names
// (`Spell_Shadow_ShadowWordPain`); see `spell_icons`.

/// One VS timer record: the debuff's icon base name plus remaining
/// milliseconds at send time.
pub struct VsRecord {
    /// Icon texture base name (case preserved; the client lower-cases).
    pub icon: String,
    /// Milliseconds until expiry at send time.
    pub remain_ms: u32,
}

/// Formats a VS body: the unit display name first, then one
/// `icon,remainMs` record per live harmful aura of the recipient's.
/// Empty records format to the bare unit name, which the client reads
/// as "clear this unit's timers" (its whole per-unit table). Records
/// whose icon is empty after hygiene are dropped — the client skips
/// records with an empty icon field.
#[must_use]
pub fn format_vs(unit: &str, records: &[VsRecord]) -> String {
    use std::fmt::Write as _;
    let mut body = sanitize_rest(unit);
    for record in records {
        let icon = sanitize_field(&record.icon);
        if icon.is_empty() {
            continue;
        }
        let _ = write!(body, ";{},{}", icon, record.remain_ms);
    }
    body
}

// --- S7 (JEF-218): AC achievements, points only (design §7.5) ---
//
// Body grammar exactly as `Achievements/Achievements.lua`
// `A.HandlePacket` splits it: the second-level kind letter is the
// first body character (one optional space tolerated), then `;`
// records, `,` fields. `L` replaces the earned set wholesale;
// `E` toasts newly earned; `P`/`C` carry progress/criterion values;
// `R` replaces the realm-first set; `F` announces one fresh claim;
// `I` answers a compare (`I <name>,-` when nobody matches).
// Points only, never power: no record grants items, titles with
// stats, mounts, or spells on either side.

/// Catalogue kind, mirroring client `Data.lua` `k` 1:1, plus the two
/// server readings of kindless rows: `CountedMeta` (rows with `cr`
/// but no `k`: continent/raid metas counted over earned sub-steps)
/// and `Meta` (`k = "meta"`: the realm-first explore-all feat).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AcKind {
    Level,
    Money,
    Skill,
    SkillsAt,
    Bags,
    Pets,
    Quests,
    ZoneQuests,
    Quest,
    Explore,
    Kill,
    Reputation,
    Exalted,
    HonorKills,
    BgWins,
    PvpRank,
    Item,
    CountedMeta,
    Meta,
}

/// One generated catalogue row: only the server-needed fields
/// (`id, p, k, kv, ga/gh, f, cl, rf, cr`). Display strings stay
/// client-side. Generated by
/// `scripts/generate_achievement_catalogue.py`; never hand-edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AcDef {
    /// Catalogue id.
    pub id: u32,
    /// Points (the `I` head total; the client recomputes when absent).
    pub points: u32,
    /// Progress-kind (or meta reading for kindless rows).
    pub kind: AcKind,
    /// Kind value (skill id, zone id, faction id, BG map id...).
    pub kv: Option<u32>,
    /// Alliance-side goal (counted kinds).
    pub ga: Option<u32>,
    /// Horde-side goal (counted kinds).
    pub gh: Option<u32>,
    /// Faction gate: 0 any, 1 Alliance, 2 Horde.
    pub faction: u8,
    /// Class gate bitmask (bit N = class id N); 0 = any class.
    pub classes: u16,
    /// Realm-first feat: never earned, only claimed via `R`/`F`.
    pub rf: bool,
    /// Sub-criteria `(criterion id, meta achievement id or 0)`.
    /// Meta links count from the earned set; plain criteria need a
    /// server mapping (none in this slice: they read 0).
    pub criteria: &'static [(u32, u32)],
}

/// Goal for a faction: Horde prefers `gh`, Alliance `ga`, each
/// falling back to the other (design §7.5 + client `goalFor`).
#[must_use]
pub const fn ac_goal(def: &AcDef, horde: bool) -> Option<u32> {
    if horde {
        match def.gh {
            Some(goal) => Some(goal),
            None => def.ga,
        }
    } else {
        match def.ga {
            Some(goal) => Some(goal),
            None => def.gh,
        }
    }
}

/// Formats earned bodies (`L` full set, `E` newly earned):
/// `id,earnedUnix;...` sorted by id for stable log diffing.
/// Empty input formats to the empty body (`L` with no rows clears).
#[must_use]
pub fn format_ac_earned(records: &[(u32, u32)]) -> String {
    let mut sorted: Vec<(u32, u32)> = records.to_vec();
    sorted.sort_unstable();
    sorted
        .iter()
        .map(|(id, at)| format!("{id},{at}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Formats a progress body: `id,value,goal;...` (goal always sent:
/// it overrides the catalogue when `> 0`, design §7.5).
#[must_use]
pub fn format_ac_progress(records: &[(u32, u32, u32)]) -> String {
    let mut sorted: Vec<(u32, u32, u32)> = records.to_vec();
    sorted.sort_unstable();
    sorted
        .iter()
        .map(|(id, value, goal)| format!("{id},{value},{goal}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Formats a criterion body: `criterionId,value;...`.
#[must_use]
pub fn format_ac_criteria(records: &[(u32, u32)]) -> String {
    let mut sorted: Vec<(u32, u32)> = records.to_vec();
    sorted.sort_unstable();
    sorted
        .iter()
        .map(|(id, value)| format!("{id},{value}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// One realm-first row: `(achievement id, player name, earned unix)`.
/// The name is a middle field: commas would shift it, so it is
/// sanitized as a non-trailing field (player names cannot contain
/// them anyway; this is defence in depth).
pub struct AcFirst<'a> {
    pub id: u32,
    pub name: &'a str,
    pub at: u32,
}

/// Formats realm-first bodies (`R` snapshot, `F` single claim):
/// `id,name,earnedUnix;...`.
#[must_use]
pub fn format_ac_firsts(records: &[AcFirst<'_>]) -> String {
    let mut sorted: Vec<(u32, String, u32)> = records
        .iter()
        .map(|row| (row.id, sanitize_field(row.name), row.at))
        .collect();
    sorted.sort_unstable();
    sorted
        .iter()
        .map(|(id, name, at)| format!("{id},{name},{at}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Standard 1.12 class tokens for the `I` head (colouring key).
/// Unknown ids fall back to the empty token (the client ignores it).
#[must_use]
pub const fn ac_class_token(class: u8) -> &'static str {
    match class {
        1 => "WARRIOR",
        2 => "PALADIN",
        3 => "HUNTER",
        4 => "ROGUE",
        5 => "PRIEST",
        7 => "SHAMAN",
        8 => "MAGE",
        9 => "WARLOCK",
        11 => "DRUID",
        _ => "",
    }
}

/// Formats an inspect answer: `name,classToken,points;id,date;...`
/// (`classToken` may be empty, `points` always sent; the client
/// recomputes from its catalogue when unparseable).
#[must_use]
pub fn format_ac_inspect(name: &str, class: u8, earned: &[(u32, u32)], points: u32) -> String {
    use std::fmt::Write as _;
    let mut body = format!(
        "{},{},{}",
        sanitize_field(name),
        ac_class_token(class),
        points
    );
    let mut sorted: Vec<(u32, u32)> = earned.to_vec();
    sorted.sort_unstable();
    for (id, at) in sorted {
        let _ = write!(body, ";{id},{at}");
    }
    body
}

/// Formats an inspect miss: `name,-` (the client toasts "nobody
/// called \<name\> was found on this realm").
#[must_use]
pub fn format_ac_inspect_missing(name: &str) -> String {
    format!("{},-", sanitize_field(name))
}

/// Upward `ac` verbs (design §7.5): `list` (throttled client-side)
/// and `inspect <Name>` (compare view). Anything else silent-drops.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AcUp {
    List,
    Inspect(String),
    Unknown,
}

/// Maximum inspected name length: well above the 1.12 create limit
/// (12) so grandfathered/test names still resolve; the lookup is
/// exact-then-case-insensitive through parameterized SQL and the
/// per-session rate limit, so length is only an allocation bound.
pub const AC_INSPECT_NAME_MAX: usize = 64;

/// Parses the args of `.wnl ac ...`: exactly `list`, or
/// `inspect <Name>` with a 1–64 character name (the client
/// pre-normalizes case, the server matches case- and then
/// case-insensitively). Longer/shorter/missing names drop.
#[must_use]
pub fn parse_ac_args(args: &str) -> AcUp {
    if args == "list" {
        return AcUp::List;
    }
    let Some(rest) = args.strip_prefix("inspect ") else {
        return AcUp::Unknown;
    };
    let name = rest.trim();
    if name.is_empty() || name.len() > AC_INSPECT_NAME_MAX {
        return AcUp::Unknown;
    }
    AcUp::Inspect(name.to_string())
}

/// Parses an `L`/`E` body back into `(id, date)` rows, mirroring
/// `A.HandlePacket`: records with unparseable ids are skipped,
/// missing dates read 0. Unknown ids are kept (the caller filters
/// against the catalogue, like `A.byId[id]`).
#[must_use]
pub fn parse_ac_earned(body: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for record in body.split(';') {
        if record.is_empty() {
            continue;
        }
        let mut fields = record.split(',');
        let Some(id) = fields.next().and_then(|f| f.parse::<u32>().ok()) else {
            continue;
        };
        let at = fields
            .next()
            .and_then(|f| f.parse::<u32>().ok())
            .unwrap_or(0);
        out.push((id, at));
    }
    out
}

/// Parses a `P` body into `(id, value, Option<goal>)` rows, mirroring
/// the handler (`g` overrides the catalogue only when `> 0`).
#[must_use]
pub fn parse_ac_progress(body: &str) -> Vec<(u32, u32, Option<u32>)> {
    let mut out = Vec::new();
    for record in body.split(';') {
        if record.is_empty() {
            continue;
        }
        let mut fields = record.split(',');
        let (Some(id), Some(value)) = (
            fields.next().and_then(|f| f.parse::<u32>().ok()),
            fields.next().and_then(|f| f.parse::<u32>().ok()),
        ) else {
            continue;
        };
        let goal = fields
            .next()
            .and_then(|f| f.parse::<u32>().ok())
            .filter(|goal| *goal > 0);
        out.push((id, value, goal));
    }
    out
}

/// Parses a `C` body into `(criterion id, value)` rows.
#[must_use]
pub fn parse_ac_criteria(body: &str) -> Vec<(u32, u32)> {
    parse_ac_earned(body)
}

/// Parses an `R`/`F` body into `(id, name, date)` rows, skipping
/// records with empty names like the handler.
#[must_use]
pub fn parse_ac_firsts(body: &str) -> Vec<(u32, String, u32)> {
    let mut out = Vec::new();
    for record in body.split(';') {
        if record.is_empty() {
            continue;
        }
        let mut fields = record.split(',');
        let (Some(id), Some(name), date) = (
            fields.next().and_then(|f| f.parse::<u32>().ok()),
            fields.next(),
            fields
                .next()
                .and_then(|f| f.parse::<u32>().ok())
                .unwrap_or(0),
        ) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        out.push((id, name.to_string(), date));
    }
    out
}

/// A parsed `I` body: head `(name, class token, optional points)`
/// plus earned `(id, date)` rows.
pub type AcInspect = (String, String, Option<u32>, Vec<(u32, u32)>);

/// Parses an `I` body into head + earned rows (`None` = miss line).
#[must_use]
pub fn parse_ac_inspect(body: &str) -> Option<AcInspect> {
    let mut records = body.split(';');
    let head = records.next()?;
    if head.is_empty() {
        return None;
    }
    let mut fields = head.split(',');
    let name = fields.next()?;
    if name.is_empty() {
        return None;
    }
    let class = fields.next()?.to_string();
    if class == "-" {
        return None;
    }
    let points = fields.next().and_then(|f| f.parse::<u32>().ok());
    let mut earned = Vec::new();
    for record in records {
        if record.is_empty() {
            continue;
        }
        let mut fields = record.split(',');
        let (Some(id), Some(at)) = (
            fields.next().and_then(|f| f.parse::<u32>().ok()),
            fields.next().and_then(|f| f.parse::<u32>().ok()),
        ) else {
            continue;
        };
        earned.push((id, at));
    }
    Some((name.to_string(), class, points, earned))
}

// --- S8 (JEF-219): RS free resets + SP dual specs (+ LL companion; PG waived) ---
//
// Body grammars exactly as `Talents/Talents.lua` splits them:
// `RS ok` or `RS err,<reason>` (`W.Split(body, ",")`, first field
// compared to literal `ok`); `SP <active>,<count>[,<secs>];name...`
// (records `;`-separated, head fields `,`-separated, names
// rest-of-record in order); `LL <spell> ;...` (records verbatim
// after `|`/control strip, `<= 80` chars shown).
// `PG` is waived in this slice: never sent (the client default
// keeps the pet bar), so no `PG` formatter exists here.
//
// Spec blobs (`wnl_character_spec.talents`) encode the live point
// distribution in character-save terms: `v1:<talentId>:<rank>,…`
// sorted by talent id, rank 0-based as `learn_talent` takes it.
// Empty string = unspent spec. The wire never carries blobs; they
// are hook-private storage (design §7.6).

/// Spec slots the wire promises (design §7.6: count = 2; the
/// grammar allows up to 4 without a client change).
pub const SPEC_COUNT: u8 = 2;
/// Hard ceiling the client enforces (`count > 4` ignored).
pub const SPEC_COUNT_MAX: u8 = 4;
/// Server-side name cap (design §7.6 stores max 40; the client
/// truncates display at 40 while rename caps at 20).
pub const SPEC_NAME_MAX: usize = 40;
/// `LL` record cap (client shows max 3 + "and N more").
pub const LL_NAME_MAX: usize = 80;

/// `RS` refusal reasons (design §7.6; unknown reasons render
/// verbatim client-side, so only these are ever emitted).
pub const RS_REASONS: [&str; 6] = [
    "combat", "instance", "dead", "cooldown", "nopoints", "disabled",
];

/// Formats an `RS` body: `ok`, or `err,<reason>`.
#[must_use]
pub fn format_rs_ok() -> String {
    "ok".to_string()
}

/// Formats an `RS err` body. `reason` must be one of
/// [`RS_REASONS`]; anything else is a caller bug, and the client
/// would show it verbatim — debug-assert rather than emit it.
#[must_use]
pub fn format_rs_err(reason: &str) -> String {
    debug_assert!(RS_REASONS.contains(&reason), "unknown RS reason");
    format!("err,{reason}")
}

/// A parsed `RS` body.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RsOutcome {
    Ok,
    Err(String),
}

/// Parses an `RS` body (`None` = neither `ok` nor `err`).
#[must_use]
pub fn parse_rs(body: &str) -> Option<RsOutcome> {
    let mut parts = body.splitn(2, ',');
    match parts.next()? {
        "ok" => Some(RsOutcome::Ok),
        "err" => Some(RsOutcome::Err(parts.next().unwrap_or("").to_string())),
        _ => None,
    }
}

/// One parsed `SP` body: active slot (1-based), slot count,
/// optional switch seconds, and names in slot order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpState {
    pub active: u8,
    pub count: u8,
    pub switch_secs: Option<u32>,
    pub names: Vec<String>,
}

/// Formats an `SP` body: `<active>,<count>[,<secs>];name1;…`.
/// Names sanitize like titles (commas survive; `;` never) and
/// truncate at [`SPEC_NAME_MAX`]; missing names format empty
/// (the client falls back to `Spec <n>`).
#[must_use]
pub fn format_sp(active: u8, count: u8, switch_secs: u32, names: &[String]) -> String {
    use std::fmt::Write as _;
    let mut body = format!("{active},{count},{switch_secs}");
    for index in 0..count {
        let name = names.get(usize::from(index)).map_or("", String::as_str);
        let mut clean = sanitize_rest(name);
        if clean.len() > SPEC_NAME_MAX {
            while !clean.is_char_boundary(SPEC_NAME_MAX) {
                clean.pop();
            }
            clean.truncate(SPEC_NAME_MAX);
        }
        let _ = write!(body, ";{clean}");
    }
    body
}

/// Parses an `SP` body (`None` = head unparsable or outside
/// `1 ≤ active ≤ count ≤ 4`, which the client ignores).
#[must_use]
pub fn parse_sp(body: &str) -> Option<SpState> {
    let (head, names) = match body.split_once(';') {
        Some((head, _)) => (head, body),
        None => (body, body),
    };
    let mut fields = head.split(',');
    let active: u8 = fields.next()?.parse().ok()?;
    let count: u8 = fields.next()?.parse().ok()?;
    if count < 1 || active < 1 || active > count || count > SPEC_COUNT_MAX {
        return None;
    }
    let switch_secs = fields.next().and_then(|f| f.parse::<u32>().ok());
    let mut tail = names.split(';');
    tail.next();
    let mut out = Vec::new();
    for _ in 0..count {
        out.push(tail.next().unwrap_or("").to_string());
    }
    Some(SpState {
        active,
        count,
        switch_secs,
        names: out,
    })
}

/// Strictly parses the upward `spec <n>` argument to a 1-based
/// slot number (design §10: reject, don't coerce `12abc`).
#[must_use]
pub fn parse_spec_num(args: &str) -> Option<u8> {
    let token = args.split_whitespace().next()?;
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    token.parse::<u8>().ok()
}

/// Strictly parses the upward `specname <n> <name…>` arguments:
/// slot number plus the rest of the line verbatim (client-side
/// the name strip is `[;,|%c]`; the server re-sanitizes at the
/// store). Returns `None` for a missing/illegal slot or an empty
/// name after trimming.
#[must_use]
pub fn parse_specname(args: &str) -> Option<(u8, String)> {
    let (num, name) = args.split_once(char::is_whitespace)?;
    let slot = parse_spec_num(num)?;
    if slot == 0 {
        return None;
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    Some((slot, name))
}

/// Sanitizes one spec name for storage: strips `; , |` and
/// control characters (commas do not survive: names are `;`
/// records and the head is `,`-joined, so a comma would shift
/// fields), truncates at [`SPEC_NAME_MAX`]. Empty after
/// sanitizing means "no name" (client falls back to `Spec <n>`).
#[must_use]
pub fn sanitize_spec_name(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| {
            if c == ',' || c == ';' || c == '|' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    if clean.len() > SPEC_NAME_MAX {
        while !clean.is_char_boundary(SPEC_NAME_MAX) {
            clean.pop();
        }
        clean.truncate(SPEC_NAME_MAX);
    }
    clean
}

/// Encodes a live point distribution as a storage blob:
/// `v1:<talentId>:<rank>,…` sorted by talent id (`rank` 0-based
/// as `learn_talent` takes it). Empty input encodes to the empty
/// string = unspent spec. The wire never carries blobs.
#[must_use]
pub fn encode_spec_blob(points: &[(u32, u32)]) -> String {
    use std::fmt::Write as _;
    if points.is_empty() {
        return String::new();
    }
    let mut sorted = points.to_vec();
    sorted.sort_unstable();
    let mut blob = String::from("v1:");
    for (index, (talent, rank)) in sorted.iter().enumerate() {
        if index > 0 {
            blob.push(',');
        }
        let _ = write!(blob, "{talent}:{rank}");
    }
    blob
}

/// Decodes a storage blob (`Some(vec![])` = unspent spec;
/// `None` = corrupt: wrong version, non-numeric, or empty
/// entries — callers fall back to the empty spec, never to
/// live-state guessing).
#[must_use]
pub fn decode_spec_blob(blob: &str) -> Option<Vec<(u32, u32)>> {
    if blob.is_empty() {
        return Some(Vec::new());
    }
    let rest = blob.strip_prefix("v1:")?;
    if rest.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for entry in rest.split(',') {
        let (talent, rank) = entry.split_once(':')?;
        if talent.is_empty()
            || rank.is_empty()
            || !talent.bytes().all(|b| b.is_ascii_digit())
            || !rank.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        out.push((talent.parse::<u32>().ok()?, rank.parse::<u32>().ok()?));
    }
    Some(out)
}

/// Formats an `LL` body: `;`-joined learned-spell names
/// (`≤ 80` chars after `|`/control strip; empties dropped —
/// the client shows the same filter).
#[must_use]
pub fn format_ll(spells: &[String]) -> String {
    spells
        .iter()
        .map(|name| {
            name.chars()
                .filter(|c| *c != '|' && !c.is_control())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty() && name.len() <= LL_NAME_MAX)
        .collect::<Vec<_>>()
        .join(";")
}

// --- S9 (JEF-220): AL merged area loot (design §7.7) ---
//
// Body grammar exactly as `Loot/Loot.lua` `W:RegisterModule("AL")`
// splits it: `;` records, `,` fields. Head record
// `<corpseCount>,<totalCopper>`; then one record per loot-window
// slot (1-based, matching the client's loot slot order) carrying
// the 1-based source corpse index (display grouping/recap only).
// The wire is pure numbers (`,;` hygiene is vacuous), so the only
// formatter rule is positional: head first, then slot records in
// window order.

/// One AL slot record: 1-based loot-window slot plus the 1-based
/// source corpse index whose item fills it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AlSlot {
    /// 1-based loot-window slot.
    pub slot: u32,
    /// 1-based source corpse index (1 = the opened corpse).
    pub source: u32,
}

/// Formats an AL body: `<corpses>,<copper>;slot,source;...`.
/// Records with a zero slot or source are dropped: the client
/// skips records where either field is `< 1`.
#[must_use]
pub fn format_al(corpses: u32, copper: u32, slots: &[AlSlot]) -> String {
    use std::fmt::Write as _;
    let mut body = format!("{corpses},{copper}");
    for slot in slots {
        if slot.slot < 1 || slot.source < 1 {
            continue;
        }
        let _ = write!(body, ";{},{}", slot.slot, slot.source);
    }
    body
}

/// A parsed AL body: merged corpse count, total copper across the
/// merge, and the per-slot source mapping in window order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlBody {
    /// Merged corpse count (always `>= 1` when parsed).
    pub corpses: u32,
    /// Total copper across all merged corpses.
    pub copper: u32,
    /// Per-slot source mapping (records the client would skip —
    /// unparseable or `< 1` fields — are dropped).
    pub slots: Vec<AlSlot>,
}

/// Parses an AL body back, mirroring `Loot.lua` `W:RegisterModule("AL")`:
/// `None` for an empty body or a head whose corpse count is missing,
/// unparseable, or `< 1` (the client returns without touching `L.al`);
/// copper defaults to `0` like the client's `tonumber(...) or 0`.
/// Field parsing is strict ASCII digits (design §10: reject, don't
/// coerce `12abc`); surrounding whitespace is trimmed to match Lua's
/// `tonumber` on the head fields.
#[must_use]
pub fn parse_al(body: &str) -> Option<AlBody> {
    fn num(field: &str) -> Option<u32> {
        let trimmed = field.trim();
        if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        trimmed.parse::<u32>().ok()
    }
    let mut records = body.split(';');
    let head = records.next()?;
    let mut head_fields = head.split(',');
    let corpses = head_fields.next().and_then(num)?;
    if corpses < 1 {
        return None;
    }
    let copper = head_fields.next().and_then(num).unwrap_or(0);
    let mut slots = Vec::new();
    for record in records {
        if record.is_empty() {
            continue;
        }
        let mut fields = record.split(',');
        let (Some(slot), Some(source)) = (fields.next().and_then(num), fields.next().and_then(num))
        else {
            continue;
        };
        if slot < 1 || source < 1 {
            continue;
        }
        slots.push(AlSlot { slot, source });
    }
    Some(AlBody {
        corpses,
        copper,
        slots,
    })
}

// --- S10 (JEF-221): NP zone service NPCs (design §7.8) ---
//
// Body grammar exactly as `Quests/Tracking.lua` `HandleNpcs` splits
// it: `;` records, `,` fields (`W.Split` keeps empties, no rejoin).
// First record is the bare AreaTable zone id; every later record is
// `npcEntry,x,y,flags,name[,subname]`. Records whose x/y do not
// parse or whose name is empty are skipped; `flags` is upper-cased
// by the client; `subname` reads `f[6]` only, so a comma inside it
// would truncate (never break) the record — the server strips
// commas anyway so the shown text matches the stored one.

/// `creature_template.npcflags` bits behind the six NP service
/// roles (`Tracking.lua:24-32`; values from
/// `vmangos/src/game/Objects/UnitDefines.h`). Repair is `0x4000`
/// (auctioneer owns `0x1000`).
pub const NPC_FLAG_VENDOR: u32 = 0x0000_0004;
/// Flight-master bit behind the `F` role.
pub const NPC_FLAG_FLIGHTMASTER: u32 = 0x0000_0008;
/// Trainer bit behind the `T` role.
pub const NPC_FLAG_TRAINER: u32 = 0x0000_0010;
/// Innkeeper bit behind the `I` role.
pub const NPC_FLAG_INNKEEPER: u32 = 0x0000_0080;
/// Banker bit behind the `B` role.
pub const NPC_FLAG_BANKER: u32 = 0x0000_0100;
/// Repair bit behind the `R` role.
pub const NPC_FLAG_REPAIR: u32 = 0x0000_4000;

/// Canonical wire order of the role letters (`SERVICE_ORDER`).
pub const NP_ROLE_ORDER: [char; 6] = ['R', 'V', 'F', 'I', 'T', 'B'];

/// Derives the NP role-flag subset from `creature_template`
/// `npcflags` plus vendor/trainer table presence (design §7.8):
/// `R` repair, `V` vendor (flag *and* vendor items — a flag-only
/// row sells nothing), `F` flight master, `I` innkeeper, `T`
/// trainer (flag *and* trainer spells — a flag-only row trains
/// nothing), `B` banker. Canonical `RVFITB` order; empty when the
/// entry serves no tracked role (gossip, auctioneer, and every
/// other flag never surface).
#[must_use]
pub fn np_role_flags(npc_flags: u32, has_vendor_items: bool, has_trainer_spells: bool) -> String {
    let mut out = String::new();
    if npc_flags & NPC_FLAG_REPAIR != 0 {
        out.push('R');
    }
    if npc_flags & NPC_FLAG_VENDOR != 0 && has_vendor_items {
        out.push('V');
    }
    if npc_flags & NPC_FLAG_FLIGHTMASTER != 0 {
        out.push('F');
    }
    if npc_flags & NPC_FLAG_INNKEEPER != 0 {
        out.push('I');
    }
    if npc_flags & NPC_FLAG_TRAINER != 0 && has_trainer_spells {
        out.push('T');
    }
    if npc_flags & NPC_FLAG_BANKER != 0 {
        out.push('B');
    }
    out
}

/// One NP record: `npcEntry,x,y,flags,name[,subname]`. `flags` is
/// the canonical subset from [`np_role_flags`]; `sub` is the
/// template subname (`None` omits the field — the client then falls
/// back to its built-in table by entry).
pub struct NpRecord {
    /// Creature entry (the client's class fallback key).
    pub entry: u32,
    /// Zone fractions (0..1), formatted by [`fmt_coord`].
    pub x: f32,
    /// Zone fractions (0..1), formatted by [`fmt_coord`].
    pub y: f32,
    /// Canonical `RVFITB` subset, never empty on the wire.
    pub flags: String,
    /// Display name (non-trailing field: no separators).
    pub name: String,
    /// Subname (`<…>` tooltip line; `None` omits the field).
    pub sub: Option<String>,
}

/// Formats an NP body: the bare `AreaTable` zone id first, then one
/// record per service NPC. Empty input formats to the bare zone id,
/// which the client reads as "no service icons here" (and still
/// sets `realmPlus`). Records with empty flags or empty names are
/// dropped — the client would render nothing for them anyway.
#[must_use]
pub fn format_np(zone_id: u32, records: &[NpRecord]) -> String {
    use std::fmt::Write as _;
    let mut body = zone_id.to_string();
    for record in records {
        if record.flags.is_empty() {
            continue;
        }
        let name = sanitize_field(&record.name);
        if name.is_empty() {
            continue;
        }
        let _ = write!(
            body,
            ";{},{},{},{},{}",
            record.entry,
            fmt_coord(record.x),
            fmt_coord(record.y),
            record.flags,
            name
        );
        if let Some(sub) = &record.sub {
            let clean = sanitize_field(sub);
            if !clean.is_empty() {
                body.push(',');
                body.push_str(&clean);
            }
        }
    }
    body
}

/// A parsed NP record, mirroring `HandleNpcs` field reads: entry
/// may be unparseable (`None`, kept like the client's unguarded
/// `tonumber`), flags upper-cased, sub from `f[6]` only.
#[derive(Clone, Debug, PartialEq)]
pub struct NpParsed {
    /// Creature entry (`None` when the field is not numeric).
    pub entry: Option<u32>,
    /// Zone fractions as sent.
    pub x: f32,
    /// Zone fractions as sent.
    pub y: f32,
    /// Role flags, upper-cased like the client reads them.
    pub flags: String,
    /// Display name (never empty: empty names are skipped).
    pub name: String,
    /// Subname (`None` when the record has no sixth field).
    pub sub: Option<String>,
}

/// Parses an NP body back (`None` = empty body or unparseable zone
/// head). Records with unparseable x/y or empty names are skipped,
/// exactly like `HandleNpcs`.
#[must_use]
pub fn parse_np(body: &str) -> Option<(u32, Vec<NpParsed>)> {
    if body.is_empty() {
        return None;
    }
    let mut records = body.split(';');
    let zone: u32 = records.next()?.parse().ok()?;
    let mut out = Vec::new();
    for record in records {
        if record.is_empty() {
            continue;
        }
        let f: Vec<&str> = record.split(',').collect();
        if f.len() < 5 {
            continue;
        }
        let (Ok(x), Ok(y)) = (f[1].parse::<f32>(), f[2].parse::<f32>()) else {
            continue;
        };
        if f[4].is_empty() {
            continue;
        }
        out.push(NpParsed {
            entry: f[0].parse::<u32>().ok(),
            x,
            y,
            flags: f[3].to_ascii_uppercase(),
            name: f[4].to_string(),
            sub: f.get(5).filter(|s| !s.is_empty()).map(|s| (*s).to_string()),
        });
    }
    Some((zone, out))
}

// --- S11 (JEF-222): CL enemy cast data (design §7.9) ---
//
// Body grammar exactly as `Casting/Casting.lua` `HandlePacket`
// splits it: `,` fields via `W.Split` (empties kept). Start:
// `<role>,<caster>,<spell>,<durMs>,<interruptible>[,<icon>][,<channel>]`;
// stop: `stop,<role>,<caster>,<interrupted>`. `role` is `target`
// (the recipient's selection: drives the target bar) or `plate`
// (nameplate bar only); the client records every cast either way.
// `durMs` is the full/channel duration in ms at send time — cast
// pushback re-sends a fresh start with the new remaining total, so
// bars track duration changes. `interruptible` reads
// `f[5] ~= "0"` (anything but literal `0` counts), so the server
// emits strict `1`/`0`. `icon` is the texture base name
// (`Spell_Shadow_ShadowBolt`, resolved through `spell_icons`);
// `channel=1` renders countdown-style. `stop` closes the bar:
// `interrupted 1` flashes red, `0` hides quietly on finish.

/// CL cast-bar role (design §7.9): `target` for recipients whose
/// current selection is the caster, `plate` for other in-range
/// recipients.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClRole {
    Target,
    Plate,
}

impl ClRole {
    /// Wire text (`target` / `plate`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Target => "target",
            Self::Plate => "plate",
        }
    }

    /// Handler-faithful read: only literal `plate` selects the
    /// nameplate bar; anything else (including empty) drives the
    /// target-bar path the way `role == "target"` does.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        if text == "plate" {
            Self::Plate
        } else {
            Self::Target
        }
    }
}

/// One CL start body: a cast the recipient should time.
pub struct ClStart {
    /// `target` (selection) or `plate` (in range).
    pub role: ClRole,
    /// Caster display name (the client's per-caster key;
    /// same-name casters collide — accepted client limit).
    pub caster: String,
    /// Spell display name.
    pub spell: String,
    /// Full/channel duration in ms at send time (a pushback
    /// re-send carries the new remaining total instead).
    pub dur_ms: u32,
    /// This realm models no interrupt immunity: every timed cast
    /// can be interrupted, so the service always sends `true`.
    /// The grammar still carries `false` for a future model.
    pub interruptible: bool,
    /// Texture base name (`None` omits the field; the client
    /// falls back to its default sentry icon).
    pub icon: Option<String>,
    /// Countdown-style (channel) rendering.
    pub channel: bool,
}

/// Formats a CL start body:
/// `role,caster,spell,durMs,interruptible[,icon][,channel]`.
/// Caster/spell are non-trailing fields (separators stripped);
/// the icon placeholder is kept when `channel` is set without an
/// icon (`...,1,,1`) so the channel flag keeps its position.
#[must_use]
pub fn format_cl_start(start: &ClStart) -> String {
    use std::fmt::Write as _;
    let mut body = format!(
        "{},{},{},{},{}",
        start.role.as_str(),
        sanitize_field(&start.caster),
        sanitize_field(&start.spell),
        start.dur_ms,
        u8::from(start.interruptible),
    );
    let icon = start
        .icon
        .as_ref()
        .map(|icon| sanitize_field(icon))
        .filter(|clean| !clean.is_empty());
    if start.channel || icon.is_some() {
        let _ = write!(body, ",{}", icon.as_deref().unwrap_or(""));
        if start.channel {
            body.push_str(",1");
        }
    }
    body
}

/// Formats a CL stop body: `stop,role,caster,interrupted`.
#[must_use]
pub fn format_cl_stop(role: ClRole, caster: &str, interrupted: bool) -> String {
    format!(
        "stop,{},{},{}",
        role.as_str(),
        sanitize_field(caster),
        u8::from(interrupted),
    )
}

/// A parsed CL body, mirroring `HandlePacket` field reads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClBody {
    Start {
        role: ClRole,
        caster: String,
        spell: String,
        dur_ms: u32,
        interruptible: bool,
        icon: Option<String>,
        channel: bool,
    },
    Stop {
        role: ClRole,
        caster: String,
        interrupted: bool,
    },
}

/// Parses a CL body back (`None` = empty body). Lenient like the
/// handler: `stop` reads role/caster/interrupted positionally
/// (missing fields default as the handler's `or` chain does);
/// a start reads `durMs` with `tonumber … or 0`, interruptible
/// as `f[5] ~= "0"` (missing counts as interruptible), and the
/// icon/channel trailers only when present.
#[must_use]
pub fn parse_cl(body: &str) -> Option<ClBody> {
    if body.is_empty() {
        return None;
    }
    let fields: Vec<&str> = body.split(',').collect();
    if fields.first() == Some(&"stop") {
        let role = ClRole::parse(fields.get(1).copied().unwrap_or("target"));
        let caster = fields.get(2).copied().unwrap_or("").to_string();
        let interrupted = fields.get(3).copied() == Some("1");
        return Some(ClBody::Stop {
            role,
            caster,
            interrupted,
        });
    }
    let role = ClRole::parse(fields.first().copied().unwrap_or("target"));
    let caster = fields.get(1).copied().unwrap_or("").to_string();
    let spell = fields.get(2).copied().unwrap_or("").to_string();
    let dur_ms = fields
        .get(3)
        .copied()
        .unwrap_or("0")
        .trim()
        .parse::<u32>()
        .unwrap_or(0);
    let interruptible = fields.get(4).is_none_or(|flag| *flag != "0");
    let icon = fields
        .get(5)
        .filter(|icon| !icon.is_empty())
        .map(|icon| (*icon).to_string());
    let channel = fields.get(6).copied() == Some("1");
    Some(ClBody::Start {
        role,
        caster,
        spell,
        dur_ms,
        interruptible,
        icon,
        channel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Client-side reassembly ported from `WenillaCore.lua`
    /// `HandlePayload` (the oracle for [`encode`]).
    fn client_reassemble(lines: &[String]) -> Option<String> {
        let mut buffers: std::collections::HashMap<String, (usize, Vec<Option<String>>)> =
            std::collections::HashMap::new();
        let mut delivered: Option<String> = None;
        for line in lines {
            let sp = line.find(' ')?;
            let tag = line[..sp].to_ascii_uppercase();
            let rest = &line[sp + 1..];
            let mut nums = rest.splitn(4, ' ');
            let (seq, frac, body) = (nums.next()?, nums.next()?, {
                let mut tail = String::new();
                for (idx, part) in nums.enumerate() {
                    if idx > 0 {
                        tail.push(' ');
                    }
                    tail.push_str(part);
                }
                tail
            });
            let (idx, total) = frac.split_once('/')?;
            let (seq_n, idx_n, total_n): (usize, usize, usize) =
                (seq.parse().ok()?, idx.parse().ok()?, total.parse().ok()?);
            if idx_n < 1 || idx_n > total_n || total_n > 64 {
                return Some(rest.to_string());
            }
            if total_n <= 1 {
                return Some(body);
            }
            let _ = seq_n;
            let key = format!("{tag}:{seq}");
            let entry = buffers.entry(key).or_insert_with(|| {
                let mut chunks = Vec::new();
                chunks.resize(total_n + 1, None);
                (total_n, chunks)
            });
            if entry.1[idx_n].is_none() {
                entry.1[idx_n] = Some(body);
            }
            if entry.1[1..=entry.0].iter().all(Option::is_some) {
                let mut full = String::new();
                for chunk in entry.1.iter().skip(1).take(entry.0) {
                    full.push_str(chunk.as_ref().expect("present"));
                }
                delivered = Some(full);
            }
        }
        delivered
    }

    #[test]
    fn hi_body_with_and_without_caps() {
        assert_eq!(hi_body("1", &[]), "HI 1");
        assert_eq!(hi_body("1", &["Quests", "CP"]), "HI 1 Quests,CP");
        // `parse_hi_body` takes the payload after `HI `.
        let (version, caps) = parse_hi_body("1 Quests,CP");
        assert_eq!(version, "1");
        assert_eq!(caps, vec!["Quests".to_string(), "CP".to_string()]);
        let (version, caps) = parse_hi_body("1");
        assert_eq!(version, "1");
        assert!(caps.is_empty());
    }

    #[test]
    fn parse_command_shapes() {
        assert_eq!(
            parse_command(".wnl hi 1.1.0"),
            Some(("hi".to_string(), "1.1.0".to_string()))
        );
        assert_eq!(
            parse_command(".WNL HI 1.1.0"),
            Some(("hi".to_string(), "1.1.0".to_string()))
        );
        assert_eq!(parse_command(".wnl"), Some((String::new(), String::new())));
        // Two-word verbs keep the remainder verbatim (case included).
        assert_eq!(
            parse_command(".wnl ch inspect FooBar"),
            Some(("ch".to_string(), "inspect FooBar".to_string()))
        );
        assert_eq!(
            parse_command(".wnl specname 1 My Spec"),
            Some(("specname".to_string(), "1 My Spec".to_string()))
        );
        // No separator: ordinary speech, never consumed.
        assert_eq!(parse_command(".wnlfoo"), None);
        assert_eq!(parse_command("hello"), None);
        assert_eq!(parse_command(".wn"), None);
        assert_eq!(parse_command(""), None);
    }

    #[test]
    fn encode_short_body_is_single_line() {
        assert_eq!(encode("HI", "1", 7), vec!["HI 1".to_string()]);
        assert_eq!(encode("CP", "", 7), vec!["CP".to_string()]);
        let body = "x".repeat(MAX_LINE_LEN - "CP ".len());
        assert_eq!(encode("CP", &body, 3), vec![format!("CP {body}")]);
    }

    #[test]
    fn encode_chunked_round_trips_through_client_logic() {
        let body = "quest-titleвижимость,".repeat(40);
        let lines = encode("CP", &body, 42);
        assert!(lines.len() > 1 && lines.len() <= MAX_CHUNKS);
        for line in &lines {
            assert!(line.len() + CARRIER_PREFIX_LEN <= MAX_CARRIER_TEXT);
            assert!(line.starts_with("CP 42 "));
        }
        assert_eq!(client_reassemble(&lines).as_deref(), Some(body.as_str()));
    }

    #[test]
    fn encode_never_splits_utf8() {
        let body = "é".repeat(300);
        let lines = encode("VG", &body, 1);
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(line.len() + CARRIER_PREFIX_LEN <= MAX_CARRIER_TEXT);
        }
        assert_eq!(client_reassemble(&lines).as_deref(), Some(body.as_str()));
    }

    #[test]
    fn encode_rejects_over_64_chunks_like_the_client() {
        let body = "y".repeat(MAX_LINE_LEN * (MAX_CHUNKS + 4));
        let lines = encode("CP", &body, 9);
        // Family-bug fallback: one unchunked line, read as a plain body.
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn classify_routes_second_hellos_and_known_verbs() {
        assert!(matches!(classify("hi", "1.1.0"), WnlCmd::Hi));
        assert!(matches!(classify("tm", "hi"), WnlCmd::Tm(_)));
        assert!(matches!(classify("wf", "hi"), WnlCmd::Wf(_)));
        assert!(matches!(classify("gm", "hi"), WnlCmd::Gm(_)));
        assert!(matches!(classify("ac", "list"), WnlCmd::Family(_, _)));
        assert!(matches!(classify("lg", "1234"), WnlCmd::Family(_, _)));
        // The S1 selftest hook is retired: unknown verb, never promotes.
        assert!(matches!(classify("selftest", ""), WnlCmd::Unknown(_, _)));
        assert!(!is_known_verb("selftest"));
        assert!(matches!(classify("frobnicate", ""), WnlCmd::Unknown(_, _)));
        assert!(matches!(classify("", ""), WnlCmd::Empty));
        // Bug-line style opaque tokens never promote.
        assert!(!is_known_verb("b.line"));
        assert!(is_known_verb("worldoff"));
    }

    #[test]
    fn sanitizers_and_split_keep_empty_fields() {
        assert_eq!(sanitize_field("a,b;c|d~e\tf\ng"), "a b c d e f g");
        assert_eq!(sanitize_rest("a,b;c|d\ne"), "a,b c d e");
        assert_eq!(split_keep("a,,c", ','), vec!["a", "", "c"]);
    }

    // --- S3 family grammar: client-parse oracles ported from
    // `Quests/Nodes.lua` (`HandlePins`, `HandleNearby`, `HandleMeta`).

    /// Parsed CP pin: id, x, y, kind, targets, title.
    type TestPin = (String, f64, f64, String, Vec<(char, u32)>, Option<String>);
    /// Parsed QZ record: id, x, y, title.
    type TestNearby = (u32, f64, f64, String);
    /// Parsed QM record: id, chain pos/len, xp, turn-in, title.
    type TestMeta = (u32, u32, u32, u32, Option<(String, f64, f64)>, String);

    /// `HandlePins` pin parse: `x,y` must parse, kind upper-cased
    /// with `:` suffixes, title rejoined from field 5 on.
    fn parse_cp_pin(record: &str) -> Option<TestPin> {
        let f: Vec<&str> = record.split(',').collect();
        if f.len() < 4 {
            return None;
        }
        let x: f64 = f[1].parse().ok()?;
        let y: f64 = f[2].parse().ok()?;
        let upper = f[3].to_ascii_uppercase();
        let kind_field: Vec<&str> = upper.split(':').collect();
        let mut kind = kind_field[0].to_string();
        if kind != "OBJ" && kind != "GIVER" && kind != "TURNIN" {
            kind = "OBJ".to_string();
        }
        let mut targets = Vec::new();
        for suffix in &kind_field[1..] {
            let (letter, num) = suffix.split_at(1);
            if let Ok(id) = num.parse::<u32>() {
                targets.push((
                    letter
                        .chars()
                        .next()
                        .expect("nonempty")
                        .to_ascii_lowercase(),
                    id,
                ));
            }
        }
        let title = if f.len() > 4 {
            let joined = f[4..].join(",");
            if joined.is_empty() {
                None
            } else {
                Some(joined)
            }
        } else {
            None
        };
        Some((f[0].to_string(), x, y, kind, targets, title))
    }

    #[test]
    fn cp_format_round_trips_through_handle_pins() {
        let body = format_cp(&[
            CpPin {
                quest_id: 414,
                x: 0.5123,
                y: 0.7,
                kind: CpKind::Obj,
                targets: vec![('m', 123), ('i', 456)],
                title: Some("Kobold Vermin, really".to_string()),
            },
            CpPin {
                quest_id: 415,
                x: 0.1,
                y: 0.2,
                kind: CpKind::TurnIn,
                targets: Vec::new(),
                title: None,
            },
            // Hostile separators in the title cannot break the record.
            CpPin {
                quest_id: 416,
                x: 0.3,
                y: 0.4,
                kind: CpKind::Giver,
                targets: vec![('!', 1), ('o', 77)],
                title: Some("a;b|c\nd".to_string()),
            },
        ]);
        let mut records: Vec<&str> = body.split(';').collect();
        assert_eq!(records.len(), 3);
        // No record may start with `<digits> <digits>/<digits>`: that
        // shape would be misread as a chunk header (design §3.3).
        for record in &records {
            let head = record.split(' ').next().unwrap_or("");
            assert!(
                !(head.contains('/') && head.chars().next().is_some_and(|c| c.is_ascii_digit())),
                "chunk-shaped record head: {head}"
            );
        }
        let (id, x, y, kind, targets, title) = parse_cp_pin(records.remove(0)).expect("pin 1");
        assert_eq!((id.as_str(), kind.as_str()), ("414", "OBJ"));
        assert!((x - 0.5123).abs() < 1e-4 && (y - 0.7).abs() < 1e-4);
        assert_eq!(targets, vec![('m', 123), ('i', 456)]);
        assert_eq!(title.as_deref(), Some("Kobold Vermin, really"));
        let (_, _, _, kind, targets, title) = parse_cp_pin(records.remove(0)).expect("pin 2");
        assert_eq!(kind, "TURNIN");
        assert!(targets.is_empty() && title.is_none());
        let (_, _, _, kind, targets, title) = parse_cp_pin(records.remove(0)).expect("pin 3");
        assert_eq!(kind, "GIVER");
        // Non-alphanumeric suffix letters are filtered, never emitted.
        assert_eq!(targets, vec![('o', 77)]);
        assert_eq!(title.as_deref(), Some("a b c d"));
        assert_eq!(format_cp(&[]), "");
    }

    /// `HandleNearby` parse: first record is the bare zone id;
    /// records need `f[7]` and numeric `x,y`.
    fn parse_qz(body: &str) -> (Option<u32>, Vec<TestNearby>) {
        let recs: Vec<&str> = body.split(';').collect();
        let zone = recs.first().and_then(|head| head.parse::<u32>().ok());
        let mut out = Vec::new();
        for record in recs.iter().skip(1) {
            let f: Vec<&str> = record.split(',').collect();
            if f.len() < 7 {
                continue;
            }
            let (Ok(id), Ok(x), Ok(y)) = (
                f[0].parse::<u32>(),
                f[1].parse::<f64>(),
                f[2].parse::<f64>(),
            ) else {
                continue;
            };
            out.push((id, x, y, f[6..].join(",")));
        }
        (zone, out)
    }

    #[test]
    fn qz_format_round_trips_through_handle_nearby() {
        let body = format_qz(
            12,
            &[
                QzRecord {
                    quest_id: 414,
                    x: 0.25,
                    y: 0.75,
                    level: 5,
                    min_level: 1,
                    giver: "Marshal, Mc;Bride".to_string(),
                    title: "Kobold Camp Cleanup".to_string(),
                },
                // Title-less records are dropped server-side (the
                // client would skip them anyway).
                QzRecord {
                    quest_id: 999,
                    x: 0.5,
                    y: 0.5,
                    level: 1,
                    min_level: 1,
                    giver: String::new(),
                    title: String::new(),
                },
            ],
        );
        let (zone, recs) = parse_qz(&body);
        assert_eq!(zone, Some(12));
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].0, 414);
        assert!((recs[0].1 - 0.25).abs() < 1e-4);
        assert_eq!(recs[0].3, "Kobold Camp Cleanup");
        assert!(
            body.contains("Marshal  Mc Bride"),
            "giver sanitized: {body}"
        );
        assert_eq!(format_qz(12, &[]), "12");
    }

    /// `HandleMeta` parse: records need `f[9]`; turn-in block
    /// present iff npc non-empty or `turnInX` parses.
    fn parse_qm(body: &str) -> Vec<TestMeta> {
        let mut out = Vec::new();
        for record in body.split(';') {
            let f: Vec<&str> = record.split(',').collect();
            if f.len() < 9 {
                continue;
            }
            let title = f[8..].join(",");
            let turn_in = if !f[7].is_empty() || f[4].parse::<f64>().is_ok() {
                let (x, y) = (f[4].parse().unwrap_or(0.0), f[5].parse().unwrap_or(0.0));
                Some((f[7].to_string(), x, y))
            } else {
                None
            };
            out.push((
                f[0].parse().unwrap_or(0),
                f[1].parse().unwrap_or(0),
                f[2].parse().unwrap_or(0),
                f[3].parse().unwrap_or(0),
                turn_in,
                title,
            ));
        }
        out
    }

    #[test]
    fn qm_format_round_trips_through_handle_meta() {
        let body = format_qm(&[
            QmRecord {
                quest_id: 414,
                chain_pos: 1,
                chain_len: 3,
                xp: 250,
                turn_in: Some(QmTurnIn {
                    x: Some(0.61),
                    y: Some(0.42),
                    zone_id: Some(12),
                    npc: "Marshal McBride".to_string(),
                }),
                title: "Kobold Camp Cleanup, part 1".to_string(),
            },
            QmRecord {
                quest_id: 999,
                chain_pos: 0,
                chain_len: 0,
                xp: 0,
                turn_in: None,
                title: String::new(),
            },
        ]);
        let recs = parse_qm(&body);
        assert_eq!(recs.len(), 1);
        let (id, pos, len, xp, turn_in, title) = &recs[0];
        assert_eq!((*id, *pos, *len, *xp), (414, 1, 3, 250));
        let (npc, x, y) = turn_in.as_ref().expect("turn-in block");
        assert_eq!(npc, "Marshal McBride");
        assert!((x - 0.61).abs() < 1e-4 && (y - 0.42).abs() < 1e-4);
        assert_eq!(title, "Kobold Camp Cleanup, part 1");
        assert_eq!(format_qm(&[]), "");
    }

    #[test]
    fn qm_unknown_turn_in_keeps_positional_shape() {
        let body = format_qm(&[QmRecord {
            quest_id: 414,
            chain_pos: 1,
            chain_len: 1,
            xp: 0,
            turn_in: None,
            title: "No Turn-In Known".to_string(),
        }]);
        // Nine positional fields; the client reads the empty turn-in
        // block as absent.
        assert_eq!(body.split(',').count(), 9);
        assert!(parse_qm(&body)[0].4.is_none());
    }

    /// Client-side `HandlePacket` ported from `Threat/Threat.lua`:
    /// the oracle every `format_vg` test below parses through.
    /// Returns `(target, entries(name, pct, tank), self(rank, pct,
    /// pull_at))`, or `None` when the client would hide the window.
    #[allow(clippy::type_complexity)] // test oracle mirrors the wire shape
    fn parse_vg(body: &str) -> Option<(String, Vec<(String, u32, bool)>, (u32, u32, u32))> {
        if body == "-" || body.is_empty() {
            return None;
        }
        let recs: Vec<&str> = body.split(';').collect();
        let target = recs[0].to_string();
        let mut entries = Vec::new();
        let (mut rank, mut mine, mut pull_at) = (0, 0, 110);
        for rec in &recs[1..] {
            let f: Vec<&str> = rec.split(',').collect();
            if f[0] == "S" {
                rank = f.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                mine = f.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
                pull_at = f.get(3).and_then(|v| v.parse().ok()).unwrap_or(110);
            } else if !f[0].is_empty() {
                entries.push((
                    f[0].to_string(),
                    f.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
                    f.get(2) == Some(&"1"),
                ));
            }
        }
        if pull_at == 0 {
            pull_at = 110;
        }
        // `top = entries[1]; if not top then hide`.
        if entries.is_empty() {
            return None;
        }
        Some((target, entries, (rank, mine, pull_at)))
    }

    fn vg_row(name: &str, threat: f32, is_self: bool, is_victim: bool) -> VgRow {
        VgRow {
            name: name.to_string(),
            threat,
            is_self,
            is_victim,
        }
    }

    #[test]
    fn vg_top_is_100_sorted_desc_with_tank_flag() {
        let body = format_vg(
            "Hogger",
            &[
                vg_row("Ilyndra", 336.0, false, false),
                vg_row("Brakkus", 1000.0, false, true),
                vg_row("You", 550.0, true, false),
            ],
            true,
        );
        let (target, entries, (rank, mine, pull_at)) =
            parse_vg(&body).expect("client shows the window");
        assert_eq!(target, "Hogger");
        // Sorted threat-descending regardless of input order; the
        // victim (current target) carries the single `1`.
        assert_eq!(
            entries,
            vec![
                ("Brakkus".to_string(), 100, true),
                ("You".to_string(), 55, false),
                ("Ilyndra".to_string(), 34, false),
            ]
        );
        // Self rank/pct ride the trailing S record; melee range
        // pulls at 110.
        assert_eq!((rank, mine, pull_at), (2, 55, 110));
    }

    #[test]
    fn vg_pct_rounds_and_clamps() {
        // 33.5 rounds to 34 (Rust round-half-away); over-top input
        // clamps to 100 so the top bar never overflows its scale.
        let body = format_vg(
            "Ragnaros",
            &[
                vg_row("Tank", 1000.0, false, true),
                vg_row("Half", 335.0, true, false),
                vg_row("Over", 5000.0, false, false),
            ],
            false,
        );
        let (_, entries, (_, mine, pull_at)) = parse_vg(&body).expect("shown");
        assert_eq!(
            entries,
            vec![
                ("Over".to_string(), 100, false),
                ("Tank".to_string(), 20, true),
                ("Half".to_string(), 7, false),
            ]
        );
        // Self is third at 335/5000 -> 7%; ranged target pulls at 130.
        assert_eq!((mine, pull_at), (7, 130));
    }

    #[test]
    fn vg_self_top_marks_rank_one() {
        let body = format_vg(
            "Hogger",
            &[
                vg_row("You", 900.0, true, true),
                vg_row("Alt", 450.0, false, false),
            ],
            true,
        );
        let (_, entries, (rank, mine, pull_at)) = parse_vg(&body).expect("shown");
        assert_eq!(entries[0], ("You".to_string(), 100, true));
        assert_eq!((rank, mine, pull_at), (1, 100, 110));
    }

    #[test]
    fn vg_victim_outside_list_clears_all_tank_flags() {
        // Victim is a pet/NPC with no row: zero `1`s, never a forged
        // tank (design §7.2).
        let body = format_vg(
            "Hogger",
            &[
                vg_row("Tank", 800.0, false, false),
                vg_row("You", 400.0, true, false),
            ],
            true,
        );
        let (_, entries, _) = parse_vg(&body).expect("shown");
        assert!(entries.iter().all(|(_, _, tank)| !tank));
    }

    #[test]
    fn vg_self_absent_ranks_zero() {
        // A zero-threat groupmate still sees the fight: rank 0,
        // mine 0, own pull-at threshold.
        let body = format_vg("Hogger", &[vg_row("Tank", 800.0, false, true)], false);
        let (_, entries, (rank, mine, pull_at)) = parse_vg(&body).expect("shown");
        assert_eq!(entries.len(), 1);
        assert_eq!((rank, mine, pull_at), (0, 0, 130));
    }

    #[test]
    fn vg_empty_table_and_hide_both_hide() {
        // No rows: target only, no top entry -> client hides.
        assert!(parse_vg(&format_vg("Hogger", &[], true)).is_none());
        assert!(parse_vg(VG_HIDE).is_none());
        assert!(parse_vg("").is_none());
    }

    #[test]
    fn vg_zero_threat_table_emits_zeros_not_nan() {
        // All-zero threat (fresh refs): no divide-by-zero, no
        // `NaN`/`inf` on the wire, top still first.
        let body = format_vg(
            "Hogger",
            &[vg_row("B", 0.0, false, true), vg_row("A", 0.0, true, false)],
            true,
        );
        let (_, entries, (rank, mine, _)) = parse_vg(&body).expect("shown");
        assert!(entries.iter().all(|(_, pct, _)| *pct == 0));
        // Stable order keeps input order on ties: self row second.
        assert_eq!((rank, mine), (2, 0));
        assert!(!body.contains("NaN") && !body.contains("inf"));
    }

    #[test]
    fn vg_caps_at_top_ten_plus_self() {
        let mut rows: Vec<VgRow> = (0..12)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)] // test threat ladder
                let threat = 1200.0 - i as f32 * 100.0;
                vg_row(&format!("P{i:02}"), threat, false, i == 0)
            })
            .collect();
        // Self dead last at rank 12.
        rows.push(vg_row("You", 5.0, true, false));
        let body = format_vg("Hogger", &rows, true);
        let (_, entries, (rank, mine, _)) = parse_vg(&body).expect("shown");
        assert_eq!(entries.len(), 11, "top 10 plus self: {body}");
        assert_eq!(entries[10].0, "You");
        // True rank survives the cap.
        assert_eq!((rank, mine), (13, 0));
        // Self inside the top 10 needs no extra row.
        rows.pop();
        rows[3].is_self = true;
        let body = format_vg("Hogger", &rows, true);
        let (_, entries, (rank, _, _)) = parse_vg(&body).expect("shown");
        assert_eq!(entries.len(), 10);
        assert_eq!(rank, 4);
    }

    #[test]
    fn vg_names_cannot_break_records() {
        // Hostile template strings never split the record shape:
        // entry names lose `,;`, the target keeps commas but loses `;`.
        let body = format_vg(
            "Hog,ger;boss",
            &[vg_row("Ta;nk,II|I~I", 100.0, true, true)],
            true,
        );
        let (target, entries, _) = parse_vg(&body).expect("shown");
        assert_eq!(target, "Hog,ger boss");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "Ta nk II I I");
    }

    #[test]
    fn vg_first_record_keeps_commas_target_verbatim() {
        // Commas are safe in the unsplit first record (design §7.2).
        let body = format_vg("Boss, the Epic", &[vg_row("You", 10.0, true, true)], true);
        assert!(body.starts_with("Boss, the Epic;"));
    }

    // --- S5 family grammar: client-parse oracle ported from
    // `Prices/Prices.lua` (`W:RegisterModule("LG")`).

    /// Parsed LG record: (item id, median, vendor, samples).
    /// Records without a numeric id are skipped; missing fields
    /// default to 0 — exactly the handler's `tonumber(f[n]) or 0`.
    type TestLg = (u32, u32, u32, u32);

    /// `LG` handler parse.
    fn parse_lg(body: &str) -> Vec<TestLg> {
        let mut out = Vec::new();
        for record in body.split(';') {
            let f: Vec<&str> = record.split(',').collect();
            let Some(id) = f.first().and_then(|v| v.parse::<u32>().ok()) else {
                continue;
            };
            let num = |index: usize| {
                f.get(index)
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0)
            };
            out.push((id, num(1), num(2), num(3)));
        }
        out
    }

    fn lg_record(item_id: u32, median: u32, vendor: u32, samples: u32) -> LgRecord {
        LgRecord {
            item_id,
            median,
            vendor,
            samples,
        }
    }

    #[test]
    fn lg_format_round_trips_traded_and_vendor_only() {
        let body = format_lg(&[
            // Traded item: median + vendor + sample count (the full
            // shape the median-history follow-up will fill in).
            lg_record(2589, 150, 10, 7),
            // Vendor-only item: median 0 + samples 0, tooltip shows
            // vendor (design §7.3: still answer, never stay silent).
            lg_record(25, 0, 50, 0),
            // Unknown item: all zeros, tooltip falls back to local.
            lg_record(999_999, 0, 0, 0),
        ]);
        assert_eq!(
            parse_lg(&body),
            vec![(2589, 150, 10, 7), (25, 0, 50, 0), (999_999, 0, 0, 0)]
        );
        // Batched records stay `;`-separated; no record carries a
        // space, so none can be misread as a `<seq> <i>/<n>` chunk
        // header (design §3.3).
        assert_eq!(body.split(';').count(), 3);
        assert!(!body.contains(' ') && !body.contains('/'));
    }

    #[test]
    fn lg_zero_samples_means_no_market_data() {
        // Vendor-only: the client shows the vendor line and skips the
        // market line (median 0 fails its `> 0` gate).
        assert_eq!(
            parse_lg(&format_lg(&[lg_record(25, 0, 50, 0)])),
            vec![(25, 0, 50, 0)]
        );
        // Empty answer formats to the empty body; the handler splits
        // one empty record, finds no numeric id, and stores nothing.
        assert_eq!(format_lg(&[]), "");
        assert!(parse_lg(&format_lg(&[])).is_empty());
    }

    #[test]
    fn lg_item_id_parses_strictly() {
        assert_eq!(parse_lg_item_id("2589"), Some(2589));
        assert_eq!(parse_lg_item_id("25"), Some(25));
        // Leading/trailing whitespace is the chat path's, not the
        // id's: first token wins.
        assert_eq!(parse_lg_item_id("2589 "), Some(2589));
        assert_eq!(parse_lg_item_id("  25  "), Some(25));
        assert_eq!(parse_lg_item_id("2589 foo"), Some(2589));
        // Reject, don't coerce (design §10): non-numeric, empty,
        // signed, and overflowing input all drop silently.
        assert_eq!(parse_lg_item_id(""), None);
        assert_eq!(parse_lg_item_id("   "), None);
        assert_eq!(parse_lg_item_id("12abc"), None);
        assert_eq!(parse_lg_item_id("abc"), None);
        assert_eq!(parse_lg_item_id("-5"), None);
        assert_eq!(parse_lg_item_id("25,89"), None);
        assert_eq!(parse_lg_item_id("4294967296"), None);
    }

    // --- S6 family grammar: client-parse oracles ported from
    // `Plates/Plates.lua` (`HandlePacket` + `updateDebuffs`).

    /// `HandlePacket` parse: first record is the unit name verbatim
    /// (returned even when empty — the handler then no-ops on it);
    /// every later record with a non-empty icon and numeric ms becomes
    /// a `(lowercased icon, deadline offset)` entry mirroring
    /// `P.timers[unit]`.
    fn parse_vs(body: &str, now: f64) -> (String, Vec<(String, f64)>) {
        let recs: Vec<&str> = body.split(';').collect();
        let unit = recs.first().copied().unwrap_or("").to_string();
        if unit.is_empty() {
            return (unit, Vec::new());
        }
        let mut timers = Vec::new();
        for rec in &recs[1..] {
            let f: Vec<&str> = rec.split(',').collect();
            let ms: Option<f64> = f.get(1).and_then(|v| v.parse().ok());
            if let (Some(icon), Some(ms)) = (f.first(), ms)
                && !icon.is_empty()
            {
                timers.push((icon.to_lowercase(), now + ms / 1000.0));
            }
        }
        (unit, timers)
    }

    /// `updateDebuffs` lookup: the plate's texture path is reduced to
    /// its lower-cased base name (`iconKey`) and matched against the
    /// unit's timer table; only deadlines after `now` render.
    fn vs_lookup(timers: &[(String, f64)], texture_path: &str, now: f64) -> Option<f64> {
        let base = texture_path
            .rsplit('\\')
            .next()
            .unwrap_or(texture_path)
            .to_lowercase();
        timers
            .iter()
            .find(|(icon, _)| *icon == base)
            .map(|(_, exp)| *exp)
            .filter(|exp| *exp > now)
    }

    fn vs_record(icon: &str, remain_ms: u32) -> VsRecord {
        VsRecord {
            icon: icon.to_string(),
            remain_ms,
        }
    }

    #[test]
    fn vs_format_round_trips_through_handle_packet() {
        let body = format_vs(
            "Hogger",
            &[
                vs_record("Spell_Shadow_ShadowWordPain", 11_437),
                vs_record("Spell_Nature_NullifyPoison", 3_000),
            ],
        );
        assert_eq!(
            body,
            "Hogger;Spell_Shadow_ShadowWordPain,11437;Spell_Nature_NullifyPoison,3000"
        );
        let (unit, timers) = parse_vs(&body, 100.0);
        assert_eq!(unit, "Hogger");
        assert_eq!(timers.len(), 2);
        assert_eq!(timers[0].0, "spell_shadow_shadowwordpain");
        assert!((timers[0].1 - 111.437).abs() < 1e-9);
        assert_eq!(timers[1].0, "spell_nature_nullifypoison");
        // A plate showing the SW:P icon keys the first timer.
        let remain = vs_lookup(
            &timers,
            "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
            100.0,
        );
        assert!((remain.unwrap() - 111.437).abs() < 1e-9);
        // No record may start with `<digits> <digits>/<digits>`: that
        // shape would be misread as a chunk header (design §3.3).
        for record in body.split(';') {
            let head = record.split(' ').next().unwrap_or("");
            assert!(
                !(head.contains('/') && head.chars().next().is_some_and(|c| c.is_ascii_digit())),
                "chunk-shaped record head: {head}"
            );
        }
    }

    #[test]
    fn vs_refresh_replaces_the_whole_unit_table() {
        // Apply: full duration. Tick: less remains. Refresh (recast):
        // full again — the handler replaces `P.timers[unit]` wholesale.
        let apply = format_vs(
            "Hogger",
            &[vs_record("Spell_Shadow_ShadowWordPain", 18_000)],
        );
        let (_, first) = parse_vs(&apply, 0.0);
        assert!((first[0].1 - 18.0).abs() < 1e-9);
        let ticked = format_vs(
            "Hogger",
            &[vs_record("Spell_Shadow_ShadowWordPain", 12_500)],
        );
        let (_, second) = parse_vs(&ticked, 5.5);
        assert!((second[0].1 - 18.0).abs() < 1e-9);
        // Same expiry instant: the countdown stays in sync with the
        // real holder, which the refresh reset to full.
        assert!((second[0].1 - first[0].1).abs() < 1e-9);
    }

    #[test]
    fn vs_expiry_removes_the_timer() {
        // Last tick before expiry still renders…
        let body = format_vs("Hogger", &[vs_record("Spell_Shadow_ShadowWordPain", 237)]);
        let (_, timers) = parse_vs(&body, 100.0);
        assert!(
            vs_lookup(
                &timers,
                "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
                100.0
            )
            .is_some()
        );
        // …past the deadline it does not (the client keeps the stale
        // entry but `updateDebuffs` requires `exp > now`).
        assert!(
            vs_lookup(
                &timers,
                "Interface\\Icons\\Spell_Shadow_ShadowWordPain",
                100.3
            )
            .is_none()
        );
        // And a refresh pass with no live auras clears the unit table.
        let (unit, cleared) = parse_vs(&format_vs("Hogger", &[]), 200.0);
        assert_eq!(unit, "Hogger");
        assert!(cleared.is_empty());
    }

    #[test]
    fn vs_multiple_auras_share_one_unit_table() {
        let body = format_vs(
            "Hogger",
            &[
                vs_record("Spell_Shadow_ShadowWordPain", 18_000),
                vs_record("Spell_Nature_CorrosiveBreath", 12_000),
                vs_record("Spell_Shadow_CurseOfMannoroth", 24_000),
            ],
        );
        let (unit, timers) = parse_vs(&body, 0.0);
        assert_eq!((unit.as_str(), timers.len()), ("Hogger", 3));
        assert!(
            vs_lookup(
                &timers,
                "Interface\\Icons\\Spell_Shadow_CurseOfMannoroth",
                0.0
            )
            .is_some()
        );
    }

    #[test]
    fn vs_unknown_unit_and_bad_records_stay_silent() {
        // Unknown unit: the server sends the bare name (clear), never a
        // fabricated timer — the handler finds no live deadline.
        let (unit, timers) = parse_vs(&format_vs("Nobody", &[]), 0.0);
        assert_eq!(unit, "Nobody");
        assert!(timers.is_empty());
        // Empty icon records are dropped server-side; non-numeric ms
        // never arrives because `remain_ms` is typed `u32`.
        let body = format_vs("Hogger", &[vs_record("", 5000)]);
        assert_eq!(body, "Hogger");
        // Unit names keep commas (first record is unsplit) but never
        // `;` (record break); icons keep neither separator.
        let body = format_vs("Hogger, Jr.;DROP", &[vs_record("Bad,Icon;Name", 1000)]);
        let (unit, timers) = parse_vs(&body, 0.0);
        assert_eq!(unit, "Hogger, Jr. DROP");
        assert_eq!(timers.len(), 1);
        assert_eq!(timers[0].0, "bad icon name");
    }

    // --- S7 (JEF-218): AC grammar edge cases (design §7.5) ---

    #[test]
    fn ac_earned_round_trips_sorted() {
        let body = format_ac_earned(&[(100, 50), (6, 0), (2, 30)]);
        assert_eq!(body, "2,30;6,0;100,50");
        assert_eq!(parse_ac_earned(&body), vec![(2, 30), (6, 0), (100, 50)]);
        // Empty set formats to the empty body (wholesale clear).
        assert_eq!(format_ac_earned(&[]), "");
        assert!(parse_ac_earned("").is_empty());
    }

    #[test]
    fn ac_earned_skips_malformed_records_like_the_handler() {
        // Bad ids skipped, missing dates read 0 (the client reads
        // `now` there; the server always sends dates, so the wire
        // agrees on every real body).
        let rows = parse_ac_earned("6,0;Bogus,9;100;7,12,extra;,5;200,x");
        assert_eq!(rows, vec![(6, 0), (100, 0), (7, 12), (200, 0)]);
        // Unknown ids are kept (the caller filters by catalogue).
        let rows = parse_ac_earned("999999,1");
        assert_eq!(rows, vec![(999_999, 1)]);
    }

    #[test]
    fn ac_progress_sends_goal_and_parses_handler_rules() {
        let body = format_ac_progress(&[(101, 50, 100), (13, 10, 100)]);
        assert_eq!(body, "13,10,100;101,50,100");
        let rows = parse_ac_progress(&body);
        assert_eq!(rows, vec![(13, 10, Some(100)), (101, 50, Some(100))]);
        // Goal 0 does not override the catalogue (`g or nil`).
        let rows = parse_ac_progress("101,50,0");
        assert_eq!(rows, vec![(101, 50, None)]);
        // Malformed rows skipped; goal-less rows kept.
        let rows = parse_ac_progress("x,1,2;101,50;102");
        assert_eq!(rows, vec![(101, 50, None)]);
    }

    #[test]
    fn ac_criteria_round_trips() {
        let body = format_ac_criteria(&[(39001, 1), (39002, 0)]);
        assert_eq!(body, "39001,1;39002,0");
        assert_eq!(parse_ac_criteria(&body), vec![(39001, 1), (39002, 0)]);
        assert_eq!(format_ac_criteria(&[]), "");
    }

    #[test]
    fn ac_firsts_sanitize_names_and_skip_empties() {
        let body = format_ac_firsts(&[
            AcFirst {
                id: 1000,
                name: "Enumtest",
                at: 42,
            },
            AcFirst {
                id: 1001,
                name: "Bad,Name;|",
                at: 43,
            },
        ]);
        assert_eq!(body, "1000,Enumtest,42;1001,Bad Name  ,43");
        let rows = parse_ac_firsts(&body);
        assert_eq!(
            rows,
            vec![
                (1000, "Enumtest".to_string(), 42),
                (1001, "Bad Name  ".to_string(), 43),
            ]
        );
        // Empty names skipped like the handler.
        assert!(parse_ac_firsts("1000,,42").is_empty());
        assert!(parse_ac_firsts("").is_empty());
    }

    #[test]
    fn ac_inspect_round_trips_and_models_the_miss() {
        let body = format_ac_inspect("Enumtest", 1, &[(1, 0), (6, 999)], 35);
        assert_eq!(body, "Enumtest,WARRIOR,35;1,0;6,999");
        let parsed = parse_ac_inspect(&body).expect("inspect body");
        assert_eq!(parsed.0, "Enumtest");
        assert_eq!(parsed.1, "WARRIOR");
        assert_eq!(parsed.2, Some(35));
        assert_eq!(parsed.3, vec![(1, 0), (6, 999)]);
        // Miss line parses to no compare.
        assert!(parse_ac_inspect("Nobody,-").is_none());
        assert!(parse_ac_inspect("").is_none());
        // Unparseable points still compare (client recomputes).
        let parsed = parse_ac_inspect("Enumtest,WARRIOR,bogus;1,0").expect("inspect body");
        assert_eq!(parsed.2, None);
        assert_eq!(parsed.3, vec![(1, 0)]);
    }

    #[test]
    fn ac_class_tokens_cover_playables() {
        assert_eq!(ac_class_token(1), "WARRIOR");
        assert_eq!(ac_class_token(5), "PRIEST");
        assert_eq!(ac_class_token(11), "DRUID");
        assert_eq!(ac_class_token(0), "");
        assert_eq!(ac_class_token(99), "");
    }

    #[test]
    fn ac_up_args_accept_only_list_and_sane_inspects() {
        assert_eq!(parse_ac_args("list"), AcUp::List);
        assert_eq!(
            parse_ac_args("inspect Enumtest"),
            AcUp::Inspect("Enumtest".to_string())
        );
        // Trailing spaces do not smuggle a second verb.
        assert_eq!(
            parse_ac_args("inspect Enumtest  "),
            AcUp::Inspect("Enumtest".to_string())
        );
        assert_eq!(parse_ac_args("list foo"), AcUp::Unknown);
        assert_eq!(parse_ac_args("inspect "), AcUp::Unknown);
        assert_eq!(parse_ac_args("inspect"), AcUp::Unknown);
        // Grandfathered/test names above the 12-char create limit
        // still resolve (the lookup is exact and parameterized).
        assert_eq!(
            parse_ac_args("inspect AVeryLongCharacterName"),
            AcUp::Inspect("AVeryLongCharacterName".to_string())
        );
        assert_eq!(
            parse_ac_args(&format!("inspect {}", "x".repeat(65))),
            AcUp::Unknown
        );
        assert_eq!(parse_ac_args("frobnicate"), AcUp::Unknown);
        assert_eq!(parse_ac_args(""), AcUp::Unknown);
    }

    #[test]
    fn ac_goal_prefers_faction_side_then_falls_back() {
        let def = AcDef {
            id: 110,
            points: 10,
            kind: AcKind::Explore,
            kv: Some(1),
            ga: Some(16),
            gh: None,
            faction: 1,
            classes: 0,
            rf: false,
            criteria: &[],
        };
        assert_eq!(ac_goal(&def, false), Some(16));
        // Horde falls back to the Alliance goal.
        assert_eq!(ac_goal(&def, true), Some(16));
        let ga_none = AcDef {
            ga: None,
            gh: None,
            ..def
        };
        assert_eq!(ac_goal(&ga_none, false), None);
    }

    #[test]
    fn ac_bodies_never_open_a_chunk_header() {
        // Transport invariant (design §3.3): no family body starts
        // with `<digits> <digits>/`. AC record heads are `id,` and
        // the `I` head is `name,class,points`.
        for body in [
            format_ac_earned(&[(1, 2)]),
            format_ac_progress(&[(1, 2, 3)]),
            format_ac_criteria(&[(1, 2)]),
            format_ac_firsts(&[AcFirst {
                id: 1000,
                name: "Enumtest",
                at: 2,
            }]),
            format_ac_inspect("Enumtest", 1, &[(1, 2)], 10),
            format_ac_inspect_missing("Nobody"),
        ] {
            let bad = body.split(';').next().is_some_and(|head| {
                let mut parts = head.splitn(2, ' ');
                match (parts.next(), parts.next()) {
                    (Some(a), Some(b)) => {
                        a.bytes().all(|c| c.is_ascii_digit()) && b.split('/').count() == 2
                    }
                    _ => false,
                }
            });
            assert!(!bad, "chunk-shaped head: {body}");
        }
    }

    // --- S8 (JEF-219) grammar edge cases ---

    #[test]
    fn rs_ok_and_err_round_trip() {
        assert_eq!(parse_rs(&format_rs_ok()), Some(RsOutcome::Ok));
        for reason in RS_REASONS {
            let body = format_rs_err(reason);
            assert_eq!(parse_rs(&body), Some(RsOutcome::Err(reason.to_string())));
        }
        assert_eq!(parse_rs(""), None);
        assert_eq!(parse_rs("oK"), None);
        assert_eq!(parse_rs("ok,extra"), Some(RsOutcome::Ok));
        assert_eq!(parse_rs("err"), Some(RsOutcome::Err(String::new())));
    }

    #[test]
    fn sp_format_parse_round_trip_two_specs() {
        let names = vec!["Raid".to_string(), "PvP Frost".to_string()];
        let body = format_sp(1, 2, 0, &names);
        assert_eq!(body, "1,2,0;Raid;PvP Frost");
        assert_eq!(
            parse_sp(&body),
            Some(SpState {
                active: 1,
                count: 2,
                switch_secs: Some(0),
                names,
            })
        );
    }

    #[test]
    fn sp_parse_rejects_out_of_range_heads() {
        // 1 ≤ active ≤ count ≤ 4, else the client ignores the line.
        assert_eq!(parse_sp("0,2,0;A;B"), None);
        assert_eq!(parse_sp("3,2,0;A;B"), None);
        assert_eq!(parse_sp("1,0,0"), None);
        assert_eq!(parse_sp("1,5,0;A;B;C;D;E"), None);
        assert_eq!(parse_sp("x,2,0;A;B"), None);
        assert_eq!(parse_sp("",), None);
    }

    #[test]
    fn sp_parse_tolerates_missing_secs_and_short_names() {
        // Older/future heads without seconds still parse; fewer
        // names than slots pad empty (client falls back to Spec n).
        let parsed = parse_sp("2,2;A").expect("parses");
        assert_eq!(parsed.active, 2);
        assert_eq!(parsed.switch_secs, None);
        assert_eq!(parsed.names, vec!["A".to_string(), String::new()]);
        // Extra names beyond count are ignored.
        let parsed = parse_sp("1,2,0;A;B;C").expect("parses");
        assert_eq!(parsed.names, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn sp_names_sanitize_and_truncate() {
        // `;` would split the record: stripped. Long names cut at 40.
        let body = format_sp(1, 1, 0, &["A;B|C,D".to_string()]);
        assert_eq!(body, "1,1,0;A B C,D");
        let long = "x".repeat(60);
        let body = format_sp(1, 1, 0, &[long]);
        assert_eq!(body.len(), "1,1,0;".len() + SPEC_NAME_MAX);
        assert_eq!(
            parse_sp(&body).expect("parses").names[0].len(),
            SPEC_NAME_MAX
        );
    }

    #[test]
    fn spec_arg_parsing_is_strict() {
        assert_eq!(parse_spec_num("2"), Some(2));
        assert_eq!(parse_spec_num("  2  "), Some(2));
        assert_eq!(parse_spec_num("12abc"), None);
        assert_eq!(parse_spec_num(""), None);
        assert_eq!(parse_spec_num("0"), Some(0));
        assert_eq!(
            parse_specname("2 Raid Wide"),
            Some((2, "Raid Wide".to_string()))
        );
        assert_eq!(parse_specname("2"), None);
        assert_eq!(parse_specname("0 X"), None);
        assert_eq!(parse_specname("2   "), None);
        assert_eq!(parse_specname("abc X"), None);
    }

    #[test]
    fn spec_name_storage_sanitizes() {
        assert_eq!(
            sanitize_spec_name("Raid, PvP;Tank|alt"),
            "Raid  PvP Tank alt"
        );
        assert_eq!(sanitize_spec_name("  "), "");
        assert_eq!(sanitize_spec_name(";;;"), "");
        let long = "y".repeat(50);
        assert_eq!(sanitize_spec_name(&long).len(), SPEC_NAME_MAX);
    }

    #[test]
    fn spec_blob_round_trip_and_edge_cases() {
        assert_eq!(encode_spec_blob(&[]), "");
        assert_eq!(decode_spec_blob(""), Some(Vec::new()));
        let points = vec![(81, 4), (55, 0), (81, 2)];
        let blob = encode_spec_blob(&points);
        assert_eq!(blob, "v1:55:0,81:2,81:4");
        assert_eq!(
            decode_spec_blob(&blob),
            Some(vec![(55, 0), (81, 2), (81, 4)])
        );
        // Corrupt inputs never guess: fall back to the empty spec.
        assert_eq!(decode_spec_blob("v0:1:2"), None);
        assert_eq!(decode_spec_blob("v1:"), None);
        assert_eq!(decode_spec_blob("v1:12abc:3"), None);
        assert_eq!(decode_spec_blob("v1:12"), None);
        assert_eq!(decode_spec_blob("v1:12:"), None);
        assert_eq!(decode_spec_blob("v1::3"), None);
        assert_eq!(decode_spec_blob("v1:1:2,"), None);
        assert_eq!(decode_spec_blob("raw"), None);
    }

    #[test]
    fn ll_format_filters_like_client() {
        let body = format_ll(&[
            "Fireball (Rank 4)".to_string(),
            "Bad|Name".to_string(),
            String::new(),
            "x".repeat(81),
            "  Frostbolt  ".to_string(),
        ]);
        assert_eq!(body, "Fireball (Rank 4);BadName;Frostbolt");
        assert_eq!(format_ll(&[]), "");
    }

    // --- S9 (JEF-220) grammar edge cases ---

    #[test]
    fn al_format_single_and_multi_corpse() {
        assert_eq!(format_al(1, 137, &[]), "1,137");
        assert_eq!(
            format_al(
                2,
                274,
                &[AlSlot { slot: 1, source: 1 }, AlSlot { slot: 2, source: 2 },]
            ),
            "2,274;1,1;2,2"
        );
    }

    #[test]
    fn al_format_drops_zero_slot_or_source() {
        // The client skips records where either field is `< 1`;
        // the formatter never emits them.
        assert_eq!(
            format_al(
                2,
                100,
                &[
                    AlSlot { slot: 0, source: 1 },
                    AlSlot { slot: 1, source: 0 },
                    AlSlot { slot: 2, source: 2 },
                ]
            ),
            "2,100;2,2"
        );
    }

    #[test]
    fn al_parse_empty_and_zero_corpses_are_none() {
        // Empty dispatch clears pins elsewhere; for AL the client
        // returns early, so the parser reports no body.
        assert_eq!(parse_al(""), None);
        assert_eq!(parse_al("0,137"), None);
        assert_eq!(parse_al("nope,137"), None);
        assert_eq!(parse_al("2abc,137"), None);
    }

    #[test]
    fn al_parse_round_trip_and_copper_default() {
        let body = format_al(
            3,
            411,
            &[
                AlSlot { slot: 1, source: 1 },
                AlSlot { slot: 2, source: 1 },
                AlSlot { slot: 3, source: 3 },
            ],
        );
        assert_eq!(
            parse_al(&body),
            Some(AlBody {
                corpses: 3,
                copper: 411,
                slots: vec![
                    AlSlot { slot: 1, source: 1 },
                    AlSlot { slot: 2, source: 1 },
                    AlSlot { slot: 3, source: 3 },
                ],
            })
        );
        // Missing copper reads 0 like the client's `tonumber(...) or 0`.
        assert_eq!(
            parse_al("2"),
            Some(AlBody {
                corpses: 2,
                copper: 0,
                slots: Vec::new(),
            })
        );
    }

    #[test]
    fn al_parse_skips_bad_records_like_client() {
        // `bad` (no comma), `3,x` (non-numeric), `0,1` and `1,0`
        // (`< 1`) are all skipped; the surviving record stays ordered.
        assert_eq!(
            parse_al("2,100;bad;3,x;0,1;1,0;2,2"),
            Some(AlBody {
                corpses: 2,
                copper: 100,
                slots: vec![AlSlot { slot: 2, source: 2 }],
            })
        );
    }

    #[test]
    fn al_parse_single_corpse_window_has_no_sources() {
        assert_eq!(
            parse_al("1,137"),
            Some(AlBody {
                corpses: 1,
                copper: 137,
                slots: Vec::new(),
            })
        );
    }

    #[test]
    fn al_parse_rights_conflict_shape_is_still_well_formed() {
        // Rights conflicts never reach the wire (the merge excludes
        // the corpse); the parser only proves the shape stays numeric
        // when several corpses contribute uneven slots.
        let parsed = parse_al("3,500;1,1;2,2;3,2;4,3").expect("body");
        assert_eq!(parsed.corpses, 3);
        assert_eq!(parsed.copper, 500);
        assert_eq!(parsed.slots.len(), 4);
    }

    #[test]
    fn al_body_never_opens_a_chunk_header() {
        // Transport invariant (design §3.3): no family body starts
        // with `<digits> <digits>/`. AL heads are `corpses,copper`.
        let body = format_al(2, 274, &[AlSlot { slot: 1, source: 1 }]);
        let bad = body.split(';').next().is_some_and(|head| {
            let mut parts = head.splitn(2, ' ');
            match (parts.next(), parts.next()) {
                (Some(a), Some(b)) => {
                    a.bytes().all(|b| b.is_ascii_digit()) && b.split('/').count() == 2
                }
                _ => false,
            }
        });
        assert!(!bad, "chunk-shaped head: {body}");
    }

    #[test]
    fn sp_rs_ll_bodies_never_open_a_chunk_header() {
        // Transport invariant (design §3.3): no family body starts
        // with `<digits> <digits>/`. SP heads are `active,count`;
        // RS heads are `ok`/`err`; LL heads are spell names.
        for body in [
            format_sp(1, 2, 0, &["Raid".to_string(), "PvP".to_string()]),
            format_rs_ok(),
            format_rs_err("combat"),
            format_ll(&["Fireball (Rank 4)".to_string()]),
        ] {
            let bad = body.split(';').next().is_some_and(|head| {
                let mut parts = head.splitn(2, ' ');
                match (parts.next(), parts.next()) {
                    (Some(a), Some(b)) => {
                        a.bytes().all(|b| b.is_ascii_digit()) && b.split('/').count() == 2
                    }
                    _ => false,
                }
            });
            assert!(!bad, "chunk-shaped head: {body}");
        }
    }

    // --- S10 family grammar: `HandleNpcs` oracle ported from
    // `Quests/Tracking.lua` (`HandleNpcs`, `Services`, `NpcKind`).

    /// `HandleNpcs` parse: first record is the bare zone id (unknown
    /// ⇒ the client's current zone); records need numeric `x,y` and
    /// a non-empty name; flags upper-cased; sub is `f[6]` or the
    /// built-in fallback by id (no fallback table here: `None`).
    fn parse_np_client(body: &str, current_zone: &str) -> (String, Vec<NpParsed>) {
        let recs: Vec<&str> = body.split(';').collect();
        let zone = recs
            .first()
            .and_then(|head| head.parse::<u32>().ok())
            .map_or(current_zone.to_string(), |id| id.to_string());
        let mut out = Vec::new();
        for record in recs.iter().skip(1) {
            let f: Vec<&str> = record.split(',').collect();
            if f.len() < 5 {
                continue;
            }
            let (Ok(x), Ok(y)) = (f[1].parse::<f32>(), f[2].parse::<f32>()) else {
                continue;
            };
            if f[4].is_empty() {
                continue;
            }
            out.push(NpParsed {
                entry: f[0].parse::<u32>().ok(),
                x,
                y,
                flags: f[3].to_ascii_uppercase(),
                name: f[4].to_string(),
                sub: f.get(5).filter(|s| !s.is_empty()).map(|s| (*s).to_string()),
            });
        }
        (zone, out)
    }

    #[test]
    fn np_format_round_trips_through_handle_npcs() {
        let body = format_np(
            12,
            &[
                NpRecord {
                    entry: 1234,
                    x: 0.5123,
                    y: 0.7,
                    flags: "RV".to_string(),
                    name: "Armorer, Dara".to_string(),
                    sub: Some("Armor".to_string()),
                },
                NpRecord {
                    entry: 5678,
                    x: 0.1,
                    y: 0.2,
                    flags: "F".to_string(),
                    name: "Gryphon Master".to_string(),
                    sub: None,
                },
                // Hostile separators in name/sub cannot break records.
                NpRecord {
                    entry: 9999,
                    x: 0.3,
                    y: 0.4,
                    flags: "T".to_string(),
                    name: "Trainer;a|b".to_string(),
                    sub: Some("Warriors, Guild".to_string()),
                },
            ],
        );
        let (zone, recs) = parse_np_client(&body, "Elwynn");
        assert_eq!(zone, "12");
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[0].entry, Some(1234));
        assert!((recs[0].x - 0.5123).abs() < 1e-4 && (recs[0].y - 0.7).abs() < 1e-4);
        assert_eq!(recs[0].flags, "RV");
        // Middle-field commas are stripped, never shifted.
        assert_eq!(recs[0].name, "Armorer  Dara");
        assert_eq!(recs[0].sub.as_deref(), Some("Armor"));
        assert_eq!(recs[1].flags, "F");
        assert_eq!(recs[1].sub, None);
        assert_eq!(recs[2].name, "Trainer a b");
        assert_eq!(recs[2].sub.as_deref(), Some("Warriors  Guild"));
        // The server parser agrees with the client oracle byte for byte.
        assert_eq!(parse_np(&body), Some((12, recs)));
    }

    #[test]
    fn np_role_flags_derive_rvfitb_in_order() {
        // Every role bit set, tables present: canonical order.
        assert_eq!(
            np_role_flags(
                0x4000 | 0x0004 | 0x0008 | 0x0080 | 0x0010 | 0x0100,
                true,
                true
            ),
            "RVFITB"
        );
        // Combined repairer-vendor (design §7.8 `RV` example).
        assert_eq!(np_role_flags(0x4004, true, false), "RV");
        // Vendor flag without vendor rows sells nothing: no `V`.
        assert_eq!(np_role_flags(0x0004, false, false), "");
        // Trainer flag without trainer spells trains nothing: no `T`.
        assert_eq!(np_role_flags(0x0010, true, false), "");
        // Trainer flag with template spells (no creature rows): `T`.
        assert_eq!(np_role_flags(0x0010, false, true), "T");
        // Untracked flags (gossip, quest giver, auctioneer, stable)
        // never surface, alone or beside a real role.
        assert_eq!(
            np_role_flags(0x0001 | 0x0002 | 0x1000 | 0x2000, false, false),
            ""
        );
        assert_eq!(np_role_flags(0x0080 | 0x0001, false, false), "I");
        assert_eq!(np_role_flags(0, false, false), "");
    }

    #[test]
    fn np_empty_zone_is_the_bare_head() {
        assert_eq!(format_np(12, &[]), "12");
        assert_eq!(parse_np("12"), Some((12, Vec::new())));
        // Flag-less and name-less records are dropped server-side
        // (the client would render nothing for them).
        let body = format_np(
            12,
            &[
                NpRecord {
                    entry: 1,
                    x: 0.5,
                    y: 0.5,
                    flags: String::new(),
                    name: "No Role".to_string(),
                    sub: None,
                },
                NpRecord {
                    entry: 2,
                    x: 0.5,
                    y: 0.5,
                    flags: "B".to_string(),
                    name: String::new(),
                    sub: None,
                },
            ],
        );
        assert_eq!(body, "12");
    }

    #[test]
    fn np_parse_skips_malformed_records_like_the_client() {
        // Bad coords, short records, and empty names vanish; empty
        // sub (`f[6] == ""`) reads as absent.
        let (zone, recs) = parse_np("12;7,0.5,0.5,B,Banker,;8,x,0.5,V,Vendor,;9,0.5;10,0.5,0.5,I,")
            .expect("zone head parses");
        assert_eq!(zone, 12);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].entry, Some(7));
        assert_eq!(recs[0].sub, None);
        assert!(parse_np("").is_none());
        assert!(parse_np("Elwynn").is_none());
    }

    #[test]
    fn np_body_never_opens_a_chunk_header() {
        // Transport invariant (design §3.3): no family body starts
        // with `<digits> <digits>/`. NP heads are bare zone ids and
        // records open with `entry,` — never space-slash.
        let body = format_np(
            12,
            &[NpRecord {
                entry: 1234,
                x: 0.5,
                y: 0.5,
                flags: "RV".to_string(),
                name: "Armorer".to_string(),
                sub: Some("Armor".to_string()),
            }],
        );
        for record in body.split(';') {
            let head = record.split(' ').next().unwrap_or("");
            assert!(
                !(head.contains('/') && head.chars().next().is_some_and(|c| c.is_ascii_digit())),
                "chunk-shaped record head: {head}"
            );
        }
    }

    fn cl_fireball(role: ClRole, dur_ms: u32) -> ClStart {
        ClStart {
            role,
            caster: "Hogger".to_string(),
            spell: "Fireball".to_string(),
            dur_ms,
            interruptible: true,
            icon: Some("Spell_Fire_Fireball02".to_string()),
            channel: false,
        }
    }

    #[test]
    fn cl_start_stop_round_trip_like_the_client() {
        // Full start with icon: every field the handler reads.
        let body = format_cl_start(&cl_fireball(ClRole::Target, 3_000));
        assert_eq!(body, "target,Hogger,Fireball,3000,1,Spell_Fire_Fireball02");
        assert_eq!(
            parse_cl(&body),
            Some(ClBody::Start {
                role: ClRole::Target,
                caster: "Hogger".to_string(),
                spell: "Fireball".to_string(),
                dur_ms: 3_000,
                interruptible: true,
                icon: Some("Spell_Fire_Fireball02".to_string()),
                channel: false,
            })
        );
        // Finish and interrupt stops: `0` hides quietly, `1`
        // flashes red.
        assert_eq!(
            format_cl_stop(ClRole::Target, "Hogger", false),
            "stop,target,Hogger,0"
        );
        assert_eq!(
            format_cl_stop(ClRole::Plate, "Hogger", true),
            "stop,plate,Hogger,1"
        );
        assert_eq!(
            parse_cl("stop,plate,Hogger,1"),
            Some(ClBody::Stop {
                role: ClRole::Plate,
                caster: "Hogger".to_string(),
                interrupted: true,
            })
        );
        assert_eq!(parse_cl(""), None);
    }

    #[test]
    fn cl_pushback_resends_fresh_start_with_remaining() {
        // Duration changes re-send a start with the new remaining
        // total (design §7.9): the bar restarts at receipt.
        let first = format_cl_start(&cl_fireball(ClRole::Plate, 3_000));
        let pushed = format_cl_start(&cl_fireball(ClRole::Plate, 3_800));
        assert_ne!(first, pushed);
        assert_eq!(
            parse_cl(&pushed),
            Some(ClBody::Start {
                role: ClRole::Plate,
                caster: "Hogger".to_string(),
                spell: "Fireball".to_string(),
                dur_ms: 3_800,
                interruptible: true,
                icon: Some("Spell_Fire_Fireball02".to_string()),
                channel: false,
            })
        );
    }

    #[test]
    fn cl_channel_and_icon_positions() {
        // Channel with an icon: icon at f[6], countdown at f[7].
        let channeled = ClStart {
            channel: true,
            ..cl_fireball(ClRole::Target, 8_000)
        };
        let body = format_cl_start(&channeled);
        assert_eq!(
            body,
            "target,Hogger,Fireball,8000,1,Spell_Fire_Fireball02,1"
        );
        assert_eq!(
            parse_cl(&body),
            Some(ClBody::Start {
                role: ClRole::Target,
                caster: "Hogger".to_string(),
                spell: "Fireball".to_string(),
                dur_ms: 8_000,
                interruptible: true,
                icon: Some("Spell_Fire_Fireball02".to_string()),
                channel: true,
            })
        );
        // Channel without an icon: the empty f[6] placeholder keeps
        // the flag at f[7].
        let no_icon = ClStart {
            icon: None,
            channel: true,
            ..cl_fireball(ClRole::Plate, 8_000)
        };
        let body = format_cl_start(&no_icon);
        assert_eq!(body, "plate,Hogger,Fireball,8000,1,,1");
        let parsed = parse_cl(&body).expect("channel parses");
        assert_eq!(
            parsed,
            ClBody::Start {
                role: ClRole::Plate,
                caster: "Hogger".to_string(),
                spell: "Fireball".to_string(),
                dur_ms: 8_000,
                interruptible: true,
                icon: None,
                channel: true,
            }
        );
        // Neither icon nor channel: no trailers at all.
        let plain = ClStart {
            icon: None,
            ..cl_fireball(ClRole::Target, 1_500)
        };
        assert_eq!(format_cl_start(&plain), "target,Hogger,Fireball,1500,1");
    }

    #[test]
    fn cl_uninterruptible_and_unknown_units() {
        // The grammar carries `0` for a future immunity model;
        // anything but literal `0` reads interruptible.
        let locked = ClStart {
            interruptible: false,
            icon: None,
            ..cl_fireball(ClRole::Target, 2_000)
        };
        let body = format_cl_start(&locked);
        assert_eq!(body, "target,Hogger,Fireball,2000,0");
        assert!(matches!(
            parse_cl(&body),
            Some(ClBody::Start {
                interruptible: false,
                ..
            })
        ));
        assert!(matches!(
            parse_cl("target,Hogger,Fireball,2000,yes"),
            Some(ClBody::Start {
                interruptible: true,
                ..
            })
        ));
        // Unknown casters arrive as the `unit <low>` fallback name:
        // commas still split, the name survives verbatim.
        assert_eq!(
            parse_cl("plate,unit 4242,Fireball,2000,1"),
            Some(ClBody::Start {
                role: ClRole::Plate,
                caster: "unit 4242".to_string(),
                spell: "Fireball".to_string(),
                dur_ms: 2_000,
                interruptible: true,
                icon: None,
                channel: false,
            })
        );
        // A non-numeric duration reads 0 like `tonumber or 0`;
        // only literal `plate` selects the nameplate bar.
        assert!(matches!(
            parse_cl("target,Hogger,Fireball,soon,1"),
            Some(ClBody::Start { dur_ms: 0, .. })
        ));
        assert_eq!(ClRole::parse("bogus"), ClRole::Target);
        assert_eq!(ClRole::parse(""), ClRole::Target);
    }

    #[test]
    fn cl_field_hygiene_never_breaks_records() {
        // Caster/spell are non-trailing fields: `,;|~` and control
        // characters become spaces, so a hostile template string
        // can never shift the handler's positional reads.
        let hostile = ClStart {
            caster: "Hog,ger;|~\nBob".to_string(),
            spell: "Fire,ball".to_string(),
            ..cl_fireball(ClRole::Target, 3_000)
        };
        let body = format_cl_start(&hostile);
        assert_eq!(
            body,
            "target,Hog ger    Bob,Fire ball,3000,1,Spell_Fire_Fireball02"
        );
        let parsed = parse_cl(&body).expect("sanitized parses");
        assert_eq!(
            parsed,
            ClBody::Start {
                role: ClRole::Target,
                caster: "Hog ger    Bob".to_string(),
                spell: "Fire ball".to_string(),
                dur_ms: 3_000,
                interruptible: true,
                icon: Some("Spell_Fire_Fireball02".to_string()),
                channel: false,
            }
        );
        // Stop hygiene: a hostile caster name cannot inject the
        // `interrupted` field.
        let stop = format_cl_stop(ClRole::Target, "Hog,ger,1", true);
        assert_eq!(stop, "stop,target,Hog ger 1,1");
        // Bodies open with a role word, never a chunk header.
        for sample in [body, stop] {
            let head = sample.split(' ').next().unwrap_or("");
            assert!(
                !(head.contains('/') && head.chars().next().is_some_and(|c| c.is_ascii_digit())),
                "chunk-shaped CL body: {head}"
            );
        }
    }
}
