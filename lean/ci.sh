#!/usr/bin/env bash
# Lean verification CI gate (Phase 0, slice 6 — JEF-307; CD seam extension —
# slice CD5, JEF-312; timer seam extension — slice W3-s5, JEF-320; combat
# seam extension — slice t17k, JEF-340; aura seam extension — slice t17r,
# JEF-349; loot seam extension — slice t17x, JEF-354; SRP seam
# extension — slice t18g, JEF-367; opcode seam
# extension — slice t18l, JEF-379; threat seam
# extension — slice t18s, JEF-387; gating seam
# extension — slice t18q, JEF-404; honor seam
# extension — slice t18w, JEF-422; coeff seam
# extension — slice JEF-429 gate; derived seam
# extension — slice JEF-447 gate; regen seam
# extension — slice JEF-462 gate; timer zero-duration
# permanence closure — slice T3, JEF-497 arm 1; combo-duration
# scaling — slice T3, JEF-497 arm 2; death-aura handling —
# slice T3, JEF-499; periodic-refresh restart —
# slice T3, JEF-498; sub-200ms duration clamp + 497a
# correction — slice T3, JEF-548 arm 2).
#
# Sixteen legs:
#   leg1  No-cheating grep over project *.lean: `lake build` exits 0 with
#         `sorry` present, so grep for whole-word `sorry`, `admit`, and
#         `native_decide`, plus any `axiom` declaration. Word matching
#         (`grep -w`) keeps prose such as "admits" green; keep the slice-4
#         convention and never write the bare words in doc comments.
#         Scope is project files only — never descend into `lean/.lake`
#         (vendored Mathlib legitimately contains `sorry`). The scan is a
#         `find` over all project *.lean, so the CD-seam files
#         (Cooldown.lean, CooldownTheorems.lean, CooldownAxiomAudit.lean,
#         CooldownGen.lean), the timer-seam files (Timer.lean,
#         Swing.lean, Cast.lean, Aura.lean, the four *Theorems.lean,
#         TimerAxiomAudit.lean, TimerGen.lean), the combat-seam
#         files (Combat.lean, CombatTheorems.lean,
#         CombatAxiomAudit.lean, CombatGen.lean), and the aura-seam
#         files (StackGate.lean, RemovalFunnel.lean,
#         StackGateTheorems.lean, RemovalFunnelTheorems.lean,
#         AuraStackAxiomAudit.lean, AuraStackGen.lean), and the
#         loot-seam files (LootCore.lean, LootRolls.lean,
#         LootRights.lean, LootWindow.lean, LootTheorems.lean,
#         LootAxiomAudit.lean, LootGen.lean, LootTraceGen.lean),
#         and the SRP-seam files (Srp.lean, SrpTheorems.lean,
#         SrpAxiomAudit.lean, SrpGen.lean),
#         and the opcode-seam files (Opcode.lean, OpcodeTheorems.lean,
#         OpcodeAxiomAudit.lean, OpcodeGen.lean),
#         and the threat-seam files (Threat.lean, ThreatTheorems.lean,
#         ThreatAxiomAudit.lean, ThreatGen.lean),
#         and the gating-seam files (Gate.lean, GateTheorems.lean,
#         GateAxiomAudit.lean, GateGen.lean),
#         and the honor-seam files (HonorCore.lean, HonorGain.lean,
#         RankBands.lean, WeeklyScores.lean, HonorTheorems.lean,
#         HonorAxiomAudit.lean, HonorGen.lean),
#         and the coeff-seam files (CoeffCore.lean,
#         BonusCombine.lean, ProcChance.lean,
#         CoeffTheorems.lean, CoeffAxiomAudit.lean,
#         CoeffGen.lean),
#         and the derived-seam files (DerivedCore.lean,
#         PlayerStats.lean, CreatureStats.lean,
#         Mitigation.lean, DerivedTheorems.lean,
#         DerivedAxiomAudit.lean, DerivedGen.lean),
#         and the regen-seam files (Regen.lean,
#         RegenTheorems.lean, RegenAxiomAudit.lean,
#         RegenGen.lean)
#         are covered with no per-file list to rot.
#   leg2  Axiom audit: `lake build` must pass, then each audit file
#         (`AzerothSpec/XpAxiomAudit.lean`, 67 theorems;
#         `AzerothSpec/CooldownAxiomAudit.lean`, 201 theorems;
#         `AzerothSpec/TimerAxiomAudit.lean`, 356 theorems over five
#         theorems files and four namespaces;
#         `AzerothSpec/CombatAxiomAudit.lean`, 218 theorems;
#         `AzerothSpec/AuraStackAxiomAudit.lean`, 332 theorems over
#         two theorems files and two namespaces;
#         `AzerothSpec/LootAxiomAudit.lean`, 268 theorems;
#         `AzerothSpec/SrpAxiomAudit.lean`, 191 theorems;
#         `AzerothSpec/OpcodeAxiomAudit.lean`, 230 theorems;
#         `AzerothSpec/ThreatAxiomAudit.lean`, 256 theorems;
#         `AzerothSpec/ExecuteGateAxiomAudit.lean`, 9 theorems;
#         `AzerothSpec/GateAxiomAudit.lean`, 609 theorems;
#         `AzerothSpec/HonorAxiomAudit.lean`, 353 theorems;
#         `AzerothSpec/CoeffAxiomAudit.lean`, 288 theorems;
#         `AzerothSpec/DerivedAxiomAudit.lean`, 522 theorems;
#         `AzerothSpec/RegenAxiomAudit.lean`, 326 theorems;
#         `AzerothSpec/EquipAxiomAudit.lean`, 16 theorems;
#         `AzerothSpec/AnticheatAxiomAudit.lean`, 5 theorems;
#         `AzerothSpec/AggroAxiomAudit.lean`, 5 theorems) is
#         elaborated directly via `lake env lean`, its capture
#         normalized (pretty-printer continuation lines joined — long
#         Cooldown names wrap `depends on axioms:` across lines), and
#         every `#print axioms` entry must show no axioms or a subset of
#         {propext, Classical.choice, Quot.sound}. Anything else —
#         `sorryAx`, `Lean.ofReduceBool`, a hand-written `axiom` — fails.
#         Joining only merges indented continuations, so a forbidden
#         axiom on a wrapped line still lands in its merged entry and
#         still fails. Completeness is enforced both ways per model:
#         every theorem/lemma in the model's theorems file(s) must have
#         a `#print axioms` entry in the *AxiomAudit.lean and vice versa
#         (compared as fully-qualified names, so a `#print` under the
#         wrong namespace fails), and the captured audit must report
#         exactly that many theorems.
#   leg3  Oracle DRT: `lake build oracle`, then the Rust differential
#         test in required-oracle mode. The test itself pins the goldens
#         (EXPECTED_VECTORS, sequential ids, byte-stability of a fresh
#         re-emission, >=95% branch coverage).
#   leg4  Cooldown trace DRT: `lake build oracle`, then `lake exe oracle
#         trace` byte-compared against `goldens/cd.jsonl`, then the Rust
#         trace differential test in required-oracle mode. The test
#         itself pins the goldens (EXPECTED_STEPS, per-step verdict +
#         full machine-state diff, byte-stability of a fresh `trace`
#         re-emission over pipes, fixture cross-checks, non-empty EXC
#         pin hit lists).
#   leg5  Timer trace DRT: `lake build oracle`, then `lake exe oracle
#         timer-trace` byte-compared against `goldens/tmr.jsonl`, then
#         the Rust timer trace differential test in required-oracle
#         mode. The test itself pins the goldens (EXPECTED_STEPS,
#         per-step full machine-state diff, byte-stability of a fresh
#         `timer-trace` re-emission over pipes, non-empty EXC-TMR pin
#         hit lists).
#   leg6  Combat trace DRT: `lake build oracle`, then `lake exe oracle
#         combat` byte-compared against `goldens/combat.jsonl`, then
#         the Rust combat vector differential test in required-oracle
#         mode. The test itself pins the goldens (EXPECTED_VECTORS,
#         per-vector verdict diff, byte-stability of a fresh `combat`
#         re-emission over pipes, fixture cross-checks, non-empty pin
#         hit lists).
#   leg7  Aura-stack trace DRT: `lake build oracle`, then `lake exe
#         oracle aura-stack` byte-compared against
#         `goldens/aura_stack.jsonl`, then the Rust aura stacking
#         trace differential tests in required-oracle mode. The tests
#         themselves pin the goldens (EXPECTED_STEPS, per-step
#         verdict + full holder-list diff, byte-stability of a fresh
#         `aura-stack` re-emission over pipes, fixture cross-checks,
#         non-empty pin hit lists).
#   leg8  Loot trace DRT: `lake build oracle`, then `lake exe oracle
#         loot` byte-compared against `goldens/loot.jsonl`, then the
#         Rust loot trace differential tests in required-oracle mode.
#         The tests themselves pin the goldens (EXPECTED_TRACES,
#         EXPECTED_STEPS, per-step verdict + full projection diff,
#         byte-stability of a fresh `loot` re-emission over pipes,
#         non-empty pin hit lists).
#   leg9  SRP vector DRT: `lake build oracle`, then `lake exe oracle
#         srp` byte-compared against `goldens/srp.jsonl`, then the
#         Rust SRP vector differential tests (protocol + mangosd) in
#         required-oracle mode. The tests themselves pin the goldens
#         (EXPECTED_VECTORS, per-vector verdict diff, byte-stability
#         of a fresh `srp` re-emission over pipes, non-empty pin hit
#         lists).
#   leg10 Opcode table DRT: `lake build oracle`, then `lake exe oracle
#         opcode` byte-compared against `goldens/opcode.jsonl`, then
#         the Rust opcode table differential test in required-oracle
#         mode. The test itself pins the goldens (EXPECTED_VECTORS,
#         per-vector row/admission/verdict diff, byte-stability of a
#         fresh `opcode` re-emission over pipes, non-empty pin hit
#         lists).
#   leg11 Threat trace DRT: `lake build oracle`, then `lake exe oracle
#         threat` byte-compared against `goldens/threat.jsonl`, then
#         the Rust threat trace differential tests (crate + live) in
#         required-oracle mode. The tests themselves pin the goldens
#         (EXPECTED_CRATE_STEPS / EXPECTED_LIVE_STEPS,
#         EXPECTED_TOTAL_LINES, per-step verdict + full manager-list
#         diff, byte-stability of a fresh `threat` re-emission over
#         pipes, non-empty pin hit lists).
#   leg12 Gate trace DRT: `lake build oracle`, then `lake exe oracle
#         gate` byte-compared against `goldens/gate.jsonl`, then the
#         Rust gate trace differential test in required-oracle mode.
#         The test itself pins the goldens (EXPECTED_STEPS, per-step
#         verdict + projection diff, byte-stability of a fresh `gate`
#         re-emission over pipes, non-empty pin hit lists).
#   leg13 Honor vector DRT: `lake build oracle`, then `lake exe oracle
#         honor` byte-compared against `goldens/honor.jsonl`, then the
#         Rust honor vector differential tests (map + DB) in
#         required-oracle mode. The tests themselves pin the goldens
#         (EXPECTED_MAP_VECTORS / EXPECTED_DB_VECTORS /
#         EXPECTED_TOTAL_VECTORS, per-vector verdict diff,
#         byte-stability of a fresh `honor` re-emission over pipes,
#         non-empty pin hit lists).
#   leg14 Coeff vector DRT: `lake build oracle`, then `lake exe oracle
#         coeff` byte-compared against `goldens/coeff.jsonl`, then the
#         Rust coeff vector differential tests (spells + map) in
#         required-oracle mode. The tests themselves pin the goldens
#         (EXPECTED_SPELLS_VECTORS / EXPECTED_VECTORS (map) /
#         EXPECTED_TOTAL_VECTORS, per-vector verdict diff,
#         byte-stability of a fresh `coeff` re-emission over pipes,
#         non-empty pin hit lists).
#   leg15 Derived vector DRT: `lake build oracle`, then `lake exe oracle
#         derived` byte-compared against `goldens/derived.jsonl`, then
#         the Rust derived vector differential tests (spells + map)
#         in required-oracle mode. The tests themselves pin the
#         goldens (EXPECTED_SPELLS_VECTORS /
#         EXPECTED_MAP_VECTORS / EXPECTED_TOTAL_VECTORS,
#         per-vector verdict diff, byte-stability of a fresh
#         `derived` re-emission over pipes, non-empty pin hit
#         lists).
#   leg16 Regen mixed DRT: `lake build oracle`, then `lake exe oracle
#         regen` byte-compared against `goldens/regen.jsonl`, then
#         the Rust regen mixed differential test in required-oracle
#         mode. The test itself pins the goldens (EXPECTED_TOTAL /
#         EXPECTED_PER_FN, sequential ids, per-step full
#         machine-state diff, byte-stability of a fresh `regen`
#         re-emission over pipes, non-empty pin hit lists).
#
# Residual-warning disposition (leg 2): `lake build` currently emits
# pre-existing scaffold warnings — the Mathlib module-system note and the
# copyright-header linter on XpTheorems.lean / XpAxiomAudit.lean /
# CooldownTheorems.lean / CooldownAxiomAudit.lean / TimerTheorems.lean /
# SwingTheorems.lean / CastTheorems.lean / AuraTheorems.lean /
# TimerAxiomAudit.lean / CombatTheorems.lean / CombatAxiomAudit.lean /
# RemovalFunnelTheorems.lean / AuraStackAxiomAudit.lean /
# LootTheorems.lean / LootAxiomAudit.lean /
# SrpTheorems.lean / SrpAxiomAudit.lean /
# OpcodeTheorems.lean / OpcodeAxiomAudit.lean /
# ThreatTheorems.lean / ThreatAxiomAudit.lean /
# ExecuteGateTheorems.lean / ExecuteGateAxiomAudit.lean /
# HonorTheorems.lean / HonorAxiomAudit.lean /
# CoeffTheorems.lean / CoeffAxiomAudit.lean /
# DerivedTheorems.lean / DerivedAxiomAudit.lean /
# RegenTheorems.lean / RegenAxiomAudit.lean /
# EquipTheorems.lean / EquipAxiomAudit.lean /
# AnticheatTheorems.lean / AnticheatAxiomAudit.lean /
# AggroTheorems.lean / AggroAxiomAudit.lean.
# They are pinned below:
# any warning outside the pin fails the gate, and a pinned warning that
# stops appearing also fails (stale pin — fix the script in the same diff
# that fixes the warning).
#
# Wired into repo CI: .github/workflows/ci.yml runs this script as the `lean`
# job on every PR and main push, and .githooks/pre-commit runs it for
# Lean-affecting staged paths.
#
# Usage: lean/ci.sh [leg1|leg2|leg3|leg4|leg5|leg6|leg7|leg8|leg9|leg10|leg11|leg12|leg13|leg14|leg15|leg16|all]   (default: all)
set -euo pipefail

