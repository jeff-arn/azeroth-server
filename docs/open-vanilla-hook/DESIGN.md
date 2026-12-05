# Open Vanilla Server Hook (HI/WNL) — S0 architecture design

> **Status update (2026-12):** slices S0–S13 shipped; this file remains the wire-shape spec for the hook and its follow-ups (JEF-223/224/225). Two framing facts have since changed and override §1 below: the project phase is now `development` (the append-only/"real characters" constraint in §1 item 1 no longer binds; new tables remain good practice, and the `mangos-db` census rule in §1 item 2 still applies), and the C++ engine is now deprecated globally, not just for this epic. Rules of record: [AGENTS.md](../../AGENTS.md).

Gate document for Linear [P-JEF-5](https://linear.app/jeff-arn/project/open-vanilla-server-hook-hi-wnl-adb5f9c93812) epic
[JEF-194](https://linear.app/jeff-arn/issue/JEF-194/add-open-vanilla-server-hook-hi-wnl-so-the-full-addon-suite-works),
branch `ui-backend-support`. Every later slice (S1 transport, S2 scoping, S3–S11 families,
S12 verification) implements against this file. Where this file and a slice issue disagree on a
wire shape, the client handler body wins and this file must be corrected in the same diff that
proves it; where this file and [AGENTS.md](../../AGENTS.md) disagree on a rule, `AGENTS.md` wins.

**Pinned client.** `orionopenwow/vanilla-remastered-ui` release **1.47.0** at
`6fd5057003a7c438de842cc7e138d4864aee7c57` ("Sync from Open Vanilla a11f0cef5e: Release 1.47.0").
All shapes below were read from that checkout's handler bodies, not from summaries. The
[CLASSIC_PLUS_ADDONS.md](https://github.com/orionopenwow/vanilla-remastered-ui/blob/6fd5057/docs/CLASSIC_PLUS_ADDONS.md)
table is a subset and in places coarser than the handlers (noted per family); it never overrides a handler.

**Implementation home.** `vmangos-rs` only. The C++ engine under `vmangos/` is deprecated for this
epic: no C++ changes, no new C++ commands, no C++ fallback path. C++ sources are cited below only
as wire-format evidence (how the 1.12.1 client turns an `SMSG_MESSAGECHAT` body into a Lua event).

## 1. Binding constraints

1. **Production phase** ([AGENTS.md](../../AGENTS.md)): real characters exist. DB migrations are
   append-only (never edit a shipped migration, never `DROP`/narrow a player-data column),
   dashboard JSON shapes are stable, save formats are locked. Every WNL table below is therefore a
   **new table** reached through a new `vmangos/sql/migrations/*_characters.sql` (or `*_logs.sql`)
   file with `CREATE TABLE IF NOT EXISTS`; no existing `characters` row gains a column.
2. **Migration gate.** [mangos-db migrations](../../vmangos-rs/crates/mangos-db/src/migrations.rs)
   refuses boot when an expected migration is unapplied, and its census test pins
   `1005 world / 18 characters / 6 logon / 7 logs`. Each slice that adds a migration file must
   update that census deliberately in the same diff, or the workspace fails its own gate test.
3. **Wire/DB byte-compatibility** ([RUST_MIGRATION_ARCHITECTURE.md](../RUST_MIGRATION_ARCHITECTURE.md) §5):
   positional rows, low-GUID-only keys, per-character serial-lane ordering through
   [mangos-db actor](../../vmangos-rs/crates/mangos-db/src/actor.rs), empty-string-not-NULL blobs.
   WNL persistence follows the same rules; WNL never invents a second save path for talents, loot,
   money, or items — it reuses the existing save machinery and stores only hook-private state.
4. **Protocol freeze** (protocol map; removed to git history in the 2026-12 docs cleanup): 1.12.1 framing, 828-slot
   opcode table, `SessionStatus` gates, `PacketProcessing` affinities. WNL adds **no opcode**.
   It rides `SMSG_MESSAGECHAT` (150) down and `CMSG_MESSAGECHAT` up, both already routed.
5. **Silent-client rule** (§3.6): a stock 1.12.1 client, a client with Pure Vanilla mode on, and a
   greeted client whose addon is disabled must all observe vanilla behaviour. No WNL line is ever
   visible chat, no gameplay result (loot, talents, money, gear) may depend on having the suite
   installed except where a family section explicitly says the feature *is* the hook (RS/SP, AL
   merge, TM/WF) — and even there the stock path stays reachable.

## 2. Sources inspected

Server (this repo, read in full or in the cited window):

- [AGENTS.md](../../AGENTS.md), [docs/ARCHITECTURE.md](../ARCHITECTURE.md),
  [docs/RUST_MIGRATION_ARCHITECTURE.md](../RUST_MIGRATION_ARCHITECTURE.md) (§3.5, §5, §12),
  `docs/migration-map/protocol.md` (removed to git history in the 2026-12 docs cleanup).
- [mangos-protocol lib](../../vmangos-rs/crates/mangos-protocol/src/lib.rs) and
  [mangosd lib](../../vmangos-rs/crates/mangosd/src/lib.rs) (crate/module inventories, `ServerConfig`).
- [chat.rs](../../vmangos-rs/crates/mangosd/src/chat.rs) (`parse_message_chat`, `build_chat_packet`,
  `build_channel_chat_packet`, `chat_msg::SYSTEM = 0x0A`, `language::ADDON = 0xFFFFFFFF`).
- [world_actor/chat.rs](../../vmangos-rs/crates/mangosd/src/world_actor/chat.rs) (`on_message_chat`,
  dot-command interception at lines 69–87 before delivery).
- [world_actor.rs `parse_commands`](../../vmangos-rs/crates/mangosd/src/world_actor.rs:6219)
  (`.`/`!` prefix, `PlayerCommands` gate, `..`/`!!` rejection) and `send_sys_text`.
- [player_login.rs `build_sys_message`](../../vmangos-rs/crates/mangosd/src/player_login.rs:389)
  (system-line packet shape) and [session_core.rs](../../vmangos-rs/crates/mangosd/src/session_core.rs)
  (queue admission, flood counters).
- [mangos-db lib](../../vmangos-rs/crates/mangos-db/src/lib.rs) and
  [migrations.rs](../../vmangos-rs/crates/mangos-db/src/migrations.rs) (per-DB actors, boot gate).
- C++ evidence only: `vmangos/src/game/Spells/AuraTracker.cpp` (`BuildAddonPacket`:
  `CHAT_MSG_PARTY` + `LANG_ADDON`, prefix before `\t`) and
  `vmangos/src/game/Chat/Chat.cpp:2003` (`ChatHandler::BuildChatPacket` per-type GUID layout).

Client (`/tmp` clone of 1.47.0 @6fd5057; paths under `Data/Interface/AddOns/`):

- `WenillaCore/WenillaCore.lua` (transport: `SendCommand`, `HandlePayload`, `HandleHandshake`,
  `ServerHas`, three carriers, slash surface), `WenillaCore/Demo.lua` (imitation feed shapes),
  `WenillaCore/Bugs.lua` (`BG`), `WenillaCore/Report.lua` (`RP`), `WenillaCore/Pace.lua` (`PZ`).
- `Quests/Nodes.lua` (`CP`, `QZ`, `QM`, `QU`, `AskRealm`), `Quests/Tracking.lua` (`NP`),
  `Quests/Data.lua` (`ZONE_IDS`, `ZONE_SIZE`), `Quests/Group.lua` (peer `CPQ`).
- `Threat/Threat.lua` (`VG`), `Prices/Prices.lua` (`LG`), `Plates/Plates.lua` (`VS`),
  `Casting/Casting.lua` (`CL`), `Meters/Meters.lua` (`CH`), `Loot/Loot.lua` (`AL`),
  `Achievements/Achievements.lua` + `Achievements/Data.lua` (`AC`, 388 catalogue rows),
  `Talents/Talents.lua` (`RS`, `SP`, `PG`, `LL`), `Vendor/Vendor.lua` (`SC`), `Bags/Bags.lua` (`VT`),
  `Guilds/Guilds.lua` (`CO`), `Raid/Raid.lua` (`RL`, peer `WNLR`),
  `Social/Armory.lua` (`AR`), `Social/Live.lua` (`LV`), `Chat/World.lua` (`WD`, `WO`).
- `Transmog/Core.lua` (`TM`), `Warfront/Warfront.lua` + `Warfront/Arena.lua`
  (`WF`, `WK/WP/WS/WE/WB/WH/WL/WV/WR/WN/WM`, `WC/WG/WQ`), `BossFights/BossFights.lua` (`BF`, `BFH`),
  `Duels/*.lua` (rides `WF/WQ/WC`), `Console/Core.lua` (`GM`, `GR`, `GB`),
  `Herald/Herald.lua` (`.bot self` / `.bot cmd`, no WNL tag), `GuildHub/Core.lua` (peer `CPGuild`),
  `Dungeons/Dungeons.lua` (peer `OWDungeons`), `Persona/Persona.lua` (peer `OWPersona`).
- `docs/CLASSIC_PLUS_ADDONS.md`, `docs/STREAMS.md` (Herald→`LV` pipeline description).

Linear (read-only): epic [JEF-194](https://linear.app/jeff-arn/issue/JEF-194/add-open-vanilla-server-hook-hi-wnl-so-the-full-addon-suite-works),
transport [JEF-212](https://linear.app/jeff-arn/issue/JEF-212/hi-handshake-wnl-transport-carriers-chunking-second-hellos),
scoping [JEF-213](https://linear.app/jeff-arn/issue/JEF-213/scope-remaining-suite-backends-tmwfgmheraldguildhubvt),
families [JEF-214](https://linear.app/jeff-arn/issue/JEF-214/cp-quest-pins-objectives-givers-turn-ins)…[JEF-222](https://linear.app/jeff-arn/issue/JEF-222/cl-enemy-cast-data).

**Not inspected, therefore not specified here:** the Open Vanilla realm server implementation
(CMaNGOS patches referenced in client comments, e.g. `OpenVanilla/Warfront.h`, realm patch numbers
0034/0052/0054). Those comments are treated as hints only; every shape below is derived from the
Lua parser that consumes it. The achievement source `realm/achievements/achievements.yml` named in
`Achievements/Data.lua`'s header is not in the UI repo; §7.5 makes the generated `Data.lua` the
server catalogue source instead.

## 3. Transport (S1 / JEF-212)

### 3.1 Greeting first: `HI`

The server speaks first. Until a `HI` line arrives the client sends nothing
(`W.connected == false` ⇒ `W:SendCommand` returns `nil`; `WenillaCore.lua:397-415`). This is the
load-bearing safety property: on a realm without the hook, no `.wnl …` line is ever said aloud.

Wire form (any carrier, §3.2):

```text
HI <serverVersion>[ <cap1>,<cap2>,...]
```

- `HandleHandshake` (`WenillaCore.lua:484-494`) splits the payload on single spaces:
  `parts[1]` → `W.serverVersion` (empty string becomes `"1"`), `parts[2]` → `W.serverAddons`
  (split on `,`; absent ⇒ `{}`). Anything past `parts[2]` is ignored today; do not send it.
- On the **first** greeting only, the client replies `.wnl hi 1.1.0` (`W.version = "1.1.0"`,
  `WenillaCore.lua:24,491`) and prints `server telemetry connected (v<serverVersion>).`
  A repeat `HI` updates version/capabilities silently (no second `hi`, no print) —
  re-greeting after a map transfer or `/reload` is therefore safe and idempotent.
- The client never compares versions numerically. `serverVersion` is display text
  (`/wnl status`). Capability negotiation is the list, not the version (§4).

**Server decision (this design):** send `HI 1 <caps>` where `<caps>` lists exactly the
capabilities implemented and enabled on this realm (§4). `1` stays fixed until a future client
requires otherwise; bumping it is a one-line config change, never a protocol fork. The greeting is
sent once per world entry, after `SMSG_LOGIN_VERIFY_WORLD` and the initial dump have been queued
(the client frame listens from `PLAYER_ENTERING_WORLD`; earlier is also received because the
`CHAT_MSG_*` handlers register at load, but world entry is the only point where the session is
known to have a player and a map). It is **not** sent on the character screen, never to a bot
session, and never before auth. If the hook is disabled by config (§5), no greeting is sent at
all — that is the master off-switch, and it must default to **on** only after S1's acceptance
passes; until then S1 ships it default-off so a half-built hook cannot wake the suite.

### 3.2 The three S→C carriers

Every server line is `<TAG> <payload>` (tag upper-case; the client upper-cases before dispatch,
`WenillaCore.lua:443`). `HI` is a tag like any other. The client accepts the same line on three
carriers (`WenillaCore.lua:11-18,539-546`); S1 must implement all three senders and prove each,
then pick one default (below).

| Carrier | Client test | Server packet (`SMSG_MESSAGECHAT`) | Notes |
|---|---|---|---|
| Addon (preferred) | `CHAT_MSG_ADDON`, `arg1 == "WNL"`, `arg4 == UnitName("player")` | type `CHAT_MSG_PARTY` (0x01), language `LANG_ADDON` (0xFFFFFFFF), sender GUID = recipient's own player GUID (twice, SAY/PARTY layout), text `WNL\t<TAG> <payload>` | The client splits prefix from body on `\t` ("Only the server can make an addon message appear to come from ourselves"). Mirrors C++ `AuraTracker::BuildAddonPacket` except the sender GUID: AuraTracker sends empty GUIDs to a *group*; WNL requires the recipient's own GUID so `arg4` resolves to the player's name. Hidden by construction (addon channel never renders). |
| System | `CHAT_MSG_SYSTEM`, text starts `WNL\t` or `WNL ` | type `CHAT_MSG_SYSTEM` (0x0A), language universal (0), sender GUID 0, text `WNL\t<TAG> <payload>` | Exactly [build_sys_message](../../vmangos-rs/crates/mangosd/src/player_login.rs:389) with a `WNL\t` prefix. `ChatFrame_OnEvent` is hooked to swallow it (`WenillaCore.lua:505-515`); a client *without* WenillaCore would see the raw line in chat — see §3.6. |
| Whisper | `CHAT_MSG_WHISPER`, `arg2 == "Wenilla"`, text starts `WNL\t`/`WNL ` | type `CHAT_MSG_WHISPER` (0x06), language universal, sender GUID must name-resolve to `Wenilla` on the client | Reserved sender `W.SERVER_SENDER = "Wenilla"`. There is no such player on this realm and forging one (fake GUID + name query answer) pollutes `/who`, ignore lists, and bot name lookups. Implement the sender for S1 acceptance behind a test-only path, but **never select it as the default** and never create a `Wenilla` character. If S1 proves the client cannot resolve an unspawned GUID's name, record that as the carrier's known limit rather than spawning state to satisfy it. |

**Default carrier: Addon.** It is the only one invisible to every other addon and to a
WenillaCore-less client (an unknown addon prefix is dropped by the stock UI; a system line is
printed). System remains the fallback when a family must reach a client whose addon channel is
disabled by config (`AddonChannel = 0`); the sender API (§5) takes the carrier as a parameter so a
family never hard-codes it. One logical line is sent on **one** carrier, never duplicated across
carriers: the client has no de-duplication, and stateful handlers (`TM`, `AC` earned toasts) would
fire twice.

Length budget per physical line: the client's own upward lines are capped by the 255-byte chat
limit, and downward chat text must stay well under the `0x2800` packet guard
(protocol map; removed to git history in the 2026-12 docs cleanup). This design caps one carrier line's **text** at
**240 bytes** (`WNL\t` + tag + payload included) so the same encoder serves every carrier,
including any future relay through a chat-typed path. Longer logical bodies use chunking (§3.3).
Text is bytes, not chars: the encoder must split on UTF-8 boundaries and count bytes.

### 3.3 Chunking: `<seq> <i>/<n> <body>`

When a `<TAG> <body>` line would exceed the budget, the payload becomes
`<seq> <i>/<n> <part>` (`WenillaCore.lua:451-481`):

- `seq` is decimal digits only (`^(%d+) (%d+)/(%d+) ?(.*)$`). The pattern is anchored at the start
  of `rest` (everything after `<TAG> `). A plain body that merely *contains* `1/2` does not match;
  a plain body that *starts* with `<digits> <digits>/<digits>` would be misread as a chunk —
  no family body below starts that way except `NP`/`QZ` (first field is a zone id followed by
  `;`, not space-slash), so no escaping is needed. Families must preserve this invariant.
- Guards: `1 ≤ i ≤ n ≤ 64`, otherwise the line falls through as an unchunked body. `n ≤ 1`
  dispatches immediately. Reassembly key is `TAG:seq`; duplicate `i` is ignored (first wins);
  completion concatenates parts `1..n` with **no separator** — the split points are invisible, so
  the encoder may split mid-field and mid-number, but never mid-UTF-8-sequence (Lua strings are
  bytes; a split sequence reassembles correctly byte-wise, but a split *inside* a part that later
  gets dropped would corrupt text — split on char boundaries anyway).
- Half-received buffers older than 10 s are dropped silently. The server must therefore emit all
  parts of one logical message back-to-back in one tick, in order (out-of-order arrival is
  tolerated by index, but TCP order makes it moot).
- `seq` scope is per `(session, tag)`. The server keeps a wrapping counter per session
  (start at 1, increment per chunked message, wrap `9999 → 1`); collisions with a still-buffered
  key inside the 10 s window would splice two bodies, so the counter must not repeat within any
  10 s window at expected rates — trivially true for every family rate in §7.

Encoder contract (S1): `encode(tag, body) -> Vec<String>` returning one unchunked payload when it
fits, else `n` chunked payloads with a fresh `seq`; `n` is computed from the 240-byte budget
minus the actual `<seq> <i>/<n> ` header width for that `n` (iterate once when `n` gains a digit).
Bodies needing `n > 64` (≈ >13 KB) are a family bug: the family must paginate at its own record
boundary (e.g. `AC L` in several `L` messages is *not* valid — `L` replaces the set; see §7.5 for
its paging rule) rather than relying on transport chunking alone.

### 3.4 C→S: `.wnl <cmd> <args>` over SAY

The client sends `SendChatMessage(".wnl " .. cmd [.. " " .. args], "SAY")`
(`WenillaCore.lua:378-415`), throttled to `CMD_PER_SEC = 4` with a 40-deep de-duplicated queue,
because every line counts against the server chat-flood guard. Properties the server must honour:

1. **Intercept before everything.** In
   [on_message_chat](../../vmangos-rs/crates/mangosd/src/world_actor/chat.rs:11), a SAY (and only
   SAY — the client never uses another type upward) whose text is `.wnl` or starts `.wnl ` is
   consumed by the hook *before* `parse_commands` and before any broadcast. It is never delivered
   as SAY, never reaches the GM command table, never triggers bot chat hooks, general-channel
   keyword reactors, or chat logging of its argument text (arguments can carry bug-report and
   player-report bodies). Log at most `cmd` + account + outcome at detail level.
2. **Case.** The client always emits lower-case `.wnl` and lower-case commands, but a human can
   type `.WNL`. Match the `.wnl` prefix case-insensitively, lower-case the command token, and
   preserve argument case (player names, outfit names, report text are case-bearing; handlers
   that need a normalized name do it themselves, as `ac inspect` does client-side).
3. **Ungreeted senders.** A greeted session is the only legitimate source, but the line must still
   be swallowed from an ungreeted one (a player pasting `.wnl …` on a stock client must not shout
   it). Rule: always consume; if the session has not been greeted, or the hook is disabled, drop
   silently with no reply. The single exception is none — even `hi` from an ungreeted session is
   dropped, because the server greets first by definition.
4. **Flood.** The client's 4/s is cooperative. The server enforces its own per-session token
   bucket (recommendation: burst 8, refill 4/s, matching the client so a conforming client never
   trips it) *in addition to* the existing session flood counters
   ([session_core.rs](../../vmangos-rs/crates/mangosd/src/session_core.rs)), and `.wnl` lines must
   not count toward SAY flood/mute accounting — they are protocol, not speech. Per-command
   stricter limits are set per family (§7, §9). Excess lines are dropped silently; never kick for
   WNL rate alone (a lagging client's queue flush looks like a burst).
5. **Unknown commands** are dropped silently. No `LANG_NO_CMD`, no help text: the client has no
   generic error display, and a system-chat error would be visible noise. Families that define an
   error reply (`RS err,…`, `TM err`, `WF` reason codes, `AC I <name>,-`) use their own tag.
6. **Argument hygiene.** Upward args arrive inside a chat line the server may have trimmed or
   space-collapsed on other paths; the hook reads the parsed `ChatRequest.text` verbatim and
   splits `cmd` on the first space, `args` = remainder verbatim (no trim beyond one leading
   space). Max accepted line length is the chat parser's own; max *processed* args length is
   240 bytes — longer inputs are truncated by the client anyway and must not be trusted beyond it.

Command inventory (every `W:SendCommand` call site at the pin; S1 implements the dispatch table
with family handlers stubbed to silent-drop until their slice lands):

| Command | Args | From | Slice |
|---|---|---|---|
| `hi` | client version (`1.1.0`) | WenillaCore handshake | S1 (record only; no reply) |
| `np` | — | Quests zone ask | NP (§7.8) |
| `qz` | — | Quests zone ask | CP family (§7.1) |
| `qm` | — | Quests meta ask | CP family (§7.1) |
| `qundo` | quest title (rest of line) | Quests log detail | CP family (§7.1, gated) |
| `lg` | item id | Prices tooltip | LG (§7.3) |
| `ac` | `list` \| `inspect <Name>` | Achievements | AC (§7.5) |
| `respec` | — | Talents | RS/SP (§7.6) |
| `spec` | spec number | Talents | RS/SP (§7.6) |
| `specname` | `<n> <name…>` | Talents | RS/SP (§7.6) |
| `specs` | — | Talents | RS/SP (§7.6) |
| `ch inspect` | player name (note: cmd token is `ch`, args start `inspect …`; call site passes `"ch inspect"` as cmd) | Meters | §8 (no slice yet) |
| `sc sell` | — (same two-word form) | Vendor | §8 |
| `tm` | subcommand line (`hi`, `outfit …`, `look …`, …) | Transmog | S2 |
| `wf` | subcommand line (`hi`, `kit …`, `bf …`, `q …`, …) | Warfront/BossFights | S2 |
| `gm` | `hi` \| `roster` \| `bugs` | Console | S2 |
| `armory` | — \| `public`\|`friends`\|`hidden`\|`newlink` | Social | §8 |
| `liveopt` | `0`\|`1` | Social | §8 |
| `worldon` / `worldoff` | — | Chat World tab | §8 |
| `report` / `appeal` | formatted report line | WenillaCore Report | §8 |
| *(bug line)* | `B.Line(category, text, context)` — the whole line *is* the command token (no separate verb) | WenillaCore Bugs | §8 |

The last row matters: `Bugs.lua:147-149` calls `W:SendCommand(B.Line(...))` with a single composed
string, so the dispatcher sees an opaque first token, not `bug`. S1's table must therefore support
a fallback matcher for the bug-line shape (defined in `Bugs.lua`; S2/§8 owns its exact grammar) —
or, until that family is scoped, classify any unrecognized `.wnl` line as silent-drop, which is
already rule 5. No special case is needed in S1 beyond not erroring.

Push-only families with **no** upward command: `CP` (server pushes pins; the client's zone asks
are `np`/`qz`/`qm`), `VG`, `VS`, `CL`, `AL`, `CH` (except inspect), `CO`, `VT`, `RL`, `LV`
(except `liveopt`), `PZ`, `LL`, `PG`. Their cadence is server-chosen (§7 each).

### 3.5 Second hellos: `tm hi`, `wf hi`, `gm hi`

Three suites stay dark until the realm answers a *second*, per-suite hello sent after the `HI`
greeting. S1 implements the dispatch and the **off** behaviour for all three; S2 scopes turning
any of them on.

- **Transmog:** client polls once when connected+active: `.wnl tm hi` (`Transmog/Core.lua:458-462`).
  `T:Send` refuses every other `tm` command until `T.on` (`Core.lua:78-81`). On:
  `TM on,<unlocked>,<max>,<active>,<nextCost>,<firstFree 0|1>`. Off: `TM off` — or silence, which
  leaves `T.on == false` identically. S1 default: **silence** (no `TM` line at all) so no
  half-state is observable; S2 may switch to explicit `TM off` if it wants the client's
  `Changed("off")` path exercised.
- **Warfront:** `.wnl wf hi` once (`Warfront.lua:642-648`); `F.Send` refuses until `F.on`.
  On: `WF 1,<tier>,<kills>,<best>,<firstLogin 0|1>,<duelsRealm 0|1>` (`Warfront.lua:581-606`).
  Any `WF` body whose first field is not `1` turns it **off** and hides the window — so the
  server must never emit a malformed `WF` line. Silence keeps it off. BossFights chains a third
  hello: on `WF 1,…` it sends `.wnl wf bf hi` and waits for `BF hi,…` (`BossFights.lua:916-920`);
  with Warfront off this never fires. S1 default: silence.
- **GM Console:** `/ovgm` sends `.wnl gm hi`; only `GM OK <accountLevel>` opens anything
  (`Console/Core.lua:284`, `OnHello` regex `^OK%s*(%d*)`). Roster/bugs (`GR`/`GB`) are ignored
  client-side until `C.gm`. Server rule is a security boundary, not a feature toggle: answer
  `gm hi` **only** when the session's account security is moderator-or-above
  (`security::MODERATOR` in [mangosd lib](../../vmangos-rs/crates/mangosd/src/lib.rs:61)),
  answer `gm roster`/`gm bugs` only to a session that has passed that check *this session*, and
  stay silent otherwise (a non-GM typing `/ovgm` sees nothing happen — by design on both sides).
  S1 implements this gate with the roster/bugs payloads deferred to S2; sending `GM OK` without
  `GR`/`GB` support opens an empty console, which is worse than silence, so S1 stays silent for
  everyone until S2 scopes the payloads. The gate logic (security check + per-session flag) still
  lands in S1 so S2 cannot get it wrong.

General rule for every present and future second hello: **silence means off, and off is a valid
terminal state.** No suite retries its hello (each polls once per connection), so a realm that
enables a suite mid-session only takes effect on the client's next `/reload` or relog — acceptable,
and it must be documented in that suite's slice, not worked around with pushes.

### 3.6 Silent-client behaviour (the rule every slice is judged by)

Four client states must all be safe:

1. **Stock 1.12.1 (no suite):** receives `HI` on the Addon carrier → unknown prefix, dropped by
   stock UI. Receives nothing else ever, because every family send is gated on the session having
   answered `.wnl hi` *or* on a family command/push trigger that only a suite client produces —
   **except** pure pushes (`VG/VS/CL/AL/CP/LV/PZ/LL`). For those, the gate is: session greeted
   **and** client `hi` received. A stock client never sends `hi`, so it never gets a push. This
   "greeted + answered" pair is the hook's definition of a *WNL session*; S1 must expose it as one
   predicate and every family must use it. (Sending pushes to a greeted-but-unanswered session
   would still be invisible on the Addon carrier, but wasteful and, on the System fallback,
   visible. Do not rely on carrier invisibility as the gate.)
2. **Suite installed, Pure Vanilla on** (`/vanilla`): `W:Dispatch` and `W:SendCommand` both refuse
   (`WenillaCore.lua:398,428`). Server pushes are received and discarded client-side; server must
   not treat continued silence as an error and must not accumulate per-session queues for it.
   Gameplay-visible server state (specs, area-loot merge) must remain operable through stock
   means (trainer respec, single-corpse loot) — see §7.6/§7.7.
3. **Suite installed, one addon disabled:** its handler is either unregistered or its `W:IsActive`
   check drops the work; several handlers still parse (`VG` parses then hides). Server cost is
   the only concern: per-family push loops should stop when the client stops asking where an ask
   exists (`LG`, `NP`), and accept the small waste where it does not (`VG` during combat).
4. **Hook disabled / ungreeted realm:** identical to stock. This is also the rollback story:
   flipping the config off and restarting returns every client to local-only behaviour with no
   client change, because the suite's local fallbacks (combat-log meters, seen prices, built-in
   NPC lists, cached achievements) are the default paths the addons already ship.

## 4. Versioning and capability advertisement

- `HI 1 <caps>`: caps are the feature names the client tests with `W:ServerHas(name)`
  (`WenillaCore.lua:419-425`, exact string match) plus the tag aliases two addons test
  themselves. Observed tests at the pin: `ServerHas("Vendor")` (`Vendor.lua:121`);
  Achievements accepts its addon id `"Achievements"` **or** `"AC"` (`Achievements.lua:474-483`).
  Every other family infers support from getting an answer (e.g. Quests sets `realmPlus` on first
  `NP`/`QZ`/`QM`; Talents enables reset only after first `SP`). The list is therefore *advisory
  with two strict consumers*: advertising a capability the server does not implement breaks
  Vendor (it would await an `SC` reply that never comes, though its pending-sale watcher only
  suppresses the local summary — the greys are *not* sold, a real regression) and misleads
  Achievements' empty-state copy. **Advertise exactly what is implemented and enabled.**
- Recommended cap strings (send both id and tag where a consumer accepts either):
  `Quests,CP,Threat,VG,Prices,LG,Plates,VS,Achievements,AC,Talents,RS,SP,Loot,AL,Essentials,NP,Casting,CL`
  filtered to landed slices, plus `Vendor,SC` / `Meters,CH` / `Transmog,TM` / `Warfront,WF`
  only when those land. Order is irrelevant; keep it stable for log diffing. Empty list
  (`HI 1` with no second field) is valid and means "transport only" — Achievements then treats
  support as *unknown* and still asks once (`ServerHas() ~= false`), so S1 alone will receive
  `ac list`, `np`, `qz`, `qm`, `specs`, `lg …` probes. All must silent-drop (rule §3.4.5) without
  marking the session broken.
- **Forward compatibility:** unknown caps are ignored by this client; unknown tags dispatch to
  nothing (`W.modules[tag]` nil ⇒ no-op); unknown *fields* are ignored **only** where the handler
  reads positionally with `tonumber(f[i]) or default` or treats the last field as rest-of-line.
  Where a handler splits the whole body (`CL`, `RS`, `SC`), appending a field is safe only if
  every read is by index from the front — true for all three today. The safe evolution rule for
  every family: **append fields at the end of a record, never insert, never repurpose, never
  change a separator.** Persona's wire states the same rule for its peer channel ("New fields are
  only ever appended"); adopt it realm-wide.
- Client upgrades: the server records the `.wnl hi <version>` string per session for logging
  only. No shape is gated on it in this design; if a future client changes a shape, that is a
  new pin and a design revision, not a runtime branch.

## 5. Crate placement (vmangos-rs)

Follows [RUST_MIGRATION_ARCHITECTURE.md](../RUST_MIGRATION_ARCHITECTURE.md) §12 boundaries:
pure wire types in `mangos-protocol`, session/world behaviour in `mangosd`, SQL in `mangos-db`,
static catalogue data beside its existing owners. No new crate: the hook is a protocol dialect
plus per-session services, not a separable subsystem, and a `mangos-wnl` crate would need the
whole world as a dependency anyway.

| Piece | Home | Contents |
|---|---|---|
| Text codec | `mangos-protocol/src/wnl.rs` (new) | `encode(tag, body, seq) -> Vec<String>` (240-byte budget, chunking §3.3), `parse_command(text) -> Option<(cmd, args)>` (`.wnl` grammar §3.4), field sanitizers (`strip_separators` for `,;|~` + control chars), record join/split helpers mirroring `W.Split` (empty fields kept). Pure, no I/O, golden-tested against handler examples incl. `Demo.lua` bodies. |
| Family body types | `mangos-protocol/src/wnl/*.rs` per family (or one module per slice) | Typed `format_*` / `parse_*` for each §7 shape. Each slice adds its own file; S1 adds only `hi`/transport. Keeps every separator decision unit-testable without a world. |
| Carriers | `mangosd/src/wnl.rs` (new) + builders in [chat.rs](../../vmangos-rs/crates/mangosd/src/chat.rs) | `build_addon_packet(recipient_guid, text)`, reuse `build_sys_message` for System, whisper builder (test-only, §3.2). One `WnlSender` API: `send(session, tag, body)` → codec → carrier packets via `reply_packet`. |
| Session state + dispatch | `mangosd/src/wnl.rs` + `world_actor/wnl.rs` (new) | Per-session `WnlState { greeted, client_version, seq, gm_ok, rate bucket, family scratch }` stored on the session entry; `on_wnl_command` dispatch table (§3.4 inventory); greeting hook at world entry; interception in `on_message_chat` before `parse_commands`. |
| Family services | `mangosd/src/world_actor/wnl_*.rs` per slice (or one `wnl/` submodule dir if files multiply) | Push loops hang off existing ticks (world 50 ms tick, map update, combat events) — no new thread, no new timer wheel. Each service reads world state through the same accessors its neighbouring handler uses. |
| Persistence | `mangos-db/src/wnl_*.rs` per table-owning slice | Prepared-style queries through the per-DB actor with the character low-GUID as serial lane, exactly like [character_save.rs](../../vmangos-rs/crates/mangos-db/src/character_save.rs). |
| Static data | Existing owners | Quest/NPC/item/spawn facts from `mangos-world-data` stores already loaded at boot (`quest_template`, `creature_template`, `spawns`, `item_prototype`, `vendor_items`, …); zone coordinate conversion from DBC `WorldMapArea` via `mangos-dbc` (new reader if absent — flagged §7.1); achievement catalogue as a checked-in data table generated from client `Data.lua` (§7.5). |
| Config | [ServerConfig](../../vmangos-rs/crates/mangosd/src/lib.rs:84) | `OpenVanilla.Enable` (master, default off until S1 acceptance, then on), `OpenVanilla.Carrier` (`addon` default, `system` fallback), per-family `OpenVanilla.<Family>.Enable` booleans defaulting to the master, `OpenVanilla.HiVersion` (default `1`). Keys documented in the `.conf.example` template in the S1 diff; live conf files stay gitignored per [AGENTS.md](../../AGENTS.md). |

Why not `mangos-protocol` for dispatch: dispatch needs session security, player/map lookups, and
DB actors — all `mangosd` state. Why not only `mangosd` for the codec: S12 verification and every
family slice need to test byte shapes without booting a world, and `mangos-protocol` already owns
that contract for opcodes/SRP6/update fields.

**Bot sessions never participate.** Bot players (`account >= 100`, headless sessions) are not
greeted, their synthesized SAY lines are not scanned for `.wnl`, and family pushes skip them.
Threat/cast/loot computations still *include* bots as world actors (a bot tank appears in `VG`
by name like any player); only delivery is human-session-only.

## 6. Session state machine

```text
                world entry (human, hook on)
  Unconnected ─────────────────────────────► Greeted ──".wnl hi <ver>"──► WNL session
       ▲                                          │                            │
       └────────────── logout / disconnect ◄──────┴────────────────────────────┘
  Greeted: HI sent. Commands consumed; family *requests* answered (LG/NP/…)
           (a request proves the suite as surely as hi does — promote to WNL
            session on first valid family command too, recording hi as implied).
  WNL session: pushes enabled. tm/wf/gm sub-states independent, default off,
               gm additionally requires the security check (§3.5).
```

Re-greet on every world entry (initial login and each map transfer that re-enters the world):
cheap, idempotent client-side, and it re-advertises caps if config changed under a restart.
Do not greet on character-screen sessions (`STATUS_AUTHED`): there is no Lua world frame
guaranteed to consume it and no player GUID for the Addon carrier's self-GUID trick.

## 7. Family designs (S3–S11)

Conventions for every subsection: **Up** = `.wnl` command(s), **Down** = tag body grammar exactly
as the handler splits it (`;` records, `,` fields unless stated), **Source** = authoritative
server data, **Store** = persistence (see §9 for DDL discipline), **Silent** = behaviour without
the hook. Field hygiene everywhere: names/titles placed in non-trailing fields must have
`, ; | ~ \t \n` and control characters stripped or replaced with space before formatting;
trailing "rest of record" fields (marked *rest*) may contain commas because the handler rejoins
them, but never `;` (record break) or `|` (client refuses raw pipes in several paths) or newline.

### 7.1 CP quest pins + QZ/QM/QU — [JEF-214](https://linear.app/jeff-arn/issue/JEF-214/cp-quest-pins-objectives-givers-turn-ins) (S3)

The issue titles only `CP`, but the Quests addon asks three questions and consumes four tags; a
`CP`-only realm leaves "quests nearby" and quest facts permanently empty while looking connected.
**This design folds `QZ` and `QM` into the CP slice** (same data, same coordinate code) and treats
`QU` (abandoned-quest restore) as an explicitly gated extra inside the same slice: implement it
only if quest-state snapshots (§9) land; otherwise leave `qundo` unanswered — the client only
offers restore after `realmPlus` is set, so answering `np/qz/qm` *creates* the expectation.
Slice acceptance must state which branch was taken. If the parent prefers strict issue scope,
the fallback is to answer `qz`/`qm` with well-formed empty bodies (below) so the UI settles
instead of spinning — but that sets `realmPlus` and surfaces a restore button that then never
answers; the honest minimum is therefore `CP+QZ+QM` together or `CP` alone with `qz`/`qm`
left silent. Recommendation: together.

**Up.** `np` and `qz` together on `PLAYER_ENTERING_WORLD` and every zone change; `qm` on world
entry and (debounced 1 s) on quest accept (`Nodes.lua:247-267`). No args: "about my current zone /
my quest log". The server must key every answer to the *asking player's* live zone and quest
state at answer time, not cache per zone across players (faction, level, and log differ).
`qundo <quest title…>` from the log's history page (`LogDetail.lua:589`), title is rest-of-line.

**Down `CP`** (`Nodes.lua:139-176`, replaces all prior CP pins each time):

```text
CP <questId>,<x>,<y>,<KIND>[:<T><id>]...[,<title rest>];...
```

`x,y` ∈ 0..1 zone space (current zone; pins are cleared client-side on zone change).
`KIND` ∈ `OBJ|GIVER|TURNIN` (unknown ⇒ `OBJ`). Optional colon suffixes on the kind field declare
objective targets: single letter + numeric id (e.g. `OBJ:I1234:C567`); letter `I` additionally
teaches the client `itemId → quest title` for tooltips. Emit suffixes when the objective's
required item/creature/gameobject ids are known; omit the whole suffix otherwise (never emit a
bare trailing colon). Title is *rest* (commas rejoined); empty/absent ⇒ client synthesizes
`Quest #<id>`. One record per pin (a quest with objectives in three places = three records).
Empty body (`CP ` with empty payload, i.e. dispatch with `""`) clears pins — the Demo stop path
uses exactly this; the server sends it when the player has no pinnable quests in zone, rather
than staying silent, *in response to* a zone ask. Push refreshes (objective complete, quest
turned in) are full replacements for the current zone: recompute, don't delta.

**Down `QZ`** (`Nodes.lua:180-205`, available quests nearby):

```text
QZ <zoneId>;<questId>,<x>,<y>,<level>,<minLevel>,<giverName>,<title rest>;...
```

First record is the bare AreaTable zone id (client maps via `ZONE_IDS`, `Quests/Data.lua:43`;
unknown id ⇒ current zone). Records lacking `f[7]` (title) are skipped — title is mandatory.
Giver name may be empty. Only quests the player could pick up now (not in log, not completed,
level/race/class/faction/prequest eligible) with a giver spawn in this zone.

**Down `QM`** (`Nodes.lua:209-234`, facts about logged quests, keyed client-side by title):

```text
QM <questId>,<chainPos>,<chainLen>,<xp>,<turnInX>,<turnInY>,<turnInZoneId>,<turnInNpc>,<title rest>;...
```

Records without `f[9]` are skipped. Turn-in block present iff npc name non-empty or `turnInX`
parses; zone via the same `ZONE_IDS` table (may differ from current zone — that's the point).
`chainPos/chainLen` from prev/next quest links; `xp` is the quest's XP reward at the player's
level as the server would grant it (not the template max), or `0` when not applicable.

**Down `QU`** (`Nodes.lua:236-244`): `QU ok,<title rest>` or `QU <anything-else>,<reason rest>`
(first field compared to literal `ok`). Restore means re-adding an abandoned quest *with its
objective progress* — that requires snapshotting quest state at abandon time (§9). Without the
snapshot table, do not fake it by re-adding at zero progress; stay silent (see headnote).

**Source.** `mangos-world-data` quest templates (objectives: required creatures/items/objects,
source/end NPCs via `creature_queststarter/ender` + gameobject equivalents), spawn positions,
plus the player's live quest log/objective counts from the map actor. Objective pin position =
centroid (or nearest spawn) of the objective target's spawns **in the player's current zone**;
targets with no spawn in zone produce no `CP` record (the arrow/ring are zone-local by design).
**Coordinates:** world `(map, x, y)` → zone `(0..1, 0..1)` needs `WorldMapArea.dbc` extents per
zone — the same numbers baked into client `ZONE_SIZE` (yards). Reuse/extend the `mangos-dbc`
readers; do not transcribe the Lua table by hand (it is the test oracle, not the source: a unit
test asserts server conversion for a known spawn matches the client's yard math within a yard).
City zones and instances: `ZONE_IDS` covers capitals; instance maps have no entry — send empty
`CP`/`QZ` there rather than guessing.

**Store.** None for CP/QZ/QM (derived per ask; cache the per-zone static half — giver spawns,
objective spawn centroids — at boot or lazily per zone, invalidate never). `QU` needs
`wnl_quest_snapshot` (§9) written on abandon, read+deleted on restore.

**Cadence.** On ask (`np/qz/qm`), plus a `CP` refresh push on quest accept/abandon/complete/
objective-complete for that player if in the relevant zone. No timer.

**Silent.** Ring/compass/coordinates work locally; no pins. Already the shipped fallback.

### 7.2 VG threat feed — [JEF-215](https://linear.app/jeff-arn/issue/JEF-215/vg-threat-table-feed) (S4)

**Up.** None. Pure push.

**Down** (`Threat.lua:76-138`):

```text
VG <targetName>;<name>,<pct>,<isTank 0|1>;...;S,<myRank>,<myPct>,<pullAt>
VG -
```

First record is the target's display name verbatim (commas safe: unsplit record; `;` never).
Entries sorted by threat descending; the handler only renders top + self + "until pull", but
send the full table up to a cap (recommendation: top 10 plus self if outside them — self's rank
comes from the `S` record regardless). `pct` semantics fixed by demo + handler math
(`Demo.lua` Vanguard block; `Threat.lua` scale = max(top.pct, pullAt)): **top entry = 100**,
others = `100 × threat / topThreat`, one decimal not required (client formats `%.1f`).
`pullAt` is the aggro-switch threshold percent for the *receiving* player: 110 melee / 130 ranged
per vanilla threat rules — compute from the recipient's current distance to the target the same
way the threat manager decides target switches; never hard-code 110 for a hunter at range.
`isTank` = the entry is the unit's current victim **or** is in a tank stance/form? Handler only
stores it (`tank = f[3] == "1"`); the shipped UI colours by top/self, so either reading renders.
Define it as "is the creature's current target" (exactly one `1`, or zero when the victim is a
pet/NPC not in the list) — simplest true statement; role inference (`.partyrole`, bot roles)
stays server-internal trivia, not wire truth. `VG -` (or empty) hides the window; the client
also auto-hides after 6 s without an update.

**Which target?** The player's current target if it is a creature in combat with a non-empty
threat list containing group members; else the creature currently attacking the player with the
largest list; else nothing (send `-` once on transition out, then stop). Per-recipient `S` record
means one body per recipient — bodies cannot be broadcast-shared. Build per group member from the
same snapshot.

**Source.** `mangos-threat` manager lists on the creature (`hated_by` reverse index exists for
"who threatens me" queries). Threat values are floats server-side; send rounded ints for pct.
Exclude entries the recipient cannot know about? Threat is group-visible information by design
(the whole point of KTM-style meters); still, only send to players in the creature's combat
group/visibility — never world-broadcast.

**Store.** None. **Cadence.** While recipient in combat with a qualifying target: every 500 ms
(demo ticks at 500 ms; faster is waste, slower feels laggy against the 6 s stale-hide), and
immediately on victim change. Stop + one `-` on combat end/target death.

**Silent.** No threat data exists in the 1.12 API; window stays hidden. `/threat` prints
"shown when the server sends threat" — accurate.

### 7.3 LG price medians + vendor prices — [JEF-216](https://linear.app/jeff-arn/issue/JEF-216/lg-price-medians-vendor-prices) (S5)

**Up.** `lg <itemId>` once per item per session, fired from every tooltip hook when connected and
uncached (`Prices.lua:125-128`). Expect bursts (bag open = dozens). The client's 4/s queue meters
them; the server token bucket (§3.4) must not be tighter.

**Down** (`Prices.lua:225-235`):

```text
LG <itemId>,<medianCopper>,<vendorCopper>,<samples>;...
```

Multiple records allowed; answer may batch the asked item plus recently-asked/queued ids.
`median = 0` + `samples = 0` means "no market data" (tooltip shows vendor only); still answer —
silence leaves `asked[id]` set with no price, same visible result, but an explicit zero record
lets the tooltip show vendor price for vendor-only items, which is half the feature.
`vendorCopper` = `item_template.SellPrice` (per unit). All values per single item, copper ints.

**Source (decision needed, recommendation here).** Vendor price: `item_prototype` store, trivial.
Median: there is no auction *history* table — live `auctionhouse` rows are current listings
only, and bot listings would poison a "market" median if counted naively. Options:
(a) median of current per-unit buyouts for that item across the linked houses at ask time,
bot-seller rows included but flagged by sample count honesty;
(b) a new rolling history (`wnl_price_sample`, §9) appended on every auction create/expire/sale,
median over 7 days (tooltip literally labels it `Market (7d)`);
(c) ship vendor-only first (`median 0, samples 0`) and defer medians.
**Recommendation: (c) in the LG slice, (b) as its named follow-up.** (a) mislabels a spot
listing snapshot as a 7-day median and, with AH-bot inventory dominating supply, mostly echoes
the bot's own price table back as "market truth". (c) is honest, useful (vendor prices for every
item without visiting a merchant), and keeps the slice read-only. Whichever the parent picks,
`samples` must count real observations behind the median — never fabricate it.

**Store.** None for (c). (b) adds `wnl_price_sample` (world/characters placement in §9).

**Cadence.** On ask only. Cache per-item vendor price in memory (static). Negative-cache unknown
item ids per session to blunt id-scanning (`PreventDataMining` config already exists server-side;
honour it: when on, only answer for items the player owns/has seen looted? Simpler and safer:
answer any *existing* template — vendor SellPrice is not secret data — but rate-limit `lg` per
session to the global bucket and cap distinct ids/minute. State the choice in the slice.)

**Silent.** Locally seen auction prices + learned buyback prices; tooltip labels them
`Auction (seen)` vs server `Market (7d)`. Fallback preserved by construction.

### 7.4 VS nameplate debuff timers — [JEF-217](https://linear.app/jeff-arn/issue/JEF-217/vs-nameplate-debuff-timers) (S6)

**Up.** None. Pure push.

**Down** (`Plates.lua:639-652`):

```text
VS <unitName>;<iconName>,<remainingMs>;...
```

First record is the unit **name string**; the client keys timers by name (`P.timers[unit]`) and
matches nameplates by their displayed name, lower-casing icon names for lookup against the
plate's debuff icons. Consequences the server must accept, not fix: two same-name creatures share
timers (last writer wins); renamed pets/players key by display name. `iconName` is the texture
base name the client extracts from the aura icon path (e.g. `Spell_Shadow_ShadowWordPain`) — the
server must send the spell's icon file base name exactly as `Spell.dbc`/template icon spells it,
case preserved (client lower-cases). `remainingMs` = milliseconds until expiry at send time;
the client converts to an absolute deadline (`GetTime() + ms/1000`), so latency eats accuracy —
send remaining, never duration. Only the *recipient's own* debuffs? The plate UI shows "your
target's debuffs" with countdowns; sending every aura on the unit would light timers the stock
UI deliberately hides for others' debuffs in 1.12 — but nameplates here only *time* icons already
shown for the target. **Decision: recipient's own harmful auras only** (caster == recipient),
matching the option copy ("your debuffs"). A later slice may widen to group-visible with a
config flag; wire shape unchanged.

**Source.** Aura holders on the unit (`mangos-entities` aura state / spells crate duration
tracking): spell icon, remaining duration. Recipients: players for whom the unit is target or
in nameplate range/combat — practically: the caster themselves while the aura lives, refreshed
on apply/refresh/stack-change and on target change. No periodic resend needed for accuracy
(client counts down locally), but a 5 s heartbeat resend for long debuffs corrects drift after
pauses; removal needs no packet (icon disappears stock-side; stale timer entry is keyed to the
icon and simply stops rendering — verify in slice test).

**Store.** None. **Cadence.** Event-driven (apply/refresh/dose) + optional 5 s correction.

**Silent.** Plates restyle locally; debuff icons show without countdown numbers.

Note the existing C++ `AuraTracker` proves group aura push over the addon carrier works on this
client, but its `AURA\t…` grammar is a different, older dialect for different addons. Do not reuse
its shape; `VS` above is the contract. (Whether the Rust port already emits `AURA` lines is out
of scope here; if it does, `VS` sends are additive and independent.)

### 7.5 AC achievements (points only) — [JEF-218](https://linear.app/jeff-arn/issue/JEF-218/ac-achievements-points-only) (S7)

Points only, never power: no items, titles with stats, mounts, or spells are granted by this
system on either side (catalogue rewards are points `p` only). The server is the truth for
earned/progress; the client is the catalogue (names, descriptions, icons, points, goals) —
`Achievements/Data.lua`, 388 rows, `version = 1`, generated upstream from a YAML not in the UI
repo. **Server catalogue decision:** generate a checked-in Rust data table (or world-DB seed via
migration) from the pinned `Data.lua` fields the server needs — `id, ga/gh (faction goals),
k/kv (criterion kind/value), cr[].id (sub-criteria), f (faction), cl (classes), rf (realm-first
flag)` — with the generator script checked in beside it (like talent builds: regenerate, never
hand-edit). Ids the server does not know are never sent; ids the client does not know are ignored
handler-side (`A.byId[id]` guard everywhere), so catalogue drift degrades silently instead of
erroring. Pin the generated table's source commit in its header.

**Up.** `ac list` (throttled client-side, `LIST_GAP`), `ac inspect <Name>` (compare view).

**Down** — one tag, second-level kind letter is the first body character
(`Achievements.lua:375-471`, records `;`-separated after the letter; a single space after the
letter is tolerated):

```text
AC L<id>,<earnedUnix>;...                  full earned set (REPLACES client state)
AC E<id>,<earnedUnix>;...                  newly earned (toast per id)
AC P<id>,<value>[,<goal>];...              progress toward goal (goal>0 overrides catalogue)
AC C<criterionId>,<value>;...              sub-criterion counters (Data.lua cr ids)
AC R<id>,<name>,<earnedUnix>;...           realm-firsts snapshot (REPLACES set)
AC F<id>,<name>,<earnedUnix>;...           realm-first just claimed (announce)
AC I<name>,<classToken>,<points>;<id>,<earnedUnix>;...   inspect answer
AC I<name>,-                                inspect: no such character
```

`L` replaces wholesale, so it must be complete in one logical message — at 388 achievements a
veteran's `L` can exceed one carrier line: transport chunking (§3.3) covers it (≈15 bytes/row ⇒
<6 KB worst case, well under 64 chunks); never split `L` into two logical `L` messages.
`I` head: name as typed-normalized, class token as the client expects for colouring, points
optional in effect (client recomputes from catalogue when absent/unparseable — still send the
server total). Timestamps are unix seconds; `0` means unknown date.

**Source.** A server evaluator over existing world events: level, skill, money held, quests
completed (total + per-zone via quest template zone), exploration (explored-zones mask vs
AreaTable areas per zone), items owned, specific quest completions, reputation standings, PvP
kills/ranks, dungeon/raid boss kills (creature-kill credit), professions. The `k` kinds in the
pinned catalogue enumerate the full set the evaluator must cover — the slice inventories them
from `Data.lua` and either implements or explicitly waives each kind (waived kinds simply never
progress; never fake progress). Evaluation points: on the triggering event (kill, quest reward,
level-up, skill-up, money change over threshold, explore) + a full recompute on `ac list` for
derived kinds (money, bags, pets) so pre-hook characters backfill honestly from current state.
Backfill earns with timestamp `0` or now? **Now is a lie about history; `0` renders dateless.**
Use `0` for anything earned by recompute whose true moment is unknowable; use real timestamps
from go-live onward. Realm-firsts: first *recorded* earn after go-live claims `F`; backfilled
earns never claim a first (the true first is unknowable) — state this in the slice; `R` snapshot
on login/list keeps late joiners consistent.

**Store.** `wnl_achievement_earned (guid, achievement_id, earned_at)`,
`wnl_achievement_progress (guid, achievement_id, value, goal)` +
`wnl_achievement_criterion (guid, criterion_id, value)` (or progress with a kind discriminator —
slice picks, §9), `wnl_realm_first (achievement_id, guid, name, earned_at)` realm-wide.
Per-character writes ride the character serial lane; realm-first claim is a single
`INSERT …` guarded by PK on `achievement_id` (first writer wins, loser reads back the winner).

**Cadence.** `E/P/C/F` pushed at earn/progress moments (progress throttled: at most one `P`/`C`
batch per player per 5 s, coalesced). `L+R` on `ac list`. Inspect reads DB (offline characters
included — name lookup in `characters`), rate-limited per session.

**Silent.** Catalogue + locally cached earned set only; window explains it needs an Open Vanilla
realm. Cached client state must never be uploaded or trusted server-side.

### 7.6 RS free resets + SP dual specs (+ PG/LL companions) — [JEF-219](https://linear.app/jeff-arn/issue/JEF-219/rssp-talent-resets-dual-specs) (S8)

Highest sacred-data risk in the epic: this family rewrites a character's talents. It goes through
the *existing* talent reset/apply code paths and character save — no parallel talent storage.

**Up.** `specs` (ask state, once per connection), `respec`, `spec <n>`, `specname <n> <name…>`.

**Down `SP`** (`Talents.lua:229-267`) — sent on `specs`, after every switch/rename, and it is the
*capability signal* (client keeps reset disabled until first `SP`):

```text
SP <active>,<count>[,<switchSeconds>];<name1>;<name2>;...
```

`1 ≤ active ≤ count ≤ 4` (outside ⇒ ignored). Names follow in order, one record per spec,
client truncates at 40; server stores max 40, strips `;,|\n` (client also strips on rename).
`switchSeconds` (optional third head field) drives the client's switching progress bar — send the
server's real cast/channel time for a switch, or `0` for instant; do not omit it once switches
take time. This design: **count = 2** (the addon's "two specs" promise; wire allows 4 later
without client change).

**Down `RS`** (`Talents.lua:209-228`): `RS ok` or `RS err,<reason>` with reason keys the client
maps to prose: `combat | instance | dead | cooldown | nopoints | disabled` (unknown reason ⇒
shown verbatim). Server rules (client pre-checks the same list, server re-checks all): not in
combat, not dead, not inside an instance (client's `inInstance` gate), has spent points, feature
enabled, plus a server reset cooldown (recommendation: none beyond a 5 s anti-spam — "free
resets" is the feature; a long cooldown contradicts it. Parent decides; wire supports either via
`cooldown`). Reset affects the **active spec only**, refunds all points, costs 0 copper
(trainer paid respec remains untouched for stock clients).

**Spec switch semantics.** `spec <n>`: save current talent point distribution into slot `active`,
clear, apply slot `n`'s distribution, set active = n, reply with fresh `SP` (the reply is how
the client ends its switching state — always reply, success or failure; failure additionally
needs… note the client has no `SP` error form: on refusal, re-send current `SP` unchanged and
let its switch timeout/prose paths cope, or send `RS err,…`? `RS` handler only speaks reset.
**Decision:** refusals re-send unchanged `SP` plus a normal system-chat line (not WNL) explaining
— visible, honest, no invented grammar). Switch restrictions mirror reset (not in combat/dead;
instance: client only blocks *reset* in instances, switch only blocks combat — follow the client:
allow switch in instances out of combat, it is the dual-spec use case). Spells granted by talents
follow the normal learn/unlearn paths; action bars are *not* saved per spec by this wire (client
planner handles builds; bars desync on switch is a known 1.12 dual-spec wart — document, don't
invent bar storage in this slice).

**Store.** `wnl_character_spec (guid, spec_index, name, talents_blob)` + active index (own row or
`wnl_character_state`). `talents_blob` encodes the point distribution in the same terms the
character save uses (talent id + rank list), **append-only format**: version-prefixed text
(`v1:talentId:rank,…`), empty string = unspent spec. First `specs` ask initializes slot 1 from
live talents, slot 2 empty. All writes inside the character save lane; a switch is one
transaction-shaped sequence (save old, apply new, persist both) — if any step fails, leave live
talents untouched and reply unchanged-`SP`.

**Companions in the same addon (decide in-slice, recommended split):**
`LL <spellName [(Rank N)]>;...` push on level-up listing newly learned ranks
(`Talents.lua:354-377`; names sanitized of `|`, ≤80 chars, client shows max 3 + "and N more").
Trivial and self-contained: **include in S8.** Source: spells learned by the level-up path in
that ding (not trainer purchases later — handler copy says "on level up"; trainer learns already
print stock messages).
`PG <0|1>` hunter pet-bar gate (`Talents.lua:323-341`; `0` = pet acts alone, hide bar). This
encodes an upstream realm's pet-training progression rule that this realm does not have.
**Waive in S8:** never send `PG` (client default keeps the bar). Revisit only if a pet-gating
feature is ever designed on purpose.

**Silent.** Planner with saved builds/share codes is fully local; trainer respec unchanged.

### 7.7 AL merged area loot — [JEF-220](https://linear.app/jeff-arn/issue/JEF-220/al-merged-area-loot) (S9)

**Up.** None. The stock loot flow drives it.

**Down** (`Loot.lua:968-984`), sent alongside `LOOT_OPENED` handling:

```text
AL <corpseCount>,<totalCopper>;<slot>,<sourceCorpseIndex>;...
```

Head: how many corpses were merged, total copper across them. Then per loot-window slot
(1-based, matching the client's loot slot order) which source corpse (1-based) it came from —
used for display grouping/recap only. The wire is metadata; **the actual merge is server loot
state**: when a WNL-session player loots a corpse, the server builds one loot window containing
that corpse's loot plus loot from other lootable corpses within radius (recommendation: 10 yd —
slice must pick and defend a number; too large invites sniping disputes, too small defeats the
feature) **that this player has loot rights on**, then sends the normal loot packets for the
merged window plus one `AL` line. Take-All / per-slot takes resolve against the merged window
and decrement the true source corpses; closing releases all sources. Group loot (rolls, master
loot, loot-order) is the hard boundary: **merge only under Free-For-All / solo looting in v1**;
under group/round-robin/master rules fall back to single-corpse windows with no `AL` line.
Quest items with per-player visibility, bind-on-pickup confirmations, and money splitting to
group members keep their existing per-item rules — the merge changes presentation grouping, not
entitlement. Any entitlement ambiguity ⇒ exclude that corpse from the merge.

Non-WNL group members looting the same corpses concurrently is the race to design against:
corpse loot state is single-owner at a time in stock flow; the merged window holds the same
per-corpse locks for its lifetime. If a source corpse despawns/decays mid-window, its slots must
clear client-side via normal `LOOT_SLOT_CLEARED` and the `AL` mapping for remaining slots stays
valid (slots are not renumbered mid-window — verify against stock behaviour in the slice).

**Store.** None (loot is ephemeral world state). **Cadence.** Once per loot open.

**Silent.** Single-window loot exactly as today — including for WNL players under excluded loot
rules. This family must be provably inert when its config is off: kill-switch tested.

### 7.8 NP zone service NPCs — [JEF-221](https://linear.app/jeff-arn/issue/JEF-221/np-zone-npc-data-services-roles) (S10)

Note the issue description's shape guess (`NP questId,x,y,OBJ|…`) is wrong — that is `CP`'s
grammar. The real one (`Tracking.lua:100-121`, header comment `Tracking.lua:10-14`):

**Up.** `np` (with `qz`, §7.1).

**Down:**

```text
NP <zoneId>;<npcEntry>,<x>,<y>,<flags>,<name>[,<subname>];...
```

`flags` is a subset string of `R V F I T B` = Repair, Vendor(sell/buy), Flight master,
Innkeeper, Trainer, Banker (`Tracking.lua:24-32`). Derived from `creature_template` npcflags +
trainer/vendor table presence; an NPC can carry several (`RV`). Trainer class filtering happens
client-side via a built-in fallback table keyed by entry (`fallbackById`) when the server record
lacks class info — the wire has no class field, so class trainers for other classes may show
until the client's fallback knows them; that's the client's shipped behaviour, not a server bug.
Include only NPCs friendly/neutral-usable by the asking player's faction (faction-gated rows are
in acceptance), alive spawn points in zone, deduped by entry+position (multiple spawns of one
entry = multiple records only if positions differ meaningfully).

**Source.** Boot-time per-zone static index from spawns + templates (shared with §7.1's
coordinate conversion). Positions are spawn positions; wandering NPCs will drift from their pin —
acceptable (client copy is "where they are" with yards-away from pin; built-in fallback has the
same property).

**Store.** None. **Cadence.** On ask; cache answer per (zone, faction) in memory.

**Silent.** Built-in list covers capitals + starting zones; other zones show no service icons.

### 7.9 CL enemy cast data — [JEF-222](https://linear.app/jeff-arn/issue/JEF-222/cl-enemy-cast-data) (S11)

**Up.** None. Pure push.

**Down** (`Casting.lua:156-166`, state keyed by caster *name* like `VS`):

```text
CL <role>,<casterName>,<spellName>,<durMs>,<interruptible 0|1>[,<icon>][,<channel 0|1>]
CL stop,<role>,<casterName>,<interrupted 0|1>
```

`role` is `target` (drives the target cast bar) or `plate` (nameplate bar only) — handler:
`Start()` always records `casts[caster]`; only `role == "target"` shows the target bar
(`Casting.lua:113-121`). The server cannot know every recipient's target cheaply per cast — but it
does know each player's selection. **Decision:** send `target` to recipients whose current target
is the caster, `plate` to other in-range recipients. Same-name casters collide in
`casts[name]` (accepted client limit, same as `VS`). `durMs` = full cast/channel duration in ms
(client starts its clock at receipt; cast *pushback* extending duration is invisible unless the
server re-sends a fresh start line with remaining-adjusted duration — **do re-send on pushback**
with `durMs` = new remaining total from now, so bars track; acceptance explicitly includes
"duration changes"). `interruptible`: `f[5] ~= "0"` — anything but literal `0` is interruptible;
send `1`/`0` strictly. `icon` = texture path or base name (`iconPath()` accepts both; demo sends
base names like `Spell_Shadow_ShadowBolt`); send base name. `channel=1` renders countdown-style.
`stop` on finish (`interrupted 0`) and on interrupt/fail (`1` → red "Interrupted" flash). No stop
needed for casts the recipient never got a start for.

**Source.** Spell cast lifecycle in the spells path (cast start, pushback, interrupt, finish) for
creature + player casters hostile/visible to the recipient. Recipients: players in visual range
of the caster (same set that would receive the stock cast visual), WNL sessions only. Swing timer
(`Casting/Swing.lua`) is purely local — no wire interaction.

**Store.** None. **Cadence.** Event-driven only.

**Silent.** In the Open Vanilla *web* client the engine reports casts locally; on stock 1.12
(this realm's client) there are no enemy cast bars without `CL` — swing timer unaffected either way.

## 8. Every other tag: disposition

The pinned client registers far more tags than the nine families above. Each gets one of:
**S2** (scope in [JEF-213](https://linear.app/jeff-arn/issue/JEF-213/scope-remaining-suite-backends-tmwfgmheraldguildhubvt), implement later),
**Follow-up** (needs a new child under the epic; shapes recorded here so filing is mechanical),
**Waive** (deliberately never send; client default is correct), **Peer-only** (no server role by
construction). S1's dispatcher silent-drops all of their commands until their row lands.

### 8.1 S2 suites (JEF-213 owns the deep scope; shapes frozen here as its starting point)

**TM Transmog.** Second hello §3.5. Down (`Transmog/Core.lua:184-340`), comma head + `;` records:
`TM off` | `TM on,<unlocked>,<max>,<active>,<nextCost>,<firstFree>` |
`TM outfits;<id>,<name>,<iconItem>,<situ>,<auto>;...` |
`TM outfit,<id>;<slot>:<lookItem>:<illusionEnchant>;...` (looks also travel `,`-joined with `/`
in chat links — server storage keeps the parsed triple form) |
`TM col,<slot>;<item>,<displayId>,<usable 0|1>;...` |
`TM known;<item>,<displayId>;...` or `TM known;*` (unlock-all realms) |
`TM look,<item>,<state>,<usable>` (state 0 not collected / 1 collected-not-from-this-item) |
`TM ill;<enchantId>,<visualId>,<name>;...` | `TM sets;<setId>,<name>,<have>,<total>,<item/item/…>;...` |
`TM csets;<id>,<name>,<looks>;...` | `TM cost,<outfitId>,<copper>` | `TM saved,<id>,<paid>` |
`TM active,<id>[,1=situational]` | `TM unlocked,<n>,<nextCost>` | `TM named|iconed,<id>` |
`TM situ,<id>,<situ>` | `TM cset` (ack → client re-asks `cset list`) | `TM new,<item>,<display>` |
`TM newill` | `TM err,<code>` (codes mapped in `T.REASON`, `Core.lua:60-73`).
Up: `.wnl tm hi|outfit <id>|look <item>|use <id>|cset list|…` (full verb list lives in
`Window.lua` call sites — S2 enumerates). This is the largest deferred surface: collection
tracking hooks every item-acquire path, outfit application rewrites visible-item update fields,
costs touch money. Storage will be account/character collection + outfits (§9 pattern). S2 decided
(§13.5 recorded): collection account-wide per client copy (`Window.lua:1577`), outfits per
character (guid-keyed). DDL follows that split when the TM build child is filed.

**WF Warfront + Arena + BossFights + Duels.** Second hello §3.5
(`WF 1,<tier>,<kills>,<best>,<firstLogin 0|1>,<duelsRealm 0|1>[,<lite 0|1>]` — lite is
OpenVanilla.Duels.Lite bare-arena mode, `Duels.lua:287-291`; S2 amendment: §8.1 draft showed six fields).
Warfront tags (`Warfront.lua`): `WK ok,…|bags,<n>,<full>|<err>` (kit equip),
`WP <slot>;<itemId>,<tier>;...` (gear pool), `WS/WE/WB ok,…|<err>` (slot/enchant/buy),
`WH ok|<err>` (share), `WL -|<id>,<votes>,<owner>,<spec>,<name>,<items>;...` (shared sets),
`WV ok,<id>,<votes>|<err>`, `WR ok|<err>` (report set), `WN streak|ended|paid,…` (bounties),
`WM <mode>` (website mode hint — normally injected by the web play page, *not* the world server;
the world server should never send `WM`).
Arena (`Arena.lua`): `WC <s2>,<s3>,<r2>,<r3>,<d1>,<matches>,<bgQueued>,<bgPlaying>,<bgBots>`,
`WG bots,<n>`, `WQ q|none|left|pop|prep|go|end|r|top|err,…` (queue/match/ratings/ladder).
BossFights rides `.wnl wf bf …` → `BF hi|go|mode|role|ready|q|fill|rbots|unq|idle|requeue|lfg|tiers|board|pop|in|pull|boss|wipe|run|end|left|err,…`
(full grammar in `BossFights.lua:13-27` header + `OnLine` parser — S2 transcribes it verbatim),
plus `BFH <raid>` which, like `WM`, is a *web-page* injection, not a server send.
Duels registers no tags of its own: it chains after Warfront's `WF/WQ/WC` handlers
(`after(tag, fn)` pattern, `Duels.lua:278-320`) and reads extra `WQ` sub-forms (`round`, `sd`,
`auto`, `ready…`, `room…`, bet lines). One server push of its own (S2 amendment):
`SN <spec>,<fresh 0|1>` on spec switch (`Duels/Specs.lua:104-108`; fresh 1 = never-used spec,
client lays out bars). Up verb missing from the §8.1 draft (S2 amendment): `.wnl wf kitbags`
(`Duels/Bars.lua:221`) → answers `WK bags,<n>,<full>`.
S2 judgment required: Warfront/Duels/BossFights are
*alternate-realm game modes* (instant-60 kits, arenas in BRD, tiered raid reruns) that conflict
with this realm's progression rules and bot stack assumptions. Recommended S2 outcome is an
explicit **waiver** for this realm (stay silent on `wf hi` forever) unless the owner wants a
separate mode realm — but that is the owner's call to record in S2, not assumed here.

**GM Console.** Second hello + gate §3.5. Down: `GM OK <level>`;
`GR` roster rows `;`-separated, each ≥25 comma fields
(`name,level,race,class,gender,zone,map,x,y,z,hp,maxhp,power,maxpower,powerType,copper,account,accountLevel,mutedSec,state,combat,latency,gmOn,guild…,ip` — guild may contain commas, ip is last;
`Console/Core.lua:134-160`); `GB` bug rows
(`id,created,name,level,class,map,zone,x,y,z,category,text…`, text is *rest*).
All player actions from the console are ordinary `.` GM commands over SAY — no extra authority.
Privacy: `GR` carries account names + IPs (client masks IP for display); S2 must decide whether
this realm wants that surface at all, and if so, minimum security `GAMEMASTER` rather than
`MODERATOR` for roster. Until then: silence (§3.5).

**Herald (in-game panel).** No WNL tag and no `.wnl` command: it drives the realm's playerbot AI
with plain `.bot self` / `.bot cmd <name> nc|co|ll …` SAY commands and reads stock system replies
(`Herald.lua` header + `orders()`). Server work, if any, is bot-command compatibility
(`.bot self` self-bot mode, `custom::herald*` strategies, `AiPlayerbot.SelfBotLevel`) inside the
existing bot stack — **not** part of the WNL hook. S2 scopes whether our PartyBot command surface
can honour it or the panel stays dark with its own "realm decides" copy. The separate Herald
*Discord* bot's `LV` feed is §8.2.

**GuildHub.** No WNL tag: guild state syncs peer-to-peer over hidden channel `CPGuild`
(`GH1~<guildKey>~<msgId>~<i>/<n>~<chunk>`, `GuildHub/Core.lua:13-40`). Server role: none beyond
stock custom-channel support, which already exists. **Peer-only** (listed in S2's title for
completeness; S2's deliverable for GuildHub is the waiver sentence, plus verifying channel
join/leave doesn't leak into visible chat with our channel implementation).

**VT bank snapshot** (`Bags.lua:677-698`): `VT <itemId>,<count>,<quality>,<iconBase>;...`
one record per bank slot in order (id ≤ 0 / unparseable ⇒ empty slot placeholder), stored
client-side as the remembered bank. Bags already remembers the bank locally at every banker
visit; `VT` only helps a fresh client/device. Cheap to serve (bank inventory read on login or on
bank close). S2 decides; recommendation: small follow-up child, send on world entry to WNL
sessions (icon base name from item template/DBC, same helper as `VS`/`CL`).

### 8.2 Follow-up families (shapes frozen; no slice yet — parent files children from this section)

| Tag(s) | Up | Down shape (handler) | What server must own | Why not in S3–S11 |
|---|---|---|---|---|
| `CH` Meters server feed | `ch inspect <name>` | `CH <name>,<classId>,<total>,<perSec>;...` or `CH inspect,<name>;<ability>,<amount>,<pct>;...` (`Meters.lua:1075-1106`) | Per-encounter damage/healing aggregation per player+ability for the group — a second combat-log pipeline. Local combat-log meters already work; server feed only fixes out-of-range/pet attribution. | Not in epic's nine; highest always-on CPU cost per value. File only with a sampling/cadence budget. |
| `SC` Vendor server sell | `sc sell` (only if `Vendor` advertised) | `SC <countSold>,<copperEarned>` (`Vendor.lua:154-160`) | Atomic sell-all-greys at open merchant (same eligibility as client `greys()`), money credit, buyback population. | Client-side sell already works; server version is a latency/atomicity nicety. **Do not advertise `Vendor`** until implemented (§4). |
| `CO` Guild board + announcements | — (listings also peer over `CPConcord`) | `CO L~<guild>~<focus>~<minLevel>~<members>~<pitch>~<poster>;...` (`~` fields!) or `CO announcement,<text rest>` (`Guilds.lua:921-933`) | Optional server mirror of recruitment listings + staff announcements. Peer channel already functions. | Server value is persistence/moderation only; pitch text is player-generated (moderation + separator hygiene for `~`). |
| `RL` Raid server pull/check | — | `RL pull,<seconds>` \| `RL check,<id>[,<by>]` (`Raid.lua:323-327`) | Nothing today: raid sync is peer over `WNLR`. Server `RL` would let *server* scripts start pull timers. | No server feature needs it. Waive until a script does. |
| `PZ` Pace tuning | — | `PZ <hearthMs>,<blessingMs>` (`Pace.lua:170-176`) | Publishing realm hearthstone-cooldown / blessing-duration overrides so tooltips/cooldowns match. | Only meaningful if this realm overrides either value. Send once after `HI` **iff** a non-stock value is configured; else waive. S1 should check current config and record the answer. |
| `BG` Bugs/feedback | bug line (§3.4 last row) | `BG ok` \| `BG err,ratelimit|empty|…` (`Bugs.lua:158-172`) | Persist to `logs` DB (+ existing GM ticket/bug surfacing?), rate-limit (client: 1/min), position/context capture server-side from session. Feeds `GB` if GM console ever lands. | Needs a moderation destination decision (Discord? dashboard inbox like client-reports?). Shape ready when owner picks one. |
| `RP` Player reports + `appeal` | `report <formatted>` (queued client-side offline), `appeal <text>` | `RP err,ratelimit|unknown|dup|off` (silence = accepted) (`Report.lua:263-276`) | Report store, dedupe, target-exists check, moderator review surface. Chat-line context is client-supplied — treat as allegation, never evidence. | Same moderation-destination decision as `BG`. Off by default until staffed (`RP err,off` is the honest interim reply — but only send it once `report` handling exists; before that, silence also queues forever client-side… see note). |
| `AR` Armory privacy | `armory [mode]` | `AR <public|friends|hidden>,<linkKey>` \| `AR err,off|rate` (`Armory.lua:97-120`) | Per-character armory mode + link key, consumed by a website armory this realm does not run. | No armory site ⇒ answer `AR err,off`? Client prints "doesn't offer yet" — truthful. File together with any future armory site work, not before. |
| `LV` LIVE streamers | `liveopt 0|1` (every WNL session, on connect/change) | `LV <Name>;<Name>;...` \| `LV -` (`Live.lua:75-86`, max 60 names) | Session opt-in set ∩ externally-fed live list (`docs/STREAMS.md`: fetcher → Herald → SOAP `.wnl livestreamers …`). Requires (a) accepting `liveopt` + replying current `LV`, (b) an ingestion path for the external list. | External pipeline (Twitch/YouTube linking) is a product the realm hasn't adopted. Minimum viable: accept `liveopt`, always reply `LV -` — stops client resends, no false LIVE marks. |
| `WD`/`WO` World chat + Discord bridge | `worldon`/`worldoff` | `WD <W|G>,<displayName>,<text rest>`; `WO 1|0` (`World.lua:177-218`) | A realm-wide cross-faction `World` channel the server joins players to, plus a Discord relay. Membership truth is server-side (`WO` corrects client setting). | This is a chat-architecture feature (moderation, faction rules, existing `dashboard`/Discord bot overlap), not a packet family. Needs its own design; do not half-answer `worldon` (client retries every 5 s while state disagrees). Until scoped: silent-drop and do not advertise — client only syncs when its World tab is enabled, so impact is bounded. |

Interim-reply note (`RP`/`AR`): for request/response families where silence leaves the client in a
waiting/queued state, the honest interim is the family's own "off" reply as soon as S1 dispatch
exists — `AR err,off`, `LV -` after `liveopt` — rather than silence. `RP` is the exception: the
client toasts "thanks" optimistically and only corrects on `err`; replying `off` to every report
before a review queue exists teaches players reports vanish. Parent/S2 picks per family and
records it; S1 ships silence for all three (no behaviour change from today).

### 8.3 Peer-only (never implement server-side; listed so S12 can prove absence is correct)

- `WNLR` raid pull/ready sync (`SendAddonMessage` PARTY/RAID, `Raid.lua:16`).
- `CPQ` party quest progress (`Quests/Group.lua`, prefix `CPQ`, `U;…`/`R;…`/`S`).
- Hidden finder/sync channels: `CPConcord` (Guilds listings), `OWDungeons` (group finder),
  `OWPersona` (RP profiles `?P/!P/#P`), `CPGuild` (GuildHub), `OWSocial` (Social LFG presence).
  Server obligations are only the stock ones: custom channels joinable, addon-language and
  channel traffic not flood-muted into uselessness, channel name length/case rules not stricter
  than stock. S12 smoke-checks each channel can be joined and stays out of default chat frames
  (client filters; server just must not force-join or announce them).
- Web-page injections `WM`/`BFH` (§8.1): delivered by the play page into the Lua VM; the world
  server sending them would double-fire mode selection. Never send.

## 9. DB / storage plan

Rules recap: new migration files only (`vmangos/sql/migrations/<timestamp>_characters.sql` unless
noted), `IF NOT EXISTS`, MyISAM-vs-InnoDB matches neighbouring character tables (slice checks the
adjacent schema dump; do not assume transactions — §5 of the migration architecture warns most
character tables are MyISAM), low-GUID `INT UNSIGNED` keys, epoch-int timestamps, positional
SELECTs append-only. Each file bumps the [migrations census](../../vmangos-rs/crates/mangos-db/src/migrations.rs)
test in the same diff. Generate files with `vmangos/sql/make_migration.py` per repo convention.

| Slice | Table(s) | Shape sketch (slice finalizes types) | Lane / lifetime |
|---|---|---|---|
| CP `QU` only | `wnl_quest_snapshot` | `(guid, quest_id, snapshot_blob TEXT, abandoned_at INT, PRIMARY KEY(guid, quest_id))` — blob = objective counts + timer state in character-save terms, `v1:`-prefixed | Character lane; written on abandon, deleted on restore/re-accept; sweep >30 d with character cleanup cadence |
| AC | `wnl_achievement_earned` | `(guid, achievement_id, earned_at, PK(guid, achievement_id))` | Character lane; insert-once |
| AC | `wnl_achievement_progress` | `(guid, kind TINYINT /*0 ach,1 criterion*/, id, value INT, goal INT NULL→store 0, PK(guid,kind,id))` | Character lane; upsert, deleted on earn |
| AC | `wnl_realm_first` | `(achievement_id PK, guid, name VARCHAR(24), earned_at)` | Realm lane (characters DB, own serial key 0); insert-once wins |
| RS/SP | `wnl_character_spec` | `(guid, spec_index TINYINT, name VARCHAR(40), talents TEXT, PK(guid, spec_index))` + active index: separate `wnl_character_state (guid PK, active_spec TINYINT)` or a sentinel row `spec_index=0` — slice picks one, documents it | Character lane, inside talent-change sequence (§7.6) |
| LG (option b only) | `wnl_price_sample` | `(item_id, unit_copper, source TINYINT /*list,sale,expire*/, sampled_at, KEY(item_id, sampled_at))` in **characters** DB beside `auctionhouse` | Auction lane; 7-day retention sweep; bot rows either excluded at write (seller account ≥ 100) or flagged — slice decides and the tooltip honesty rule (§7.3) follows it |
| BG/RP (follow-up) | `wnl_bug_report`, `wnl_player_report` in **logs** DB | Mirror `client_report_*` conventions (`20261121175904_logs.sql`): reporter guid/account, position snapshot, category, text capped, status | Logs lane; moderation retention per owner policy |
| TM/WF (S2 only) | decided by S2 | — | No DDL in S1–S11 for these |

Explicit non-storage: CP/QZ/QM, VG, VS, CL, AL, NP, LL, VT (read-through), LV opt-in (session-only
per `Live.lua` header — persist nothing), WO membership (if ever: character setting, own design).

Character deletion: every `wnl_*` per-character table must be added to the character-delete
cleanup path in its slice (hard delete + keep-days sweep), or rows orphan forever. Account-wide
anything (TM collection if S2 chooses account scope) keys by account id instead and is exempt —
another reason that choice precedes DDL.

Dashboard impact: none in S1–S11. No endpoint reads `wnl_*` tables; if a future dashboard view
wants achievement/spec data it adds fields additively per production API rules. Discord bot:
none. The hook is invisible to both Python services (they never see `.wnl` traffic; §3.4.1 keeps
it out of chat logs they might scrape — verify no log parser keys on SAY text in S1).

## 10. Security and robustness

- **Authority.** `.wnl` confers none. Every command acts only on the sender's own character
  (inspect/compare read *display* state of others: `AC I`, future `CH inspect` — both already
  public-by-design surfaces; still rate-limit them). `gm *` re-checks account security server-side
  on every command, not once at hello. No WNL command may move money/items except its family's
  defined path (`SC` sell, TM costs, WF shop — all deferred, all must reuse stock trade/vendor
  validation, never credit from parsed client numbers).
- **Injection.** All SQL through `mangos-db` prepared/escaped paths; client strings (names,
  titles, report text) are never interpolated raw (the printf-SQL history in §5 of the migration
  architecture is the cautionary tale). All outbound player-derived strings pass the §7 separator
  sanitizer; inbound numbers parse with `tonumber`-equivalent strictness (reject, don't coerce
  `12abc`).
- **Length/rate caps.** Global bucket (§3.4.4) + per-command: `lg` distinct-id cap, `ac inspect`
  1/2 s, `report/bug` stricter (§8.2), `spec/respec` serialized per character (in-flight switch ⇒
  drop), `qundo` 1/5 s. Chunked *inbound* does not exist (client never chunks upward; a `.wnl`
  line claiming chunk grammar is just an unknown command).
- **Parser safety.** The codec and every family parser are fuzz-adjacent surfaces on an
  internet-facing port (8085 scanner traffic is documented production reality): no `unwrap` on
  split indexes, byte caps before allocation, `W.Split`-faithful empty-field handling. S1
  includes malformed-line unit tests (empty, 240+, only separators, non-UTF8 already impossible
  post-chat-parse but test anyway at codec level).
- **Privacy.** `GR` (IPs/accounts) gated §8.1; `LV` only ever lists double-opted-in names;
  `WD` display names are Discord names — sanitize as untrusted text; bug/report bodies may
  contain anything a player typed — store as text, render escaped everywhere (dashboard/Discord).

## 11. Build order (S1 → S11, with S2/S12 placed)

Serial, one writer on `ui-backend-support` ([STATE.md](STATE.md) concurrency limit 1). Order
below keeps the issue order where dependencies allow and moves exactly two things: **NP's data
index is built inside the CP slice** (shared zone/coordinate code; NP's own slice then only adds
its formatter+flags), and **S2 runs immediately after S1** (its waivers decide `HI` caps and
whether `TM/WF/GM` silence is permanent — later families shouldn't guess). Risk still rises
monotonically: read-only derived data first, event pushes next, persistent progression, then the
two state-mutating families last-but-one, casts last (pure push, zero storage, safe to cut if
time runs out without orphaning data).

| Step | Slice | Why here | Unblocks |
|---|---|---|---|
| S1 | [JEF-212](https://linear.app/jeff-arn/issue/JEF-212/hi-handshake-wnl-transport-carriers-chunking-second-hellos) transport | Everything depends on greeting/carriers/chunk/dispatch + WNL-session predicate. Ships default-off→on gate, codec tests, scripted greeted/ungreeted proof. | All |
| S2 | [JEF-213](https://linear.app/jeff-arn/issue/JEF-213/scope-remaining-suite-backends-tmwfgmheraldguildhubvt) scoping (no code) | Freezes TM/WF/GM/Herald/GuildHub/VT outcomes + files §8.2 follow-ups (or waivers) while only transport exists to rework. Uses §8 as its draft. | HI caps final form; S12 checklist |
| S3 | [JEF-214](https://linear.app/jeff-arn/issue/JEF-214/cp-quest-pins-objectives-givers-turn-ins) CP+QZ+QM (+QU gate) | Largest visible win; read-only; builds zone-coordinate + per-zone static index reused by NP. | NP index |
| S4 | [JEF-215](https://linear.app/jeff-arn/issue/JEF-215/vg-threat-table-feed) VG | First periodic push loop; proves per-recipient cadence + combat gating pattern VS/CL reuse. | Push patterns |
| S5 | [JEF-216](https://linear.app/jeff-arn/issue/JEF-216/lg-price-medians-vendor-prices) LG (vendor-first per §7.3) | Read-only request/response; proves burst handling. Median history, if approved, is a follow-up after S11. | — |
| S6 | [JEF-217](https://linear.app/jeff-arn/issue/JEF-217/vs-nameplate-debuff-timers) VS | First aura-lifecycle hooks. | CL aura/cast adjacency |
| S7 | [JEF-218](https://linear.app/jeff-arn/issue/JEF-218/ac-achievements-points-only) AC | First persistent family + codegen catalogue; event-hook inventory is the long pole. | DB patterns for S8 |
| S8 | [JEF-219](https://linear.app/jeff-arn/issue/JEF-219/rssp-talent-resets-dual-specs) RS/SP + LL (PG waived) | Mutates talents; needs AC's DB confidence + save-lane care. | — |
| S9 | [JEF-220](https://linear.app/jeff-arn/issue/JEF-220/al-merged-area-loot) AL | Mutates loot windows; narrowest blast radius only after FFA-only rule + kill-switch proven in test. | — |
| S10 | [JEF-221](https://linear.app/jeff-arn/issue/JEF-221/np-zone-npc-data-services-roles) NP | Thin slice on S3's index (formatter + npcflag derivation + faction filter). Placed late per issue order; could swap with S4 if a quick win is wanted — no dependency either way after S3. | — |
| S11 | [JEF-222](https://linear.app/jeff-arn/issue/JEF-222/cl-enemy-cast-data) CL | Pure event push, no storage; safe tail. | — |
| S12 | Final verification (read-only) | Whole-hook audit vs this file + each acceptance; silent-client matrix; peer-channel smoke; caps-vs-implemented diff. | Epic close |

Each family slice's definition of done (repo standard + hook-specific): `cargo fmt --check`,
`clippy -D warnings` (pedantic workspace lints), `cargo test` for touched crates incl. new codec
golden tests with at least one `Demo.lua`-derived body and one malformed body; migration census
updated iff DDL added; greeted-vs-ungreeted scripted session note; diff reported, no commit
(parent batches). In-game smoke on atlas (WoW 1.12.1 client machine) is required before the epic
is called done (S12), but per-slice server proof must not depend on it — scripted sessions drive
the real socket/chat path headlessly, in the style of existing
[mangosd loopback tests](../../vmangos-rs/crates/mangosd/tests/loopback.rs).

## 12. Verification matrix (what S12 checks, built slice by slice)

| Claim | Proof |
|---|---|
| Ungreeted/stock client unaffected | Scripted session with hook off and with hook on-but-no-hi-answer: zero WNL-tagged packets beyond the single Addon-carrier `HI`; normal chat/loot/talents intact. |
| Greeting + caps truthful | Parse `HI` from a real session; diff caps against implemented dispatch entries mechanically. |
| Chunking round-trip | Codec property test: random bodies 0–13 KB encode → client-algorithm reassembly (reimplemented in test from `WenillaCore.lua:451-481`) → identity. Plus one >240 B family body over a scripted session. |
| `.wnl` invisibility | Two scripted players in SAY range: sender's `.wnl` never appears in peer's chat packets, server log chat lines, or bot keyword reactions. |
| Second-hello gating | `tm hi`/`wf hi` silence ⇒ suites dark (assert no `TM`/`WF` line emitted); `gm hi` silence for `SEC_PLAYER`, and (only if S2 enables) `GM OK` exclusively for GM accounts. |
| Per-family shapes | Golden unit tests per §7 grammar + one live scripted exchange per family (accept quest → `CP`; grouped combat → `VG` 3-bar invariants: top=100, `S` rank matches sort; tooltip ask → `LG`; DoT → `VS` countdown within ±250 ms; deed → `AC E` + relog `L` persistence; respec/switch round-trip incl. refusal reasons; 3-corpse pull → `AL` merged Take-All exactness + group-loot fallback; zone asks → `NP` faction cases; mob cast + interrupt → `CL` start/stop,1). |
| Silent fallbacks | Hook config off at runtime (restart): suite local modes only; trainer respec + single loot verified stock. |
| Peer channels | Join `CPConcord/OWDungeons/OWPersona/CPGuild` from scripted client; traffic passes, nothing force-announced. |

## 13. Decisions left to the parent/owner (defaults above stand until overridden)

1. `LG` median source: vendor-only first (recommended) vs 7-day history now (§7.3).
2. `RS` cooldown: anti-spam only (recommended) vs a real cooldown (§7.6).
3. `AL` merge radius (10 yd recommended) and confirmation of FFA-only v1 (§7.7).
4. `QU` restore: snapshots in CP slice vs permanent silence (§7.1).
5. S2 outcomes for TM (build vs waive), WF/Duels/BossFights (waiver recommended), GM console
   (payloads + minimum security), Herald self-bot compatibility (§8.1).
6. Moderation destination for `BG`/`RP` before either leaves silence (§8.2); `PZ` emission iff
   pace overrides exist (S1 to report current values).
7. `HI` version string stays `1` (recommended) — any other value is cosmetic but must be one
   deliberate choice in config, not per-family drift.

## Appendix A. Tag index (pinned client, server-relevant)

Down tags implemented by S3–S11: `CP QZ QM QU` (§7.1), `VG` (§7.2), `LG` (§7.3), `VS` (§7.4),
`AC` (§7.5), `RS SP LL` + waived `PG` (§7.6), `AL` (§7.7), `NP` (§7.8), `CL` (§7.9).
Transport: `HI` (§3.1). S2: `TM`, `WF WK WP WS WE WB WH WL WV WR WN WC WG WQ BF`, `SN`, `GM GR GB`, `VT` (§8.1, SN per S2 amendment).
Follow-up: `CH SC CO RL PZ BG RP AR LV WD WO` (§8.2). Never send: `WM BFH` (web injections, §8.3).
Peer-only (no tag): `WNLR CPQ CPConcord OWDungeons OWPersona CPGuild` (§8.3).

## Appendix B. Upward command index

`.wnl hi` (S1) · `np qz qm qundo` (CP/NP) · `lg` (LG) · `ac` (AC) · `respec spec specname specs`
(RS/SP) · `ch inspect`, `sc sell`, `armory`, `liveopt`, `worldon/worldoff`, `report`, `appeal`,
bug-line (§8.2) · `tm …`, `wf …` incl. `wf bf …`, `gm …` (S2). Full call-site table in §3.4.



