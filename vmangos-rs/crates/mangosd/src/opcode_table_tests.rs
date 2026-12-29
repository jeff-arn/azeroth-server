//! Opcode table differential test: Lean dispatch goldens vs Rust.
//!
//! Lean pilot opcode seam, slice JEF-378. The Lean oracle
//! (`lean/AzerothSpec/OpcodeGen.lean`, driven as `lake exe oracle
//! opcode`) emits one JSON object per line pinning dispatch inputs
//! to the model's outputs; this test diffs every line against the
//! real dispatch path. The checked-in copy lives at
//! `lean/goldens/opcode.jsonl`.
//!
//! Families (kept in sync with `OpcodeGen.lean`):
//!
//! * `consts`: shared numeric pins (table size, bypass opcodes,
//!   chat opcode, max packet size).
//! * `slot`: all 828 rows — status/processing codes and the
//!   registered flag against `OPCODE_TABLE`, the empty-body queue
//!   admission against the real [`queue_admission`], and the
//!   canonical logged-in verdict against the real
//!   [`SessionCore::process`] (verdict plus full flag state).
//! * `status`: the 6-status by 16-flag census (96 vectors) through
//!   the real [`SessionCore::process`], verdict plus full flag
//!   state, on representative opcodes.
//! * `chat`/`chatbody`: the chat reroute table and body-driven
//!   admission against [`chat_processing`] and
//!   [`queue_admission`], including the little-endian byte-order
//!   pin and short-body fallthrough.
//! * `header`: the header range check against the real
//!   [`ClientHeader::decode`] over `u16`/`u32` wire edges
//!   (written priority, boundaries).
//! * `flood`: per-opcode flood probes plus boundary sequences
//!   against the real [`SessionCore::allow_packet`] (verdicts
//!   plus final counters; a refusal still leaves counts raised).
//!
//! The test lives in-crate as a child module of `session_core`
//! because the session flags under test have no public getters
//! by design (the CD4/timer/loot/aura/combat precedent); no
//! production behavior changes. The oracle is driven
//! exe-over-pipes/JSON only.
//!
//! Silent arms stay named: `exc-opc-1` (524 maxType queue
//! silences), `exc-opc-2`/`exc-opc-3` (the two logged-in status
//! silences), and `bypass-row` (ping/auth rows whose admission
//! value is counterfactual — production never consults them,
//! P-OPC-2). The `silent-unexpected` pin must stay unhit: any new
//! silent arm fails the suite. Deliberately NOT diffed here (no
//! callable Rust unit; see the DRT cells in
//! `agent-docs/spec-mapping.md`): the socket route (inline async; its
//! opcode constants ARE diffed), the drain composition (every
//! called unit IS diffed), the flood kick bit, and the EXC-OPC-4
//! skip (unreachable, proven zero in `OpcodeTheorems`).
//!
//! Layout: `AZEROTH_GOLDENS` overrides the golden file (default:
//! `lean/goldens/opcode.jsonl` beside the workspace root, located
//! via `CARGO_MANIFEST_DIR`). When the oracle binary is present
//! (`AZEROTH_ORACLE_BIN`, default
//! `lean/.lake/build/bin/oracle`) the test additionally re-emits
//! fresh vectors over pipes and requires byte-identical output
//! (emitter stability); otherwise that leg is skipped with a
//! warning unless `AZEROTH_ORACLE_REQUIRED=1`, in which case
//! absence fails.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use mangos_protocol::opcode_table::{OPCODE_TABLE, opcode_id};
use mangos_protocol::opcodes::{lookup_opcode, opcode_meta};
use mangos_protocol::world::{
    AuthCrypt, ClientHeader, MAX_CLIENT_PACKET_SIZE, NUM_MSG_TYPES, opcode,
};

use super::{Dispatch, QueueAdmission, SessionCore, chat_processing, queue_admission};

/// Vectors in `lean/goldens/opcode.jsonl` (all families).
const EXPECTED_VECTORS: u32 = 1006;

// Minimal JSON parser (objects, strings, integers, booleans, arrays).
// The schema has no floats or nulls; the parser rejects them so
// emitter drift fails loudly.