LEAN_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(dirname "$LEAN_DIR")"

log_of() { mktemp -t lean-gate-"$1"-XXXXXX.log; }

fail() { echo "GATE FAIL ($1): $2"; echo "--- log tail ($3):"; tail -30 "$3"; exit 1; }
pass() { echo "GATE PASS ($1): $2"; }

# In the `all` path the oracle is built once up front (run_all) and
# LEAN_GATE_PREBUILT=1 tells each DRT leg to skip its own rebuild; a
# single-leg invocation still builds exactly as before. Failure
# semantics are unchanged: a broken oracle build fails the gate, at
# the hoist instead of inside the first DRT leg.
build_oracle() {
    if [ -n "${LEAN_GATE_PREBUILT:-}" ]; then return 0; fi
    (cd "$LEAN_DIR" && lake build oracle >"$1" 2>&1)
}

# Run leg functions concurrently (bounded by $1; override the bound
# with LEAN_GATE_JOBS), then replay each leg's captured output in the
# order given so the transcript matches a sequential run. fail()
# inside a leg exits only its subshell; statuses are collected and
# the gate exits 1 if any leg failed. Pooled legs share no writable
# state: logs and fresh emissions are per-leg mktemp files, goldens
# are only read, and cargo serializes any residual compilation on
# its target lock. Each function receives its leg tag as $1 (the DRT
# legs ignore it; run_audit uses it as the seam tag).
run_pool() {
    local maxjobs="$1"; shift
    local dir; dir="$(mktemp -d -t lean-gate-pool-XXXXXX)"
    local legs=() pids=() spec leg fn p running i rc failed=0
    for spec in "$@"; do
        leg="${spec%%:*}"; fn="${spec#*:}"
        while :; do
            running=0
            for p in ${pids[@]+"${pids[@]}"}; do
                if kill -0 "$p" 2>/dev/null; then running=$((running + 1)); fi
            done
            if [ "$running" -lt "$maxjobs" ]; then break; fi
            sleep 1
        done
        ( "$fn" "$leg" ) >"$dir/$leg.out" 2>&1 &
        legs+=("$leg"); pids+=("$!")
    done
    i=0
    while [ "$i" -lt "${#legs[@]}" ]; do
        rc=0
        wait "${pids[$i]}" || rc=$?
        echo "$rc" >"$dir/${legs[$i]}.rc"
        i=$((i + 1))
    done
    for leg in "${legs[@]}"; do
        cat "$dir/$leg.out"
        if [ "$(cat "$dir/$leg.rc")" -ne 0 ]; then failed=1; fi
    done
    rm -rf "$dir"
    if [ "$failed" -ne 0 ]; then exit 1; fi
}

