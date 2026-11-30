#!/usr/bin/env python3
"""JEF-38 modifier isolation: Improved-X talent deltas, measured directly.

Scope: every Improved-X PASSIVE-VERIFIED row in the audited builds
(`docs/rust-migration-evidence/spell-campaign/results-*.jsonl`,
including the JEF-36 rotation files). JEF-37 proved each such talent
is *learned* (aura latched, often with no flat field change); this
slice proves the modifier itself *works* by casting an affected spell
with and without the talent over the real wire and comparing the
isolated delta against the fork-expected range derived from the bench
`spell_template` row (same table the server's loader reads).

Method per talent (unique spell id; one row covers its audited files):
  1. seed the class fixture WITHOUT the talent (frees its point cost),
  2. login, run the scenario casts for one affected spell (N times),
  3. learn the talent over the real wire (CMSG_LEARN_TALENT),
  4. run the same scenario casts again,
  5. compare the isolated delta vs the fork-expected delta.

Leg types (observable per spellmod op family):
  cost       mana/rage/energy spent per cast (single cast each side)
  casttime   CMSG->SPELL_GO latency over N casts (control: outcome same)
  damage     damage-log amounts over N casts on fresh dummies
  ticks      periodic tick amounts (DoT/HoT/channel)
  healcrit   heal-log crit flags over N casts (Regrowth)
  critmean   damage mean shift incl. crits (Flamestrike, Moonfire)
  buff_field update-field value after buff (AP/armor/stamina/maxhealth)
  duration   aura-expiry latency after cast
  cooldown   time to second GO under immediate recast
  rage_ticks rage sampled after Bloodrage (tick sizes)
  power_gain power gained by a fixed-yield cast (Life Tap, Berserker Rage)
  rage_mark  mark-AP shift via directed shots (Hunter's Mark, probed first)

Talents with no wire-observable delta under any live scenario ride as
BLOCKED with a named remainder reason (missing seam or infeasible
boundary), never as silent passes.

Fork-expected math mirrors the engine transcription
(`Player::ApplySpellMod`, `cooldown.rs::apply_spell_mod`):
  flat mods add the template amount (effectBasePoints, no scaling on
  these rows) to the base; pct mods scale the flat-adjusted base via
  spell_mod_apply(base, flat, pct). Amounts below come from the bench
  DB at BENCH_BUILD, the same rows the server loads.

Artifacts (namespaced; audited files are never overwritten):
  docs/rust-migration-evidence/spell-campaign/results-<Class>-modifier-isolation.jsonl
  docs/rust-migration-evidence/spell-campaign/run-<Class>-modifier-isolation.log

Usage:
  spell_modifier_isolation.py --self-test   # offline checks, no server needed
  spell_modifier_isolation.py --plan        # per-class measurement plan
  spell_modifier_isolation.py --class Priest [--only 15014 ...]
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
EVIDENCE_DIR = REPO_ROOT / "docs" / "rust-migration-evidence" / "spell-campaign"

sys.path.insert(0, str(SCRIPT_DIR))
import spell_passive_diff as pd  # noqa: E402  # isort: skip


# --------------------------------------------------------------------------
# Measurement plan: talent spell -> leg config.
# leg: one of cost/casttime/damage/ticks/healcrit/critmean/buff_field/
#      duration/cooldown/rage_ticks/power_gain/rage_mark/remainder.
# affected: lowest-rank affected PASS spell (same modifier for all ranks).
# op/amount: spellmod op + template amount (effectBasePoints; these rows
#      carry no level scaling, verified in --self-test).
# metric notes say exactly what is compared.
# --------------------------------------------------------------------------

PLAN: dict[int, dict] = {
    # -- Priest (shadow build; holy file adds 15014) --
    14767: {
        "leg": "buff_field",
        "n": 1,
        "affected": 10938,
        "op": 8,
        "amount": 29,
        "field": "stamina/maxhealth",
        "metric": "Fortitude rank 4 (+54 sta) x1.30 on self; rank 1 is truncation-invisible",
    },
    14769: {
        "leg": "remainder",
        "affected": 17,
        "op": 8,
        "amount": 14,
        "reason": "absorb-magnitude: no incoming-damage-on-warded-ally seam; aura latch already PASS-verified",
    },
    15014: {
        "leg": "cost",
        "n": 1,
        "affected": 2050,
        "op": 14,
        "amount": -16,
        "metric": "Lesser Heal mana cost x0.84; heal amount unchanged (control)",
    },
    15316: {
        "leg": "cooldown",
        "n": 1,
        "affected": 8092,
        "op": 11,
        "amount": -2501,
        "metric": "Mind Blast recast boundary 8.0s -> 5.5s; damage unchanged (control)",
    },
    15317: {
        "leg": "duration",
        "n": 1,
        "affected": 589,
        "op": 1,
        "amount": 5999,
        "metric": "SW:P aura expiry +6.0s; tick amounts unchanged (control)",
    },
    15448: {
        "leg": "cooldown",
        "n": 1,
        "affected": 8122,
        "op": 11,
        "amount": -4001,
        "metric": "Psychic Scream recast boundary 30s -> 26s",
    },
    # -- Mage (frost build; rotation files add fire/arcfrost ranks) --
    11069: {
        "leg": "casttime",
        "n": 5,
        "affected": 133,
        "op": 10,
        "amount": -101,
        "metric": "Fireball GO latency -100ms; damage unchanged (control)",
    },
    12473: {
        "leg": "casttime",
        "n": 5,
        "affected": 116,
        "op": 10,
        "amount": -201,
        "metric": "Frostbolt GO latency -201ms; damage unchanged (control)",
    },
    16766: {
        "leg": "casttime",
        "n": 5,
        "affected": 116,
        "op": 10,
        "amount": -501,
        "metric": "Frostbolt GO latency -501ms; damage unchanged (control)",
    },
    12350: {
        "leg": "critmean",
        "n": 24,
        "affected": 2120,
        "op": 7,
        "amount": 14,
        "metric": "Flamestrike true log-crit fraction +14pp over N casts (HitInfo flags; the amount "
        "heuristic undercounts ~3x since only crits of above-median rolls clear without-max x 1.15)",
    },
    12464: {
        "leg": "remainder",
        "affected": 5143,
        "op": 9,
        "amount": 59,
        "reason": "pushback-resist: no incoming-damage-during-channel seam",
    },
    16770: {
        "leg": "remainder",
        "affected": 5143,
        "op": 9,
        "amount": 99,
        "reason": "pushback-resist: no incoming-damage-during-channel seam",
    },
    12475: {
        "leg": "cooldown",
        "n": 1,
        "affected": 122,
        "op": 11,
        "amount": -4001,
        "metric": "Frost Nova recast boundary 25s -> 21s",
    },
    12490: {
        "leg": "damage",
        "n": 8,
        "affected": 120,
        "op": 0,
        "amount": 34,
        "metric": "Cone of Cold damage x1.35 over N casts",
    },
    12488: {
        "leg": "remainder",
        "affected": 10,
        "op": None,
        "amount": None,
        "reason": "inherits base BLOCKED: Blizzard has no observable wire outcome (FAIL apply); chill script unmeasurable",
    },
    # -- Druid (balance build; resto file adds heal ranks) --
    16818: {
        "leg": "casttime",
        "n": 5,
        "affected": 9912,
        "op": 10,
        "amount": -501,
        "metric": "Wrath GO latency -501ms; damage unchanged (control)",
    },
    16825: {
        "leg": "damage",
        "n": 12,
        "affected": 9835,
        "op": 8,
        "amount": 9,
        "metric": "Moonfire direct x1.10, crit-trimmed (DoT ticks unobservable: base-engine remainder)",
    },
    16926: {
        "leg": "casttime",
        "n": 5,
        "affected": 25298,
        "op": 10,
        "amount": -501,
        "metric": "Starfire GO latency -501ms; damage unchanged (control)",
    },
    17055: {
        "leg": "buff_field",
        "n": 1,
        "affected": 9885,
        "op": 8,
        "amount": 34,
        "field": "all-stats",
        "metric": "Mark of the Wild stats x1.35 on ally",
    },
    17073: {
        "leg": "casttime",
        "n": 5,
        "affected": 25297,
        "op": 10,
        "amount": -501,
        "metric": "Healing Touch GO latency -501ms; heal unchanged (control)",
    },
    17078: {
        "leg": "healcrit",
        "n": 20,
        "affected": 9858,
        "op": 7,
        "amount": 49,
        "metric": "Regrowth heal-log crit fraction +50pp over N casts; direct amount unchanged (control)",
    },
    17113: {"leg": "ticks", "n": 2, "affected": 25299, "op": 8, "amount": 14, "metric": "Rejuvenation ticks x1.15"},
    17249: {
        "leg": "remainder",
        "affected": 17329,
        "op": 18,
        "amount": 64,
        "reason": "proc-on-being-hit: no incoming-hit-on-caster seam",
    },
    # -- Shaman (enhance build; elemental/resto files add ranks) --
    16227: {
        "leg": "casttime",
        "n": 5,
        "affected": 331,
        "op": 10,
        "amount": -301,
        "metric": "Healing Wave GO latency -301ms; heal unchanged (control)",
    },
    16229: {
        "leg": "casttime",
        "n": 5,
        "affected": 331,
        "op": 10,
        "amount": -501,
        "metric": "Healing Wave GO latency -501ms; heal unchanged (control)",
    },
    16287: {
        "leg": "casttime",
        "n": 5,
        "affected": 2645,
        "op": 10,
        "amount": -2001,
        "metric": "Ghost Wolf GO latency -2001ms",
    },
    # -- Warlock (smruin build; affliction/dsruin files add ranks) --
    17803: {
        "leg": "rate_attempt",
        "n": 12,
        "needs_amount": False,
        "affected": 686,
        "op": None,
        "amount": None,
        "metric": "Shadow Vulnerability on crit over N Shadow Bolts; underpowered -> remainder with evidence",
    },
    17805: {
        "leg": "ticks",
        "n": 3,
        "affected": 11700,
        "op": 8,
        "amount": 3,
        "metric": "Drain Life rank 6 ticks x1.04 (rank 1 is sub-quantum: trunc hides +4% of ~10)",
    },
    17813: {
        "leg": "casttime",
        "n": 5,
        "affected": 172,
        "op": 10,
        "amount": -1601,
        "metric": "Corruption GO latency -1601ms; ticks unchanged (control)",
    },
    17814: {
        "leg": "casttime",
        "n": 5,
        "affected": 172,
        "op": 10,
        "amount": -2001,
        "metric": "Corruption GO latency -2001ms (2.0s -> instant); ticks unchanged (control)",
    },
    18183: {
        "leg": "power_gain",
        "n": 1,
        "needs_amount": False,
        "affected": 1454,
        "op": None,
        "amount": 19,
        "metric": "Life Tap mana gained +20% (dummy-aura hardcoded handler)",
    },
    18693: {
        "leg": "remainder",
        "affected": 6201,
        "op": None,
        "amount": 19,
        "reason": "fixture-reagent: soul shard absent (same blocker as audited rows)",
    },
    18696: {
        "leg": "remainder",
        "affected": 3110,
        "op": 8,
        "amount": 29,
        "reason": "no-pet: imp summon blocked by shard reagent (same blocker as audited rows)",
    },
    18830: {
        "leg": "ticks",
        "n": 3,
        "affected": 11713,
        "op": 8,
        "amount": 5,
        "metric": "Curse of Agony rank 4 ticks x1.06 (rank 1 ticks are sub-quantum: +6% of ~7 truncates away)",
    },
    # -- Hunter (mm build; bm/surv files add ranks) --
    19407: {
        "leg": "remainder",
        "affected": 5116,
        "op": None,
        "amount": None,
        "reason": "stun proc rate (~5%/rank) over 12s-CD casts: infeasible cast count",
    },
    19424: {
        "leg": "rage_mark",
        "n": 6,
        "affected": 1130,
        "op": 8,
        "amount": 11,
        "extra_seed": [14287],
        "metric": "Arcane Shot vs marked dummy x(1+mark AP effect); base-mark gate first",
    },
    19425: {
        "leg": "rage_mark",
        "n": 6,
        "affected": 1130,
        "op": 8,
        "amount": 14,
        "extra_seed": [14287],
        "metric": "Arcane Shot vs marked dummy x(1+mark AP effect); base-mark gate first",
    },
    19573: {
        "leg": "remainder",
        "affected": 136,
        "op": None,
        "amount": 49,
        "reason": "no-pet plus dispel-on-debuffed-pet seam missing",
    },
    19575: {
        "leg": "remainder",
        "affected": 982,
        "op": 10,
        "amount": -6001,
        "reason": "target-not-dead: no dead-pet scenario (same blocker as audited row)",
    },
    # -- Rogue (combat build; assassination file adds ranks) --
    13792: {
        "leg": "duration",
        "n": 1,
        "affected": 1776,
        "op": 1,
        "amount": 1499,
        "metric": "Gouge aura expiry +1.5s on dummy",
    },
    13863: {
        "leg": "cost",
        "n": 1,
        "affected": 1752,
        "op": 14,
        "amount": -6,
        "metric": "Sinister Strike energy 45 -> 40; damage unchanged (control)",
    },
    14117: {
        "leg": "remainder",
        "affected": 1752,
        "op": 18,
        "amount": 9,
        "reason": "poison proc rate: no melee white-swing driver seam",
    },
    14162: {
        "leg": "damage",
        "n": 14,
        "affected": 2098,
        "op": 0,
        "amount": 4,
        "metric": "1-CP Eviscerate damage x1.05 over N casts",
    },
    14163: {
        "leg": "damage",
        "n": 14,
        "affected": 2098,
        "op": 0,
        "amount": 9,
        "metric": "1-CP Eviscerate damage x1.10 over N casts",
    },
    14165: {
        "leg": "duration",
        "n": 1,
        "affected": 5171,
        "op": 1,
        "amount": 14,
        "metric": "Slice and Dice buff expiry +15%",
    },
    14167: {
        "leg": "duration",
        "n": 1,
        "affected": 5171,
        "op": 1,
        "amount": 44,
        "metric": "Slice and Dice buff expiry +45%",
    },
    # -- Paladin (ret build; holy/prot files add ranks) --
    20048: {
        "leg": "buff_field",
        "n": 1,
        "affected": 25291,
        "op": 8,
        "amount": 19,
        "field": "attack-power",
        "metric": "Blessing of Might AP x1.20 on ally",
    },
    20142: {
        "leg": "buff_field",
        "n": 1,
        "affected": 10293,
        "op": 8,
        "amount": 24,
        "field": "armor",
        "metric": "Devotion Aura armor x1.25 on self",
    },
    20235: {
        "leg": "loh_proc",
        "n": 1,
        "affected": 10310,
        "op": 11,
        "amount": -1200001,
        "trigger": 20236,
        "metric": "20236 armor proc on LoH target with/without (cooldown arm 60->40min infeasible: shared-path remainder)",
    },
    20245: {
        "leg": "regen_attempt",
        "n": 1,
        "affected": 25290,
        "op": 8,
        "amount": 19,
        "metric": "Blessing of Wisdom regen-rate shift over fixed window; underpowered -> remainder with evidence",
    },
    20332: {
        "leg": "damage",
        "n": 6,
        "affected": 20286,
        "op": 8,
        "amount": 14,
        "metric": "Judgement of Righteousness damage x1.15 (seal 21084 up)",
    },
    20470: {
        "leg": "remainder",
        "affected": 25780,
        "op": 8,
        "amount": 49,
        "reason": "threat-only: no wire-observable outcome (classify_only precedent)",
    },
    20489: {
        "leg": "cooldown",
        "n": 1,
        "affected": 10308,
        "op": 11,
        "amount": -15001,
        "metric": "Hammer of Justice recast boundary 60s -> 45s; stun duration unchanged (control)",
    },
    # -- Warrior (fury build; arms/prot files add ranks) --
    12282: {
        "leg": "cost",
        "n": 1,
        "affected": 78,
        "op": 14,
        "amount": -11,
        "metric": "Heroic Strike rage 150 -> 140 internal; damage unchanged (control)",
    },
    12664: {
        "leg": "cost",
        "n": 1,
        "affected": 78,
        "op": 14,
        "amount": -31,
        "metric": "Heroic Strike rage 150 -> 120 internal; damage unchanged (control)",
    },
    12288: {
        "leg": "remainder",
        "affected": 6552,
        "op": 1,
        "amount": 999,
        "reason": "interrupt lockout: Pummel has no castable scenario (melee interrupt seam missing); rank spell has no Talent.dbc learn path (JEF-37 R2 phantom)",
    },
    12707: {
        "leg": "remainder",
        "affected": 6552,
        "op": 1,
        "amount": 1999,
        "reason": "interrupt lockout: Pummel has no castable scenario (melee interrupt seam missing); rank spell has no Talent.dbc learn path (JEF-37 R2 phantom)",
    },
    12708: {
        "leg": "remainder",
        "affected": 6552,
        "op": None,
        "amount": 39,
        "reason": "Pummel has no castable scenario; rank spell has no Talent.dbc learn path (JEF-37 R2 phantom)",
    },
    12318: {
        "leg": "buff_field",
        "n": 1,
        "affected": 25289,
        "op": 8,
        "amount": 4,
        "field": "attack-power",
        "metric": "Battle Shout AP x1.05 on self",
    },
    12860: {
        "leg": "buff_field",
        "n": 1,
        "affected": 25289,
        "op": 8,
        "amount": 19,
        "field": "attack-power",
        "metric": "Battle Shout AP x1.20 on self",
    },
    12861: {
        "leg": "buff_field",
        "n": 1,
        "affected": 25289,
        "op": 8,
        "amount": 24,
        "field": "attack-power",
        "metric": "Battle Shout AP x1.25 on self",
    },
    12327: {
        "leg": "remainder",
        "affected": 1161,
        "op": 11,
        "amount": -120001,
        "reason": "cooldown-boundary-infeasible: 10min -> 8min (code path shared with short-CD measurements); rank spell has no Talent.dbc learn path (JEF-37 R2 phantom)",
    },
    12886: {
        "leg": "remainder",
        "affected": 1161,
        "op": 11,
        "amount": -180001,
        "reason": "cooldown-boundary-infeasible: 10min -> 7min (code path shared with short-CD measurements); rank spell has no Talent.dbc learn path (JEF-37 R2 phantom)",
    },
    12659: {
        "leg": "ticks",
        "n": 2,
        "affected": 772,
        "op": 8,
        "amount": 34,
        "metric": "Rend ticks x1.35 (Battle Stance + rage setup)",
    },
    12800: {
        "leg": "remainder",
        "affected": 6572,
        "op": None,
        "amount": -1,
        "reason": "stun proc: Revenge needs a dodge/parry/block gate (no deterministic seam)",
    },
    12811: {
        "leg": "cost",
        "n": 1,
        "affected": 7386,
        "op": 14,
        "amount": -31,
        "metric": "Sunder Armor rage 150 -> 120 internal; armor debuff unchanged (control)",
    },
    12818: {
        "leg": "rage_ticks",
        "n": 1,
        "affected": 2687,
        "op": 8,
        "amount": 49,
        "metric": "Bloodrage rage ticks +49 flat internal (aura 107)",
    },
    12944: {
        "leg": "duration",
        "n": 1,
        "affected": 2565,
        "op": 1,
        "amount": 1999,
        "metric": "Shield Block buff expiry +2.0s (charges arm needs incoming attacks: remainder)",
    },
    20500: {
        "leg": "remainder",
        "affected": 18499,
        "op": None,
        "amount": None,
        "needs_amount": False,
        "reason": (
            "proc-dead-data: the 1.12.1 talent is a proc-trigger aura (wowhead-classic spell 20500 "
            "-> Berserker Rage Effect 23690, +50 rage energize), but the trigger is unfireable under "
            "fork-identical gates: the cast-end raise carries PROC_EX_CAST_END while the proc event "
            "(spell_proc_event 20500, procEx 0) has none (IsSpellProcEventCanTriggeredBy CAST_END gate), "
            "and the family mask (0x10000000) is shared only with Paladin blessings, Wound Poison and "
            "Berserker Rage itself — no reachable non-cast dealer event. The fork has no custom "
            "handling (no 20500/23690 references outside the base x1.3 Player.cpp:2266), so fork "
            "behavior is also 0 rage on cast. Wire-measured 0 -> 0 on the fixed bench: engine matches."
        ),
    },
}


# --------------------------------------------------------------------------
# Inventory + fork-expected math (pure).
# --------------------------------------------------------------------------


def audited_improved_x() -> list[dict]:
    """Unique (class, spell_id) Improved-X PASSIVE-VERIFIED rows."""
    seen: dict[tuple[str, int], dict] = {}
    for path in sorted(EVIDENCE_DIR.glob("results-*.jsonl")):
        if "-passive-diff" in path.name or "-modifier-isolation" in path.name:
            continue
        for line in path.read_text().splitlines():
            line = line.strip()
            if not line or "PASSIVE-VERIFIED" not in line:
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if row.get("verdict") != "PASSIVE-VERIFIED":
                continue
            if "Improved" not in (row.get("name") or ""):
                continue
            sid = row.get("spell_id") or row.get("spell") or row.get("id")
            cls = row.get("class")
            if cls is None or sid is None:
                continue
            key = (cls, int(sid))
            if key not in seen:
                seen[key] = {"class": cls, "spell_id": int(sid), "name": row.get("name"), "source": path.name}
    return [seen[k] for k in sorted(seen)]


def spell_mod_apply(base: float, flat: float, pct: float) -> float:
    """Mirror of the engine's `spell_mod_apply` (fork ApplySpellMod)."""
    return base + ((base + flat) * pct / 100.0 + flat)


