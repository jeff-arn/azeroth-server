#!/usr/bin/env python3
"""RigPilot spike: sensor-driven control instead of screenshot steering.

Arranges each case character by SQL in the deterministic GM Island
arena (JEF-271: fixed dummy/player geometry on map 1, mage 19 yd
(JEF-291 D40: 24 yd left Fire Blast outside its 20 yd range),
warrior 3.5 yd melee; with every case spell granted and placed on
its action slot),
then drives the real client only at the boundaries
(launch/login/logout, plus an in-session reset between cases —
Escape plus the addon's resetwatch gate; the old camp/re-enter
path survives only behind --relog-reset).
In world, the RigPilot addon senses target/range at frame rate
and reports it as a solid-colour strip plus structured RESULT
lines; the host drives real keys (Tab, walk, action button) off
a 1-pixel crop of that strip:

  /rig probe            -> which 5875 APIs exist
  /rig sensor Fireball  -> range strip + spellcast/health watcher

Addon movement/cast calls are inert on build 5875 (blocked or
silent no-ops, measured in pilot-20261206-084547), so protected
actions stay on the host hardware path. Pass/fail rests on the
addon RESULT lines plus DB online/offline checks. Prints
PILOT-SPIKE-PASS on success; exit 0 pass, 1 failure, 2 setup
error. Run from the repository root.
"""

from __future__ import annotations

import json
import math
import os
import pathlib
import re
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import castbar_probe  # noqa: E402
import rig  # noqa: E402
import scenario_golden as golden  # noqa: E402
import server  # noqa: E402

# Per-character arrangement (JEF-271 deterministic GM Island
# arena): fixed dummy/player geometry on map 1 — no live-spawn
# source lookup, no home-anchored offsets. Anchor evidence (all
# measured, quoted in the JEF-271 report): game_tele 412 GMIsland
# map 1 (16226.2,16257,13.20,o1.65); maps/0010101.map +
# vmaps/001_01_01.vmtile + mmaps/0010101.mmtile present (tile 1,1
# coverage); terrain from a faithful port of the mangos-assets
# gridmap float height path, self-validated <0.005 against the
# mailbox/healer/tele spots. The t89 candidate (16226,16310)
# sits under a chair building whose chairs float 8-18 yd above
# terrain 12.92 (constructed WMO floors, not ground) — the arena
# uses the open apron ~20 yd south of it instead. Zero
# gameobjects in x[16215,16235] y[16235,16270]; the only creature
# within 150 yd is the stationary friendly Spirit Healer ~93 yd
# away (faction 35); zero live Timber Wolf / Stonetusk Boar
# map-wide (the preflight count in create_dummy enforces exactly
# the dummy). Dummies sit 17 yd apart in y (JEF-291 D40: the
# wolf moved 5 yd south along the validated ray so the mage
# arranges 19 yd — inside Fire Blast's 20 yd range), each out of
# the other's spell range (mage player to boar still 36 yd vs
# 35 yd max range; warrior player to wolf 13.5 yd vs 5 yd Rend),
# so a mis-targeted cast fizzles out of range instead of PASSing
# on the wrong target — and the segment identity gate fails loudly.
CHARACTERS = {
    "mage": {
        "guid": 900014,
        "row_y": 190,
        # Timber Wolf dummy (entry 69: faction 32, level 2 — same
        # faction as the retired Ragged Young Wolf source) at
        # interpolated ground 12.10 (JEF-291 D40: 5 yd south of
        # the parsed 13.02 spot along the monotonic 8.81->13.02
        # ray, no crest; the run's coordinate read-back validates
        # the placement). Player 19 yd south (inside every mage
        # spell's range, including Fire Blast's 20 yd — the S9d
        # RED ran at 24 yd, outside it) on the same ray; player
        # z is dummy ground +1 (falls ~5 yd — gentle for the
        # 10 HP death case). Facing is computed toward the
        # dummy. The death case overrides to melee (case
        # arrange_dist).
        "map": 1,
        "dummy_guid": 990705,
        "dummy_entry": 69,
        "target": "Timber Wolf",
        "arena_dummy": (16224.0, 16251.0, 12.10),
        "arena_ray": (0.0, -1.0),
        "dummy_respawn": (2, 3),
        "arrange_dist": 19.0,
        "arrange_dz": 1.0,
    },
    "warrior": {
        "guid": 2,  # Groktar
        "row_y": 142,
        # Stonetusk Boar dummy (entry 113: boar display 503,
        # faction 189 — matching the retired Mottled Boar
        # source) at parsed ground 13.12. Groktar 3.5 yd south
        # (inside Rend's ~5 yd range, preserved) at dummy ground
        # +8 — the proven fall-to-ground step-down (arrange_dz
        # 1.0 buried the warrior in pilot-20261206-234318).
        "map": 1,
        "dummy_guid": 990706,
        "dummy_entry": 113,
        "target": "Stonetusk Boar",
        "arena_dummy": (16224.0, 16268.0, 13.12),
        "arena_ray": (0.0, -1.0),
        "dummy_respawn": (180, 180),
        "arrange_dist": 3.5,
        "arrange_dz": 8.0,
    },
}

# Tranche-1 spell cases. `button` is the DB character_action
# button (main bar, no stance pages for a mage); the host clicks
# ActionButton<button+1> and the addon range-checks that slot.
CASES = [
    {"key": "fireball", "char": "mage", "spell": "Fireball", "spell_id": 133, "button": 0},
    {"key": "frostbolt", "char": "mage", "spell": "Frostbolt", "spell_id": 116, "button": 1},
    # Tranche-2 damage legs (JEF-260): distinct-name hostile-unit
    # direct damage on the proven mage geometry (same dummy,
    # same ray, same map-0 wolf spot). Fire Blast R1 (2136:
    # instant, 20 yd, 40 mana, needs 6, rangeIndex 3) exercises
    # the instant path (health-drop only — instants fire no
    # SPELLCAST_* on 5875). Pyroblast R1 (11366: 6 s, 35 yd,
    # 125 mana, needs 20, rangeIndex 35) exercises the long
    # timed path with a START. Same-name ranks are deliberately
    # avoided: findActionSlot resolves by spell name, so a
    # rank-2 case would oracle rank 1's slot. Weakest first,
    # kill blow last. In-session the dummy does NOT regen
    # between cases (it stays in combat): measured
    # 100->56->16->dead, so Fire Blast (3rd) kills the remainder
    # and Pyroblast runs against the respawn, which the
    # target-gated resetwait covers (90 s bound).
    {
        "key": "fire-blast",
        "char": "mage",
        "spell": "Fire Blast",
        "spell_id": 2136,
        "button": 3,
        "min_level": 6,
        # Instant on 5875: fires no SPELLCAST_START (021109:
        # START=0 with a health-drop PASS), so the post-logout
        # segment verifier exempts it from the START assertion.
        "instant": True,
    },
    {
        "key": "pyroblast",
        "char": "mage",
        "spell": "Pyroblast",
        "spell_id": 11366,
        "button": 4,
        # ActionButton5's mouse coordinate is unreliable: stock
        # 176 went silent 60 s+ in run 014418 AND the profiled
        # 196 went silent in four December-9 runs (live yellow
        # target, zero STARTs, zero UI errors), while /cast and
        # keypress "5" START + kill the same spell in the same
        # geometry — the server is proven innocent, the fault
        # is input-side (JEF-291 D40; button-5 hitbox forensics
        # bundled for a harness follow-up). Drive it by keybind
        # like a player: same button, no coordinates. The DB
        # slot stays 4 (sensor oracle + icon).
        "click_x": 196,
        "keypress": "5",
        "min_level": 20,
        # Long-cast pacing: rank 1 casts 6 s (SpellCastTimes
        # 171), so the loop's 2 s reclick would restart it
        # mid-cast; 10 s spacing covers the cast plus
        # wolf-melee pushback with margin.
        "click_interval": 10.0,
        # Designated kill blow, ordered last: rank 1 hits
        # 141-187 on the 100-HP dummy, so the verdict is the
        # sensor's target-gone-after-band (built for one-shot
        # kills), not a health drop. no_tab keeps Tab from
        # stealing that verdict or PASSing on a wanderer.
        "no_tab": True,
    },
    # Opt-in (JEF-291 D40): Scorch R1 (2948: 1.5 s, 30 yd,
    # 50 mana, needs 22) shares button 4 with Pyroblast, so it
    # rides the same keybind trigger — the button-5 mouse
    # coordinate goes silent for it too.
    {
        "key": "scorch",
        "char": "mage",
        "spell": "Scorch",
        "spell_id": 2948,
        "button": 4,
        "click_x": 196,
        "keypress": "5",
        "min_level": 22,
        "opt_in": True,
    },
    # Opt-in only until the melee arrange proves out: the old
    # 28 yd approach ray crossed a slope crest and never entered
    # an interact band (pilot-20261206-175225), and map-1
    # source-derived dummies never manifested in retries
    # (pilot-20261206-231444, -232059, -233432; map-0 isolation
    # -234318 buried at arrange_dz 1.0). This run arranges
    # Groktar 3.5 yd from a map-1 boar dummy at the mage-proven
    # +8 fall-to-ground step, with a pre-cast spawn-ground gate
    # that fails fast as arrange-invalid instead of burning
    # 60 s on a buried spawn.
    {
        "key": "rend",
        "char": "warrior",
        "spell": "Rend",
        "spell_id": 6546,
        "button": 72,  # Battle Stance bonus-bar first slot
        "click_slot": 0,
        "precast": "/cast Bloodrage",
        "pulse": True,  # melee window is brief; move in short pulses
        "opt_in": True,
    },
    # Opt-in only: channels cleanly against the stationary dummy
    # but deals no damage (pilot-20261206-170955), so it currently
    # documents a server channel-tick gap rather than gating runs.
    {
        "key": "arcane-missiles",
        "char": "mage",
        "spell": "Arcane Missiles",
        "spell_id": 5143,
        "button": 2,
        "band": 4,
        "opt_in": True,
        # Rank 1 needs level 8 (spellLevel 8); the fixture mage
        # was level 5. A case must run at its spell's required
        # level (JEF-258).
        "min_level": 8,
    },
    # Opt-in, UNRUN (JEF-260): Hamstring R1 (1715: melee, 10
    # rage, needs 8, spell_template rangeIndex 2) is the next
    # melee damage leg after Rend — single hostile-unit target
    # with damage, so the current sensors (range, health-drop)
    # could assert it, with the same Bloodrage precast + pulse +
    # spawn-ground gate as Rend. Not run yet: the melee path
    # shares Rend's 5875 never-clearing action-state wedge
    # (pilot-20261207-004142), so it needs one `--case hamstring`
    # run to disposition before it can join any batch. Stays
    # opt-in until then.
    {
        "key": "hamstring",
        "char": "warrior",
        "spell": "Hamstring",
        "spell_id": 1715,
        "button": 73,  # Battle Stance bonus-bar second slot
        "click_slot": 1,
        "precast": "/cast Bloodrage",
        "pulse": True,  # melee window is brief; move in short pulses
        "min_level": 8,
        "opt_in": True,
    },
    # Opt-in, JEF-261 aura family (self side): Frost Armor R1
    # (168) self-buff. buffwatch baselines the player buff list
    # and PASSes only when the gained buffs contain the expected
    # aura texture (JEF-272) — no target, no range. Expected
    # texture is measured, not guessed: run 023227 baselined
    # Spell_Frost_FrostArmor02. Button 1 reuses the proven x=62
    # coordinate (solo run: only this case's spell is granted).
    {
        "key": "frost-armor",
        "char": "mage",
        "spell": "Frost Armor",
        "spell_id": 168,
        "button": 1,
        "kind": "buff",
        "expect_texture": "Spell_Frost_FrostArmor02",
        "opt_in": True,
    },
    # Opt-in, JEF-261 heal/mana family: Evocation R1 (12051)
    # channel with the mana pool SQL-drained to ~20%. manawatch
    # measures the regen slope for 8 s, then PASSes only when
    # mana beats the extrapolated baseline by 150 (channel gain
    # is in the hundreds) AND the channel was observed
    # (CHANNEL_START, the 5875 channel signal per JEF-259) AND
    # the channel start shows no cast drain vs READY (JEF-272
    # cost/channel/gain). Ally-heal legs (Druid 5187) stay
    # wire-only: they need a second simultaneous client, which
    # is JEF-263's subject, not this slice's.
    {
        "key": "evocation",
        "char": "mage",
        "spell": "Evocation",
        "spell_id": 12051,
        "button": 1,
        "kind": "mana",
        "drain_mana_to": 100,
        "min_level": 20,
        "opt_in": True,
    },
    # Opt-in, JEF-261 quest/XP family: the mage de-leveled to 5
    # (captured + restored by the runner) kills the Timber Wolf
    # dummy with native Frostbolt R1 and xpwatch PASSes only on
    # a UnitXP rise tied to kill credit (JEF-272: the rise needs
    # a target cleared after interact evidence). JEF-274: the
    # one-shot Pyroblast design is dead — run 114128 reconfirms
    # slot=nil at de-level 5 (the level-20 talent spell leaves
    # the book at login while trainer spells 2948/12051 survive,
    # and the save diff deletes the row), so the case uses a
    # native spell and earns the kill over ~5 casts. Each recast
    # is preceded by the JEF-262 release (recast_release: the
    # 5875 stuck bar wedges every later timed cast — run 024717:
    # one START then 50 s of silent yellow) with an immediate
    # re-/target (release clears it; no_tab never Tabs), and the
    # addon forgets the targeting session on release so the
    # release-clear cannot mint false kill credit. Weakening via
    # health_percent stays a dead path (the server only reads it
    # for the dead-or-zero check, run 025216). Quest
    # accept/progress and loot-window actuation stay manual: no
    # questgiver stands within safe arrange range of the proven
    # ground, and no deterministic host path opens a corpse loot
    # window.
    {
        "key": "xp-kill",
        "char": "mage",
        "spell": "Frostbolt",
        "spell_id": 116,
        "button": 1,
        "kind": "xp",
        "sensor_cmd": "/rig xpwatch Frostbolt",
        "expect": "RESULT|PASS|xpwatch",
        # JEF-272: the XP rise must tie to kill credit — a rise
        # with no clearing kill never passes.
        "expect_re": r"RESULT\|PASS\|xpwatch\|.*kill=true",
        "set_level": 5,
        "click_interval": 6.0,
        "recast_release": True,
        "no_tab": True,
        "opt_in": True,
    },
    # Opt-in, JEF-261 corpse/ghost family: the mage de-leveled to
    # 5 at 10 HP dies to the arranged dummy's retaliation, releases
    # via RepopMe, and PASSes as a ghost; the host then asserts
    # the corpse row, camps as a ghost, asserts the saved-ghost
    # flags, re-enters as a ghost, and SQL-revives. Corpse reclaim
    # past the 30 s delay stays in the death wire probe
    # (scripted driver walks back). JEF-272: deathwatch tracks
    # the victim's HP, so a timeout distinguishes a miss (no HP
    # drop) from non-retaliation (drop, no death) in the RESULT
    # detail. JEF-274: the mage arranges IN MELEE (2.5 yd, the
    # death wire probe's approach distance) instead of the
    # ranged ray — run 112428 proved the pull lands from range
    # (thp 61) but the stationary movement_type-0 dummy never
    # closes 24 yd in 90 s, so the 10-HP mage waits untouched.
    # Melee-in-place retaliation needs no chase. spell_id/button
    # make the pull-spell grant explicit (was a persisted row).
    {
        "key": "death",
        "char": "mage",
        "spell": "deathwatch",
        "spell_id": 133,
        "button": 0,
        "kind": "death",
        "expect": "RESULT|PASS|deathwatch",
        "set_level": 5,
        "death_hp": 10,
        "arrange_dist": 2.5,
        "arrange_dz": 1.0,
        "opt_in": True,
    },
    # Opt-in, JEF-274 trainer family: the mage learns one real
    # spell from a spawned class trainer (Khelden Bremen, entry
    # 198, arena-placed like a dummy with the same read-back +
    # uniqueness discipline). Interact by name-target plus
    # target-portrait right-click (fixed UI), gossip option and
    # trainer rows at fixed default-layout coordinates, Train
    # button, spellbook panel as the client-observable proof.
    # Verdict is DB-grade: exactly the taught spell row appears
    # in character_spell and money drops by its cost (wire opcodes
    # CMSG_TRAINER_LIST/BUY_SPELL are server-implemented; the
    # loopback trainer suite covers the packet layer). Stays
    # opt-in: a scripted choreography proof, not a protocol gate.
    {
        "key": "trainer-learn",
        "char": "mage",
        "spell": "trainer",
        "kind": "trainer",
        "expect": "RESULT|PASS|trainer",
        "fund_to": 10000,
        # Taught spell + tuition, both measured in run 122402
        # (row 1 Arcane Intellect R1, cost 10c, learned line in
        # chat). The arrange deletes this row pre-start so every
        # run re-learns it deterministically.
        "teach_spell": 1459,
        "teach_cost": 10,
        "opt_in": True,
        "flushed_exempt": True,
    },
    # Opt-in, JEF-275 player-systems family: the mage equips a
    # granted Blood Ring (+5 STA) from the backpack via real
    # client input (/script UseContainerItem at the chat box —
    # the same CMSG_AUTOEQUIP_ITEM a right-click sends). Verdict
    # is DB-grade (inventory row at finger1) plus the
    # addon-observed link change and the +50 max HP rise. Wire
    # opcodes for equip are server-implemented (loopback equip
    # probe); bank deposit/withdraw stays manual/atlas —
    # CMSG_AUTOBANK_ITEM/CMSG_AUTOSTORE_BANK_ITEM have no server
    # dispatch and no banker stands on the arena. Stays opt-in:
    # a scripted inventory proof, not a protocol gate.
    {
        "key": "equip-stat",
        "char": "mage",
        "spell": "Blood Ring",
        "kind": "gear",
        "min_level": 19,
        "expect": "RESULT|PASS|gearwatch",
        "expect_re": r"RESULT\|PASS\|gearwatch\|equip\|.*\|now=4998\|.*matched=1",
        "opt_in": True,
    },
    # Opt-in, JEF-264 visual gate: Fireball on the proven mage
    # geometry (button 0, stock coordinate), but the verdict is
    # the stock cast bar FILLING OVER TIME in a locally decoded
    # in-container frame burst — not just the sensor's
    # health-drop PASS. The burst never steers: the walk/click
    # loop still runs off the addon colour strip, and the bar
    # pixels are only asserted post-logout. Stays opt-in: it is
    # a rendering proof, not a protocol gate, and llvmpipe is
    # the only renderer measured so far.
    {
        "key": "castbar",
        "char": "mage",
        "spell": "Fireball",
        "spell_id": 133,
        "button": 0,
        "kind": "visual",
        "opt_in": True,
    },
    # Opt-in only (JEF-259b stuck-cast-state regression): three
    # timed casts (Fireball, Frostbolt, Fireball) in ONE world
    # session with NO relog reset between casts. Each next cast
    # starts only after the previous terminal signal plus a
    # normal GCD. JEF-259 documents that build 5875 never fires
    # completion STOP and holds the cast bar full after PASS, so
    # a recast in the same session can block with "Another
    # action is in progress" — this case must FAIL (with
    # RigPilot RESULT lines plus a screenshot) when the 2nd or
    # 3rd cast cannot start. Stays opt-in until green
    # end-to-end (its no-reset inter-cast pacing is the wedge
    # detector; the default in-session reset is separate).
    {
        "key": "multi-cast",
        "char": "mage",
        "multicast": True,
        "spell": "MultiCast",
        "casts": [
            {"spell": "Fireball", "spell_id": 133, "button": 0},
            {"spell": "Frostbolt", "spell_id": 116, "button": 1},
            {"spell": "Fireball", "spell_id": 133, "button": 0},
        ],
        "opt_in": True,
    },
    # Opt-in, JEF-291 D13 blocked-half proof: the Factory Door
    # wall (WALL_GO) stands mid-ray between the mage arrange spot
    # and the wolf dummy. Geometry is identical to the default
    # batch (19 yd, in range), but the S1 cast LOS arm must
    # refuse every cast through the wall. The verdict is the
    # addon's loswatch silent-window PASS (range proven, zero
    # STARTs, zero damage across 60 s): build 5875 never
    # surfaces SMSG_CAST_RESULT as a UI error (out-of-range
    # runs show none), so no positive block event exists. The
    # wall-less default batch is the positive control (same
    # spells land there, same click path). Stays opt-in: a
    # negative-half proof, not a protocol gate. Never walks:
    # stepping around the wall would invalidate the block.
    {
        "key": "los-wall",
        "char": "mage",
        "spell": "Fire Blast",
        "spell_id": 2136,
        "button": 3,
        "kind": "loswall",
        "opt_in": True,
        "expect": "RESULT|PASS|loswatch",
        "expect_re": r"RESULT\|PASS\|loswatch\|blocked\|.*target=Timber Wolf",
    },
    # Opt-in, JEF-291 D40 button-4 input control: the keybind
    # path ("5") activates the same button without mouse
    # coordinates. Proves the spell+server when the click
    # coordinate goes silent (chatcast trigger below proved
    # the server innocent first: /cast START + kill).
    {
        "key": "keypress-pyro",
        "char": "mage",
        "spell": "Pyroblast",
        "spell_id": 11366,
        "button": 4,
        "kind": "damage",
        "keypress": "5",
        "click_interval": 10.0,
        "no_tab": True,
        "opt_in": True,
        "expect": "RESULT|PASS|sensor|Pyroblast",
        "expect_re": r"RESULT\|PASS\|sensor\|Pyroblast\|target-gone-after-band",
    },
    # Opt-in, JEF-291 D40 dead-click oracle: one-shot dump of
    # action slot 5's usable/mana/range/cooldown/current state
    # (the facts behind the stock button art) at the arranged
    # spot with the wolf targeted. Pyroblast rides along for
    # the grant so the slot holds the arranged spell. The
    # verdict is post-logout: the ACTSTATE line is recorded.
    {
        "key": "actstate-5",
        "char": "mage",
        "spell": "Pyroblast",
        "spell_id": 11366,
        "button": 4,
        "kind": "actstate",
        "slot": 5,
        "opt_in": True,
        "expect": "ACTSTATE|slot=5",
        # JEF-291 D40 hitbox map: hover each candidate x over
        # the button row and screenshot the tooltip, pinning
        # the true hitbox when clicks go silent. 24/138 are
        # known-good controls (fireball/fire-blast tooltips must
        # appear — proving mouse mapping and tooltip delivery).
        "hover_xs": [24, 138, 160, 176, 196, 216],
    },
    # Opt-in, JEF-291 D15 area-flag proof: the addon dumps the
    # client's resolved zone texts at the arranged arena spot
    # (GM Island, AreaTable 876). The verdict is post-logout:
    # the ZONE line names the pinned zone. Tavern entry and
    # GO-interact stays manual: no rest-flagged area and no
    # lootable/gossip GO exist on the arena (all 42 tavern
    # triggers are map 0; arena GOs are chairs + one mailbox
    # with no deterministic verdict path), so there is nothing
    # to arrange into.
    {
        "key": "zone-read",
        "char": "mage",
        "spell": "zonewatch",
        "kind": "zone",
        "opt_in": True,
        "expect": "ZONE|zone=GM Island",
    },
]