# Hash of everything that can change this gate's outcome: HEAD, the
# tracked diff under lean/ and vmangos-rs/, and untracked files there.
# Printed by `stamp-hash`; stamped on full success so the pre-commit
# hook can skip re-running this exact gate on a bit-identical tree.
gate_input_hash() {
    (cd "$ROOT" && {
        git rev-parse HEAD
        git diff HEAD -- lean vmangos-rs
        git ls-files --others --exclude-standard -- lean vmangos-rs \
            | while IFS= read -r f; do
                [ -f "$f" ] && shasum -a 256 "$f"
            done
    } 2>/dev/null | shasum -a 256 | awk '{print $1}')
}

write_gate_stamp() {
    local gd h
    gd="$(cd "$ROOT" && git rev-parse --git-dir 2>/dev/null)" || gd=""
    h="$(gate_input_hash)"
    [ -n "$gd" ] && [ -n "$h" ] || return 0
    case "$gd" in /*) ;; *) gd="$ROOT/$gd" ;; esac
    printf '%s %s\n' "$h" "$(date +%s)" >"$gd/lean-gate.stamp" || true
}

# Full gate: leg1 and leg2 stay sequential (leg2's warning pin reads
# its own build log), then one hoisted oracle build feeds the pooled
# DRT legs. The checks are exactly the sequential ones.
run_all() {
    leg1_sorry_grep
    leg2_axiom_audit
    local warmlog; warmlog="$(log_of oracle-build)"
    (cd "$LEAN_DIR" && lake build oracle >"$warmlog" 2>&1) \
        || fail leg3 "'lake build oracle' failed" "$warmlog"
    LEAN_GATE_PREBUILT=1
    run_pool "${LEAN_GATE_JOBS:-4}" \
        leg3:leg3_oracle_drt leg4:leg4_trace_drt \
        leg5:leg5_timer_trace_drt leg6:leg6_combat_trace_drt \
        leg7:leg7_aura_stack_trace_drt leg8:leg8_loot_trace_drt \
        leg9:leg9_srp_vector_drt leg10:leg10_opcode_table_drt \
        leg11:leg11_threat_trace_drt leg12:leg12_gate_trace_drt \
        leg13:leg13_honor_vector_drt leg14:leg14_coeff_vector_drt \
        leg15:leg15_derived_vector_drt leg16:leg16_regen_mixed_drt
    write_gate_stamp
}

leg1_sorry_grep() {
    local log; log="$(log_of leg1)"
    # Project .lean files only; prune the vendored .lake tree.
    files=()
    while IFS= read -r f; do files+=("$f"); done < <(find "$LEAN_DIR" -path "$LEAN_DIR/.lake" -prune -o -type f -name '*.lean' -print | sort)
    [ "${#files[@]}" -gt 0 ] || { echo "no .lean files found" >"$log"; fail leg1 "no .lean files found" "$log"; }
    {
        echo "scanned ${#files[@]} files:"
        printf '%s\n' "${files[@]}"
    } >"$log"
    local hits decls
    hits="$(grep -rnw -E 'sorry|admit|native_decide' "${files[@]}" || true)"
    decls="$(grep -rnE '^[[:space:]]*axiom[[:space:]]' "${files[@]}" || true)"
    if [ -n "$hits" ] || [ -n "$decls" ]; then
        { echo "$hits"; echo "$decls"; } >>"$log"
        fail leg1 "cheating-marker grep hit" "$log"
    fi
    pass leg1 "no sorry/admit/native_decide/axiom in ${#files[@]} project .lean files"
}

# Audit one audit file over one or more theorems files; appends one result
# line "$tag audited=<n> thms=<m>" to $3. Fails the gate (never returns) on
# any mismatch. Shared build log is $4 (warning-pin context on failure).
# Remaining args are one or more "thms_rel:ns" pairs: every theorem/lemma
# at line start in each theorems file must have a `#print axioms ns.name`
# entry in the audit file and vice versa, compared as fully-qualified
# names (so a `#print` under the wrong namespace fails). Multi-pair units
# (the timer seam: five theorems files sharing one audit file across four
# namespaces) elaborate the audit file once and check the union; a
# single-pair unit behaves exactly as before.
audit_one() {
    local tag="$1" audit_rel="$2" results="$3" log="$4"; shift 4
    [ "$#" -ge 1 ] || fail leg2 "$tag: no theorems files given" "$log"
    local audit; audit="$(log_of leg2-audit-"$tag")"
    (cd "$LEAN_DIR" && lake env lean "$audit_rel" >"$audit" 2>&1) \
        || fail leg2 "'lake env lean' on $audit_rel failed" "$audit"

    # Join pretty-printer continuation lines (leading whitespace) so each
    # `#print axioms` entry parses as one line. Fail-closed: joining only
    # merges indented continuations into the preceding entry; it neither
    # drops nor reorders entries, and a mid-token break would produce a
    # fragment outside the allowlist and fail below.
    local joined; joined="$(log_of leg2-joined-"$tag")"
    awk '/^[ \t]/{ sub(/^[ \t]+/, " "); printf "%s", $0; next }
         { if (started) printf "\n"; printf "%s", $0; started=1 }
         END { if (started) printf "\n" }' "$audit" >"$joined"

    # --- completeness: theorem set == audited set, both == reported count ---
    local thms=0 prints
    prints="$(grep -c '^#print axioms ' "$LEAN_DIR/$audit_rel" || true)"
    local thm_names audit_names
    thm_names="$(log_of leg2-thms-"$tag")"; audit_names="$(log_of leg2-names-"$tag")"
    : >"$thm_names"; : >"$audit_names"
    local pair thms_rel ns count seen_ns=""
    for pair in "$@"; do
        thms_rel="${pair%%:*}"; ns="${pair#*:}"
        count="$(grep -cE '^(theorem|lemma) ' "$LEAN_DIR/$thms_rel" || true)"
        thms=$((thms + ${count:-0}))
        grep -oE '^(theorem|lemma) [A-Za-z0-9_]+' "$LEAN_DIR/$thms_rel" \
            | awk -v ns="$ns" '{print ns "." $2}' >>"$thm_names" || true
        # Audit-side extraction is per namespace, not per file: pairs
        # sharing a namespace (Timer.lean + TimerTheorems.lean) must not
        # double-list its `#print` entries.
        case " $seen_ns " in
            *" $ns "*) ;;
            *)
                grep -oE "#print axioms $ns\\.[A-Za-z0-9_]+" "$LEAN_DIR/$audit_rel" \
                    | sed 's/#print axioms //' >>"$audit_names" || true
                seen_ns="$seen_ns $ns" ;;
        esac
    done
    sort -o "$thm_names" "$thm_names"
    sort -o "$audit_names" "$audit_names"
    if ! diff -u "$thm_names" "$audit_names" >>"$log" 2>&1; then
        fail leg2 "$tag: theorem set != audited set" "$log"
    fi

    # --- allowlist: only propext / Classical.choice / Quot.sound ---
    local parsed
    parsed="$(awk '
        /does not depend on any axioms/ { count++; next }
        /depends on axioms: \[/ {
            count++;
            line = $0
            sub(/.*depends on axioms: \[/, "", line)
            sub(/\].*/, "", line)
            n = split(line, parts, /, */)
            for (i = 1; i <= n; i++)
                if (parts[i] != "propext" && parts[i] != "Classical.choice" && parts[i] != "Quot.sound")
                    print "FORBIDDEN AXIOM: " parts[i] " <= " $0
            next
        }
        END { print "audited=" count+0 }
    ' "$joined")"
    echo "[$tag] $parsed" | tr '\n' ';' >>"$log"; echo >>"$log"
    echo "$parsed" | grep -q 'FORBIDDEN AXIOM' && fail leg2 "$tag: forbidden axiom in audit" "$log"
    local audited; audited="$(echo "$parsed" | sed -n 's/^audited=//p')"
    if [ "$audited" != "$prints" ] || [ "$prints" != "$thms" ]; then
        echo "[$tag] count mismatch: theorems=$thms prints=$prints audited=$audited" >>"$log"
        fail leg2 "$tag: audit count mismatch" "$log"
    fi
    echo "$tag audited=$audited thms=$thms" >>"$results"
    echo "leg2 ($tag): $audited/$thms audited, axioms clean"
}

