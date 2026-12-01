# Epic 4 · Admin surfaces — coordination state

Epic: Linear project Rust Migration Parity Long-Tail, owner decisions
JEF-48 and JEF-52 (both IMPLEMENT, recorded 2026-12-01).

Coordinator: hc terminal `t16` (`epic4-admin-surfaces`), coordinator role.
Parent: hc terminal `t5`. Report done/stuck via `hc send t5`.
State lives in this doc, not in memory.

## Rules

- Serial order: one child per slice; next spawns after prior slice verifies.
- Children never commit, push, amend, rebase, reset, or write Linear.
- Coordinator reviews every diff and batch-commits after central verification.
- Verification (tests + config-gate checks) runs per slice before moving on.
- Evidence standard: inspect the actual source, test, and config bodies
  cited; search output only locates candidates.
- Blocked/error, or stuck after two attempts on the same failure: do not
  loop — report to the parent with `hc send t5` and stop.
- Code contradicting binding docs: stop and report the contradiction.

## Binding docs (all slices)

- `docs/rust-migration-evidence/PARITY-LONG-TAIL.md` §4 (systems and
  admin surfaces) + §6–§7 decisions/close-out context.
- `docs/rust-migration-evidence/TIER4-CANARY-RUNBOOK.md` (waiver context:
  loot holes, anticheat/Warden, RA/SOAP/console + GM-ticket reduction,
  DynamicRespawn gate).
- Fork C++ sources under `vmangos/src/` for RA/SOAP/console/Warden
  behavior (e.g. `vmangos/src/mangosd/remote/`, `vmangos/src/game/`,
  `vmangos/src/mangosd/mangosd.conf.dist.in`, `vmangos/src/mangosd/Master.cpp`).
- Rust crates they port into: `vmangos-rs/crates/mangosd/`,
  `vmangos-rs/crates/mangos-world-data/`, `vmangos-rs/crates/mangos-map/`
  (loot), `vmangos-rs/crates/mangos-protocol/` (opcodes), `mangos-config`.

## Hard constraints (all slices)

- Fork-exact behavior on every ported surface.
- Listeners default off; nothing enabled on the droplet without a separate
  deploy decision (droplet `Console.Enable=0` stays).
- Auth behavior tested per surface.
- No credentials in code, Linear, git, or logs.
- Regression test per slice.

## Slices (serial)

| Slice | Issue | Model | Child terminal | Status | Diff reviewed | Verified |
|---|---|---|---|---|---|---|
| RA remote admin, fork-exact behind config gate, defaults off | JEF-55 (1/3) | Spark | `jef-55-ra` (t17) | DONE | yes | yes — 13/13 `ra_remote_admin` pass centrally, fmt clean |
| SOAP remote admin, same bar | JEF-55 (2/3) | Spark | `jef-55-soap` (t18) | DONE | yes | yes — 15/15 `soap_remote_admin` pass centrally, fmt clean |
| Console admin, same bar | JEF-55 (3/3) | Spark | `jef-55-console` (t19) | DONE | yes | yes — 8/8 `console_admin` + 13/13 RA + 15/15 SOAP pass centrally, fmt clean |
| Warden session checks, fork-exact against fork module set | JEF-54 | Spark | `jef-54-warden` (t1b) | DONE | yes | yes — 21/21 `warden_session` pass centrally, fmt clean, lockfile +sha1 only |
| Loot-hole safe-direction fixes (autostore re-checks loot permission; repeat roll votes deduplicated), test-first with regressions | JEF-203 | Spark | `jef-203-loot-holes` (t1c) | DONE | yes | yes — 3/3 `loot_holes_tests` + 130 mangos-map lib + 26 loopback pass centrally, fmt clean |

Model note: all five slices use Spark — every slice is security-sensitive
or fork-exact logic (auth gates, session checks, loot permission), none is
purely mechanical.

## Log

- 2026-12-01: coordination opened; five slices scoped serially; starting slice 1 (JEF-55 RA).
- 2026-12-01: slice 1 spawned (t17 `jef-55-ra`, Spark); launch task delivered as run argv, child working; awaiting handoff before verification.
- 2026-12-01: slice 1 DONE + VERIFIED — fork-exact RA behind `Ra.Enable` (default false); 13/13 `ra_remote_admin` pass in central re-run; `cargo fmt --check` clean on mangosd/mangos-db; no credentials, no droplet/deploy changes. Named remainder: live command dispatch over RA deferred to slice 2 (executor seam).
- 2026-12-01: slice 2 DONE + VERIFIED — fork-exact SOAP behind `SOAP.Enabled` (default false, 127.0.0.1:7878); 15/15 `soap_remote_admin` pass centrally incl. live 401/401/200 wire test; fmt clean; RA files untouched. Named remainder (shared): live world-thread dispatch (CliCommandHolder promise wait) has no Rust counterpart yet.
- 2026-12-01: slice 3 DONE + VERIFIED — fork-exact console behind `Console.Enable` (Rust default false); 8/8 `console_admin` + 13/13 RA + 15/15 SOAP pass centrally; fmt clean; RA/SOAP files untouched. Adjudication (not a contradiction): fork code defaults `Console.Enable` true (`Master.cpp:213,215`, dist `= 1`), but the goal's hard constraint mandates defaults-off and the droplet sets explicit 0 — Rust default false matches effective droplet behavior, documented in `console.rs`. Added remainders: console-EOF `StopNow` signalling + >255-byte fgets continuation unmodeled (documented in-slice).
- 2026-12-01: slice 4 DONE + VERIFIED — fork-exact Warden engine (`warden.rs` ~1000 lines, 9 `Warden.*` keys with fork defaults, triplet/module-set loading, HandlePacket verdict table, SHA1 checksum arm, RC4/keygen) default-inert (no sessions without explicit enable); 21/21 `warden_session` pass centrally (incl. independent-oracle vectors); fmt clean; lockfile diff is +sha1 only; no credentials. Documented deviations: keygen FillUp-first steady state, empty-challenge withhold, no _DEBUG exemption, collapsed stream-read failures. Remainder: RC4 wire application + session-key plumbing, live CMSG_WARDEN_DATA dispatch, scan-content positives, per-build payloads, timeout pump, ban/GM enforcement.
- 2026-12-01: slice 5 DONE + VERIFIED — safe-direction loot fixes test-first (failing-first proof observed: NONE take granted pre-fix, repeat vote double-counted); 3/3 `loot_holes_tests` + 130 mangos-map lib + 26 loopback pass centrally; fmt clean; slices 1–4 files untouched. No existing test encoded the old behavior (only the `handle_loot_roll` doc comment needed updating). Gap closed by coordinator: waiver text in `PARITY-LONG-TAIL.md` §4 and `TIER4-CANARY-RUNBOOK.md` now records JEF-203 as executed. Remainder: real-client group-roll smoke stays owner-side evidence; stash@{0} (2026-10-04) left untouched.
- 2026-12-01: GOAL COMPLETE — all five slices DONE + centrally verified; clippy clean on touched crates; batch-committed `aee6d48c` (code) + `63296512` (docs). Tree clean (pre-existing untracked HCR files untouched). Commit notes: first attempt blocked by missing gitleaks on minimal PATH (found at /opt/homebrew/bin, retried with it on PATH); first subject rejected by commit-msg hook (uppercase start), retried lowercase-imperative.