def template_amount(summary: dict, op: int) -> int | None:
    """Template amount for the spellmod effect with this op.

    These rows carry no level scaling (asserted in self-test), so the
    engine amount equals effectBasePoints exactly.
    """
    for e in summary["effects"]:
        if e["aura"] in (pd.AURA_ADD_FLAT_MODIFIER, pd.AURA_ADD_PCT_MODIFIER) and e["misc_value"] == op:
            return e["base_points"]
    return None


def expected_delta(base: float, amount: int, is_pct: bool) -> float:
    """Fork-expected with-talent outcome for a without-talent base.

    Pct arms (ADD_PCT_MODIFIER) scale via the fork composition; flat
    arms add the template amount.
    """
    if is_pct:
        return spell_mod_apply(base, 0.0, float(amount))
    return base + float(amount)


# --------------------------------------------------------------------------
# Self-test (offline) + plan.
# --------------------------------------------------------------------------


def run_self_test() -> int:
    table = pd.load_spell_table()
    inv = audited_improved_x()
    # 70 rows in audited builds; 17814 appears in two Warlock files
    # (affliction + dsruin), so 69 unique (class, spell) measurements.
    assert len(inv) == 69, f"expected 69 Improved-X pairs, got {len(inv)}"
    missing = [i["spell_id"] for i in inv if i["spell_id"] not in PLAN]
    assert not missing, f"unplanned Improved-X spells: {missing}"
    extra = [s for s in PLAN if s not in {i["spell_id"] for i in inv}]
    assert not extra, f"plan covers non-audited spells: {extra}"
    for sid, cfg in PLAN.items():
        rec = table.get(sid)
        assert rec is not None, f"{sid} missing from spell_template"
        summary = pd.spell_summary(sid, rec)
        assert pd.is_passive(summary), f"{sid} {summary['name']} not passive"
        if cfg["leg"] == "remainder":
            assert cfg.get("reason"), f"{sid} remainder without reason"
            continue
        if not cfg.get("needs_amount", True):
            pass  # probe legs: no template-amount assertion
        else:
            assert cfg["op"] is not None, f"{sid} measurable leg without op"
            got = template_amount(summary, cfg["op"])
            assert got == cfg["amount"], f"{sid} {summary['name']}: plan amount {cfg['amount']} != template {got}"
        # Affected spell exists in the template.
        assert cfg["affected"] in table, f"{sid} affected {cfg['affected']} missing"
    # Modifier effects must be deterministic: no dice spread and no
    # level scaling, so the engine amount equals effectBasePoints.
    cols = ["`entry`"]
    for i in (1, 2, 3):
        cols += [
            f"`effect{j}{i}`"
            for j in (
                "",
                "ApplyAuraName",
                "BasePoints",
                "MiscValue",
                "BaseDice",
                "DieSides",
                "RealPointsPerLevel",
                "DicePerLevel",
            )
        ]
    det = pd.sql_rows(
        "mangos",
        f"SELECT {', '.join(cols)} FROM spell_template t1 "
        "WHERE build=(SELECT max(build) FROM spell_template t2 "
        "WHERE t1.entry=t2.entry AND build <= 5875)",
    )
    for row in det:
        sid = int(row[0])
        if sid not in PLAN or PLAN[sid]["leg"] == "remainder":
            continue
        if not PLAN[sid].get("needs_amount", True):
            continue
        op = PLAN[sid]["op"]
        for i in (0, 1, 2):
            b = 1 + i * 8
            eff, aura, _bp, misc = row[b], row[b + 1], row[b + 2], row[b + 3]
            if eff != "6" or aura not in ("107", "108"):
                continue
            if int(float(misc)) != op:
                continue
            assert int(float(row[b + 5])) <= 1, f"{sid}: dieSides spread on spellmod"
            assert int(float(row[b + 4])) == 1, f"{sid}: baseDice != 1 on spellmod"
            assert float(row[b + 6]) == 0, f"{sid}: realPointsPerLevel on spellmod"
            assert float(row[b + 7]) == 0, f"{sid}: dicePerLevel on spellmod"
    # Engine-math spot checks (fork ApplySpellMod composition).
    assert spell_mod_apply(150.0, 0.0, -16.0) == 126.0  # Improved Healing
    assert spell_mod_apply(100.0, 0.0, 35.0) == 135.0  # Rend/CoC +35%
    assert expected_delta(3500.0, -501, False) == 2999.0  # cast time -501ms
    assert expected_delta(150.0, -11, False) == 139.0  # Heroic Strike rage
    assert expected_delta(500.0, -16, True) == 420.0  # Improved Healing mana
    print("SELFTEST modifier-isolation ok: 69 pairs planned, template amounts hold")
    print("SPELL-MODIFIER-ISOLATION-SELFTEST-PASS")
    return 0