# Dispatcher for the pooled leg2 audits: replicates each seam's
# audit_one call with per-tag result/log files under $AUDIT_DIR (set
# by leg2_axiom_audit). The tag log is seeded with the leg2 build log
# so a failure tail keeps the same warning-pin context as the
# sequential run.
run_audit() {
    local tag="$1"
    local r="$AUDIT_DIR/$tag.results" l="$AUDIT_DIR/$tag.log"
    cp "$AUDIT_SEED" "$l"
    : >"$r"
    case "$tag" in
        Xp) audit_one Xp AzerothSpec/XpAxiomAudit.lean "$r" "$l" \
                AzerothSpec/XpTheorems.lean:AzerothSpec.Xp ;;
        Cooldown) audit_one Cooldown AzerothSpec/CooldownAxiomAudit.lean "$r" "$l" \
                AzerothSpec/CooldownTheorems.lean:AzerothSpec.Cooldown ;;
        Timer) audit_one Timer AzerothSpec/TimerAxiomAudit.lean "$r" "$l" \
                AzerothSpec/Timer.lean:AzerothSpec.Timer \
                AzerothSpec/TimerTheorems.lean:AzerothSpec.Timer \
                AzerothSpec/SwingTheorems.lean:AzerothSpec.Swing \
                AzerothSpec/CastTheorems.lean:AzerothSpec.Cast \
                AzerothSpec/AuraTheorems.lean:AzerothSpec.Aura ;;
        Combat) audit_one Combat AzerothSpec/CombatAxiomAudit.lean "$r" "$l" \
                AzerothSpec/CombatTheorems.lean:AzerothSpec.Combat ;;
        AuraStack) audit_one AuraStack AzerothSpec/AuraStackAxiomAudit.lean "$r" "$l" \
                AzerothSpec/StackGateTheorems.lean:AzerothSpec.StackGate \
                AzerothSpec/RemovalFunnelTheorems.lean:AzerothSpec.RemovalFunnel ;;
        Loot) audit_one Loot AzerothSpec/LootAxiomAudit.lean "$r" "$l" \
                AzerothSpec/LootTheorems.lean:AzerothSpec.Loot ;;
        Srp) audit_one Srp AzerothSpec/SrpAxiomAudit.lean "$r" "$l" \
                AzerothSpec/SrpTheorems.lean:AzerothSpec.Srp ;;
        Opcode) audit_one Opcode AzerothSpec/OpcodeAxiomAudit.lean "$r" "$l" \
                AzerothSpec/OpcodeTheorems.lean:AzerothSpec.Opcode ;;
        Threat) audit_one Threat AzerothSpec/ThreatAxiomAudit.lean "$r" "$l" \
                AzerothSpec/ThreatTheorems.lean:AzerothSpec.Threat ;;
        ExecuteGate) audit_one ExecuteGate AzerothSpec/ExecuteGateAxiomAudit.lean "$r" "$l" \
                AzerothSpec/ExecuteGateTheorems.lean:AzerothSpec.ExecuteGate ;;
        Gate) audit_one Gate AzerothSpec/GateAxiomAudit.lean "$r" "$l" \
                AzerothSpec/GateTheorems.lean:AzerothSpec.Gate ;;
        Honor) audit_one Honor AzerothSpec/HonorAxiomAudit.lean "$r" "$l" \
                AzerothSpec/HonorTheorems.lean:AzerothSpec.Honor ;;
        Coeff) audit_one Coeff AzerothSpec/CoeffAxiomAudit.lean "$r" "$l" \
                AzerothSpec/CoeffTheorems.lean:AzerothSpec.Coeff ;;
        Derived) audit_one Derived AzerothSpec/DerivedAxiomAudit.lean "$r" "$l" \
                AzerothSpec/DerivedTheorems.lean:AzerothSpec.Derived ;;
        Regen) audit_one Regen AzerothSpec/RegenAxiomAudit.lean "$r" "$l" \
                AzerothSpec/RegenTheorems.lean:AzerothSpec.Regen ;;
        Equip) audit_one Equip AzerothSpec/EquipAxiomAudit.lean "$r" "$l" \
                AzerothSpec/EquipTheorems.lean:AzerothSpec.Equip ;;
        Anticheat) audit_one Anticheat AzerothSpec/AnticheatAxiomAudit.lean "$r" "$l" \
                AzerothSpec/AnticheatTheorems.lean:AzerothSpec.Anticheat ;;
        Aggro) audit_one Aggro AzerothSpec/AggroAxiomAudit.lean "$r" "$l" \
                AzerothSpec/AggroTheorems.lean:AzerothSpec.Aggro ;;
        *) fail leg2 "unknown audit tag: $tag" "$l" ;;
    esac
}