def create_dummy(info: str, char_key: str) -> dict:
    """Insert the character's stationary arena dummy (JEF-271).

    Fixed GM Island coordinates from CHARACTERS (arena_dummy) — no
    live-spawn source lookup, no home-anchored offsets. Must run
    before server start so the spawn loads.
    The caller deletes the row again in teardown."""
    char = CHARACTERS[char_key]
    dummy_guid = int(char["dummy_guid"])
    # Unique-name dummy (JEF-260/JEF-257, preserved): the inserted
    # row carries dummy_entry whose name is unique map-wide, so
    # /target can only acquire the dummy. Vanilla Lua cannot
    # target by GUID — no GUID targeting is implemented or
    # claimed anywhere; GUIDs appear only as host/DB evidence.
    target_name = str(char["target"])
    dummy_entry = int(char["dummy_entry"])
    dummy_x, dummy_y, dummy_z = (float(v) for v in char["arena_dummy"])
    ray_x, ray_y = (float(v) for v in char["arena_ray"])
    # The dummy faces its arranged player (down the arrange ray);
    # the death case relies on dummy retaliation melee.
    facing = math.atan2(ray_y, ray_x)
    if facing < 0:
        facing += 2 * math.pi
    respawn_min, respawn_max = (int(v) for v in char.get("dummy_respawn", (120, 120)))
    # Stationary dummy (movement_type 0, wander 0), full health,
    # widest patch window (0/10, as the live rows carry) so the
    # entry's template patch rows (69/0, 113/0+7) always resolve.
    # Respawn seconds are per character: fast for the mage
    # kill-blow path (fire-blast kills the remainder, pyroblast
    # runs against the respawn), slow for the warrior (Rend
    # never kills in the wedge era; matches the retired source
    # rows' 180/180).
    server.sql(info, "mangos", f"DELETE FROM creature WHERE guid={dummy_guid}")
    # Fencepost hygiene: a dummy killed during a run leaves a
    # future-dated characters.creature_respawn row that suppresses
    # the spawn at the next boot (the dummy boots invisible inside
    # the delay window). Clear it here (pre-server-start) and again
    # in teardown (delete_dummy). Both arena dummies share this
    # path; the DELETE is a no-op when no row exists.
    server.sql(info, "characters", f"DELETE FROM creature_respawn WHERE guid={dummy_guid}")
    server.sql(
        info,
        "mangos",
        "INSERT INTO creature (guid,id,id2,id3,id4,id5,map,position_x,position_y,"
        "position_z,orientation,spawntimesecsmin,spawntimesecsmax,wander_distance,"
        "health_percent,mana_percent,movement_type,spawn_flags,visibility_mod,"
        "patch_min,patch_max) "
        f"VALUES ({dummy_guid},{dummy_entry},0,0,0,0,{int(char['map'])},{dummy_x:.3f},{dummy_y:.3f},"
        f"{dummy_z:.3f},{facing:.5f},{respawn_min},{respawn_max},0,100,100,0,"
        f"0,0,0,10)",
    )
    # Fail fast on silent SQL: read the row back and prove the
    # dummy landed where computed (JEF-257: never burn a rig run
    # on an arrange that did not take).
    placed = server.sql(
        info,
        "mangos",
        f"SELECT position_x,position_y,position_z FROM creature WHERE guid={dummy_guid}",
    )
    try:
        px, py, pz = (float(v) for v in placed.split("\t")[:3])
    except ValueError:
        raise RuntimeError(f"dummy {dummy_guid} row missing after INSERT: {placed!r}")
    if abs(px - dummy_x) > 0.02 or abs(py - dummy_y) > 0.02 or abs(pz - dummy_z) > 0.02:
        raise RuntimeError(
            f"dummy {dummy_guid} misplaced: want ({dummy_x:.3f},{dummy_y:.3f},{dummy_z:.3f}) "
            f"got ({px:.3f},{py:.3f},{pz:.3f})"
        )
    # Fail fast on a suppressed spawn: prove no future-dated
    # respawn row survives for this guid (load_respawn_table keeps
    # respawn_time > now and holds the spawn until then). The
    # server is not started yet, so nothing can re-insert one.
    leftover = server.sql(
        info,
        "characters",
        f"SELECT guid,respawn_time FROM creature_respawn WHERE guid={dummy_guid}",
    )
    if leftover.strip():
        raise RuntimeError(f"dummy {dummy_guid} has a suppressing respawn row: {leftover!r}")
    # Preflight uniqueness (JEF-271 hard rule): vanilla Lua cannot
    # target by GUID, so ambiguity is made impossible by arena
    # choice + unique entry/name — and proven here before the
    # server starts: exactly one live row may carry the dummy's
    # name on the arena map (the dummy itself), else a
    # same-name wanderer could steal /target or Tab. Zero means
    # the INSERT did not take; more than one means the name is
    # no longer unique (fail fast, never burn a rig run).
    same_name = server.sql(
        info,
        "mangos",
        "SELECT COUNT(*) FROM creature c JOIN creature_template ct ON ct.entry=c.id "
        f"AND ct.`patch`=c.patch_min WHERE ct.name='{target_name}' AND c.map={int(char['map'])}",
    )
    if same_name.strip() != "1":
        raise RuntimeError(
            f"dummy {dummy_guid} name {target_name!r} not unique on map {int(char['map'])}: count={same_name!r}"
        )
    return {
        "char": char_key,
        "spawn_guid": dummy_guid,
        "arena": [dummy_x, dummy_y, dummy_z],
        "entry": dummy_entry,
        "map": int(char["map"]),
        "position": [dummy_x, dummy_y, dummy_z],
    }


def delete_dummy(info: str, dummy_guid: int) -> None:
    server.sql(info, "mangos", f"DELETE FROM creature WHERE guid={dummy_guid}")
    # Fencepost hygiene (see create_dummy): a dummy killed during
    # the run leaves a future-dated respawn row that would suppress
    # the next boot's spawn — clear it in teardown too.
    server.sql(info, "characters", f"DELETE FROM creature_respawn WHERE guid={dummy_guid}")


# JEF-275 player-systems family: one deterministic equip case.
# Blood Ring (entry 4998, +5 stamina) granted into backpack slot
# 31 (client container (0, 9)) under a fixed grant guid, equipped
# via host-typed /script UseContainerItem — the real client path
# (same wire as right-clicking the bag item), no unmeasured bag
# pixels. The arrange leaves both finger slots empty and fails
# fast naming any occupant; Lua equipment id 11 (finger1) is
# server slot 10. Marginal +5 STA above 20 stamina is +50 max HP
# (health_bonus_from_stamina in mangos-entities), asserted from
# the gearwatch PASS detail plus DB read-back.
GEAR_GRANT_GUID = 950010
GEAR_ITEM_ENTRY = 4998
GEAR_BAG_SLOT = 31  # server slot; client container slot 9 (31 - 22)
GEAR_LUA_SLOT = 11  # finger1; server equipment slot 10
GEAR_SERVER_SLOT = 10
GEAR_EXPECT_RISE = 50


# JEF-274 trainer fixture: a real class-trainer entry spawned on
# the arena like a dummy (fixed coordinates, pre-server-start,
# deleted in teardown). Distinct from the combat dummy: friendly,
# never damaged, only talked to.
TRAINER_NPC = {
    "guid": 990707,
    "entry": 198,  # Khelden Bremen, Stormwind mage trainer (faction 12)
    "name": "Khelden Bremen",
    # 3.5 yd north of the mage arrange spot, on the same ray:
    # server ground 9.80 (oracle-probed), inside gossip range.
    "pos": (16224.0, 16235.5, 9.80),
    "map": 1,
}