/// Parsed JSON value.
#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Int(i128),
    Bool(bool),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_obj().map(Json::Obj),
            Some(b'[') => self.parse_arr().map(Json::Arr),
            Some(b'"') => self.parse_str().map(Json::Str),
            Some(b't' | b'f') => self.parse_bool().map(Json::Bool),
            Some(b'-' | b'0'..=b'9') => self.parse_num().map(Json::Int),
            found => Err(format!("unexpected byte {found:?} at {}", self.pos)),
        }
    }

    fn parse_obj(&mut self) -> Result<BTreeMap<String, Json>, String> {
        self.pos += 1; // `{`
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at {}", self.pos));
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            if map.insert(key, val).is_some() {
                return Err("duplicate object key".to_owned());
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                found => {
                    return Err(format!(
                        "expected ',' or '}}' at {}, found {found:?}",
                        self.pos
                    ));
                }
            }
        }
    }

    fn parse_arr(&mut self) -> Result<Vec<Json>, String> {
        self.pos += 1; // `[`
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(items);
                }
                found => {
                    return Err(format!(
                        "expected ',' or ']' at {}, found {found:?}",
                        self.pos
                    ));
                }
            }
        }
    }

    fn parse_bool(&mut self) -> Result<bool, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            return Ok(true);
        }
        if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            return Ok(false);
        }
        Err(format!("bad literal at {}", self.pos))
    }

    fn parse_num(&mut self) -> Result<i128, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digits {
            return Err(format!("bad number at {start}"));
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(format!("float rejected at {start}"));
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|err| format!("bad number: {err}"))?
            .parse::<i128>()
            .map_err(|err| format!("bad number: {err}"))
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.pos += 1; // `"`
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".to_owned()),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => return Err("escapes rejected".to_owned()),
                Some(byte) => {
                    out.push(byte as char);
                    self.pos += 1;
                }
            }
        }
    }
}

fn parse_line(line: &str) -> Result<BTreeMap<String, Json>, String> {
    let mut parser = Parser {
        bytes: line.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing bytes at {}", parser.pos));
    }
    match value {
        Json::Obj(map) => Ok(map),
        _ => Err("top level must be an object".to_owned()),
    }
}

/// Test context: failure accumulator plus per-(family, pin) hits.
#[derive(Default)]
struct Ctx {
    failures: Vec<String>,
    hits: BTreeMap<(String, String), u32>,
    counts: BTreeMap<String, u32>,
}

impl Ctx {
    fn fail(&mut self, msg: String) {
        self.failures.push(msg);
    }

    fn hit(&mut self, family: &str, pin: &str) {
        *self
            .hits
            .entry((family.to_owned(), pin.to_owned()))
            .or_insert(0) += 1;
    }

    /// Every pin in the inventory; an unknown pin fails the vector.
    fn check_pins(&mut self, id: u32, family: &str, obj: &BTreeMap<String, Json>) {
        let pins = match obj.get("pins") {
            Some(Json::Arr(pins)) => pins,
            other => {
                self.fail(format!("id {id}: pins not an array: {other:?}"));
                return;
            }
        };
        for pin in pins {
            let Json::Str(pin) = pin else {
                self.fail(format!("id {id}: non-string pin: {pin:?}"));
                continue;
            };
            if !is_known_pin(pin) {
                self.fail(format!("id {id}: unknown pin {pin}"));
                continue;
            }
            self.hit(family, pin);
        }
    }

    fn expect_pin(&mut self, family: &str, pin: &str, want: u32) {
        let got = self
            .hits
            .get(&(family.to_owned(), pin.to_owned()))
            .copied()
            .unwrap_or(0);
        if got != want {
            self.fail(format!(
                "pin {family}:{pin} hits {got}, want exactly {want}"
            ));
        }
    }

    fn expect_pin_nonempty(&mut self, family: &str, pin: &str) {
        let got = self
            .hits
            .get(&(family.to_owned(), pin.to_owned()))
            .copied()
            .unwrap_or(0);
        if got == 0 {
            self.fail(format!("pin {family}:{pin} never hit"));
        }
    }
}

/// The static pin inventory: every tag the emitter may send.
fn is_known_pin(pin: &str) -> bool {
    matches!(
        pin,
        "consts"
            | "slot"
            | "status"
            | "chat"
            | "chatbody"
            | "chatbody:reroute"
            | "chatbody:short"
            | "chatbody:ignore"
            | "header"
            | "flood"
            | "st:authed"
            | "st:loggedIn"
            | "st:transfer"
            | "st:lrolo"
            | "st:never"
            | "st:unhandled"
            | "exc-opc-1"
            | "exc-opc-2"
            | "exc-opc-3"
            | "silent-unexpected"
            | "unregistered"
            | "bypass-row"
            | "chat-row"
            | "chat:async"
            | "chat:map"
            | "chat:world"
            | "live-never"
            | "sole-112"
            | "transfer-220"
            | "lrolo-slot"
            | "authed-slot"
            | "p-opc-7-clear"
            | "flood:exempt"
            | "flood:vslow"
            | "flood:slow"
            | "flood:neutral"
            | "flood:vslow-bound"
            | "flood:vslow-break"
            | "flood:slow-bound"
            | "flood:slow-break"
            | "flood:total-bound"
            | "flood:total-break"
            | "flood:exempt-nocount"
            | "flood:fallthrough"
            | "flood:refusal-raised"
    ) || pin.starts_with("canon:")
        || pin.starts_with("unexp:")
        || pin.starts_with("header:")
}