leg2_axiom_audit() {
    local log results; log="$(log_of leg2-build)"; results="$(log_of leg2-results)"
    (cd "$LEAN_DIR" && lake build >"$log" 2>&1) \
        || fail leg2 "'lake build' failed" "$log"

    # --- residual-warning pin (fail-closed both directions) ---
    local pin_alt='Mathlib\.Tactic.*module system|XpTheorems\.lean:1:1:|XpAxiomAudit\.lean:1:1:|CooldownTheorems\.lean:1:1:|CooldownAxiomAudit\.lean:1:1:|TimerTheorems\.lean:1:1:|SwingTheorems\.lean:1:1:|CastTheorems\.lean:1:1:|AuraTheorems\.lean:1:1:|TimerAxiomAudit\.lean:1:1:|CombatTheorems\.lean:1:1:|CombatAxiomAudit\.lean:1:1:|RemovalFunnelTheorems\.lean:1:1:|AuraStackAxiomAudit\.lean:1:1:|LootTheorems\.lean:1:1:|LootAxiomAudit\.lean:1:1:|SrpTheorems\.lean:1:1:|SrpAxiomAudit\.lean:1:1:|OpcodeTheorems\.lean:1:1:|OpcodeAxiomAudit\.lean:1:1:|ThreatTheorems\.lean:1:1:|ThreatAxiomAudit\.lean:1:1:|ExecuteGateTheorems\.lean:1:1:|ExecuteGateAxiomAudit\.lean:1:1:|GateTheorems\.lean:1:1:|GateAxiomAudit\.lean:1:1:|HonorTheorems\.lean:1:1:|HonorAxiomAudit\.lean:1:1:|CoeffTheorems\.lean:1:1:|CoeffAxiomAudit\.lean:1:1:|DerivedTheorems\.lean:1:1:|DerivedAxiomAudit\.lean:1:1:|RegenTheorems\.lean:1:1:|RegenAxiomAudit\.lean:1:1:|EquipTheorems\.lean:1:1:|EquipAxiomAudit\.lean:1:1:|AnticheatTheorems\.lean:1:1:|AnticheatAxiomAudit\.lean:1:1:|AggroTheorems\.lean:1:1:|AggroAxiomAudit\.lean:1:1:'
    local warnlog; warnlog="$(log_of leg2-warnings)"
    grep '^warning:' "$log" | sort -u >"$warnlog" || true
    local pins=( 'Mathlib\.Tactic.*module system' 'XpTheorems\.lean:1:1:' 'XpAxiomAudit\.lean:1:1:' 'CooldownTheorems\.lean:1:1:' 'CooldownAxiomAudit\.lean:1:1:' 'TimerTheorems\.lean:1:1:' 'SwingTheorems\.lean:1:1:' 'CastTheorems\.lean:1:1:' 'AuraTheorems\.lean:1:1:' 'TimerAxiomAudit\.lean:1:1:' 'CombatTheorems\.lean:1:1:' 'CombatAxiomAudit\.lean:1:1:' 'RemovalFunnelTheorems\.lean:1:1:' 'AuraStackAxiomAudit\.lean:1:1:' 'LootTheorems\.lean:1:1:' 'LootAxiomAudit\.lean:1:1:' 'SrpTheorems\.lean:1:1:' 'SrpAxiomAudit\.lean:1:1:' 'OpcodeTheorems\.lean:1:1:' 'OpcodeAxiomAudit\.lean:1:1:' 'ThreatTheorems\.lean:1:1:' 'ThreatAxiomAudit\.lean:1:1:' 'ExecuteGateTheorems\.lean:1:1:' 'ExecuteGateAxiomAudit\.lean:1:1:' 'GateTheorems\.lean:1:1:' 'GateAxiomAudit\.lean:1:1:' 'HonorTheorems\.lean:1:1:' 'HonorAxiomAudit\.lean:1:1:' 'CoeffTheorems\.lean:1:1:' 'CoeffAxiomAudit\.lean:1:1:' 'DerivedTheorems\.lean:1:1:' 'DerivedAxiomAudit\.lean:1:1:' 'RegenTheorems\.lean:1:1:' 'RegenAxiomAudit\.lean:1:1:' 'EquipTheorems\.lean:1:1:' 'EquipAxiomAudit\.lean:1:1:' 'AnticheatTheorems\.lean:1:1:' 'AnticheatAxiomAudit\.lean:1:1:' 'AggroTheorems\.lean:1:1:' 'AggroAxiomAudit\.lean:1:1:' )
    local pin unmatched=0
    for pin in "${pins[@]}"; do
        grep -qE "$pin" "$warnlog" \
            || { echo "stale pin (no longer emitted, update gate): $pin" >>"$log"; unmatched=1; }
    done
    local total matched
    total="$(wc -l <"$warnlog" | tr -d ' ')"
    matched="$(grep -E "$pin_alt" "$warnlog" | wc -l | tr -d ' ')"
    if [ "$total" != "$matched" ]; then
        echo "unpinned warnings present:" >>"$log"
        grep -vE "$pin_alt" "$warnlog" >>"$log"
        unmatched=1
    fi
    [ "$unmatched" -eq 0 ] || fail leg2 "warning pin mismatch" "$log"

    # --- per-model audits (each fail-closed; see audit_one) ---
    # The 18 audits are independent `lake env lean` elaborations, so
    # they run concurrently (run_audit replicates each call with
    # per-tag files); results are concatenated in the fixed seam
    # order below, keeping the summary deterministic.
    AUDIT_DIR="$(mktemp -d -t lean-gate-audit-XXXXXX)"
    AUDIT_SEED="$log"
    local audit_tags=(Xp Cooldown Timer Combat AuraStack Loot Srp Opcode \
        Threat ExecuteGate Gate Honor Coeff Derived Regen Equip Anticheat Aggro)
    local specs=() t
    for t in "${audit_tags[@]}"; do specs+=("$t:run_audit"); done
    run_pool "${LEAN_GATE_JOBS:-4}" "${specs[@]}"
    for t in "${audit_tags[@]}"; do cat "$AUDIT_DIR/$t.results" >>"$results"; done
    rm -rf "$AUDIT_DIR"
    local summary
    summary="$(tr '\n' ';' <"$results")"
    pass leg2 "$summary axioms ⊆ {propext, Classical.choice, Quot.sound}"
}