def create_npc(info: str, guid: int, entry: int, name: str, pos: tuple, facing: float, map_id: int = 1) -> dict:
    """Insert one stationary arena NPC (JEF-274 trainer pattern).

    Same discipline as create_dummy: pre-server-start INSERT,
    coordinate read-back, unique-name preflight (exactly 1 live
    row with this name on the map), respawn-row hygiene. The
    caller deletes the row again in teardown."""
    x, y, z = (float(v) for v in pos)
    server.sql(info, "mangos", f"DELETE FROM creature WHERE guid={int(guid)}")
    server.sql(info, "characters", f"DELETE FROM creature_respawn WHERE guid={int(guid)}")
    server.sql(
        info,
        "mangos",
        "INSERT INTO creature (guid,id,id2,id3,id4,id5,map,position_x,position_y,"
        "position_z,orientation,spawntimesecsmin,spawntimesecsmax,wander_distance,"
        "health_percent,mana_percent,movement_type,spawn_flags,visibility_mod,"
        "patch_min,patch_max) "
        f"VALUES ({int(guid)},{int(entry)},0,0,0,0,{int(map_id)},{x:.3f},{y:.3f},"
        f"{z:.3f},{facing:.5f},120,120,0,100,100,0,"
        f"0,0,0,10)",
    )
    placed = server.sql(
        info,
        "mangos",
        f"SELECT position_x,position_y,position_z FROM creature WHERE guid={int(guid)}",
    )
    try:
        px, py, pz = (float(v) for v in placed.split("\t")[:3])
    except ValueError:
        raise RuntimeError(f"npc {guid} row unreadable after INSERT: {placed!r}")
    if abs(px - x) > 0.02 or abs(py - y) > 0.02 or abs(pz - z) > 0.02:
        raise RuntimeError(f"npc {guid} misplaced: want ({x:.3f},{y:.3f},{z:.3f}) got ({px:.3f},{py:.3f},{pz:.3f})")
    same_name = server.sql(
        info,
        "mangos",
        "SELECT COUNT(*) FROM creature c JOIN creature_template ct ON ct.entry=c.id "
        f"AND ct.`patch`=c.patch_min WHERE ct.name='{name}' AND c.map={int(map_id)}",
    )
    if same_name.strip() != "1":
        raise RuntimeError(f"npc {guid} name {name!r} not unique on map {int(map_id)}: count={same_name!r}")
    return {"spawn_guid": int(guid), "entry": int(entry), "position": [x, y, z]}


# JEF-291 D13 blocked-half fixture: a real door GO with extractor
# collision (Factory Door entry 13965, display 394 Deadminedoor01:
# ~1.8 x 8.9 x 7.4 yd bounds in temp_gameobject_models, .vmo
# present) planted mid-ray between the mage arrange spot and the
# wolf dummy. TYPE_DOOR files into the dynamic tree (not
# losOK-excluded, not server-only) and state 1 (GO_STATE_READY)
# marks it collision-enabled, so the S1 cast LOS arm refuses
# casts through it while the wall-less batch (same geometry,
# same config) stays green as the positive control. Yaw pi/2
# lays the door's long axis across the ray.
WALL_GO = {
    "guid": 990708,
    "entry": 13965,
    "name": "Factory Door",
    "pos": (16224.0, 16241.5, 10.3),
    "yaw": 1.5708,
    "map": 1,
}


def create_wall_go(info: str) -> dict:
    """Insert the D13 blocking wall (pre-server-start, like dummies).

    Same discipline as create_npc: INSERT, coordinate read-back,
    unique-name preflight (exactly 1 Factory Door on map 1).
    The caller deletes the row again in teardown."""
    guid = int(WALL_GO["guid"])
    entry = int(WALL_GO["entry"])
    x, y, z = (float(v) for v in WALL_GO["pos"])
    yaw = float(WALL_GO["yaw"])
    server.sql(info, "mangos", f"DELETE FROM gameobject WHERE guid={guid}")
    server.sql(
        info,
        "mangos",
        "INSERT INTO gameobject (guid,id,map,position_x,position_y,"
        "position_z,orientation,rotation0,rotation1,rotation2,rotation3,"
        "spawntimesecsmin,spawntimesecsmax,animprogress,state,spawn_flags,"
        "visibility_mod,patch_min,patch_max) "
        f"VALUES ({guid},{entry},1,{x:.3f},{y:.3f},{z:.3f},{yaw:.5f},"
        "0,0,0,0,900,900,100,1,0,0,0,10)",
    )
    placed = server.sql(
        info,
        "mangos",
        f"SELECT position_x,position_y,position_z FROM gameobject WHERE guid={guid}",
    )
    try:
        px, py, pz = (float(v) for v in placed.split("\t")[:3])
    except ValueError:
        raise RuntimeError(f"wall {guid} row unreadable after INSERT: {placed!r}")
    if abs(px - x) > 0.02 or abs(py - y) > 0.02 or abs(pz - z) > 0.02:
        raise RuntimeError(f"wall {guid} misplaced: want ({x:.3f},{y:.3f},{z:.3f}) got ({px:.3f},{py:.3f},{pz:.3f})")
    same_name = server.sql(
        info,
        "mangos",
        "SELECT COUNT(*) FROM gameobject g JOIN gameobject_template t ON t.entry=g.id "
        f"WHERE t.name='{WALL_GO['name']}' AND g.map=1",
    )
    if same_name.strip() != "1":
        raise RuntimeError(f"wall name {WALL_GO['name']!r} not unique on map 1: count={same_name!r}")
    return {"spawn_guid": guid, "entry": entry, "position": [x, y, z]}


def delete_wall_go(info: str, guid: int) -> None:
    """Remove the D13 wall row so the next boot spawns clean."""
    server.sql(info, "mangos", f"DELETE FROM gameobject WHERE guid={int(guid)}")


def arrange_near_dummy(info: str, dummy: dict, char_key: str, run_cases: list[dict]) -> dict:
    """Place the case character (offline) at its arrange distance.

    The character stands its arrange distance from the dummy
    along the arena ray (mage 19 yd, inside every mage spell's
    range per JEF-291 D40; warrior 3.5 yd, inside Rend's ~5 yd
    range).
    Height is the dummy's parsed ground height plus the
    character's step-down (mage +1 falls ~5 yd to the ray foot;
    warrior +8 is the proven fall-to-ground shape). An explicit
    arrange_pos pin overrides the computed spot when set.
    """
    arranged_case_keys = {case["key"] for case in run_cases}
    char = CHARACTERS[char_key]
    char_guid = int(char["guid"])
    wolf_x, wolf_y, wolf_z = dummy["position"]
    map_s = dummy["map"]
    guid_s = dummy["spawn_guid"]
    entry_s = dummy["entry"]
    # Stand the character's arrange distance from the dummy
    # along the fixed arena ray (mage 19 yd, inside every ranged
    # spell's initiation envelope on a no-crest monotonic ray;
    # warrior 3.5 yd, inside Rend's ~5 yd range). A case-level
    # arrange_dist/arrange_dz overrides the character default
    # (JEF-274: the death case arranges in melee, not on the
    # ranged ray). Height is the dummy's parsed ground height
    # plus the step-down, which falls to ground on world entry
    # (warrior +8 proven; mage +1 gentle for the 10 HP death
    # case).
    dist = float(char.get("arrange_dist", 28.0))
    dz = float(char.get("arrange_dz", 8.0))
    for case in run_cases:
        if case.get("arrange_dist") is not None:
            dist = float(case["arrange_dist"])
        if case.get("arrange_dz") is not None:
            dz = float(case["arrange_dz"])
    ray_x, ray_y = (float(v) for v in char["arena_ray"])
    length = math.hypot(ray_x, ray_y) or 1.0
    player_x = wolf_x + ray_x / length * dist
    player_y = wolf_y + ray_y / length * dist
    player_z = wolf_z + dz
    if char.get("arrange_pos"):
        player_x, player_y, player_z = (float(v) for v in char["arrange_pos"])
    facing = math.atan2(wolf_y - player_y, wolf_x - player_x)
    if facing < 0:
        facing += 2 * math.pi
    server.sql(
        info,
        "characters",
        f"UPDATE characters SET map={int(map_s)}, "
        f"position_x={player_x:.3f}, position_y={player_y:.3f}, "
        f"position_z={player_z:.3f}, orientation={facing:.5f} "
        f"WHERE guid={char_guid} AND online=0",
    )
    # Fail fast on silent SQL: read the row back and prove the
    # character landed where computed (an online=1 row or a
    # logout-save race silently skips the UPDATE and the run
    # would start from a stale spot).
    landed = server.sql(
        info,
        "characters",
        f"SELECT position_x,position_y,position_z FROM characters WHERE guid={char_guid}",
    )
    try:
        lx, ly, lz = (float(v) for v in landed.split("\t")[:3])
    except ValueError:
        raise RuntimeError(f"character {char_guid} row unreadable after arrange: {landed!r}")
    if abs(lx - player_x) > 0.02 or abs(ly - player_y) > 0.02 or abs(lz - player_z) > 0.02:
        raise RuntimeError(
            f"character {char_guid} arrange did not take: want "
            f"({player_x:.3f},{player_y:.3f},{player_z:.3f}) got ({lx:.3f},{ly:.3f},{lz:.3f})"
        )
    # The fixture mage has an empty spellbook; grant every case
    # spell and arrange its action slot so IsActionInRange works
    # as the exact range oracle for that case.
    min_level = 0
    for case in CASES:
        if case["char"] != char_key or case["key"] not in arranged_case_keys:
            continue
        min_level = max(min_level, int(case.get("min_level", 0)))
    if min_level > 0:
        # A case spell can need a higher level than the fixture
        # character (AM rank 1 needs 8; the mage was 5. Scorch
        # rank 1 needs 22). Bump while offline; persists like the
        # granted spells and buttons below (JEF-258).
        server.sql(
            info,
            "characters",
            f"UPDATE characters SET level=GREATEST(level, {min_level}) WHERE guid={char_guid} AND online=0",
        )
    # Grant every run case's spell and slot (idempotent:
    # INSERT IGNORE / REPLACE, so re-runs only re-assert persisted
    # rows). The old code granted a single loop-leftover case
    # inside the min_level block — and nothing at min_level 0 —
    # so tranche-1 survived on rows persisted by earlier runs and
    # any fresh spell (JEF-260 Fire Blast, Scorch) would arrange
    # an empty slot. Multi-cast rides the casts block below.
    # JEF-261: spell-less multicasts carry no spell_id (the
    # death kind carries its pull spell since JEF-274).
    for case in CASES:
        if case["char"] != char_key or case["key"] not in arranged_case_keys:
            continue
        if case.get("multicast") or "spell_id" not in case:
            continue
        server.sql(
            info,
            "characters",
            f"INSERT IGNORE INTO character_spell (guid, spell) VALUES ({char_guid}, {int(case['spell_id'])})",
        )
        server.sql(
            info,
            "characters",
            "REPLACE INTO character_action (guid, button, action, type) "
            f"VALUES ({char_guid}, {int(case['button'])}, {int(case['spell_id'])}, 0)",
        )
    # Additive only: a multi-cast case needs every cast's spell
    # granted and slotted, independent of the min_level block
    # above (which only handles single-spell cases and is left
    # untouched). Idempotent: spells persist across runs like
    # the single-case grants.
    for case in CASES:
        if case["char"] != char_key or case["key"] not in arranged_case_keys:
            continue
        for cast in case.get("casts", []):
            server.sql(
                info,
                "characters",
                f"INSERT IGNORE INTO character_spell (guid, spell) VALUES ({char_guid}, {int(cast['spell_id'])})",
            )
            server.sql(
                info,
                "characters",
                "REPLACE INTO character_action (guid, button, action, type) "
                f"VALUES ({char_guid}, {int(cast['button'])}, {int(cast['spell_id'])}, 0)",
            )
    # Fixture repair (JEF-257): an equipped slot whose instance
    # row disagrees with the inventory (wrong owner/item, zero
    # durability debris) loads as an empty slot — Groktar's main
    # hand 880601 was item 3928/owner 0/dur 0 while the inventory
    # declares Doomulus Prime 22348, so the client red-flagged
    # "Requires Melee Weapon" and every Rend click died
    # (pilot-20261207-003028: bands 1111/arange 1 held, Rend
    # never landed, 10x "Another action is in progress").
    # Reconcile only mismatched rows; legitimately worn gear is
    # untouched. Idempotent: consistent rows match 0 rows.
    server.sql(
        info,
        "characters",
        "UPDATE item_instance ii JOIN character_inventory ci ON ci.item_guid = ii.guid "
        f"SET ii.owner_guid = {char_guid}, ii.item_id = ci.item_id, "
        "ii.durability = (SELECT max_durability FROM mangos.item_template "
        "WHERE entry = ci.item_id LIMIT 1) "
        f"WHERE ci.guid = {char_guid} AND ci.bag = 0 AND ci.slot < 19 "
        f"AND (ii.owner_guid != {char_guid} OR ii.item_id != ci.item_id)",
    )
    return {
        "spawn_guid": int(guid_s),
        "entry": int(entry_s),
        "wolf": [wolf_x, wolf_y, wolf_z],
        "player": [player_x, player_y, player_z],
        "facing": facing,
    }


def chatlog_text() -> str:
    return rig.dexec(
        "sh",
        "-c",
        "cat /rig/client/Logs/WoWChatLog.txt 2>/dev/null || true",
        check=False,
    )


def wait_result(needle: str, timeout: float) -> str:
    """Wait for a RigPilot RESULT line containing needle in chat log."""

    def probe() -> str:
        hits = [
            line
            for line in chatlog_text().splitlines()
            if needle in line and ("RIGRESULT" in line or "RESULT|" in line)
        ]
        return hits[-1] if hits else ""

    return golden.wait_until(probe, timeout, interval=2)


def collect_pilot_files(ad: pathlib.Path) -> None:
    golden.collect_client_logs()
    rig.dexec(
        "sh",
        "-c",
        "find /rig/client/WTF -name 'RigPilot.lua' "
        "-exec cp {} /artifacts/client-logs/RigPilot-SavedVariables.lua \\; "
        "2>/dev/null || true",
        check=False,
    )


def dismiss_blocked() -> None:
    """Click Ignore on a possible addon-blocked popup (harmless sky
    click at the same coordinates when no popup is present)."""
    rig.click(583, 227)
    time.sleep(1)


def status_color() -> str:
    """Decode RigPilot's solid-colour status strip from a 1px crop."""
    out = rig.dexec(
        "sh",
        "-c",
        "import -window root /tmp/rigpix.png 2>/dev/null && "
        "convert /tmp/rigpix.png -crop 12x12+6+216 +repage -resize 1x1! txt:-",
        check=False,
    )
    match = re.search(r"#([0-9A-Fa-f]{6})", out)
    if not match:
        return "unknown"
    raw = match.group(1)
    r, g, b = (int(raw[i : i + 2], 16) for i in (0, 2, 4))
    if g > 170 and r < 110 and b < 110:
        return "green"
    if r > 170 and g > 170 and b < 110:
        return "yellow"
    if r > 170 and b > 170:
        return "magenta"
    if r > 170:
        return "red"
    if max(r, g, b) < 60:
        return "black"
    return f"rgb({r},{g},{b})"


def key_down(key_name: str) -> None:
    rig.dexec("xdotool", "keydown", key_name)


def key_up(key_name: str) -> None:
    rig.dexec("xdotool", "keyup", key_name)


def read_results(ad: pathlib.Path) -> str:
    text = ""
    for rel in ("client-logs/WoWChatLog.txt", "client-logs/RigPilot-SavedVariables.lua"):
        path = ad / rel
        if path.exists():
            text += path.read_text(errors="replace") + "\n"
    return text