fn get_int(ctx: &mut Ctx, id: u32, obj: &BTreeMap<String, Json>, key: &str) -> Option<i128> {
    match obj.get(key) {
        Some(Json::Int(n)) => Some(*n),
        other => {
            ctx.fail(format!("id {id}: {key} not an int: {other:?}"));
            None
        }
    }
}

fn get_str<'a>(
    ctx: &mut Ctx,
    id: u32,
    obj: &'a BTreeMap<String, Json>,
    key: &str,
) -> Option<&'a str> {
    match obj.get(key) {
        Some(Json::Str(s)) => Some(s.as_str()),
        other => {
            ctx.fail(format!("id {id}: {key} not a string: {other:?}"));
            None
        }
    }
}

fn get_bool(ctx: &mut Ctx, id: u32, obj: &BTreeMap<String, Json>, key: &str) -> Option<bool> {
    match obj.get(key) {
        Some(Json::Bool(b)) => Some(*b),
        other => {
            ctx.fail(format!("id {id}: {key} not a bool: {other:?}"));
            None
        }
    }
}

fn get_obj<'a>(
    ctx: &mut Ctx,
    id: u32,
    obj: &'a BTreeMap<String, Json>,
    key: &str,
) -> Option<&'a BTreeMap<String, Json>> {
    match obj.get(key) {
        Some(Json::Obj(map)) => Some(map),
        other => {
            ctx.fail(format!("id {id}: {key} not an object: {other:?}"));
            None
        }
    }
}

fn get_arr<'a>(
    ctx: &mut Ctx,
    id: u32,
    obj: &'a BTreeMap<String, Json>,
    key: &str,
) -> Option<&'a Vec<Json>> {
    match obj.get(key) {
        Some(Json::Arr(items)) => Some(items),
        other => {
            ctx.fail(format!("id {id}: {key} not an array: {other:?}"));
            None
        }
    }
}

fn as_int_list(items: &[Json]) -> Option<Vec<i128>> {
    items
        .iter()
        .map(|item| match item {
            Json::Int(n) => Some(*n),
            _ => None,
        })
        .collect()
}

fn as_bool_list(items: &[Json]) -> Option<Vec<bool>> {
    items
        .iter()
        .map(|item| match item {
            Json::Bool(b) => Some(*b),
            _ => None,
        })
        .collect()
}