leg3_oracle_drt() {
    local log; log="$(log_of leg3)"
    build_oracle "$log" \
        || fail leg3 "'lake build oracle' failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --test xp_lean_oracle >>"$log" 2>&1) \
        || fail leg3 "oracle DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg3 "oracle DRT green (${summary:-see log})"
}

leg4_trace_drt() {
    local log; log="$(log_of leg4)"
    build_oracle "$log" \
        || fail leg4 "'lake build oracle' failed" "$log"
    # Oracle trace mode byte-stability vs the checked-in goldens (the Rust
    # test re-checks this exe-over-pipes; this step pins trace mode directly).
    local fresh; fresh="$(log_of leg4-trace)"
    (cd "$LEAN_DIR" && lake exe oracle trace >"$fresh" 2>>"$log") \
        || fail leg4 "'lake exe oracle trace' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/cd.jsonl"; then
        echo "trace emission differs from goldens/cd.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/cd.jsonl" | head -20 >>"$log" || true
        fail leg4 "oracle trace emission differs from goldens/cd.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib cooldown_trace >>"$log" 2>&1) \
        || fail leg4 "cooldown trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg4 "cooldown trace DRT green (${summary:-see log})"
}

leg5_timer_trace_drt() {
    local log; log="$(log_of leg5)"
    build_oracle "$log" \
        || fail leg5 "'lake build oracle' failed" "$log"
    # Oracle timer-trace mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg5-trace)"
    (cd "$LEAN_DIR" && lake exe oracle timer-trace >"$fresh" 2>>"$log") \
        || fail leg5 "'lake exe oracle timer-trace' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/tmr.jsonl"; then
        echo "timer-trace emission differs from goldens/tmr.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/tmr.jsonl" | head -20 >>"$log" || true
        fail leg5 "oracle timer-trace emission differs from goldens/tmr.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib timer_trace >>"$log" 2>&1) \
        || fail leg5 "timer trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg5 "timer trace DRT green (${summary:-see log})"
}

