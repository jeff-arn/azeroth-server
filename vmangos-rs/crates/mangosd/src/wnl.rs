//! WNL transport state + carrier builders (design §3, §5).
//!
//! The text codec lives in [`mangos_protocol::wnl`]; this module owns the
//! per-session state machine, the three S→C carrier packet builders, and
//! the `WnlSender` encode-then-send helper. Dispatch and the world-entry
//! greeting hook live in `world_actor/wnl.rs`.

use std::time::Instant;

use mangos_guid::ObjectGuid;
use mangos_protocol::world::WorldPacket;

use crate::chat::{build_chat_packet, chat_msg, language};
use crate::player_login::build_sys_message;

/// Carrier prefix every S→C line carries (`WNL\t<TAG> <payload>`).
pub const CARRIER_PREFIX: &str = "WNL\t";

/// S→C carrier selection (design §3.2). Whisper is implemented but never
/// the default: see [`build_whisper_packet_for_test`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WnlCarrier {
    /// `CHAT_MSG_ADDON` prefix `WNL`, sent as the player themselves.
    /// Invisible to every client, including WenillaCore-less ones.
    Addon,
    /// `CHAT_MSG_SYSTEM` text `WNL\t…`. Visible raw without the suite.
    System,
}

impl WnlCarrier {
    /// Parses `OpenVanilla.Carrier`; anything but `system` is the Addon
    /// default (a `whisper` value must never select the whisper carrier).
    #[must_use]
    pub fn from_config(value: &str) -> Self {
        if value.eq_ignore_ascii_case("system") {
            Self::System
        } else {
            Self::Addon
        }
    }
}

/// Prefixes one `<TAG> <payload>` line for the wire.
#[must_use]
pub fn carrier_text(payload: &str) -> String {
    format!("{CARRIER_PREFIX}{payload}")
}

/// Addon-carrier packet: `CHAT_MSG_PARTY` + `LANG_ADDON`, recipient's own
/// player GUID twice (SAY/PARTY layout) so `arg4` resolves to the
/// player's name client-side (design §3.2).
#[must_use]
pub fn build_addon_packet(recipient: ObjectGuid, payload: &str) -> WorldPacket {
    build_chat_packet(
        chat_msg::PARTY,
        &carrier_text(payload),
        language::ADDON,
        0,
        recipient,
    )
}

/// System-carrier packet: stock system-line shape with the `WNL\t`
/// prefix (design §3.2).
#[must_use]
pub fn build_system_packet(payload: &str) -> WorldPacket {
    build_sys_message(&carrier_text(payload))
}

/// Whisper-carrier packet (design §3.2): `CHAT_MSG_WHISPER` from the
/// reserved `Wenilla` sender. Implemented so S1 proves all three
/// carriers, but **never selected as the default and never wired to
/// config** — there is no `Wenilla` character on this realm and forging
/// one pollutes `/who`, ignore lists, and bot name lookups. Test-only by
/// convention: no non-test caller may use it.
#[must_use]
pub fn build_whisper_packet_for_test(
    sender: ObjectGuid,
    payload: &str,
    chat_tag: u8,
) -> WorldPacket {
    build_chat_packet(
        chat_msg::WHISPER,
        &carrier_text(payload),
        language::UNIVERSAL,
        chat_tag,
        sender,
    )
}

/// Per-session WNL state (design §6): `greeted` is set when the server
/// sends `HI`, `answered_hi` when the client answers `.wnl hi` (or sends
/// a known family verb, which proves the suite as surely as `hi` does).
/// Pushes are gated on [`WnlState::is_session`]; `gm_ok` records the
/// moderator-or-above second-hello check for S2's payloads.
pub struct WnlState {
    /// The server sent `HI` on this session (world entry, human only).
    pub greeted: bool,
    /// Client version from `.wnl hi <version>` (`implied` when promoted
    /// by a family verb); empty until answered.
    pub client_version: String,
    /// Greeted + answered: the hook's definition of a WNL session.
    pub answered_hi: bool,
    /// Last chunk `seq` issued; wraps `1..=9999`.
    pub seq: u16,
    /// `gm hi` passed the security check this session (payloads deferred
    /// to S2; the flag still lands in S1 so S2 cannot get it wrong).
    pub gm_ok: bool,
    /// Cooperative-flood token bucket: burst 8, refill 4/s, matching the
    /// client's own 4/s throttle so a conforming client never trips it
    /// (design §3.4.4). Excess lines drop silently, never kick.
    tokens: f64,
    last_refill: Instant,
}