def selected_cases() -> list[dict]:
    wanted: list[str] = []
    args = sys.argv[1:]
    for i, arg in enumerate(args):
        if arg == "--case" and i + 1 < len(args):
            wanted.extend(args[i + 1].split(","))
    if not wanted:
        return [case for case in CASES if not case.get("opt_in")]
    by_key = {case["key"]: case for case in CASES}
    unknown = [key for key in wanted if key not in by_key]
    if unknown:
        raise RuntimeError(f"unknown case(s): {', '.join(unknown)}")
    return [by_key[key] for key in wanted]


# Pre-cast spawn-ground gate (JEF-257 rework, melee
# arrangements only — see MELEE_GATE_DIST): a buried spawn
# reads red (target held, out of range) or black (no target) at
# spawn and never reaches yellow — pilot-20261206-234318 burned
# the full 60 s loop on red->black with START=0. Fail fast as
# arrange-invalid instead: a bounded settle covers target-
# acquisition lag, then a genuine addon RESULT|FAIL line (via
# /rig stop with the cause) plus a dedicated screenshot.
# Returns None when the spawn stands (proceed to the cast loop)
# or a short cause string when arrange-invalid. Screenshots stay
# the void evidence for eyes — the rig does not pass/fail on
# pixels (see rig README); the strip is the exact range oracle,
# and no-yellow-in-window cannot pass anyway (the cast loop
# only clicks on yellow).
SPAWN_GROUND_SECS = 15.0
# The spawn-ground gate is melee-only: ranged cases legitimately
# start red and walk into range, so only arrangements at or
# inside melee distance fail fast here (JEF-257 disposition).
MELEE_GATE_DIST = 5.0


def spawn_ground_gate(steps: golden.Steps, key: str, initial: str) -> str | None:
    """Bounded pre-cast spawn check. See SPAWN_GROUND_SECS comment."""
    if initial in ("yellow", "green", "magenta"):
        steps.record(f"{key}-spawn-ground-gate", True, f"{initial} at spawn, spawn stands")
        return None
    last = initial
    deadline = time.time() + SPAWN_GROUND_SECS
    while time.time() < deadline:
        time.sleep(1.0)
        last = status_color()
        if last in ("yellow", "green", "magenta"):
            steps.record(f"{key}-spawn-ground-gate", True, f"{last} within settle, spawn stands")
            return None
        if last == "black":
            rig.key("Tab")  # acquisition lag, not arrange: re-acquire while settling
    cause = "no-target-at-spawn" if last == "black" else "out-of-range-at-spawn"
    steps.record(
        f"{key}-spawn-ground-gate",
        False,
        f"arrange-invalid: {cause} (initial={initial} final={last})",
    )
    return cause


def run_spell_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """One adaptive spell case inside the current world session.

    JEF-261: cases may override the sensor command (`sensor_cmd`,
    e.g. `/rig xpwatch Fireball`) and the flushed-PASS substring
    (`expect`); the walk/click/strip loop is shared.
    """
    key = case["key"]
    sensor_cmd = case.get("sensor_cmd") or f"/rig sensor {case['spell']}"
    if not case.get("sensor_cmd") and case.get("band"):
        sensor_cmd += f" {case['band']}"
    golden.chat(sensor_cmd)
    time.sleep(2)
    # Target the arranged spawn by name; bare Tab picks whatever
    # creature happens to be nearest, which may not lie along the
    # arranged facing ray the walk loop follows.
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-target")
    initial = status_color()
    steps.record(f"{key}-sensor-target", initial in ("red", "yellow"), initial)

    # Melee-only gate: ranged cases start red and walk in via
    # the loop below, so they skip the fail-fast gate.
    gate_cause = None
    if float(CHARACTERS[case["char"]].get("arrange_dist", 28.0)) <= MELEE_GATE_DIST:
        gate_cause = spawn_ground_gate(steps, key, initial)
    if gate_cause is not None:
        golden.chat(f"/rig stop arrange-invalid-{gate_cause}")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-arrange-invalid")
        print(f"PILOT-ARRANGE-INVALID ({key}): {gate_cause}")
        return {
            "case": key,
            "spell": case["spell"],
            "spell_id": case["spell_id"],
            "button": case["button"],
            "initial": initial,
            "final": status_color(),
            "saw_yellow": False,
            "ok": False,
            "arrange_invalid": True,
            "gate_cause": gate_cause,
            # No sensor was issued on this path, so the
            # post-logout segment verifier pairs no segment.
            "sensed": False,
        }

    saw_yellow = initial == "yellow"
    final_color = initial
    moving = False
    last_cast = 0.0
    last_tab = 0.0
    precast_done = not case.get("precast")
    # Per-case click override (JEF-260): escape hatch when a
    # bar slot's stock 24+38*N coordinate proves dead; unused
    # while every case initiates on-formula.
    click_x = int(case.get("click_x", 24 + 38 * int(case.get("click_slot", case["button"]))))
    rig.key("KP_Divide")  # walk: poll overshoot stays in spell range
    try:
        deadline = time.time() + 60
        while time.time() < deadline:
            final_color = status_color()
            if final_color in ("green", "magenta"):
                break
            if final_color == "yellow":
                saw_yellow = True
                if moving:
                    key_up("w")
                    moving = False
                if not precast_done:
                    golden.chat(case["precast"])
                    precast_done = True
                    last_cast = time.time()
                elif time.time() - last_cast >= float(case.get("click_interval", 2.0)):
                    if case.get("recast_release") and last_cast > 0:
                        # JEF-274 mid-case wedge clear: the stuck 5875
                        # bar blocks every timed recast in one session,
                        # so clear before every reclick (never the first
                        # — nothing is stuck yet). Release also clears
                        # the target, so re-acquire by name right after
                        # (recast cases are no_tab and never Tab).
                        rig.key("Escape")
                        golden.chat("/rig release")
                        time.sleep(2)
                        golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
                        time.sleep(2)
                    trigger_cast(case, click_x)
                    last_cast = time.time()
            elif final_color == "red":
                if case.get("pulse"):
                    rig.hold("w", 0.7)
                elif not moving:
                    key_down("w")
                    moving = True
            elif final_color == "black":
                if moving:
                    key_up("w")
                    moving = False
                # Kill-blow cases (JEF-260 no_tab) never Tab: the
                # sensor's target-gone-after-band verdict exists
                # for one-shot kills, but a Tab re-acquire lands
                # in ~50 ms and steals it 6/6 times (run
                # 014829) — plus Tab can grab a wrong-name
                # wanderer and PASS on the wrong target.
                if not case.get("no_tab") and time.time() - last_tab >= 3.0:
                    rig.key("Tab")
                    last_tab = time.time()
            time.sleep(0.2)
    finally:
        if moving:
            key_up("w")
        rig.key("KP_Divide")  # back to run
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    ok = final_color == "green"
    steps.record(f"{key}-close", saw_yellow, f"initial={initial} final={final_color}")
    steps.record(f"{key}-cast", ok, final_color or "no terminal colour")
    return {
        "case": key,
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "button": case["button"],
        "initial": initial,
        "final": final_color,
        "saw_yellow": saw_yellow,
        "ok": ok,
        # JEF-261: flushed-PASS substring override (xpwatch etc.).
        "expect": case.get("expect") or f"RESULT|PASS|sensor|{case['spell']}",
        # JEF-272: optional anti-vacuity regex from the case
        # (xpwatch kill=true); None keeps the plain substring.
        "expect_re": case.get("expect_re"),
    }


def trigger_cast(case: dict, click_x: int) -> None:
    """Fire one cast attempt: mouse click, keybind, or typed /cast.

    JEF-291 D40: the typed /cast path (CastSpellByName) bypasses
    the action button entirely, and the keybind path ("5")
    activates the same button without mouse coordinates — so a
    dead button coordinate cannot eat the attempt either way.
    The sensor, strip, and segment verifier are identical for
    all three fingers; keypress stays closest to the original
    (same button), chatcast is the button-independent control.
    """
    if case.get("chatcast"):
        golden.chat(f"/cast {case['spell']}")
    elif case.get("keypress"):
        rig.key(str(case["keypress"]))
    else:
        rig.click(click_x, 744)


def run_loswall_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Blocked-LOS proof: identical geometry, wall present, no cast lands.

    Arms the addon's loswatch (range oracle on the spell slot),
    targets the wolf, and clicks the instant Fire Blast steadily
    across the watch window. Every cast must be refused
    server-side (S1 LOS arm) with no client-visible event at
    all — the loswatch PASS mints on the silent window (range
    proven, zero STARTs, zero damage). Never walks: stepping
    around the wall would invalidate the block, so a non-yellow
    start fails fast as arrange-invalid. The strip terminal (green) is the live
    verdict; the flushed PASS line plus zero SPELLCAST_START is
    asserted post-logout in main().
    """
    key = case["key"]
    golden.chat(f"/rig loswatch {case['spell']}")
    time.sleep(2)
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-target")
    initial = status_color()
    if initial != "yellow":
        steps.record(f"{key}-sensor-target", False, f"want yellow, got {initial}")
        golden.chat("/rig stop loswall-not-in-range")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-arrange-invalid")
        print(f"PILOT-ARRANGE-INVALID ({key}): not-in-range-at-spawn")
        return {
            "case": key,
            "kind": "loswall",
            "spell": case["spell"],
            "spell_id": case["spell_id"],
            "initial": initial,
            "final": status_color(),
            "ok": False,
            "expect": case.get("expect") or "RESULT|PASS|loswatch",
            "expect_re": case.get("expect_re"),
        }
    steps.record(f"{key}-sensor-target", True, initial)
    click_x = int(case.get("click_x", 24 + 38 * int(case.get("click_slot", case["button"]))))
    saw_green = False
    attempts = 0
    # The blocked PASS mints on the addon's 60 s window; wait it
    # out with margin, clicking steadily on yellow.
    deadline = time.time() + 80
    last_cast = 0.0
    while time.time() < deadline:
        final_color = status_color()
        if final_color == "green":
            saw_green = True
            break
        if final_color == "yellow" and time.time() - last_cast >= 3.0:
            rig.click(click_x, 744)
            attempts += 1
            last_cast = time.time()
        time.sleep(0.2)
    steps.record(f"{key}-attempts", attempts >= 5, f"clicks sent={attempts}")
    if not saw_green:
        golden.chat("/rig stop loswall-no-block-error")
        time.sleep(3)
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    final_color = status_color()
    ok = final_color == "green"
    steps.record(f"{key}-blocked", ok, f"final={final_color}")
    return {
        "case": key,
        "kind": "loswall",
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "initial": initial,
        "final": final_color,
        "ok": ok,
        "expect": case.get("expect") or "RESULT|PASS|loswatch",
        "expect_re": case.get("expect_re"),
    }


def run_actstate_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Dead-click oracle: dump the action slot state, no cast.

    Targets the wolf (so range/usable read against the live
    target), issues one-shot /rig actstate, and screenshots.
    The verdict is post-logout (the ACTSTATE line).
    """
    key = case["key"]
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    golden.chat(f"/rig actstate {int(case.get('slot', 5))}")
    time.sleep(4)
    golden.shot_checked(steps, f"{index:02d}-{key}-actstate")
    for hx in case.get("hover_xs") or []:
        rig.dexec("xdotool", "mousemove", str(int(hx)), "735")
        time.sleep(2)
        golden.shot_checked(steps, f"{index:02d}-{key}-hover-{int(hx)}")
    steps.record(f"{key}-dumped", True, "actstate issued")
    return {
        "case": key,
        "kind": "actstate",
        "spell": case["spell"],
        "initial": "n/a",
        "final": "green",
        "ok": True,
        "expect": case.get("expect") or "ACTSTATE|slot=",
    }


def run_zone_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Area-flag read proof: dump the client's resolved zone texts.

    One-shot /rig zonewatch at the arranged arena spot; the
    verdict is post-logout (the ZONE line names the pinned
    zone). Always live-oks: a missing line fails the flushed
    check in main().
    """
    key = case["key"]
    golden.chat("/rig zonewatch")
    time.sleep(4)
    golden.shot_checked(steps, f"{index:02d}-{key}-zone")
    steps.record(f"{key}-dumped", True, "zonewatch issued")
    return {
        "case": key,
        "kind": "zone",
        "spell": case["spell"],
        "initial": "n/a",
        "final": "green",
        "ok": True,
        "expect": case.get("expect") or "ZONE|zone=",
    }


# Frames per visual burst (JEF-264): a pre-click negative control
# plus frames spanning the 1.5 s Fireball cast. Each in-container
# `import -window root` costs ~1 s, so back-to-back captures pace
# themselves across the cast window with no added sleeps.
VISUAL_BURST_FRAMES = 6


def run_visual_castbar_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Timed-cast visual gate: the stock bar must fill OVER TIME.

    Same proven mage geometry as the default fireball case
    (button 0, stock coordinate, 19 yd arrange), same sensor, but
    between the first click and the strip terminal the host
    captures a fixed burst of full-screen frames in-container.
    The burst never steers anything — the walk/click loop below
    reads only the addon strip, exactly like run_spell_case —
    and the bar pixels are decoded and asserted post-logout in
    main() via castbar_probe. A fizzled click (zero START, run
    224350) leaves the burst flat and fails the gate honestly;
    the sensor row still records its own verdict separately.
    """
    key = case["key"]
    golden.chat(f"/rig sensor {case['spell']}")
    time.sleep(2)
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-target")
    initial = status_color()
    steps.record(f"{key}-sensor-target", initial in ("red", "yellow"), initial)

    click_x = int(case.get("click_x", 24 + 38 * int(case.get("click_slot", case["button"]))))
    rig.key("KP_Divide")  # walk: poll overshoot stays in spell range
    burst: list[str] = []
    clicked = False
    last_cast = 0.0
    saw_yellow = initial == "yellow"
    final_color = initial
    moving = False
    last_tab = 0.0
    try:
        deadline = time.time() + 90
        while time.time() < deadline:
            final_color = status_color()
            if final_color in ("green", "magenta"):
                if clicked and len(burst) >= castbar_probe.MIN_FRAMES:
                    break
                if not clicked:
                    break
            if final_color == "yellow":
                saw_yellow = True
                if moving:
                    key_up("w")
                    moving = False
                if not clicked:
                    # Negative control first: the bar must read
                    # absent before the cast starts.
                    burst.append(f"{index:02d}-{key}-burst0.png")
                    golden.shot_checked(steps, f"{index:02d}-{key}-burst0")
                    rig.click(click_x, 744)
                    clicked = True
                    last_cast = time.time()
                    # Fill the burst back-to-back with no strip
                    # polls between frames: a health-drop
                    # terminal lands ~3 s after the click while
                    # each in-container import costs ~1 s, so
                    # polling between captures starves the burst
                    # (run 053313: green after only 3 frames).
                    # Back-to-back captures span the 1.5 s cast
                    # window; every frame belongs to this one
                    # cast because clicks stay suppressed until
                    # the burst is complete.
                    while len(burst) < VISUAL_BURST_FRAMES:
                        burst.append(f"{index:02d}-{key}-burst{len(burst)}.png")
                        golden.shot_checked(steps, f"{index:02d}-{key}-burst{len(burst) - 1}")
                elif time.time() - last_cast >= 3.0:
                    # Burst done, still yellow (fizzled first
                    # click): reclick at cast-safe spacing so the
                    # sensor verdict still gets its chance. The
                    # burst stands as captured — flat means the
                    # visual gate fails honestly.
                    rig.click(click_x, 744)
                    last_cast = time.time()
            elif final_color == "red":
                if not moving:
                    key_down("w")
                    moving = True
            elif final_color == "black":
                if moving:
                    key_up("w")
                    moving = False
                if not case.get("no_tab") and time.time() - last_tab >= 3.0:
                    rig.key("Tab")
                    last_tab = time.time()
            time.sleep(0.2)
    finally:
        if moving:
            key_up("w")
        rig.key("KP_Divide")  # back to run
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    ok = final_color == "green"
    steps.record(f"{key}-close", saw_yellow, f"initial={initial} final={final_color}")
    steps.record(f"{key}-cast", ok, final_color or "no terminal colour")
    steps.record(f"{key}-burst-captured", len(burst) >= castbar_probe.MIN_FRAMES, f"{len(burst)} frames")
    return {
        "case": key,
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "button": case["button"],
        "initial": initial,
        "final": final_color,
        "saw_yellow": saw_yellow,
        "ok": ok,
        "kind": "visual",
        "burst": burst,
        # Same sensor expectation as the damage twin: the cast
        # must genuinely land, not just render.
        "expect": f"RESULT|PASS|sensor|{case['spell']}",
    }


