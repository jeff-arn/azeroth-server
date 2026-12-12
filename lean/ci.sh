#!/usr/bin/env bash
# Lean verification CI gate (Phase 0, slice 6 — JEF-307; CD seam extension —
# slice CD5, JEF-312).
#
# Four legs:
#   leg1  No-cheating grep over project *.lean: `lake build` exits 0 with
#         `sorry` present, so grep for whole-word `sorry`, `admit`, and
#         `native_decide`, plus any `axiom` declaration. Word matching
#         (`grep -w`) keeps prose such as "admits" green; keep the slice-4
#         convention and never write the bare words in doc comments.
#         Scope is project files only — never descend into `lean/.lake`
#         (vendored Mathlib legitimately contains `sorry`). The scan is a
#         `find` over all project *.lean, so the CD-seam files
#         (Cooldown.lean, CooldownTheorems.lean, CooldownAxiomAudit.lean,
#         CooldownGen.lean) are covered with no per-file list to rot.
#   leg2  Axiom audit: `lake build` must pass, then each audit file
#         (`AzerothSpec/XpAxiomAudit.lean`, 63 theorems;
#         `AzerothSpec/CooldownAxiomAudit.lean`, 121 theorems) is
#         elaborated directly via `lake env lean`, its capture
#         normalized (pretty-printer continuation lines joined — long
#         Cooldown names wrap `depends on axioms:` across lines), and
#         every `#print axioms` entry must show no axioms or a subset of
#         {propext, Classical.choice, Quot.sound}. Anything else —
#         `sorryAx`, `Lean.ofReduceBool`, a hand-written `axiom` — fails.
#         Joining only merges indented continuations, so a forbidden
#         axiom on a wrapped line still lands in its merged entry and
#         still fails. Completeness is enforced both ways per model:
#         every theorem/lemma in the *Theorems.lean must have a
#         `#print axioms` entry in the *AxiomAudit.lean and vice versa,
#         and the captured audit must report exactly that many theorems.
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
#
# Residual-warning disposition (leg 2): `lake build` currently emits
# pre-existing scaffold warnings — the Mathlib module-system note and the
# copyright-header linter on XpTheorems.lean / XpAxiomAudit.lean /
# CooldownTheorems.lean / CooldownAxiomAudit.lean. They are pinned below:
# any warning outside the pin fails the gate, and a pinned warning that
# stops appearing also fails (stale pin — fix the script in the same diff
# that fixes the warning).
#
# Wired into repo CI: .github/workflows/ci.yml runs this script as the `lean`
# job on every PR and main push, and .githooks/pre-commit runs it for
# Lean-affecting staged paths.
#
# Usage: lean/ci.sh [leg1|leg2|leg3|leg4|all]   (default: all)
set -euo pipefail

LEAN_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(dirname "$LEAN_DIR")"

log_of() { mktemp -t lean-gate-"$1"-XXXXXX.log; }

fail() { echo "GATE FAIL ($1): $2"; echo "--- log tail ($3):"; tail -30 "$3"; exit 1; }
pass() { echo "GATE PASS ($1): $2"; }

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

# Audit one (theorems-file, audit-file, namespace) unit; appends one result
# line "$tag audited=<n> thms=<m>" to $5. Fails the gate (never returns) on
# any mismatch. Shared build log is $6 (warning-pin context on failure).
audit_one() {
    local tag="$1" thms_rel="$2" audit_rel="$3" ns="$4" results="$5" log="$6"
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
    local thms prints
    thms="$(grep -cE '^(theorem|lemma) ' "$LEAN_DIR/$thms_rel" || true)"
    prints="$(grep -c '^#print axioms ' "$LEAN_DIR/$audit_rel" || true)"
    local thm_names audit_names
    thm_names="$(log_of leg2-thms-"$tag")"; audit_names="$(log_of leg2-names-"$tag")"
    grep -oE '^(theorem|lemma) [A-Za-z0-9_]+' "$LEAN_DIR/$thms_rel" | awk '{print $2}' | sort >"$thm_names"
    grep -oE "#print axioms $ns\\.[A-Za-z0-9_]+" "$LEAN_DIR/$audit_rel" | sed "s/#print axioms $ns\\.//" | sort >"$audit_names"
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

leg2_axiom_audit() {
    local log results; log="$(log_of leg2-build)"; results="$(log_of leg2-results)"
    (cd "$LEAN_DIR" && lake build >"$log" 2>&1) \
        || fail leg2 "'lake build' failed" "$log"

    # --- residual-warning pin (fail-closed both directions) ---
    local pin_alt='Mathlib\.Tactic.*module system|XpTheorems\.lean:1:1:|XpAxiomAudit\.lean:1:1:|CooldownTheorems\.lean:1:1:|CooldownAxiomAudit\.lean:1:1:'
    local warnlog; warnlog="$(log_of leg2-warnings)"
    grep '^warning:' "$log" | sort -u >"$warnlog" || true
    local pins=( 'Mathlib\.Tactic.*module system' 'XpTheorems\.lean:1:1:' 'XpAxiomAudit\.lean:1:1:' 'CooldownTheorems\.lean:1:1:' 'CooldownAxiomAudit\.lean:1:1:' )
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
    audit_one Xp AzerothSpec/XpTheorems.lean AzerothSpec/XpAxiomAudit.lean 'AzerothSpec.Xp' "$results" "$log"
    audit_one Cooldown AzerothSpec/CooldownTheorems.lean AzerothSpec/CooldownAxiomAudit.lean 'AzerothSpec.Cooldown' "$results" "$log"
    local summary
    summary="$(tr '\n' ';' <"$results")"
    pass leg2 "$summary axioms ⊆ {propext, Classical.choice, Quot.sound}"
}

leg3_oracle_drt() {
    local log; log="$(log_of leg3)"
    (cd "$LEAN_DIR" && lake build oracle >"$log" 2>&1) \
        || fail leg3 "'lake build oracle' failed" "$log"
    (cd "$ROOT/vmangos-rs" && AZEROTH_ORACLE_REQUIRED=1 cargo test --locked -p mangos-map --test xp_lean_oracle >>"$log" 2>&1) \
        || fail leg3 "oracle DRT failed" "$log"
    local summary
    summary="$(grep -E 'test result|running 1 test' "$log" | tr '\n' ' ')"
    pass leg3 "oracle DRT green (${summary:-see log})"
}

leg4_trace_drt() {
    local log; log="$(log_of leg4)"
    (cd "$LEAN_DIR" && lake build oracle >"$log" 2>&1) \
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

case "${1:-all}" in
    leg1) leg1_sorry_grep ;;
    leg2) leg2_axiom_audit ;;
    leg3) leg3_oracle_drt ;;
    leg4) leg4_trace_drt ;;
    all) leg1_sorry_grep; leg2_axiom_audit; leg3_oracle_drt; leg4_trace_drt ;;
    *) echo "usage: $0 [leg1|leg2|leg3|leg4|all]" >&2; exit 2 ;;
esac