leg6_combat_trace_drt() {
    local log; log="$(log_of leg6)"
    build_oracle "$log" \
        || fail leg6 "'lake build oracle' failed" "$log"
    # Oracle combat mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg6-trace)"
    (cd "$LEAN_DIR" && lake exe oracle combat >"$fresh" 2>>"$log") \
        || fail leg6 "'lake exe oracle combat' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/combat.jsonl"; then
        echo "combat emission differs from goldens/combat.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/combat.jsonl" | head -20 >>"$log" || true
        fail leg6 "oracle combat emission differs from goldens/combat.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib combat_oracle >>"$log" 2>&1) \
        || fail leg6 "combat trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg6 "combat trace DRT green (${summary:-see log})"
}

leg7_aura_stack_trace_drt() {
    local log; log="$(log_of leg7)"
    build_oracle "$log" \
        || fail leg7 "'lake build oracle' failed" "$log"
    # Oracle aura-stack mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg7-trace)"
    (cd "$LEAN_DIR" && lake exe oracle aura-stack >"$fresh" 2>>"$log") \
        || fail leg7 "'lake exe oracle aura-stack' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/aura_stack.jsonl"; then
        echo "aura-stack emission differs from goldens/aura_stack.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/aura_stack.jsonl" | head -20 >>"$log" || true
        fail leg7 "oracle aura-stack emission differs from goldens/aura_stack.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib aura_stacking >>"$log" 2>&1) \
        || fail leg7 "aura-stack trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg7 "aura-stack trace DRT green (${summary:-see log})"
}

leg8_loot_trace_drt() {
    local log; log="$(log_of leg8)"
    build_oracle "$log" \
        || fail leg8 "'lake build oracle' failed" "$log"
    # Oracle loot mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg8-trace)"
    (cd "$LEAN_DIR" && lake exe oracle loot >"$fresh" 2>>"$log") \
        || fail leg8 "'lake exe oracle loot' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/loot.jsonl"; then
        echo "loot emission differs from goldens/loot.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/loot.jsonl" | head -20 >>"$log" || true
        fail leg8 "oracle loot emission differs from goldens/loot.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib loot_trace >>"$log" 2>&1) \
        || fail leg8 "loot trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg8 "loot trace DRT green (${summary:-see log})"
}

leg9_srp_vector_drt() {
    local log; log="$(log_of leg9)"
    build_oracle "$log" \
        || fail leg9 "'lake build oracle' failed" "$log"
    # Oracle srp mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg9-vectors)"
    (cd "$LEAN_DIR" && lake exe oracle srp >"$fresh" 2>>"$log") \
        || fail leg9 "'lake exe oracle srp' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/srp.jsonl"; then
        echo "srp emission differs from goldens/srp.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/srp.jsonl" | head -20 >>"$log" || true
        fail leg9 "oracle srp emission differs from goldens/srp.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-protocol --test srp_lean_oracle >>"$log" 2>&1) \
        || fail leg9 "SRP protocol vector DRT failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangosd --test srp_ra_lean_oracle >>"$log" 2>&1) \
        || fail leg9 "SRP RA vector DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg9 "SRP vector DRT green (${summary:-see log})"
}

leg10_opcode_table_drt() {
    local log; log="$(log_of leg10)"
    build_oracle "$log" \
        || fail leg10 "'lake build oracle' failed" "$log"
    # Oracle opcode mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg10-vectors)"
    (cd "$LEAN_DIR" && lake exe oracle opcode >"$fresh" 2>>"$log") \
        || fail leg10 "'lake exe oracle opcode' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/opcode.jsonl"; then
        echo "opcode emission differs from goldens/opcode.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/opcode.jsonl" | head -20 >>"$log" || true
        fail leg10 "oracle opcode emission differs from goldens/opcode.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangosd --lib opcode_table >>"$log" 2>&1) \
        || fail leg10 "opcode table DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg10 "opcode table DRT green (${summary:-see log})"
}

leg11_threat_trace_drt() {
    local log; log="$(log_of leg11)"
    build_oracle "$log" \
        || fail leg11 "'lake build oracle' failed" "$log"
    # Oracle threat mode byte-stability vs the checked-in goldens (the
    # Rust tests re-check this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg11-trace)"
    (cd "$LEAN_DIR" && lake exe oracle threat >"$fresh" 2>>"$log") \
        || fail leg11 "'lake exe oracle threat' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/threat.jsonl"; then
        echo "threat emission differs from goldens/threat.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/threat.jsonl" | head -20 >>"$log" || true
        fail leg11 "oracle threat emission differs from goldens/threat.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-threat --test threat_lean_oracle >>"$log" 2>&1) \
        || fail leg11 "threat crate trace DRT failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib threat_trace >>"$log" 2>&1) \
        || fail leg11 "threat live trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg11 "threat trace DRT green (${summary:-see log})"
}