impl WnlState {
    /// Fresh state: ungreeted, full bucket.
    #[must_use]
    pub fn new() -> Self {
        Self {
            greeted: false,
            client_version: String::new(),
            answered_hi: false,
            seq: 0,
            gm_ok: false,
            tokens: f64::from(WNL_BURST),
            last_refill: Instant::now(),
        }
    }

    /// Push gate: greeted **and** answered (design §3.6).
    #[must_use]
    pub const fn is_session(&self) -> bool {
        self.greeted && self.answered_hi
    }

    /// Next chunk `seq`, wrapping `9999 → 1`.
    pub fn next_seq(&mut self) -> u16 {
        self.seq = if self.seq >= mangos_protocol::wnl::MAX_SEQ {
            1
        } else {
            self.seq + 1
        };
        self.seq
    }

    /// Bucket check at `now` (production passes `Instant::now()`).
    pub fn try_consume_at(&mut self, now: Instant) -> bool {
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        if elapsed > 0.0 {
            self.tokens =
                (self.tokens + elapsed * f64::from(WNL_REFILL_PER_SEC)).min(f64::from(WNL_BURST));
            self.last_refill = now;
        }
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Bucket check against the wall clock.
    pub fn try_consume(&mut self) -> bool {
        self.try_consume_at(Instant::now())
    }
}

impl Default for WnlState {
    fn default() -> Self {
        Self::new()
    }
}

/// Token-bucket burst (design §3.4.4 recommendation).
pub const WNL_BURST: u32 = 8;
/// Token-bucket refill per second (matches the client's 4/s throttle).
pub const WNL_REFILL_PER_SEC: u32 = 4;

/// Encodes one logical line with the session's `seq`, consuming a fresh
/// `seq` only when the body actually chunks (design §3.3: the counter
/// advances per chunked message).
#[must_use]
pub fn encode_wnl(tag: &str, body: &str, state: &mut WnlState) -> Vec<String> {
    let probe = mangos_protocol::wnl::encode(tag, body, 0);
    if probe.len() <= 1 {
        probe
    } else {
        let seq = state.next_seq();
        mangos_protocol::wnl::encode(tag, body, seq)
    }
}

/// Security gate for the GM console second hello (design §3.5): only
/// moderator-or-above sessions may open it. Re-checked on every `gm`
/// command, not once at hello.
#[must_use]
pub const fn gm_hello_granted(security: u8) -> bool {
    security >= crate::security::MODERATOR
}

#[cfg(test)]
mod tests {
    use super::*;
    use mangos_guid::HighGuid;

    #[test]
    fn carrier_defaults_to_addon_never_whisper() {
        assert_eq!(WnlCarrier::from_config("addon"), WnlCarrier::Addon);
        assert_eq!(WnlCarrier::from_config("ADDON"), WnlCarrier::Addon);
        assert_eq!(WnlCarrier::from_config("system"), WnlCarrier::System);
        assert_eq!(WnlCarrier::from_config("SYSTEM"), WnlCarrier::System);
        // Whisper and garbage both fall back to Addon (never default).
        assert_eq!(WnlCarrier::from_config("whisper"), WnlCarrier::Addon);
        assert_eq!(WnlCarrier::from_config(""), WnlCarrier::Addon);
        assert_eq!(WnlCarrier::from_config("yell"), WnlCarrier::Addon);
    }

