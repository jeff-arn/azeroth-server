#!/usr/bin/env bash
# Lean verification CI gate (Phase 0, slice 6 — JEF-307).
#
# Three legs:
#   leg1  No-cheating grep over project *.lean: `lake build` exits 0 with
#         `sorry` present, so grep for whole-word `sorry`, `admit`, and
#         `native_decide`, plus any `axiom` declaration. Word matching
#         (`grep -w`) keeps prose such as "admits" green; keep the slice-4
#         convention and never write the bare words in doc comments.
#         Scope is project files only — never descend into `lean/.lake`
#         (vendored Mathlib legitimately contains `sorry`).
#   leg2  Axiom audit: `lake build` must pass, then
#         `lake env lean AzerothSpec/XpAxiomAudit.lean` is captured and
#         every `#print axioms` line must show no axioms or a subset of
#         {propext, Classical.choice, Quot.sound}. Anything else —
#         `sorryAx`, `Lean.ofReduceBool`, a hand-written `axiom` — fails.
#         Completeness is enforced both ways: every theorem/lemma in
#         XpTheorems.lean must have a `#print axioms` entry in
#         XpAxiomAudit.lean and vice versa, and the captured audit must
#         report exactly that many theorems (currently 63).
#   leg3  Oracle DRT: `lake build oracle`, then the Rust differential
#         test in required-oracle mode. The test itself pins the goldens
#         (EXPECTED_VECTORS, sequential ids, byte-stability of a fresh
#         re-emission, >=95% branch coverage).
#
# Residual-warning disposition (leg 2): `lake build` currently emits two
# pre-existing scaffold warnings — the Mathlib module-system note and the
# copyright-header linter on XpTheorems.lean / XpAxiomAudit.lean. They are
# pinned below: any warning outside the pin fails the gate, and a pinned
# warning that stops appearing also fails (stale pin — fix the script in
# the same diff that fixes the warning).
#
# NOT wired into repo CI: no workflow or script calls this file yet.
# Wiring needs coordinator review of this diff first.
#
# Usage: lean/ci.sh [leg1|leg2|leg3|all]   (default: all)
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

leg2_axiom_audit() {
    local log audit; log="$(log_of leg2-build)"; audit="$(log_of leg2-audit)"
    (cd "$LEAN_DIR" && lake build >"$log" 2>&1) \
        || fail leg2 "'lake build' failed" "$log"

    # --- residual-warning pin (fail-closed both directions) ---
    local warnlog; warnlog="$(log_of leg2-warnings)"
    grep '^warning:' "$log" | sort -u >"$warnlog" || true
    local pins=( 'Mathlib\.Tactic.*module system' 'XpTheorems\.lean:1:1:' 'XpAxiomAudit\.lean:1:1:' )
    local pin unmatched=0
    for pin in "${pins[@]}"; do
        grep -qE "$pin" "$warnlog" \
            || { echo "stale pin (no longer emitted, update gate): $pin" >>"$log"; unmatched=1; }
    done
    local total matched
    total="$(wc -l <"$warnlog" | tr -d ' ')"
    matched="$(grep -E 'Mathlib\.Tactic.*module system|XpTheorems\.lean:1:1:|XpAxiomAudit\.lean:1:1:' "$warnlog" | wc -l | tr -d ' ')"
    if [ "$total" != "$matched" ]; then
        echo "unpinned warnings present:" >>"$log"
        grep -vE 'Mathlib\.Tactic.*module system|XpTheorems\.lean:1:1:|XpAxiomAudit\.lean:1:1:' "$warnlog" >>"$log"
        unmatched=1
    fi
    [ "$unmatched" -eq 0 ] || fail leg2 "warning pin mismatch" "$log"

    # --- audit capture (deterministic: elaborates the audit file directly) ---
    (cd "$LEAN_DIR" && lake env lean AzerothSpec/XpAxiomAudit.lean >"$audit" 2>&1) \
        || fail leg2 "'lake env lean' on XpAxiomAudit.lean failed" "$audit"

    # --- completeness: theorem set == audited set, both == reported count ---
    local thms prints
    thms="$(grep -cE '^(theorem|lemma) ' "$LEAN_DIR/AzerothSpec/XpTheorems.lean" || true)"
    prints="$(grep -c '^#print axioms ' "$LEAN_DIR/AzerothSpec/XpAxiomAudit.lean" || true)"
    local thm_names audit_names
    thm_names="$(log_of leg2-thms)"; audit_names="$(log_of leg2-names)"
    grep -oE '^(theorem|lemma) [A-Za-z0-9_]+' "$LEAN_DIR/AzerothSpec/XpTheorems.lean" | awk '{print $2}' | sort >"$thm_names"
    grep -oE '#print axioms AzerothSpec\.Xp\.[A-Za-z0-9_]+' "$LEAN_DIR/AzerothSpec/XpAxiomAudit.lean" | sed 's/#print axioms AzerothSpec\.Xp\.//' | sort >"$audit_names"
    if ! diff -u "$thm_names" "$audit_names" >>"$log" 2>&1; then
        fail leg2 "theorem set != audited set" "$log"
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
    ' "$audit")"
    echo "$parsed" >>"$log"
    echo "$parsed" | grep -q 'FORBIDDEN AXIOM' && fail leg2 "forbidden axiom in audit" "$log"
    local audited; audited="$(echo "$parsed" | sed -n 's/^audited=//p')"
    if [ "$audited" != "$prints" ] || [ "$prints" != "$thms" ]; then
        echo "count mismatch: theorems=$thms prints=$prints audited=$audited" >>"$log"
        fail leg2 "audit count mismatch" "$log"
    fi
    pass leg2 "$audited/$thms theorems audited, axioms ⊆ {propext, Classical.choice, Quot.sound}"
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

case "${1:-all}" in
    leg1) leg1_sorry_grep ;;
    leg2) leg2_axiom_audit ;;
    leg3) leg3_oracle_drt ;;
    all) leg1_sorry_grep; leg2_axiom_audit; leg3_oracle_drt ;;
    *) echo "usage: $0 [leg1|leg2|leg3|all]" >&2; exit 2 ;;
esac