leg12_gate_trace_drt() {
    local log; log="$(log_of leg12)"
    build_oracle "$log" \
        || fail leg12 "'lake build oracle' failed" "$log"
    # Oracle gate mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg12-trace)"
    (cd "$LEAN_DIR" && lake exe oracle gate >"$fresh" 2>>"$log") \
        || fail leg12 "'lake exe oracle gate' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/gate.jsonl"; then
        echo "gate emission differs from goldens/gate.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/gate.jsonl" | head -20 >>"$log" || true
        fail leg12 "oracle gate emission differs from goldens/gate.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib gate_trace >>"$log" 2>&1) \
        || fail leg12 "gate trace DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg12 "gate trace DRT green (${summary:-see log})"
}

leg13_honor_vector_drt() {
    local log; log="$(log_of leg13)"
    build_oracle "$log" \
        || fail leg13 "'lake build oracle' failed" "$log"
    # Oracle honor mode byte-stability vs the checked-in goldens (the
    # Rust tests re-check this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg13-vectors)"
    (cd "$LEAN_DIR" && lake exe oracle honor >"$fresh" 2>>"$log") \
        || fail leg13 "'lake exe oracle honor' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/honor.jsonl"; then
        echo "honor emission differs from goldens/honor.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/honor.jsonl" | head -20 >>"$log" || true
        fail leg13 "oracle honor emission differs from goldens/honor.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --test honor_lean_oracle >>"$log" 2>&1) \
        || fail leg13 "honor map vector DRT failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-db --lib honor_oracle >>"$log" 2>&1) \
        || fail leg13 "honor DB vector DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg13 "honor vector DRT green (${summary:-see log})"
}

leg14_coeff_vector_drt() {
    local log; log="$(log_of leg14)"
    build_oracle "$log" \
        || fail leg14 "'lake build oracle' failed" "$log"
    # Oracle coeff mode byte-stability vs the checked-in goldens (the
    # Rust tests re-check this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg14-vectors)"
    (cd "$LEAN_DIR" && lake exe oracle coeff >"$fresh" 2>>"$log") \
        || fail leg14 "'lake exe oracle coeff' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/coeff.jsonl"; then
        echo "coeff emission differs from goldens/coeff.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/coeff.jsonl" | head -20 >>"$log" || true
        fail leg14 "oracle coeff emission differs from goldens/coeff.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-spells --test coeff_lean_oracle >>"$log" 2>&1) \
        || fail leg14 "coeff spells vector DRT failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib coeff_oracle >>"$log" 2>&1) \
        || fail leg14 "coeff map vector DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg14 "coeff vector DRT green (${summary:-see log})"
}

leg15_derived_vector_drt() {
    local log; log="$(log_of leg15)"
    build_oracle "$log" \
        || fail leg15 "'lake build oracle' failed" "$log"
    # Oracle derived mode byte-stability vs the checked-in goldens (the
    # Rust tests re-check this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg15-vectors)"
    (cd "$LEAN_DIR" && lake exe oracle derived >"$fresh" 2>>"$log") \
        || fail leg15 "'lake exe oracle derived' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/derived.jsonl"; then
        echo "derived emission differs from goldens/derived.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/derived.jsonl" | head -20 >>"$log" || true
        fail leg15 "oracle derived emission differs from goldens/derived.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-spells --test derived_lean_oracle >>"$log" 2>&1) \
        || fail leg15 "derived spells vector DRT failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib derived_oracle >>"$log" 2>&1) \
        || fail leg15 "derived map vector DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg15 "derived vector DRT green (${summary:-see log})"
}

leg16_regen_mixed_drt() {
    local log; log="$(log_of leg16)"
    build_oracle "$log" \
        || fail leg16 "'lake build oracle' failed" "$log"
    # Oracle regen mode byte-stability vs the checked-in goldens (the
    # Rust test re-checks this exe-over-pipes; this step pins the mode
    # directly).
    local fresh; fresh="$(log_of leg16-trace)"
    (cd "$LEAN_DIR" && lake exe oracle regen >"$fresh" 2>>"$log") \
        || fail leg16 "'lake exe oracle regen' failed" "$log"
    if ! cmp -s "$fresh" "$LEAN_DIR/goldens/regen.jsonl"; then
        echo "regen emission differs from goldens/regen.jsonl (first diff):" >>"$log"
        diff "$fresh" "$LEAN_DIR/goldens/regen.jsonl" | head -20 >>"$log" || true
        fail leg16 "oracle regen emission differs from goldens/regen.jsonl" "$log"
    fi
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --lib lean_regen >>"$log" 2>&1) \
        || fail leg16 "regen mixed DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg16 "regen mixed DRT green (${summary:-see log})"
}

case "${1:-all}" in
    leg1) leg1_sorry_grep ;;
    leg2) leg2_axiom_audit ;;
    leg3) leg3_oracle_drt ;;
    leg4) leg4_trace_drt ;;
    leg5) leg5_timer_trace_drt ;;
    leg6) leg6_combat_trace_drt ;;
    leg7) leg7_aura_stack_trace_drt ;;
    leg8) leg8_loot_trace_drt ;;
    leg9) leg9_srp_vector_drt ;;
    leg10) leg10_opcode_table_drt ;;
    leg11) leg11_threat_trace_drt ;;
    leg12) leg12_gate_trace_drt ;;
    leg13) leg13_honor_vector_drt ;;
    leg14) leg14_coeff_vector_drt ;;
    leg15) leg15_derived_vector_drt ;;
    leg16) leg16_regen_mixed_drt ;;
    stamp-hash) gate_input_hash ;;
    all) run_all ;;
    *) echo "usage: $0 [leg1|leg2|leg3|leg4|leg5|leg6|leg7|leg8|leg9|leg10|leg11|leg12|leg13|leg14|leg15|leg16|stamp-hash|all]" >&2; exit 2 ;;
esac