    #[test]
    fn addon_packet_shape_is_party_self_guid_with_prefix() {
        use mangos_protocol::opcode_table::opcode_id;
        let guid = ObjectGuid::new(HighGuid::PLAYER, 7);
        let packet = build_addon_packet(guid, "HI 1");
        assert_eq!(packet.opcode(), opcode_id::SMSG_MESSAGECHAT);
        let mut expected = vec![chat_msg::PARTY as u8];
        expected.extend_from_slice(&language::ADDON.to_le_bytes());
        expected.extend_from_slice(&guid.raw().to_le_bytes());
        expected.extend_from_slice(&guid.raw().to_le_bytes());
        let text = "WNL\tHI 1";
        expected.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        expected.extend_from_slice(text.as_bytes());
        expected.push(0);
        expected.push(0);
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn system_packet_shape_is_sys_message_with_prefix() {
        use mangos_protocol::opcode_table::opcode_id;
        let packet = build_system_packet("HI 1");
        assert_eq!(packet.opcode(), opcode_id::SMSG_MESSAGECHAT);
        let mut expected = vec![chat_msg::SYSTEM as u8];
        expected.extend_from_slice(&0u32.to_le_bytes());
        expected.extend_from_slice(&0u64.to_le_bytes());
        let text = "WNL\tHI 1";
        expected.extend_from_slice(&(text.len() as u32 + 1).to_le_bytes());
        expected.extend_from_slice(text.as_bytes());
        expected.push(0);
        expected.push(0);
        assert_eq!(packet.body(), expected.as_slice());
    }

    #[test]
    fn whisper_packet_shape_proves_third_carrier() {
        use mangos_protocol::opcode_table::opcode_id;
        let sender = ObjectGuid::new(HighGuid::PLAYER, 7);
        let packet = build_whisper_packet_for_test(sender, "HI 1", 0);
        assert_eq!(packet.opcode(), opcode_id::SMSG_MESSAGECHAT);
        assert_eq!(packet.body()[0], chat_msg::WHISPER as u8);
        let text = "WNL\tHI 1";
        assert!(
            packet
                .body()
                .windows(text.len())
                .any(|w| w == text.as_bytes())
        );
    }

    #[test]
    fn session_gate_needs_greeted_and_answered() {
        let mut state = WnlState::new();
        assert!(!state.is_session());
        state.greeted = true;
        assert!(!state.is_session());
        state.answered_hi = true;
        assert!(state.is_session());
    }

    #[test]
    fn token_bucket_bursts_then_refills() {
        use std::time::Duration;
        let mut state = WnlState::new();
        let start = Instant::now();
        for _ in 0..WNL_BURST {
            assert!(state.try_consume_at(start));
        }
        assert!(!state.try_consume_at(start));
        // 250 ms at 4/s refills exactly one token.
        let later = start + Duration::from_millis(250);
        assert!(state.try_consume_at(later));
        assert!(!state.try_consume_at(later));
    }

    #[test]
    fn seq_wraps_at_9999() {
        let mut state = WnlState::new();
        state.seq = 9998;
        assert_eq!(state.next_seq(), 9999);
        assert_eq!(state.next_seq(), 1);
        assert_eq!(state.next_seq(), 2);
    }

    #[test]
    fn encode_consumes_seq_only_when_chunked() {
        let mut state = WnlState::new();
        let single = encode_wnl("HI", "1", &mut state);
        assert_eq!(single, vec!["HI 1".to_string()]);
        assert_eq!(state.seq, 0);
        let big = "z".repeat(600);
        let chunked = encode_wnl("CP", &big, &mut state);
        assert!(chunked.len() > 1);
        assert_eq!(state.seq, 1);
        for line in &chunked {
            assert!(line.starts_with("CP 1 "));
            assert!(line.len() + CARRIER_PREFIX.len() <= mangos_protocol::wnl::MAX_CARRIER_TEXT);
        }
    }

    /// Extracts the text of a `SMSG_MESSAGECHAT` body the way the 1.12.1
    /// client turns it into a Lua event: type, language, sender guids,
    /// length-prefixed message, chat tag.
    fn packet_text(packet: &WorldPacket) -> String {
        use mangos_protocol::buffer::PacketReader;
        let body = packet.body();
        let mut reader = PacketReader::new(body);
        let msg_type = reader.read_u8().expect("message type");
        let _lang = reader.read_u32_le().expect("language");
        let _sender = reader.read_u64_le().expect("sender guid");
        // SAY/PARTY/YELL repeat the sender guid (see `build_chat_packet`).
        if msg_type == chat_msg::SAY as u8
            || msg_type == chat_msg::PARTY as u8
            || msg_type == chat_msg::YELL as u8
        {
            let _sender_again = reader.read_u64_le().expect("second sender guid");
        }
        let _len = reader.read_u32_le().expect("message length");
        reader.read_cstring()
    }

    /// Parses `<seq> <i>/<n> <body>` exactly like the client's
    /// `^(%d+) (%d+)/(%d+) ?(.*)$` pattern on `rest`.
    fn chunk_header(rest: &str) -> Option<(&str, usize, usize, &str)> {
        let (seq, tail) = rest.split_once(' ')?;
        if seq.is_empty() || !seq.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let slash = tail.find('/')?;
        let (idx_str, after) = (&tail[..slash], &tail[slash + 1..]);
        if idx_str.is_empty() || !idx_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (total_str, body) = match after.find(' ') {
            Some(idx) => (&after[..idx], &after[idx + 1..]),
            None => (after, ""),
        };
        if total_str.is_empty() || !total_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some((seq, idx_str.parse().ok()?, total_str.parse().ok()?, body))
    }

    /// Client-side reassembly ported from `WenillaCore.lua`
    /// `HandlePayload` (same oracle as the protocol crate tests).
    fn client_reassemble(payloads: &[String]) -> Option<String> {
        let mut buffers: std::collections::HashMap<String, (usize, Vec<Option<String>>)> =
            std::collections::HashMap::new();
        let mut delivered = None;
        for payload in payloads {
            let text = payload.strip_prefix(CARRIER_PREFIX).unwrap_or(payload);
            let Some(sp) = text.find(' ') else {
                continue;
            };
            let (tag, rest) = (&text[..sp], &text[sp + 1..]);
            let Some((seq, idx, total, body)) = chunk_header(rest) else {
                // No chunk header: plain body, dispatched as-is.
                delivered = Some(rest.to_string());
                continue;
            };
            if idx < 1 || idx > total || total > 64 {
                // Guard failure: falls through as an unchunked body.
                delivered = Some(rest.to_string());
                continue;
            }
            if total <= 1 {
                delivered = Some(body.to_string());
                continue;
            }
            let key = format!("{}:{seq}", tag.to_ascii_uppercase());
            let entry = buffers.entry(key).or_insert_with(|| {
                let mut chunks = Vec::new();
                chunks.resize(total + 1, None);
                (total, chunks)
            });
            if entry.0 != total {
                continue;
            }
            if entry.1[idx].is_none() {
                entry.1[idx] = Some(body.to_string());
            }
            if entry.1[1..=entry.0].iter().all(Option::is_some) {
                let mut full = String::new();
                for chunk in entry.1.iter().skip(1).take(entry.0) {
                    full.push_str(chunk.as_ref().expect("present"));
                }
                delivered = Some(full);
            }
        }
        // Drop half-received buffers older than 10 s (client behaviour);
        // the test feeds all parts back-to-back, so none expire.
        delivered
    }

    #[test]
    fn chunked_packets_reassemble_like_client() {
        use mangos_protocol::wnl::MAX_CARRIER_TEXT;
        let recipient = ObjectGuid::new(HighGuid::PLAYER, 7);
        // A >240 B logical body, as S3+ families will push.
        let body = "Victim,1234,5678,910;".repeat(30);
        let mut state = WnlState::new();
        state.greeted = true;
        state.answered_hi = true;
        let parts = encode_wnl("VS", &body, &mut state);
        assert!(parts.len() > 1);
        let packets: Vec<WorldPacket> = parts
            .iter()
            .map(|part| build_addon_packet(recipient, part))
            .collect();
        // Every carrier line fits the budget, prefix included.
        for packet in &packets {
            let text = packet_text(packet);
            assert!(text.starts_with(CARRIER_PREFIX));
            assert!(text.len() <= MAX_CARRIER_TEXT);
        }
        let texts: Vec<String> = packets.iter().map(packet_text).collect();
        assert_eq!(client_reassemble(&texts).as_deref(), Some(body.as_str()));
    }

    #[test]
    fn gm_gate_requires_moderator() {
        assert!(!gm_hello_granted(crate::security::PLAYER));
        assert!(gm_hello_granted(crate::security::MODERATOR));
        assert!(gm_hello_granted(crate::security::GAMEMASTER));
        assert!(gm_hello_granted(crate::security::ADMINISTRATOR));
    }
}