# Post-terminal settle before the NEXT cast's sensor baselines,
# keyed by the previous cast's spell. Rank-1 Fireball applies a
# 4 s damage dot; a fresh sensor started mid-dot instant-PASSes
# on the next tick (run 223759), so the sensor must start on
# stable health. Frostbolt applies no dot: normal GCD suffices.
DOT_SETTLE_AFTER = {"Fireball": 6.0}


# Pre-JEF-262 between-case reset via camp/re-enter: kept for
# character switches (a fresh session needs char select) and
# behind --relog-reset (baseline + fallback). A completed cast
# can leave this client reporting "Another action is in
# progress" for later casts (pilot-20261206-102739), so regen
# alone was never a reliable reset — the relog was the reset.
def relog_between_cases(
    steps: golden.Steps, info: str, account_id: int, dummies: dict, cases: list[dict], index: int
) -> None:
    golden.chat("/camp")
    back_offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
    steps.record("between-case-logout", bool(back_offline))
    next_case = cases[index]
    next_char = next_case["char"]
    if back_offline:
        # Re-arrange while offline: without a facing
        # API or target coordinates, the next case must
        # start from the same deterministic geometry.
        # Wait out the async logout save first, or it
        # overwrites the arranged orientation/position.
        time.sleep(5)
        arranged = arrange_near_dummy(info, dummies[next_char], next_char, cases)
        steps.record("between-case-rearrange", True, f"dummy guid {arranged['spawn_guid']}")
    rig.click(895, int(CHARACTERS[next_char]["row_y"]))
    time.sleep(2)
    online = golden.enter_world(info, account_id)
    steps.record(
        "between-case-reenter",
        int(CHARACTERS[next_char]["guid"]) in online,
        f"online={online}",
    )
    time.sleep(5)
    rig.click(517, 437)
    time.sleep(2)


# JEF-262: in-session reset between cases (no camp/re-enter).
# A completed cast can leave this client reporting "Another
# action is in progress" for later casts (pilot-20261206-225928
# cast2 zero-START, Rend pilot-20261207-004142 17x errors), so
# regen alone is not a reliable reset. Cancellation is real
# input: Escape cancels any client-side stuck cast UI and clears
# the target — the same key a player hammers. Readiness for the
# next spell is then gated on the addon's resetwatch
# (player-side only, no target needed): action-clear via
# IsCurrentAction on the next spell's slot, the GetSpellCooldown
# remainder, and mana percent. Proof is twofold: live (green
# strip before the next case starts) and post-logout (the
# generalized segment verifier asserts per-case START +
# terminal + zero blocked errors, and each reset row carries a
# flushed resetwatch READY line).
def run_in_session_reset(steps: golden.Steps, prev_case: dict, next_case: dict, index: int) -> dict:
    tag = f"reset-{prev_case['key']}-to-{next_case['key']}"
    next_spell = str(next_case.get("spell", ""))
    pre = status_color()
    rig.key("Escape")
    time.sleep(1)
    golden.shot_checked(steps, f"{index:02d}-{tag}-escape")
    # Addon-context clearer: Run B proved the host Escape moves
    # neither the stuck cast bar (previous spell still shown 1 s
    # later) nor the target (frame still held). SpellStopCasting
    # + ClearTarget from the slash context is the remaining
    # in-session candidate — the release screenshot shows whether
    # the bar hid, and the next cast's START is the verdict.
    golden.chat("/rig release")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{tag}-release")
    # Dot settle before the next watcher baselines: shared with
    # the multi-cast inter-cast settle, so the next sensor starts
    # on stable health. It masks nothing — a stuck cast state
    # still fails the resetwatch gate below.
    settle = DOT_SETTLE_AFTER.get(str(prev_case.get("spell", "")), 0.0)
    if settle > 0:
        steps.record(f"{tag}-settle", True, f"{settle:.0f}s after {prev_case.get('spell')}")
        time.sleep(settle)
    # Target-gated readiness: every reset waits, bounded, for a
    # live in-range target as well as player readiness
    # (resetwatch-target holds yellow till both coincide). The
    # plain ready gate is not enough: the previous case may have
    # KILLED the dummy (fire-blast kills the 16-HP remainder in
    # the no-regen in-session batch), and the next kill-blow case
    # cannot Tab onto the respawn (no_tab) while a single
    # pre-loop /target can miss a mid-respawn window — a corpse
    # shares the name but fails casts server-side, so an
    # untargeted wait would burn the next loop on a corpse.
    # Kill detection via the live RIGRESULT say is NOT used: on
    # this client addon says render as faux-language gibberish
    # in WoWChatLog.txt (042532: 8 says, all ELODERUNG-shaped),
    # so no live chatlog-say assertion can match — the strip is
    # the only live channel, and the flushed RESULT lines are
    # the post-hoc one. The unconditional wait costs ~4 s when
    # the target is already held and covers respawns (90 s bound,
    # ~17 s observed) when it is not.
    tname = CHARACTERS[next_case["char"]]["target"]
    golden.chat(f"/rig resetwatch {next_spell} target")
    golden.chat(f"/target {tname}")
    last_retarget = time.time()
    deadline = time.time() + 90
    while time.time() < deadline:
        if status_color() == "green":
            break
        if time.time() - last_retarget >= 10:
            golden.chat(f"/target {tname}")
            last_retarget = time.time()
        time.sleep(2)
    reached = status_color() == "green"
    final_color = status_color()
    golden.shot_checked(steps, f"{index:02d}-{tag}-ready")
    ok = bool(reached) and final_color == "green"
    steps.record(f"{tag}-ready", ok, f"strip={final_color} (was {pre})")
    return {
        "case": tag,
        "spell": "resetwatch",
        "initial": pre,
        "final": final_color,
        "saw_yellow": False,
        "ok": ok,
        "expect": f"RESULT|PASS|resetwatch|ready|spell={next_spell}",
    }


# --------------------------------------------------------------------------
# JEF-261 non-damage family runners.
# --------------------------------------------------------------------------

GHOST_FLAG = 0x2000


def capture_fixture(info: str, char_key: str) -> dict:
    """Snapshot the level/health/mana/money the family setup mutates."""
    char = CHARACTERS[char_key]
    row = server.sql(
        info,
        "characters",
        f"SELECT level,health,power1,money FROM characters WHERE guid={int(char['guid'])}",
    )
    level, health, power1, money = (int(v) for v in row.split("\t")[:4])
    return {"guid": int(char["guid"]), "level": level, "health": health, "power1": power1, "money": money}


def apply_case_fixture(info: str, case: dict) -> None:
    """Offline per-case fixture mutation (de-level, mana drain,
    death-spot placement). Runs while the character is offline,
    so the next login loads it. Idempotent restores happen in
    restore_fixture after the final logout."""
    char = CHARACTERS[case["char"]]
    char_guid = int(char["guid"])
    if case.get("set_level"):
        server.sql(
            info,
            "characters",
            f"UPDATE characters SET level={int(case['set_level'])} WHERE guid={char_guid} AND online=0",
        )
    if case.get("kind") == "buff":
        # A previous run's click casts for real even when its
        # watcher already terminated (022710 → 023227 carried
        # Frost Armor across sessions): purge the aura offline so
        # buffwatch baselines clean. Idempotent.
        server.sql(
            info,
            "characters",
            f"DELETE FROM character_aura WHERE guid={char_guid} AND spell={int(case['spell_id'])}",
        )
    if case.get("drain_mana_to") is not None:
        # No mana-max column exists on characters (power1 only),
        # so drain to an absolute low pool: any level-20+ mage
        # max is an order of magnitude above 100, and Evocation
        # restores in the hundreds.
        server.sql(
            info,
            "characters",
            f"UPDATE characters SET power1={int(case['drain_mana_to'])} WHERE guid={char_guid} AND online=0",
        )
    if case.get("fund_to") is not None:
        # JEF-274 trainer funding: grants tuition money offline;
        # restored post-logout via the money capture. The taught
        # spell row is deleted so every run re-learns it
        # deterministically (idempotent: missing rows match 0).
        server.sql(
            info,
            "characters",
            f"UPDATE characters SET money={int(case['fund_to'])} WHERE guid={char_guid} AND online=0",
        )
        if case.get("teach_spell") is not None:
            server.sql(
                info,
                "characters",
                f"DELETE FROM character_spell WHERE guid={char_guid} AND spell={int(case['teach_spell'])}",
            )
    if case.get("kind") == "gear":
        # JEF-275 equip-stat grant: a Blood Ring in backpack slot
        # 31 under a fixed guid. Pre-start cleanup deletes the
        # grant wherever it sits (equipped or bag) so every run
        # re-equips deterministically (idempotent: missing rows
        # match 0). Fail-fast preflights: both finger slots must
        # be empty (auto_equip would otherwise fall through to
        # finger2 and the watched slot would stay empty) and slot
        # 31 must be free.
        server.sql(
            info,
            "characters",
            f"DELETE FROM character_inventory WHERE item_guid={GEAR_GRANT_GUID}",
        )
        server.sql(info, "characters", f"DELETE FROM item_instance WHERE guid={GEAR_GRANT_GUID}")
        finger = server.sql(
            info,
            "characters",
            f"SELECT slot, item_id FROM character_inventory WHERE guid={char_guid} "
            f"AND bag=0 AND slot IN ({GEAR_SERVER_SLOT},{GEAR_SERVER_SLOT + 1})",
        )
        if finger.strip():
            raise RuntimeError(f"gear arrange blocked: finger slot occupied: {finger!r}")
        held = server.sql(
            info,
            "characters",
            f"SELECT item_guid FROM character_inventory WHERE guid={char_guid} AND bag=0 AND slot={GEAR_BAG_SLOT}",
        )
        if held.strip():
            raise RuntimeError(f"gear arrange blocked: backpack slot {GEAR_BAG_SLOT} held: {held!r}")
        server.sql(
            info,
            "characters",
            "INSERT INTO item_instance (guid,item_id,owner_guid,creator_guid,"
            "gift_creator_guid,`count`,duration,charges,flags,enchantments,"
            "random_property_id,durability,text,generated_loot) "
            f"VALUES ({GEAR_GRANT_GUID},{GEAR_ITEM_ENTRY},{char_guid},"
            "0,0,1,0,NULL,0,'',0,0,0,0)",
        )
        server.sql(
            info,
            "characters",
            "INSERT INTO character_inventory (guid,bag,slot,item_guid,item_id) "
            f"VALUES ({char_guid},0,{GEAR_BAG_SLOT},{GEAR_GRANT_GUID},{GEAR_ITEM_ENTRY})",
        )
        placed = server.sql(
            info,
            "characters",
            f"SELECT bag, slot, item_id FROM character_inventory "
            f"WHERE guid={char_guid} AND item_guid={GEAR_GRANT_GUID}",
        )
        if placed.strip() != f"0\t{GEAR_BAG_SLOT}\t{GEAR_ITEM_ENTRY}":
            raise RuntimeError(f"gear grant misplaced: want 0/{GEAR_BAG_SLOT}/{GEAR_ITEM_ENTRY} got {placed!r}")
    if case.get("kind") == "death":
        # The mage arranges in melee (case arrange_dist, the death
        # wire probe's approach distance) and dies to the dummy's
        # in-place retaliation: run 112428 proved the pull lands
        # from the 24 yd ray (thp 61) but the stationary dummy
        # never closes 24 yd in 90 s, so ranged-pull-then-wait is
        # dead. The trogg spot stays abandoned (runs 030312/030817:
        # no proximity aggro in 90 s, and the targeted trogg read
        # out of range — the live trogg never manifested). Only
        # level/health/flags change here; position comes from
        # arrange_near_dummy above, which already read-back-
        # verified it.
        server.sql(info, "characters", f"DELETE FROM corpse WHERE player_guid={char_guid}")
        server.sql(
            info,
            "characters",
            "UPDATE characters SET "
            f"level={int(case.get('set_level', 5))}, health={int(case.get('death_hp', 10))}, "
            f"death_expire_time=0, character_flags=character_flags & ~{GHOST_FLAG}, online=0 "
            f"WHERE guid={char_guid} AND online=0",
        )


def restore_fixture(info: str, capture: dict) -> None:
    """Undo apply_case_fixture after the final logout (offline)."""
    if not capture:
        return
    guid = int(capture["guid"])
    server.sql(
        info,
        "characters",
        f"UPDATE characters SET level={capture['level']}, health={capture['health']}, "
        f"power1={capture['power1']}, money={capture['money']}, death_expire_time=0, "
        f"character_flags=character_flags & ~{GHOST_FLAG}, online=0 "
        f"WHERE guid={guid} AND online=0",
    )
    server.sql(info, "characters", f"DELETE FROM corpse WHERE player_guid={guid}")


def case_click_x(case: dict) -> int:
    """Proven-coordinate click for the case's bar slot (JEF-260:
    the stock 24+38*N formula lands dead on higher slots)."""
    return int(case.get("click_x", 24 + 38 * int(case.get("click_slot", case["button"]))))