def run_plan() -> int:
    by_class: dict[str, list] = {}
    for item in audited_improved_x():
        by_class.setdefault(item["class"], []).append(item)
    n_measure = n_rem = 0
    for cls in sorted(by_class):
        print(f"== {cls} ==")
        for item in sorted(by_class[cls], key=lambda i: i["spell_id"]):
            cfg = PLAN[item["spell_id"]]
            tag = "MEASURE" if cfg["leg"] != "remainder" else "REMAINDER"
            if cfg["leg"] != "remainder":
                n_measure += 1
            else:
                n_rem += 1
            print(
                f"  {tag} {item['spell_id']} {item['name']}: "
                f"{cfg['leg']} affected={cfg['affected']} "
                f"{cfg.get('metric') or cfg.get('reason')}"
            )
    print(f"plan: {n_measure} measure legs, {n_rem} named remainders")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--plan", action="store_true")
    parser.add_argument("--class", dest="class_name", default=None)
    parser.add_argument("--only", type=int, action="append", default=None)
    args = parser.parse_args()
    if args.self_test:
        return run_self_test()
    if args.plan:
        return run_plan()
    if args.class_name:
        import spell_modifier_isolation_wire as wire  # noqa: PLC0415

        return wire.run_class_diffs(args.class_name, args.only)
    parser.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