fn as_str_list(items: &[Json]) -> Option<Vec<&str>> {
    items
        .iter()
        .map(|item| match item {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

/// Rust [`Dispatch`] in the emitter's string encoding. The
/// unexpected-reason text is pinned exactly (text-identical on
/// both sides per the model).
fn dispatch_str(ctx: &mut Ctx, id: u32, dispatch: Dispatch) -> Option<String> {
    match dispatch {
        Dispatch::Execute => Some("execute".to_owned()),
        Dispatch::DropSilent => Some("silent".to_owned()),
        Dispatch::DropNotAllowed => Some("notAllowed".to_owned()),
        Dispatch::DropUnhandled => Some("unhandled".to_owned()),
        Dispatch::DropWrongStatus => Some("wrongStatus".to_owned()),
        Dispatch::FloodBreak => Some("floodBreak".to_owned()),
        Dispatch::DropUnexpected(reason) => match reason {
            "the player has not logged in yet" => Some("unexpected:notLoggedIn".to_owned()),
            "the player has not logged in yet and not recently logout" => {
                Some("unexpected:notLoggedInNotRecent".to_owned())
            }
            "the player is still in world" => Some("unexpected:stillInWorld".to_owned()),
            "the player is still in queue" => Some("unexpected:stillInQueue".to_owned()),
            other => {
                ctx.fail(format!("id {id}: unexpected reason text drift: {other}"));
                None
            }
        },
    }
}

fn check_consts(ctx: &mut Ctx, id: u32, lean: &BTreeMap<String, Json>) {
    let num = get_int(ctx, id, lean, "numMsgTypes");
    let ping = get_int(ctx, id, lean, "ping");
    let auth = get_int(ctx, id, lean, "auth");
    let chat = get_int(ctx, id, lean, "chat");
    let max = get_int(ctx, id, lean, "maxPkt");
    if num != Some(NUM_MSG_TYPES as i128) {
        ctx.fail(format!("id {id}: numMsgTypes {num:?}"));
    }
    if ping != Some(i128::from(opcode::CMSG_PING)) {
        ctx.fail(format!("id {id}: ping {ping:?}"));
    }
    if auth != Some(i128::from(opcode::CMSG_AUTH_SESSION)) {
        ctx.fail(format!("id {id}: auth {auth:?}"));
    }
    if chat != Some(i128::from(opcode_id::CMSG_MESSAGECHAT)) {
        ctx.fail(format!("id {id}: chat {chat:?}"));
    }
    if max != Some(i128::from(MAX_CLIENT_PACKET_SIZE)) {
        ctx.fail(format!("id {id}: maxPkt {max:?}"));
    }
}

fn check_slot(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(op) = get_int(ctx, id, inputs, "opcode") else {
        return;
    };
    if !(0..828).contains(&op) {
        ctx.fail(format!("id {id}: opcode out of range: {op}"));
        return;
    }
    let op = op as u16;
    let Some(meta) = opcode_meta(op) else {
        ctx.fail(format!("id {id}: opcode_meta({op}) is None"));
        return;
    };
    let status = get_int(ctx, id, lean, "status");
    let processing = get_int(ctx, id, lean, "processing");
    let registered = get_bool(ctx, id, lean, "registered");
    if status != Some(i128::from(meta.status as u8)) {
        ctx.fail(format!(
            "id {id}: slot {op} status {status:?}, Rust {:?}",
            meta.status
        ));
    }
    if processing != Some(i128::from(meta.processing as u8)) {
        ctx.fail(format!(
            "id {id}: slot {op} processing {processing:?}, Rust {:?}",
            meta.processing
        ));
    }
    if registered != Some(meta.registered) {
        ctx.fail(format!(
            "id {id}: slot {op} registered {registered:?}, Rust {}",
            meta.registered
        ));
    }
    // Empty-body queue admission through the real fn.
    let admission = get_str(ctx, id, lean, "admission");
    match queue_admission(meta, op, &[]) {
        QueueAdmission::DropSilently => {
            if admission != Some("silent") {
                ctx.fail(format!("id {id}: slot {op} admission {admission:?}"));
            }
            if lean.contains_key("class") {
                ctx.fail(format!("id {id}: slot {op} silent with class key"));
            }
        }
        QueueAdmission::Queue(class) => {
            if admission != Some("queue") {
                ctx.fail(format!("id {id}: slot {op} admission {admission:?}"));
            }
            let want = get_int(ctx, id, lean, "class");
            if want != Some(i128::from(class as u8)) {
                ctx.fail(format!("id {id}: slot {op} class {want:?}, Rust {class:?}"));
            }
        }
    }
    // Canonical logged-in verdict through the real status filter.
    let mut core = SessionCore::new();
    core.set_player_state(true, true);
    core.set_recently_logged_out(false);
    core.set_in_queue(false);
    core.begin_update();
    let dispatch = core.process(meta, op);
    let Some(want) = dispatch_str(ctx, id, dispatch) else {
        return;
    };
    let canonical = get_str(ctx, id, lean, "canonical");
    if canonical != Some(want.as_str()) {
        ctx.fail(format!(
            "id {id}: slot {op} canonical {canonical:?}, Rust {want}"
        ));
    }
    let Some(flags) = get_arr(ctx, id, lean, "canonFlags") else {
        return;
    };
    let Some(flags) = as_bool_list(flags) else {
        ctx.fail(format!("id {id}: slot {op} canonFlags not bools"));
        return;
    };
    let rust_flags = [
        core.has_player,
        core.player_in_world,
        core.recently_logged_out,
        core.in_queue,
    ];
    if flags.as_slice() != rust_flags.as_slice() {
        ctx.fail(format!(
            "id {id}: slot {op} canonFlags {flags:?}, Rust {rust_flags:?}"
        ));
    }
}

fn check_status(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(status) = get_int(ctx, id, inputs, "status") else {
        return;
    };
    let Some(op) = get_int(ctx, id, inputs, "opcode") else {
        return;
    };
    if !(0..828).contains(&op) {
        ctx.fail(format!("id {id}: opcode out of range: {op}"));
        return;
    }
    let op = op as u16;
    // Representative row: registered lookup except slot 512, which
    // replays the unregistered fallback row through `opcode_meta`.
    let meta = if op == 512 {
        opcode_meta(op)
    } else {
        lookup_opcode(op)
    };
    let Some(meta) = meta else {
        ctx.fail(format!("id {id}: no meta for rep {op}"));
        return;
    };
    if i128::from(meta.status as u8) != status {
        ctx.fail(format!(
            "id {id}: rep {op} status {:?}, golden status {status}",
            meta.status
        ));
    }
    let Some(flags) = get_arr(ctx, id, inputs, "flags") else {
        return;
    };
    let Some(flags) = as_bool_list(flags) else {
        ctx.fail(format!("id {id}: flags not bools"));
        return;
    };
    if flags.len() != 4 {
        ctx.fail(format!("id {id}: flags len {}", flags.len()));
        return;
    }
    let mut core = SessionCore::new();
    core.set_player_state(flags[0], flags[1]);
    core.set_recently_logged_out(flags[2]);
    core.set_in_queue(flags[3]);
    core.begin_update();
    let dispatch = core.process(meta, op);
    let Some(want) = dispatch_str(ctx, id, dispatch) else {
        return;
    };
    let golden = get_str(ctx, id, lean, "dispatch");
    if golden != Some(want.as_str()) {
        ctx.fail(format!(
            "id {id}: status {status} flags {flags:?}: {golden:?}, Rust {want}"
        ));
    }
    let Some(flags_out) = get_arr(ctx, id, lean, "flags") else {
        return;
    };
    let Some(flags_out) = as_bool_list(flags_out) else {
        ctx.fail(format!("id {id}: lean flags not bools"));
        return;
    };
    let rust_flags = [
        core.has_player,
        core.player_in_world,
        core.recently_logged_out,
        core.in_queue,
    ];
    if flags_out.as_slice() != rust_flags.as_slice() {
        ctx.fail(format!(
            "id {id}: status {status} flags {flags:?} out {flags_out:?}, Rust {rust_flags:?}"
        ));
    }
}

fn check_chat(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(ct) = get_int(ctx, id, inputs, "chatType") else {
        return;
    };
    if !(0..=0xFFFF_FFFF_i128).contains(&ct) {
        ctx.fail(format!("id {id}: chatType out of u32 range: {ct}"));
        return;
    }
    let class = chat_processing(ct as u32);
    let want = get_int(ctx, id, lean, "class");
    if want != Some(i128::from(class as u8)) {
        ctx.fail(format!(
            "id {id}: chatType {ct} class {want:?}, Rust {class:?}"
        ));
    }
}

fn check_chatbody(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(op) = get_int(ctx, id, inputs, "opcode") else {
        return;
    };
    if !(0..828).contains(&op) {
        ctx.fail(format!("id {id}: opcode out of range: {op}"));
        return;
    }
    let op = op as u16;
    let Some(body) = get_arr(ctx, id, inputs, "body") else {
        return;
    };
    let Some(body) = as_int_list(body) else {
        ctx.fail(format!("id {id}: body not ints"));
        return;
    };
    if body.iter().any(|b| !(0..256).contains(b)) {
        ctx.fail(format!("id {id}: body byte out of range"));
        return;
    }
    let body: Vec<u8> = body.iter().map(|b| *b as u8).collect();
    let Some(meta) = opcode_meta(op) else {
        ctx.fail(format!("id {id}: opcode_meta({op}) is None"));
        return;
    };
    let admission = get_str(ctx, id, lean, "admission");
    match queue_admission(meta, op, &body) {
        QueueAdmission::DropSilently => {
            if admission != Some("silent") {
                ctx.fail(format!("id {id}: chatbody admission {admission:?}"));
            }
            if lean.contains_key("class") {
                ctx.fail(format!("id {id}: chatbody silent with class key"));
            }
        }
        QueueAdmission::Queue(class) => {
            if admission != Some("queue") {
                ctx.fail(format!("id {id}: chatbody admission {admission:?}"));
            }
            let want = get_int(ctx, id, lean, "class");
            if want != Some(i128::from(class as u8)) {
                ctx.fail(format!("id {id}: chatbody class {want:?}, Rust {class:?}"));
            }
        }
    }
    // The decoded chat type rides the golden only for rerouted
    // bodies; cross-check the little-endian read either way.
    match lean.get("chatType") {
        Some(Json::Int(ct)) => {
            if body.len() < 4 || op != opcode_id::CMSG_MESSAGECHAT {
                ctx.fail(format!("id {id}: chatType key on non-reroute"));
                return;
            }
            let rust = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
            if *ct != i128::from(rust) {
                ctx.fail(format!("id {id}: chatType {ct}, Rust {rust}"));
            }
        }
        None => {
            if body.len() >= 4 && op == opcode_id::CMSG_MESSAGECHAT {
                ctx.fail(format!("id {id}: reroute without chatType key"));
            }
        }
        other => ctx.fail(format!("id {id}: chatType not an int: {other:?}")),
    }
}

fn check_header(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(size) = get_int(ctx, id, inputs, "size") else {
        return;
    };
    let Some(op) = get_int(ctx, id, inputs, "opcode") else {
        return;
    };
    if !(0..=0xFFFF_i128).contains(&size) || !(0..=0xFFFF_FFFF_i128).contains(&op) {
        ctx.fail(format!("id {id}: size/opcode out of wire range"));
        return;
    }
    let verdict = get_str(ctx, id, lean, "verdict");
    let lean_size = get_int(ctx, id, lean, "size");
    let lean_op = get_int(ctx, id, lean, "opcode");
    if lean_size != Some(size) || lean_op != Some(op) {
        ctx.fail(format!("id {id}: header echo drift"));
    }
    let mut wire = [0u8; 6];
    wire[0..2].copy_from_slice(&(size as u16).to_be_bytes());
    wire[2..6].copy_from_slice(&(op as u32).to_le_bytes());
    let mut crypt = AuthCrypt::new();
    match ClientHeader::decode(&mut crypt, &mut wire) {
        Ok(header) => {
            if verdict != Some("ok") {
                ctx.fail(format!("id {id}: header accepted, golden {verdict:?}"));
                return;
            }
            if header.size != size as u16 || header.opcode != op as u32 {
                ctx.fail(format!("id {id}: header field drift: {header:?}"));
            }
            let payload = get_int(ctx, id, lean, "payload");
            if payload != Some(header.payload_len() as i128) {
                ctx.fail(format!("id {id}: payload {payload:?}"));
            }
        }
        Err(malformed) => {
            let rust = match malformed {
                mangos_protocol::world::MalformedHeader::SizeTooSmall { .. } => "small",
                mangos_protocol::world::MalformedHeader::SizeTooLarge { .. } => "large",
                mangos_protocol::world::MalformedHeader::OpcodeOutOfRange { .. } => "range",
            };
            if verdict != Some(rust) {
                ctx.fail(format!("id {id}: header {rust}, golden {verdict:?}"));
                return;
            }
            if malformed.size() != size as u16 || malformed.opcode() != op as u32 {
                ctx.fail(format!("id {id}: malformed echo drift"));
            }
            if lean.contains_key("payload") {
                ctx.fail(format!("id {id}: rejected header with payload key"));
            }
        }
    }
}

fn check_flood(
    ctx: &mut Ctx,
    id: u32,
    inputs: &BTreeMap<String, Json>,
    lean: &BTreeMap<String, Json>,
) {
    let Some(seq) = get_arr(ctx, id, inputs, "seq") else {
        return;
    };
    let Some(seq) = as_int_list(seq) else {
        ctx.fail(format!("id {id}: seq not ints"));
        return;
    };
    if seq.iter().any(|op| !(0..=0xFFFF_i128).contains(op)) {
        ctx.fail(format!("id {id}: seq opcode out of u16 range"));
        return;
    }
    let mut core = SessionCore::new();
    core.begin_update();
    let zeroed = core.flood_counters();
    if zeroed.total != 0 || zeroed.slow != 0 || zeroed.very_slow != 0 {
        ctx.fail(format!("id {id}: begin_update leaves {zeroed:?}"));
    }
    let mut verdicts = Vec::with_capacity(seq.len());
    for op in &seq {
        verdicts.push(core.allow_packet(*op as u16));
    }
    let Some(want) = get_arr(ctx, id, lean, "verdicts") else {
        return;
    };
    let Some(want) = as_str_list(want) else {
        ctx.fail(format!("id {id}: verdicts not strings"));
        return;
    };
    if want.len() != verdicts.len() {
        ctx.fail(format!(
            "id {id}: verdict len {} vs {}",
            want.len(),
            verdicts.len()
        ));
        return;
    }
    for (step, (golden, rust)) in want.iter().zip(verdicts.iter()).enumerate() {
        let rust_str = if *rust { "allow" } else { "deny" };
        if golden != &rust_str {
            ctx.fail(format!("id {id}: step {step} {golden}, Rust {rust_str}"));
        }
    }
    let Some(counters) = get_arr(ctx, id, lean, "counters") else {
        return;
    };
    let Some(counters) = as_int_list(counters) else {
        ctx.fail(format!("id {id}: counters not ints"));
        return;
    };
    let rust = core.flood_counters();
    let rust_counters = [
        rust.total as i128,
        rust.slow as i128,
        rust.very_slow as i128,
    ];
    if counters.as_slice() != rust_counters.as_slice() {
        ctx.fail(format!(
            "id {id}: counters {counters:?}, Rust {rust_counters:?}"
        ));
    }
}

fn golden_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_GOLDENS") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/goldens/opcode.jsonl")
}

fn oracle_path() -> PathBuf {
    if let Ok(path) = std::env::var("AZEROTH_ORACLE_BIN") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../lean/.lake/build/bin/oracle")
}

fn check_stability(ctx: &mut Ctx, golden_bytes: &[u8]) {
    let bin = oracle_path();
    if !bin.exists() {
        if std::env::var("AZEROTH_ORACLE_REQUIRED").as_deref() == Ok("1") {
            ctx.fail(format!("oracle binary missing at {}", bin.display()));
        } else {
            println!(
                "oracle binary absent ({}): stability leg skipped",
                bin.display()
            );
        }
        return;
    }
    match Command::new(&bin).arg("opcode").output() {
        Ok(out) if out.status.success() && out.stdout.as_slice() == golden_bytes => {
            println!("stability: fresh oracle emission byte-identical");
        }
        Ok(out) => {
            let fresh = String::from_utf8_lossy(&out.stdout);
            let filed = String::from_utf8_lossy(golden_bytes);
            let mut detail = format!(
                "line count {} vs {}",
                fresh.lines().count(),
                filed.lines().count()
            );
            for (n, (a, b)) in fresh.lines().zip(filed.lines()).enumerate() {
                if a != b {
                    detail = format!("first diff at line {n}:\n  fresh: {a}\n  filed: {b}");
                    break;
                }
            }
            let stderr: String = String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(500)
                .collect();
            ctx.fail(format!(
                "oracle stability mismatch ({detail}); status {}; stderr: {stderr}",
                out.status
            ));
        }
        Err(err) => ctx.fail(format!("run oracle {}: {err}", bin.display())),
    }
}

/// The whole table, agreed slot by slot: row data, admission,
/// and canonical verdicts, plus the status/chat/header/flood
/// families and the pin censuses.
#[test]
#[allow(clippy::too_many_lines)]
fn lean_opcode_table_matches_rust() {
    // Independent Rust-side census first: the table under test
    // is the 828-slot registry, not a silent substitute.
    assert_eq!(OPCODE_TABLE.len(), 828);
    assert_eq!(OPCODE_TABLE.iter().filter(|m| m.registered).count(), 826);

    let path = golden_path();
    let bytes = match std::fs::read(&path) {
        Ok(found) => found,
        Err(err) => panic!("read {}: {err}", path.display()),
    };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(found) => found,
        Err(err) => panic!("goldens not UTF-8: {err}"),
    };
    let mut ctx = Ctx::default();
    let mut next_id: u32 = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let obj = match parse_line(line) {
            Ok(obj) => obj,
            Err(err) => {
                ctx.fail(format!("line {next_id}: JSON parse: {err}"));
                next_id += 1;
                continue;
            }
        };
        let id = match obj.get("id") {
            Some(Json::Int(n)) => *n,
            other => {
                ctx.fail(format!("line {next_id}: id not an int: {other:?}"));
                next_id += 1;
                continue;
            }
        };
        if id != i128::from(next_id) {
            ctx.fail(format!("line {next_id}: id is {id}"));
        }
        let id = next_id;
        next_id += 1;
        let Some(family) = get_str(&mut ctx, id, &obj, "fn") else {
            continue;
        };
        let family = family.to_owned();
        *ctx.counts.entry(family.clone()).or_insert(0) += 1;
        ctx.check_pins(id, &family, &obj);
        let inputs = get_obj(&mut ctx, id, &obj, "in");
        let lean = get_obj(&mut ctx, id, &obj, "lean");
        let (Some(inputs), Some(lean)) = (inputs, lean) else {
            continue;
        };
        match family.as_str() {
            "consts" => check_consts(&mut ctx, id, lean),
            "slot" => check_slot(&mut ctx, id, inputs, lean),
            "status" => check_status(&mut ctx, id, inputs, lean),
            "chat" => check_chat(&mut ctx, id, inputs, lean),
            "chatbody" => check_chatbody(&mut ctx, id, inputs, lean),
            "header" => check_header(&mut ctx, id, inputs, lean),
            "flood" => check_flood(&mut ctx, id, inputs, lean),
            other => ctx.fail(format!("id {id}: unknown family {other}")),
        }
    }
    if next_id != EXPECTED_VECTORS {
        ctx.fail(format!(
            "vector count {next_id}, want exactly {EXPECTED_VECTORS}"
        ));
    }
    for (family, want) in [
        ("consts", 1),
        ("slot", 828),
        ("status", 96),
        ("chat", 21),
        ("chatbody", 8),
        ("header", 15),
        ("flood", 37),
    ] {
        let got = ctx.counts.get(family).copied().unwrap_or(0);
        if got != want {
            ctx.fail(format!("family {family} count {got}, want {want}"));
        }
    }
    // Table census pins (the proven counts, re-asserted here so a
    // golden/table skew fails loudly).
    ctx.expect_pin("slot", "st:never", 525);
    ctx.expect_pin("slot", "st:loggedIn", 290);
    ctx.expect_pin("slot", "st:authed", 8);
    ctx.expect_pin("slot", "st:transfer", 1);
    ctx.expect_pin("slot", "st:lrolo", 2);
    ctx.expect_pin("slot", "st:unhandled", 2);
    ctx.expect_pin("slot", "exc-opc-1", 524);
    ctx.expect_pin("slot", "unregistered", 2);
    ctx.expect_pin("slot", "live-never", 4);
    ctx.expect_pin("slot", "sole-112", 1);
    ctx.expect_pin("slot", "transfer-220", 1);
    ctx.expect_pin("slot", "lrolo-slot", 2);
    ctx.expect_pin("slot", "authed-slot", 8);
    ctx.expect_pin("slot", "bypass-row", 2);
    ctx.expect_pin("slot", "chat-row", 1);
    ctx.expect_pin("slot", "canon:execute", 300);
    ctx.expect_pin("slot", "canon:notAllowed", 525);
    ctx.expect_pin("slot", "canon:unhandled", 2);
    ctx.expect_pin("slot", "canon:unexpected:stillInWorld", 1);
    // Session-gating pins: the two named silences, the authed
    // flag clear, and every unexpected reason hit.
    ctx.expect_pin("status", "exc-opc-2", 4);
    ctx.expect_pin("status", "exc-opc-3", 4);
    ctx.expect_pin("status", "p-opc-7-clear", 4);
    ctx.expect_pin("status", "silent-unexpected", 0);
    ctx.expect_pin_nonempty("status", "unexp:notLoggedIn");
    ctx.expect_pin_nonempty("status", "unexp:notLoggedInNotRecent");
    ctx.expect_pin_nonempty("status", "unexp:stillInWorld");
    ctx.expect_pin_nonempty("status", "unexp:stillInQueue");
    // Chat/header/flood coverage pins.
    ctx.expect_pin("chat", "chat:async", 11);
    ctx.expect_pin("chat", "chat:map", 3);
    ctx.expect_pin("chat", "chat:world", 7);
    ctx.expect_pin_nonempty("chatbody", "chatbody:reroute");
    ctx.expect_pin_nonempty("chatbody", "chatbody:short");
    ctx.expect_pin_nonempty("chatbody", "chatbody:ignore");
    ctx.expect_pin_nonempty("header", "header:ok");
    ctx.expect_pin_nonempty("header", "header:small");
    ctx.expect_pin_nonempty("header", "header:large");
    ctx.expect_pin_nonempty("header", "header:range");
    ctx.expect_pin("flood", "flood:exempt", 10);
    ctx.expect_pin("flood", "flood:vslow", 11);
    ctx.expect_pin("flood", "flood:slow", 5);
    ctx.expect_pin("flood", "flood:neutral", 3);
    ctx.expect_pin_nonempty("flood", "flood:vslow-bound");
    ctx.expect_pin_nonempty("flood", "flood:vslow-break");
    ctx.expect_pin_nonempty("flood", "flood:slow-bound");
    ctx.expect_pin_nonempty("flood", "flood:slow-break");
    ctx.expect_pin_nonempty("flood", "flood:total-bound");
    ctx.expect_pin_nonempty("flood", "flood:total-break");
    ctx.expect_pin_nonempty("flood", "flood:exempt-nocount");
    ctx.expect_pin_nonempty("flood", "flood:fallthrough");
    ctx.expect_pin_nonempty("flood", "flood:refusal-raised");

    check_stability(&mut ctx, &bytes);

    if !ctx.failures.is_empty() {
        for failure in ctx.failures.iter().take(40) {
            eprintln!("DRT failure: {failure}");
        }
        panic!("{} DRT failures", ctx.failures.len());
    }
    println!("opcode DRT: {next_id} vectors agree, all pins hit");
}