def run_buff_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Self-buff case: no target, no walk — click once, the
    buffwatch PASSes on any player buff gain."""
    key = case["key"]
    golden.chat(f"/rig buffwatch {case.get('expect_texture', '')}".rstrip())
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-start")
    initial = status_color()
    if not steps.record(f"{key}-watch", initial == "black", initial):
        # Already terminal before any click (run 022710: the
        # watcher passed 0.09 s after start on empty-vs-empty) —
        # the case is compromised, fail honestly, no click.
        golden.chat("/rig stop")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-blocked")
        return {
            "case": key,
            "spell": case["spell"],
            "spell_id": case["spell_id"],
            "button": case["button"],
            "initial": initial,
            "final": status_color(),
            "saw_yellow": False,
            "ok": False,
            "expect": "RESULT|PASS|buffwatch",
            # The gain must name a real texture (run 022710
            # vacuity) AND match the expected aura texture
            # (JEF-272 gating): the host passes expect_texture
            # to /rig buffwatch and requires matched=1 here.
            "expect_re": r"RESULT\|PASS\|buffwatch\|gain\|.*\|now=\S.*\|matched=1",
        }
    rig.click(case_click_x(case), 744)
    reached = golden.wait_until(lambda: status_color() in ("green", "magenta"), 30, interval=0.5)
    final_color = status_color()
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    ok = bool(reached) and final_color == "green"
    steps.record(f"{key}-cast", ok, f"strip={final_color}")
    return {
        "case": key,
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "button": case["button"],
        "initial": initial,
        "final": final_color,
        "saw_yellow": False,
        "ok": ok,
        "expect": "RESULT|PASS|buffwatch",
        # The gain must name a real texture (run 022710
        # vacuity) AND match the expected aura texture
        # (JEF-272 gating): the host passes expect_texture
        # to /rig buffwatch and requires matched=1 here.
        "expect_re": r"RESULT\|PASS\|buffwatch\|gain\|.*\|now=\S.*\|matched=1",
    }


def run_mana_case(steps: golden.Steps, case: dict, index: int) -> dict:
    """Mana-gain case: wait out the 8 s regen baseline (strip
    black, no clicks), then click once on yellow and hold for
    the channel-driven rise."""
    key = case["key"]
    golden.chat("/rig manawatch")
    ready = golden.wait_until(lambda: status_color() == "yellow", 30, interval=1)
    color_now = status_color()
    if not steps.record(f"{key}-ready", bool(ready), f"color={color_now}"):
        golden.chat("/rig stop")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-blocked")
        return {
            "case": key,
            "spell": case["spell"],
            "spell_id": case["spell_id"],
            "button": case["button"],
            "initial": "black",
            "final": color_now,
            "saw_yellow": False,
            "ok": False,
            "expect": "RESULT|PASS|manawatch",
        }
    golden.shot_checked(steps, f"{index:02d}-{key}-ready")
    rig.click(case_click_x(case), 744)
    reached = golden.wait_until(lambda: status_color() in ("green", "magenta"), 90, interval=0.5)
    final_color = status_color()
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    ok = bool(reached) and final_color == "green"
    steps.record(f"{key}-cast", ok, f"strip={final_color}")
    return {
        "case": key,
        "spell": case["spell"],
        "spell_id": case["spell_id"],
        "button": case["button"],
        "initial": "black",
        "final": final_color,
        "saw_yellow": True,
        "ok": ok,
        "expect": "RESULT|PASS|manawatch",
        # JEF-272: the flushed PASS must carry the channel,
        # cost, and gain assertions — a bare rise is not
        # enough (a wrong-spell click also moves mana).
        "expect_re": r"RESULT\|PASS\|manawatch\|.*channeled=true.*costok=true",
    }


def run_death_case(steps: golden.Steps, case: dict, index: int, info: str, account_id: int) -> dict:
    """Corpse/ghost case: the arranged 10-HP mage dies to the
    arranged dummy's retaliation, releases via RepopMe, and PASSes as a ghost;
    the host then asserts the corpse row, camps as a ghost,
    asserts the saved-ghost flags, re-enters as a ghost, and
    leaves the SQL revive to the caller (restore_fixture)."""
    key = case["key"]
    char = CHARACTERS[case["char"]]
    char_guid = int(char["guid"])
    row_y = int(char["row_y"])
    golden.chat("/rig deathwatch")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-start")
    # Pull the arranged dummy at melee range (unique name):
    # the trogg spot is abandoned (runs 030312/030817 — no
    # proximity aggro, targeted trogg out of range). Run 112428
    # showed the stationary dummy never closes range, so the
    # mage stands inside wolf melee (case arrange_dist) and the
    # 10-HP mage dies to in-place retaliation once the pull
    # lands — the death wire probe's approach-then-pull pattern.
    # Button 0 is the granted Fireball slot (case spell_id);
    # one cast is wedge-safe.
    golden.chat(f"/target {CHARACTERS[case['char']]['target']}")
    time.sleep(2)
    rig.click(24, 744)
    died = golden.wait_until(lambda: status_color() == "red", 90, interval=1)
    if not steps.record(f"{key}-died", bool(died), f"strip={status_color()}"):
        golden.chat("/rig stop")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-blocked")
        return {
            "case": key,
            "spell": "deathwatch",
            "initial": "black",
            "final": status_color(),
            "ok": False,
            "expect": case.get("expect") or "RESULT|PASS|deathwatch",
        }
    golden.shot_checked(steps, f"{index:02d}-{key}-dead")
    golden.chat("/script RepopMe()")
    ghosted = wait_result("deathwatch", 60)
    final_color = status_color()
    golden.shot_checked(steps, f"{index:02d}-{key}-ghost")
    corpse_row = server.sql(info, "characters", f"SELECT COUNT(*) FROM corpse WHERE player_guid={char_guid}").strip()
    steps.record(f"{key}-corpse-row", corpse_row == "1", f"corpse rows={corpse_row}")
    ok = bool(ghosted) and final_color == "green" and corpse_row == "1"
    if not steps.record(f"{key}-ghost", ok, f"strip={final_color} corpse={corpse_row}"):
        return {
            "case": key,
            "spell": "deathwatch",
            "initial": "black",
            "final": final_color,
            "ok": False,
            "expect": case.get("expect") or "RESULT|PASS|deathwatch",
        }
    # Camp as a ghost, then prove the saved-ghost state in SQL.
    golden.chat("/camp")
    back_offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
    steps.record(f"{key}-logout-ghost", bool(back_offline), f"offline={back_offline}")
    saved = ""
    if back_offline:
        saved = server.sql(
            info,
            "characters",
            f"SELECT character_flags FROM characters WHERE guid={char_guid}",
        ).strip()
        corpse_kept = server.sql(
            info, "characters", f"SELECT COUNT(*) FROM corpse WHERE player_guid={char_guid}"
        ).strip()
        ok = ok and (int(saved or "0") & GHOST_FLAG) != 0 and corpse_kept == "1"
        steps.record(
            f"{key}-saved-ghost",
            (int(saved or "0") & GHOST_FLAG) != 0 and corpse_kept == "1",
            f"flags={saved} corpse={corpse_kept}",
        )
    # Re-enter: the saved ghost must still read ghost.
    rig.click(895, row_y)
    time.sleep(2)
    online = golden.enter_world(info, account_id)
    steps.record(f"{key}-reenter", char_guid in online, f"online={online}")
    golden.chat("/rig deathwatch")
    relog = wait_result("deathwatch", 60)
    golden.shot_checked(steps, f"{index:02d}-{key}-relog")
    ok = ok and bool(relog) and status_color() == "green"
    steps.record(f"{key}-relog-ghost", bool(relog), f"strip={status_color()}")
    golden.chat("/camp")
    golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
    return {
        "case": key,
        "spell": "deathwatch",
        "initial": "black",
        "final": status_color(),
        "ok": ok,
        "expect": case.get("expect") or "RESULT|PASS|deathwatch",
    }


# JEF-274 trainer interact coordinates (fixed default UI at
# 1024x768, fresh WTF each run). Portrait right-click does NOT
# greet on 5875 — only the 3D-model right-click does (run
# 121632: gossip opened 3 s after the (470,280) model click,
# never after portrait clicks). Gossip option measured by
# 3x crop (text center y255); spell row 1 + Train measured in
# run 122402 (Arcane Intellect selected green, Train at the
# frame bottom). All proven by the 122402 learned line.
TRAINER_PORTRAIT_RCLICK = (367, 42)
TRAINER_GOSSIP_OPTION1 = (165, 255)
TRAINER_SPELL_ROW1 = (180, 240)
TRAINER_TRAIN_BUTTON = (250, 548)


def run_trainer_case(steps: golden.Steps, case: dict, index: int, info: str, account_id: int) -> dict:
    """Trainer-learn case: real spell from the spawned arena trainer.

    Name-target, 3D-model right-click (portrait right-click never
    greets on 5875), gossip option, first trainer-list row,
    Train, spellbook panel as the client-observable proof. The
    verdict is DB-grade, asserted here after a self-camp (the
    learn persists at save): exactly the taught spell row
    appears and money drops by exactly its cost. The main flow's
    final camp is then a no-op and restore returns the tuition.
    """
    key = case["key"]
    char = CHARACTERS[case["char"]]
    char_guid = int(char["guid"])
    teach = int(case["teach_spell"])
    cost = int(case["teach_cost"])
    pre_spells = server.sql(
        info,
        "characters",
        f"SELECT spell FROM character_spell WHERE guid={char_guid} ORDER BY spell",
    )
    pre_money = int(
        server.sql(
            info,
            "characters",
            f"SELECT money FROM characters WHERE guid={char_guid}",
        ).strip()
    )
    golden.chat(f"/target {TRAINER_NPC['name']}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-targeted")
    rig.click(470, 280, 3)
    time.sleep(3)
    golden.shot_checked(steps, f"{index:02d}-{key}-window1")
    rig.click(*TRAINER_GOSSIP_OPTION1)
    time.sleep(3)
    golden.shot_checked(steps, f"{index:02d}-{key}-window2")
    rig.click(*TRAINER_SPELL_ROW1)
    time.sleep(1)
    rig.click(*TRAINER_TRAIN_BUTTON)
    time.sleep(3)
    golden.shot_checked(steps, f"{index:02d}-{key}-window3")
    rig.key("p")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-spellbook")
    # Self-camp so the learn persists before the DB verdict; the
    # main flow's final camp is a no-op afterwards.
    golden.chat("/camp")
    offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
    steps.record(f"{key}-logout", bool(offline), f"offline={offline}")
    post_spells = server.sql(
        info,
        "characters",
        f"SELECT spell FROM character_spell WHERE guid={char_guid} ORDER BY spell",
    )
    post_money = int(
        server.sql(
            info,
            "characters",
            f"SELECT money FROM characters WHERE guid={char_guid}",
        ).strip()
    )
    pre_set = set(pre_spells.split())
    post_set = set(post_spells.split())
    learned = post_set - pre_set
    spent = pre_money - post_money
    ok_learn = learned == {str(teach)}
    ok_spend = spent == cost
    ok = bool(offline) and ok_learn and ok_spend
    steps.record(f"{key}-learned", ok_learn, f"new={sorted(learned)} want={teach}")
    steps.record(f"{key}-spent", ok_spend, f"spent={spent} want={cost}")
    steps.record(f"{key}-verdict", ok, f"offline={offline}")
    return {
        "case": key,
        "spell": "trainer",
        "initial": "n/a",
        "final": "green" if ok else "red",
        "ok": ok,
        "expect": case.get("expect") or "RESULT|PASS|trainer",
        "flushed_exempt": True,
        "pre_spells": pre_spells.strip(),
        "pre_money": pre_money,
        "post_spells": post_spells.strip(),
        "post_money": post_money,
    }


def run_gear_case(steps: golden.Steps, case: dict, index: int, info: str, account_id: int) -> dict:
    """Equip-stat case: no target, no walk, no clicks.

    The gearwatch PASSes on the finger1 link changing to the
    granted Blood Ring; the host then asserts the DB equipment
    row plus the +50 max HP rise parsed from the live RIGRESULT
    line, with the character frame as client-observable proof
    (trainer 'p' precedent). Self-camp persists the equip for
    the post-logout DB verdict; the grant rows are deleted
    either way so the fixture never keeps the ring.
    """
    key = case["key"]
    char = CHARACTERS[case["char"]]
    char_guid = int(char["guid"])
    golden.chat(f"/rig gearwatch {GEAR_LUA_SLOT} {GEAR_ITEM_ENTRY}")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-start")
    initial = status_color()
    if not steps.record(f"{key}-watch", initial == "black", f"strip={initial}"):
        golden.chat("/rig stop")
        time.sleep(3)
        golden.shot_checked(steps, f"{index:02d}-{key}-blocked")
        return {
            "case": key,
            "spell": case["spell"],
            "initial": initial,
            "final": status_color(),
            "ok": False,
            "expect": case.get("expect") or "RESULT|PASS|gearwatch",
        }
    # Attempt-2 diagnostics: read-only bag layout (grounds the
    # Lua<->server slot mapping post-logout), sensor-API
    # callability probe, and scriptErrors so a failing /script
    # surfaces as a visible dialog in the after screenshot.
    # Attempt 1 ended link-empty with the blocked-action popup up
    # and the ring unmoved — this run discriminates a blocked
    # link API from a failed equip send.
    golden.chat("/rig bagscan")
    time.sleep(4)
    golden.chat(f"/rig gearprobe {GEAR_LUA_SLOT}")
    time.sleep(2)
    golden.chat("/console scriptErrors 1")
    time.sleep(1)
    # Real-client equip by item id (slot-agnostic): the same
    # CMSG_AUTOEQUIP_ITEM a bag right-click sends.
    equip_lua = (
        "/script for b=0,4 do for s=1,20 do local l=GetContainerItemLink(b,s) "
        'if l and string.find(l,"4998") then UseContainerItem(b,s) end end end'
    )
    golden.chat(equip_lua)
    reached = golden.wait_until(lambda: status_color() in ("green", "magenta"), 90, interval=1)
    final_color = status_color()
    rig.key("c")
    time.sleep(2)
    golden.shot_checked(steps, f"{index:02d}-{key}-after")
    rig.key("c")
    time.sleep(1)
    ok_watch = bool(reached) and final_color == "green"
    steps.record(f"{key}-equip", ok_watch, f"strip={final_color}")
    # Self-camp so the equip persists before the DB verdict; the
    # main flow's final camp is then a no-op. The stat rise is
    # asserted post-logout from the flushed PASS detail — live
    # chatlog says are faux-language gibberish on 5875, so no
    # live RIGRESULT parse (see the wait_result note).
    golden.chat("/camp")
    offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
    steps.record(f"{key}-logout", bool(offline), f"offline={offline}")
    equipped = ""
    if offline:
        equipped = server.sql(
            info,
            "characters",
            f"SELECT bag, slot, item_id FROM character_inventory "
            f"WHERE guid={char_guid} AND item_guid={GEAR_GRANT_GUID}",
        ).strip()
    ok_db = equipped == f"0\t{GEAR_SERVER_SLOT}\t{GEAR_ITEM_ENTRY}"
    steps.record(f"{key}-equipped", ok_db, f"at={equipped!r} want=0/{GEAR_SERVER_SLOT}/{GEAR_ITEM_ENTRY}")
    server.sql(info, "characters", f"DELETE FROM character_inventory WHERE item_guid={GEAR_GRANT_GUID}")
    server.sql(info, "characters", f"DELETE FROM item_instance WHERE guid={GEAR_GRANT_GUID}")
    ok = ok_watch and bool(offline) and ok_db
    steps.record(f"{key}-verdict", ok, f"watch={ok_watch} db={ok_db} at={equipped!r}")
    return {
        "case": key,
        "spell": case["spell"],
        "initial": initial,
        "final": final_color,
        "ok": ok,
        "rise_pending": True,
        "expect": case.get("expect") or "RESULT|PASS|gearwatch",
        # The flushed PASS must name the equip with the expected
        # item id (buffwatch JEF-272 anti-vacuity rule).
        "expect_re": r"RESULT\|PASS\|gearwatch\|equip\|.*\|now=4998\|.*matched=1",
    }


def run_multicast_case(steps: golden.Steps, case: dict, index: int) -> list[dict]:
    """Cast every entry of a multi-cast case in ONE world session.

    No relog reset between casts: each next cast starts only after
    the previous cast's terminal strip state plus a normal GCD
    (>= 2 s since the previous click, no long masking sleeps).
    Live control runs off the colour strip only: run 222925
    proved the container chat log never carries addon EVENT or
    RIGRESULT lines live (they land in SavedVariables at flush),
    so per-cast START/STOP/blocked-error assertions run
    post-logout in verify_multicast_segments, not here. Returns
    one result row per cast so the shared flushed-PASS check
    covers each cast's spell. A cast that never reaches terminal
    is failed via `/rig stop` so the failure still carries
    genuine RigPilot RESULT lines, plus a dedicated screenshot.

    LOS-aware arrange (run 224350): the yellow strip only proves
    IsActionInRange, which is a range oracle, not line of sight —
    224350 sat at arange=1 staring into the Coldridge slope and a
    single click fizzled with zero STARTs. So each cast retries
    its click boundedly (a fizzled click costs no mana and
    re-clicking an in-flight cast is a harmless no-op), and the
    FIRST cast alone may walk forward toward the dummy's proven
    flat ground and retry once: no terminal has completed yet so
    no stuck cast state can exist, making that correction pure
    arrange. Later casts inherit the corrected placement.
    """
    key = case["key"]
    target = CHARACTERS[case["char"]]["target"]
    rows: list[dict] = []
    ok_so_far = True
    prev_terminal_at = 0.0
    prev_spell = ""
    for cast_num, cast in enumerate(case["casts"], start=1):
        spell = cast["spell"]
        tag = f"{key}-cast{cast_num}-{spell.lower()}"
        # Settle before baselining: rank-1 Fireball leaves a 4 s
        # damage dot (run 223759: the next sensor instant-PASSed
        # 0.2 s after its CMD on a dot tick, before any click).
        # The settle ends before the next cast is attempted, so a
        # genuinely stuck cast state still fails below — it masks
        # nothing, it just lets the sensor baseline stable health.
        if cast_num > 1:
            settle = DOT_SETTLE_AFTER.get(prev_spell, 0.0)
            wait = settle - (time.time() - prev_terminal_at)
            if wait > 0:
                steps.record(f"{tag}-settle", True, f"{settle:.0f}s after {prev_spell} terminal")
                time.sleep(wait)
        if not ok_so_far:
            steps.record(f"{tag}-skipped", False, "earlier cast failed")
            rows.append(
                {
                    "case": key,
                    "spell": spell,
                    "spell_id": cast["spell_id"],
                    "button": cast["button"],
                    "cast_index": cast_num,
                    # No sensor issued: the verifier must not
                    # demand a segment for this cast.
                    "sensed": False,
                    "ok": False,
                }
            )
            continue
        golden.chat(f"/rig sensor {spell}")
        time.sleep(2)
        golden.chat(f"/target {target}")
        time.sleep(2)
        # Wait for in-range (yellow); the fresh sensor resets the
        # strip to black, so a stale green cannot leak across casts.
        saw_yellow = golden.wait_until(lambda: status_color() == "yellow", 30, interval=1)
        color_now = status_color()
        # Green here (not yellow) with no click yet means the
        # fresh sensor instant-PASSed on unstable health (dot
        # tick) rather than on a real cast — a sensor-baseline
        # artifact, recorded as such, not a stuck cast state.
        detail = f"color={color_now}"
        if not saw_yellow and color_now == "green":
            detail += " (instant PASS before click: unstable baseline)"
        if not steps.record(f"{tag}-in-range", bool(saw_yellow), detail):
            golden.chat("/rig stop")
            time.sleep(3)
            golden.shot_checked(steps, f"{index:02d}-{tag}-blocked")
            rows.append(
                {
                    "case": key,
                    "spell": spell,
                    "spell_id": cast["spell_id"],
                    "button": cast["button"],
                    "cast_index": cast_num,
                    # Sensor was issued (a segment exists) even
                    # though range never established.
                    "sensed": True,
                    "ok": False,
                }
            )
            ok_so_far = False
            continue
        # Visible-target evidence: the target frame plus this
        # screenshot name the arranged spawn before any click;
        # per-segment STATE los-evidence lands post-logout.
        golden.shot_checked(steps, f"{index:02d}-{tag}-target")
        click_x = 24 + 38 * int(cast["button"])
        final_color = "yellow"
        last_click_at = 0.0
        # wait_until returns the predicate value (True), not the
        # colour — re-read the strip to learn green vs magenta.
        # Bounded click retries: one click can fizzle with zero
        # START (run 224350) while a later identical click from
        # the same spot lands (run 222159 fireball needed the
        # default case's repeated clicks). Fireball R1 is a 1.5 s
        # cast plus ~1.5 s projectile at this distance, so 10 s
        # per attempt leaves ample margin without masking a
        # genuinely stuck state across 3 attempts.
        for _attempt in range(3):
            rig.click(click_x, 744)
            last_click_at = time.time()
            reached = golden.wait_until(lambda: status_color() in ("green", "magenta"), 10, interval=0.5)
            final_color = status_color()
            if bool(reached) and final_color == "green":
                break
        click_at = last_click_at
        adjusted = False
        if final_color != "green" and cast_num == 1:
            # LOS correction, first cast only: nothing has reached
            # terminal yet so no stuck cast state can exist — this
            # is pure arrange, done in-world (no blind SQL-teleport
            # retries). Walk toward the target, downhill to the
            # dummy's proven flat ground, then re-acquire,
            # re-establish yellow, and run one more click cycle.
            key_down("w")
            time.sleep(1.5)
            key_up("w")
            time.sleep(1)
            golden.chat(f"/target {target}")
            time.sleep(2)
            re_yellow = golden.wait_until(lambda: status_color() == "yellow", 15, interval=1)
            adjusted = True
            steps.record(f"{tag}-los-adjust", bool(re_yellow), f"color={status_color()}")
            if re_yellow:
                golden.shot_checked(steps, f"{index:02d}-{tag}-target-readjusted")
                for _attempt in range(3):
                    rig.click(click_x, 744)
                    last_click_at = time.time()
                    reached = golden.wait_until(lambda: status_color() in ("green", "magenta"), 10, interval=0.5)
                    final_color = status_color()
                    if bool(reached) and final_color == "green":
                        break
                click_at = last_click_at
        if not steps.record(
            f"{tag}-terminal",
            final_color == "green",
            f"strip={final_color} adjusted={adjusted}",
        ):
            # Cast never reached terminal (stuck cast state can
            # block the recast outright): force a genuine
            # RigPilot RESULT|FAIL line via /rig stop, not a
            # host-only verdict, and screenshot the stuck state.
            golden.chat("/rig stop")
            time.sleep(3)
            golden.shot_checked(steps, f"{index:02d}-{tag}-blocked")
        golden.shot_checked(steps, f"{index:02d}-{tag}-after")
        prev_terminal_at = time.time()
        prev_spell = spell
        rows.append(
            {
                "case": key,
                "spell": spell,
                "spell_id": cast["spell_id"],
                "button": cast["button"],
                "cast_index": cast_num,
                "initial": "yellow",
                "final": final_color,
                # A sensor segment exists for every attempted
                # cast (pass or fail); only never-attempted
                # skips carry sensed=False.
                "sensed": True,
                "ok": bool(reached) and final_color == "green",
            }
        )
        if not (bool(reached) and final_color == "green"):
            ok_so_far = False
        elif cast_num < len(case["casts"]):
            # Normal GCD after the terminal signal before the
            # next cast is allowed — paced, not a masking sleep.
            elapsed = time.time() - click_at
            if elapsed < 2.0:
                time.sleep(2.0 - elapsed)
    return rows


def state_los_ok(payload: str, want_target: str) -> bool:
    """True when a sensor STATE line shows the arranged target plus
    range-or-band evidence (arange=1 exact oracle or any interact
    band) — the post-logout half of LOS-aware arrange. Yellow only
    proves the same live; this pins it per cast segment."""
    if not payload.startswith("STATE|sensor|"):
        return False
    fields = dict(part.split("=", 1) for part in payload.split("|")[2:] if "=" in part)
    if fields.get("target") != want_target:
        return False
    if fields.get("arange") == "1":
        return True
    return "1" in (fields.get("bands") or "")


def verify_multicast_segments(steps: golden.Steps, blob: str, rows: list[dict]) -> bool:
    """Post-logout per-cast proof from SavedVariables (full fidelity).

    Segments the collected RIG| lines on CMD|sensor boundaries and
    asserts per cast: SPELLCAST_START arrived, a terminal signal
    (STOP where it fires, else health-drop PASS) arrived, and zero
    UI_ERROR 'Another action is in progress' occurred. Records
    START-to-START and terminal-to-next-START latencies on the
    client clock (both ends share it). Three sequential
    target-health-drop PASSes assert the cumulative target health
    drop across the casts. Returns True iff every cast verifies.

    JEF-262: also covers plain damage cases sharing the session —
    every row that issued a CMD|sensor pairs with its segment in
    order, so the default no-relog batch gets the same START /
    terminal / zero-blocked proof plus inter-case clear latencies
    as the opt-in multi-cast case. Instant spells (Fire Blast)
    are exempt from the START assertion: they fire none on 5875.
    """
    text = blob.replace("\\124", "|")
    events: list[tuple[float, str]] = []
    for line in text.splitlines():
        match = re.search(r"RIG\|([\d.]+)\|(.*)", line)
        if match:
            # SavedVariables lines carry a Lua trailer: ...", — strip it.
            payload = re.sub(r'",?\s*$', "", match.group(2))
            events.append((float(match.group(1)), payload))
    by_key = {case["key"]: case for case in CASES}

    def issues_sensor(row: dict) -> bool:
        if "cast_index" in row:
            return bool(row.get("sensed"))
        case = by_key.get(row["case"])
        if case is None or case.get("multicast"):
            # Reset rows and unknown rows issue no CMD|sensor.
            return False
        if case.get("kind", "damage") != "damage":
            # buff/mana/death/xp watchers have their own verdicts.
            return False
        # Arrange-invalid rows return before issuing a sensor.
        return bool(row.get("sensed", True))

    sensor_rows = [row for row in rows if issues_sensor(row)]
    case_char = next((c["char"] for c in CASES if c.get("multicast")), None)
    want_target = CHARACTERS[case_char]["target"] if case_char else ""
    bounds = [i for i, (_, payload) in enumerate(events) if payload.startswith("CMD|sensor|")]
    # Sensors are issued in case order, so segments align with
    # the sensed (attempted) rows in order. Skipped casts never
    # issued a sensor and pair with no segment — otherwise a
    # single failed cast would hide every per-cast verdict
    # behind this early return (run 225408: 2 segments/3 rows).
    sensed_rows = [row for row in sensor_rows if row.get("sensed", True)]
    if not steps.record(
        "multi-cast-segments",
        len(bounds) >= len(sensed_rows),
        f"{len(bounds)} sensor segments for {len(sensed_rows)} sensed casts "
        f"({len(sensor_rows) - len(sensed_rows)} skipped)",
    ):
        return False
    pairs = list(zip(sensed_rows, bounds))
    ok = True
    prev_start_ts = 0.0
    prev_result_ts = 0.0
    for row in sensor_rows:
        spell = row["spell"]
        if "cast_index" in row:
            tag = f"multi-cast-cast{row['cast_index']}-{spell.lower()}"
        else:
            tag = f"{row['case']}-segment"
        # Instant spells fire no SPELLCAST_START on 5875 (Fire
        # Blast 021109: START=0 with a health-drop PASS).
        timed = not bool(by_key.get(row["case"], {}).get("instant"))
        pos = next((p for r, p in pairs if r is row), None)
        if pos is None:
            steps.record(f"{tag}-skipped-no-sensor", True, "cast never attempted, no segment expected")
            continue
        end = min([i for i in bounds if i > pos], default=len(events))
        seg = events[pos:end]
        starts = [(ts, p) for ts, p in seg if p.startswith("EVENT|SPELLCAST_START")]
        stops = [(ts, p) for ts, p in seg if p.startswith("EVENT|SPELLCAST_STOP")]
        blocked = [(ts, p) for ts, p in seg if p.startswith("EVENT|UI_ERROR") and "nother action" in p.lower()]
        passes = [(ts, p) for ts, p in seg if p.startswith(f"RESULT|PASS|sensor|{spell}")]
        if timed and not steps.record(
            f"{tag}-start-verified", len(starts) >= 1, f"SPELLCAST_START count={len(starts)}"
        ):
            ok = False
        # JEF-259: completion STOP never fires on build 5875, so
        # STOP stays recorded, not asserted; the terminal signal
        # is the RESULT PASS detail (health-drop) or a STOP.
        steps.record(f"{tag}-stop-recorded", True, f"SPELLCAST_STOP count={len(stops)}")
        if not steps.record(f"{tag}-no-blocked-error-verified", not blocked, f"'Another action' count={len(blocked)}"):
            ok = False
        detail = passes[0][1] if passes else ""
        if not steps.record(f"{tag}-terminal-verified", bool(passes), detail[-100:] or "no sensor PASS"):
            ok = False
        # Target identity (JEF-271 hard rule): every sensed damage
        # cast's segment must show the arranged target's name with
        # range-or-band evidence (arange=1 exact oracle or any
        # interact band). The addon STATE lines already carry
        # name/level/health/range (target=/tlvl=/thp=/bands=/
        # arange=); this asserts them host-side per cast, so a
        # wrong-target PASS fails the run loudly instead of
        # passing on the wrong unit. Vanilla Lua cannot target by
        # GUID — identity rests on arena choice + unique
        # entry/name + the preflight SQL count, asserted here.
        if "cast_index" in row:
            want = want_target
        else:
            want = CHARACTERS.get(by_key.get(row["case"], {}).get("char", ""), {}).get("target", "")
        if want:
            los = any(state_los_ok(p, want) for _, p in seg)
            if not steps.record(
                f"{tag}-los-evidence",
                los,
                f"target={want} with arange/band in segment" if los else "no target+range STATE",
            ):
                ok = False
        if starts and prev_start_ts:
            start_ts = starts[0][0]
            steps.record(
                f"{tag}-clear-latency",
                True,
                f"{start_ts - prev_start_ts:.1f}s START-to-START, "
                f"{start_ts - prev_result_ts:.1f}s terminal-to-next-START",
            )
        if starts:
            prev_start_ts = starts[0][0]
        if passes:
            prev_result_ts = passes[0][0]
    # Cumulative drop: each sensed cast's segment must show a
    # terminal damage signal — a health-drop (or target-gone)
    # PASS detail, or a STOP completion (accepted terminal per
    # the task; STOP never fires on 5875 per JEF-259 but counts
    # where present). Skipped casts pair with no segment and
    # count against the total: cumulative damage requires every
    # cast to have landed.
    health_drops = 0
    for row, pos in pairs:
        end = min([i for i in bounds if i > pos], default=len(events))
        seg_payloads = [p for _, p in events[pos:end]]
        damage_pass = any(
            p.startswith("RESULT|PASS") and (p.endswith("target-health-drop") or p.endswith("target-gone-after-band"))
            for p in seg_payloads
        )
        stop_completion = any(p.startswith("EVENT|SPELLCAST_STOP") for p in seg_payloads)
        if damage_pass or stop_completion:
            health_drops += 1
    if not steps.record(
        "multi-cast-cumulative-drop",
        health_drops == len(sensor_rows),
        f"{health_drops}/{len(sensor_rows)} casts ended by damage terminal",
    ):
        ok = False
    return ok


def main() -> int:
    cases = selected_cases()  # validate --case before starting anything
    keep = "--keep" in sys.argv
    if not os.environ.get("RIG_RUN_DIR"):
        stamp = time.strftime("%Y%m%d-%H%M%S")
        os.environ["RIG_RUN_DIR"] = str(rig.run_root() / f"pilot-{stamp}")
    steps = golden.Steps()
    ad = server.run_dir()
    result: dict = {"run_dir": str(ad), "steps": steps.rows}
    server_started = False
    dummies: dict[str, dict] = {}
    exit_code = 0
    try:
        try:
            info0 = server.login_info(ad)
            for char_key in dict.fromkeys(case["char"] for case in cases):
                dummy = create_dummy(info0, char_key)
                dummies[char_key] = dummy
                steps.record(
                    f"dummy-spawn-{char_key}",
                    True,
                    f"guid {dummy['spawn_guid']} arena {dummy['arena']}",
                )
            result["dummies"] = dummies
            # JEF-274: trainer NPC shares the pre-start spawn window
            # (same boot-visibility rules as dummies) when a trainer
            # case runs. Faces the mage arrange spot (south).
            result["npcs"] = {}
            if any(case.get("kind") == "trainer" for case in cases):
                npc = create_npc(
                    info0,
                    TRAINER_NPC["guid"],
                    TRAINER_NPC["entry"],
                    TRAINER_NPC["name"],
                    TRAINER_NPC["pos"],
                    4.71239,
                    TRAINER_NPC["map"],
                )
                result["npcs"]["trainer"] = npc
                steps.record("npc-spawn-trainer", True, f"guid {npc['spawn_guid']}")
            # JEF-291 D13: the blocking wall shares the pre-start
            # spawn window (same boot-visibility rules as dummies).
            result["wall"] = None
            if any(case.get("kind") == "loswall" for case in cases):
                wall = create_wall_go(info0)
                result["wall"] = wall
                steps.record("wall-spawn", True, f"guid {wall['spawn_guid']}")
        except RuntimeError as exc:
            steps.record("dummy-spawn", False, str(exc))
            return finish(ad, result, 2)
        try:
            record = server.start()
        except RuntimeError as exc:
            steps.record("server-start", False, str(exc))
            return finish(ad, result, 2)
        server_started = True
        steps.record("server-start", True)
        info = server.login_info(ad)
        account_id = int(record["fixture"]["account_id"])

        first_char = cases[0]["char"]
        arranged = arrange_near_dummy(info, dummies[first_char], first_char, cases)
        result["arranged"] = arranged
        steps.record("arrange-sql", True, f"dummy guid {arranged['spawn_guid']}")
        # JEF-261 family setup: capture the fixture once, then
        # apply each run case's offline mutation (de-level, mana
        # drain, death-spot placement). Restore happens after the
        # final logout below.
        fixture_capture: dict = {}
        try:
            for case in cases:
                if (
                    case.get("set_level") is not None
                    or case.get("drain_mana_to") is not None
                    or case.get("fund_to") is not None
                    or case.get("kind") in ("buff", "death", "gear")
                ):
                    if case["char"] not in fixture_capture:
                        fixture_capture[case["char"]] = capture_fixture(info, case["char"])
                    apply_case_fixture(info, case)
            result["fixture_capture"] = fixture_capture
        except RuntimeError as exc:
            steps.record("family-fixture", False, str(exc))
            return finish(ad, result, 2, server_started, keep)

        try:
            rig.up(pilot=True)
        except RuntimeError as exc:
            steps.record("rig-up-pilot", False, str(exc))
            return finish(ad, result, 2, server_started, keep)
        steps.record("rig-up-pilot", True)

        rig.launch()
        alive = golden.wait_until(rig.client_alive, 120)
        if not steps.record("client-launch", bool(alive)):
            return finish(ad, result, 1, server_started, keep)
        time.sleep(40)
        golden.shot_checked(steps, "01-login")
        rig.login(server.account_name(), os.environ.get("RIG_PASSWORD", "password123"))
        golden.maybe_realm_picker(steps)
        first = CHARACTERS[first_char]
        rig.click(895, int(first["row_y"]))
        time.sleep(2)
        golden.shot_checked(steps, f"02d-{first_char}-selected")

        online = golden.enter_world(info, account_id)
        golden.shot_checked(steps, "03-world")
        if not steps.record("enter-world", int(first["guid"]) in online, f"online={online}"):
            return finish(ad, result, 1, server_started, keep)

        time.sleep(5)
        rig.click(517, 437)  # dismiss a possible first-login dialog
        time.sleep(2)
        golden.chat("/rig chatlog")
        time.sleep(2)

        golden.chat("/rig probe")
        time.sleep(8)
        steps.record("pilot-probe-issued", rig.client_alive())

        # Batch of sensor cases in this one world session. Each
        # case re-acquires a target; arrangement was done once by
        # SQL. Between cases the in-session reset runs (JEF-262:
        # Escape plus the resetwatch readiness gate) — the old
        # camp/re-enter relog survives only behind --relog-reset
        # or across characters (a char switch needs char select).
        # JEF-261: non-damage kinds dispatch to family runners.
        use_relog = "--relog-reset" in sys.argv
        result["reset_mode"] = "relog" if use_relog else "in-session"
        result["cases"] = []
        batch_t0 = time.time()
        for index, case in enumerate(cases, start=1):
            kind = case.get("kind", "damage")
            if kind == "buff":
                row = run_buff_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "mana":
                row = run_mana_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "death":
                row = run_death_case(steps, case, index, info, account_id)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "trainer":
                row = run_trainer_case(steps, case, index, info, account_id)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "gear":
                row = run_gear_case(steps, case, index, info, account_id)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "loswall":
                row = run_loswall_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "zone":
                row = run_zone_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if kind == "actstate":
                row = run_actstate_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            if case.get("multicast"):
                # Multi-cast: all casts run inside this world
                # session (no relog between them); one row per
                # cast so the flushed-PASS check below covers
                # each cast's spell.
                multi_rows = run_multicast_case(steps, case, index)
                result["cases"].extend(multi_rows)
                if not all(row["ok"] for row in multi_rows):
                    exit_code = 1
                continue
            if kind == "visual":
                # JEF-264: timed-cast visual gate. Same sensor
                # expectation as damage (the cast must land),
                # plus the post-logout bar-fill assertion below.
                row = run_visual_castbar_case(steps, case, index)
                result["cases"].append(row)
                if not row["ok"]:
                    exit_code = 1
                continue
            row = run_spell_case(steps, case, index)
            result["cases"].append(row)
            if not row["ok"]:
                exit_code = 1
            if index < len(cases):
                next_case = cases[index]
                if next_case["char"] != case["char"] or use_relog:
                    # Relog path: a character switch needs char
                    # select, and --relog-reset forces the old
                    # camp/re-enter shape (baseline + fallback).
                    relog_between_cases(steps, info, account_id, dummies, cases, index)
                else:
                    reset_row = run_in_session_reset(steps, case, next_case, index)
                    result["cases"].append(reset_row)
                    if not reset_row["ok"]:
                        exit_code = 1
        result["batch_wall_s"] = round(time.time() - batch_t0)
        print(f"BATCH-WALL {result['batch_wall_s']}s reset={result['reset_mode']}")
        golden.shot_checked(steps, "04-after-cases")

        golden.chat("/camp")
        offline = golden.wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
        golden.shot_checked(steps, "05-after-logout")
        if not steps.record("logout-offline", bool(offline)):
            exit_code = 1
        # JEF-261: restore the family fixture mutations while
        # offline (de-level, mana drain, death-spot placement).
        for char_key, capture in fixture_capture.items():
            restore_fixture(info, capture)
            steps.record(f"fixture-restore-{char_key}", True, f"level={capture['level']}")
        collect_pilot_files(ad)
        blob = read_results(ad)
        result["pilot_lines"] = [line for line in blob.splitlines() if "RIG|" in line or "RESULT" in line][-200:]
        flushed = blob.replace("\\124", "|")
        for row in result["cases"]:
            # JEF-274: exempt rows assert their verdict in-runner
            # (post-logout DB reads) instead of the flushed addon
            # lines — used where no sensor exists yet (trainer).
            if row.get("flushed_exempt"):
                row["flushed_pass"] = True
                steps.record(f"{row['case']}-results-flushed", True, "exempt: in-runner verdict")
                continue
            expect = row.get("expect") or f"RESULT|PASS|sensor|{row['spell']}"
            present = expect in flushed
            # Optional anti-vacuity regex (buffwatch: the gain must
            # name a real texture, run 022710).
            if present and row.get("expect_re"):
                present = re.search(row["expect_re"], flushed) is not None
            row["flushed_pass"] = present
            if not steps.record(
                f"{row['case']}-results-flushed",
                present,
                "sensor PASS in collected files" if present else "missing sensor result",
            ):
                exit_code = 1
        # JEF-291 post-logout asserts for the new kinds.
        for row in result["cases"]:
            if row.get("kind") == "loswall":
                tag = row["case"]
                # The block must be silent on the cast-state
                # channel: no START may fire in a wall run (an
                # unblocked mis-arrange would START like the
                # batch control).
                starts = blob.count("SPELLCAST_START")
                if not steps.record(tag + "-no-start", starts == 0, f"SPELLCAST_START count={starts}"):
                    exit_code = 1
                # And no damage terminal may appear either.
                damage = [line for line in blob.splitlines() if "target-health-drop" in line]
                if not steps.record(tag + "-no-damage", not damage, f"health-drop lines={len(damage)}"):
                    exit_code = 1
            if row.get("kind") == "zone":
                tag = row["case"]
                zline = next((line for line in flushed.splitlines() if "ZONE|zone=" in line), "")
                steps.record(tag + "-zone-line", bool(zline), zline[-160:] or "no ZONE line")
                if not zline:
                    exit_code = 1
            if row.get("kind") == "actstate":
                tag = row["case"]
                aline = next((line for line in flushed.splitlines() if "ACTSTATE|slot=" in line), "")
                steps.record(tag + "-actstate-line", bool(aline), aline[-160:] or "no ACTSTATE line")
                if not aline:
                    exit_code = 1
        # JEF-275 gear post-logout asserts: the client-visible
        # bag layout (bagscan grounds the Lua<->server slot
        # mapping), the sensor-API callability probe, and the
        # stat rise parsed from the flushed PASS detail. The
        # shared flushed check above already gates the PASS
        # line itself.
        for row in result["cases"]:
            if row.get("case") != "equip-stat":
                continue
            tag = row["case"]
            scan_hit = f"BAGSCAN|bag=0|slot={GEAR_BAG_SLOT - 22}|id={GEAR_ITEM_ENTRY}" in blob
            steps.record(tag + "-bagscan", scan_hit, f"ring at (0,{GEAR_BAG_SLOT - 22})")
            probe = next((line for line in blob.splitlines() if "GEARPROBE|" in line), "")
            steps.record(tag + "-gearprobe", "linkfn=function" in probe, probe[-160:])
            rise_match = re.search(r"RESULT\|PASS\|gearwatch\|equip\|[^\n]*?hpmax=(\d+)>(\d+)", blob)
            rise = (int(rise_match.group(2)) - int(rise_match.group(1))) if rise_match else 0
            ok_rise = rise == GEAR_EXPECT_RISE
            steps.record(tag + "-rise", ok_rise, f"rise={rise} want={GEAR_EXPECT_RISE}")
            row["rise"] = rise
            if row.get("rise_pending") and not (scan_hit and ok_rise):
                row["ok"] = False
                exit_code = 1
        # Per-case segment proof: SavedVariables flushed at
        # logout carries full-fidelity per-cast events (run
        # 222925). Runs when any CMD|sensor-issuing case ran —
        # the opt-in multi-cast case and, since JEF-262, plain
        # damage cases sharing one world session.
        if any(case.get("multicast") or case.get("kind", "damage") == "damage" for case in cases):
            if not verify_multicast_segments(steps, blob, result["cases"]):
                exit_code = 1
        # JEF-264 visual gate: locally decode each visual case's
        # frame burst and assert the stock bar filled OVER TIME.
        # This runs post-logout on the kept burst PNGs — the
        # pixels never steered the in-world loop (the strip did).
        for row in result["cases"]:
            if row.get("kind") != "visual":
                continue
            tag = row["case"]
            burst = [str(ad / name) for name in row.get("burst") or []]
            missing = [p for p in burst if not pathlib.Path(p).exists()]
            if missing:
                steps.record(f"{tag}-fill-over-time", False, f"burst frames missing: {missing}")
                exit_code = 1
                continue
            try:
                probe = castbar_probe.analyze_burst(burst)
            except ValueError as exc:
                steps.record(f"{tag}-fill-over-time", False, f"decode failed: {exc}")
                exit_code = 1
                continue
            detail = f"{probe['detail']} fractions={[round(f, 3) for f in probe['fractions']]}"
            if not steps.record(f"{tag}-fill-over-time", probe["ok"], detail):
                exit_code = 1
        # JEF-232 event leg: timed casts should produce SPELLCAST
        # events. Recorded separately so a missing cast-state signal
        # is visible per run even when damage assertions pass.
        # JEF-259: completion STOP never fires on build 5875 (see
        # rig README) while stale cleanup STOPs appear
        # nondeterministically, so STOP stays recorded, not asserted.
        # JEF-261: instant/channel/death-only selections have no
        # timed START (Frost Armor is instant, death casts nothing)
        # — assert START only when a START-producing kind ran.
        result["spellcast_start_events"] = blob.count("SPELLCAST_START")
        result["spellcast_stop_events"] = blob.count("SPELLCAST_STOP")
        result["channel_start_events"] = blob.count("SPELLCAST_CHANNEL_START")
        result["channel_stop_events"] = blob.count("SPELLCAST_CHANNEL_STOP")
        needs_start = any(
            # Channels (Evocation) fire CHANNEL_START, not timed
            # SPELLCAST_START (run 024009: chan_start=1, start=0).
            # Instants (Fire Blast) never fire START on 5875
            # either (021109: START=0 with a health-drop PASS), so
            # an instant-only selection cannot satisfy this leg.
            (case.get("multicast") or case.get("kind", "damage") in ("damage", "xp")) and not case.get("instant")
            for case in cases
        )
        if not steps.record(
            "jef232-spellcast-events",
            result["spellcast_start_events"] > 0 if needs_start else True,
            f"start={result['spellcast_start_events']} stop={result['spellcast_stop_events']}",
        ):
            exit_code = 1
    finally:
        if rig.container_running():
            collect_pilot_files(ad)
        if not keep and rig.container_running():
            rig.kill_client()
            rig.down()
        for dummy in dummies.values():
            try:
                delete_dummy(server.login_info(ad), int(dummy["spawn_guid"]))
            except RuntimeError as exc:
                print(f"dummy cleanup failed: {exc}")
        for npc in (result.get("npcs") or {}).values():
            try:
                delete_dummy(server.login_info(ad), int(npc["spawn_guid"]))
            except RuntimeError as exc:
                print(f"npc cleanup failed: {exc}")
        if result.get("wall"):
            try:
                delete_wall_go(server.login_info(ad), int(result["wall"]["spawn_guid"]))
            except RuntimeError as exc:
                print(f"wall cleanup failed: {exc}")
        if any(case.get("kind") == "gear" for case in cases):
            # Grant hygiene safety net (the runner deletes these
            # post-verdict; this covers aborted runs): the JEF-275
            # ring must never persist on the fixture.
            try:
                grant_info = server.login_info(ad)
                server.sql(
                    grant_info,
                    "characters",
                    f"DELETE FROM character_inventory WHERE item_guid={GEAR_GRANT_GUID}",
                )
                server.sql(
                    grant_info,
                    "characters",
                    f"DELETE FROM item_instance WHERE guid={GEAR_GRANT_GUID}",
                )
            except RuntimeError as exc:
                print(f"gear grant cleanup failed: {exc}")
        if server_started and not keep:
            server.stop()
    return finish(ad, result, exit_code)


def finish(
    ad: pathlib.Path,
    result: dict,
    code: int,
    server_started: bool = False,
    keep: bool = True,
) -> int:
    if server_started and not keep:
        server.stop()
    if not keep and rig.container_running():
        rig.kill_client()
        rig.down()
    result["exit_code"] = code
    result["finished_at"] = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    (ad / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print("PILOT-SPIKE-PASS" if code == 0 else f"PILOT-SPIKE-FAIL ({code})")
    print(f"evidence: {ad}")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
