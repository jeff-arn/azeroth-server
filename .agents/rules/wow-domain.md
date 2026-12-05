# WoW vanilla 1.12.1 domain rules

The server targets the World of Warcraft 1.12.1 client (the final patch before The Burning Crusade). Mechanics you remember from retail, Wrath, or even TBC are often wrong here. This file lists the parts that bite — read it before "fixing" something that looks weird.

## Era and scope

- Client version: **1.12.1** (build 5875). No TBC, no Wrath, no Cata, no anything later.
- Level cap: **60**. Talent points: 51 at 60 (1 per level from 10–60).
- Classes: Warrior, Paladin (Alliance only), Hunter, Rogue, Priest, Shaman (Horde only), Mage, Warlock, Druid. **No Death Knight, Monk, Demon Hunter, or Evoker.**
- Races: Alliance (Human, Dwarf, Night Elf, Gnome), Horde (Orc, Undead, Tauren, Troll). **No Blood Elf, Draenei, Worgen, etc.**
- Faction restrictions: Paladin = Alliance only; Shaman = Horde only. Don't write code that assumes paladins on the Horde or shamans on the Alliance — it breaks talent application and spell teaching.
- Vanilla has no dual-spec, no Dungeon Finder, no achievements, no transmog, no void storage. **One exception:** the Open Vanilla (WNL) addon hook exposes opt-in modern-style features (achievements, dual-spec, and friends) to greeted addon clients only. A stock 1.12.1 client must observe pure vanilla behavior — the silent-client rule below governs every such feature. Spec: `docs/open-vanilla-hook/DESIGN.md`.

### The silent-client rule (WNL features)

- No WNL line is ever sent to a client that has not completed the addon greeting; Pure Vanilla mode and disabled addons are stock clients.
- WNL rides existing chat opcodes (`SMSG_MESSAGECHAT` / `CMSG_MESSAGECHAT`). It adds **no opcode** and changes no packet shape.
- WNL state lives in hook-private tables. It reuses existing save machinery for talents, loot, money, and items — never invent a second save path for real game state.
- Non-greeted players in the same world must be unaffected (e.g. non-WNL viewers keep independent loot views).

## Spell, talent, and skill systems

- Spell IDs come from `DBC` files (extracted client data). Don't invent spell IDs. Look them up in `Spell.dbc` (parsed by `mangos-dbc`) or cross-reference on wowhead-classic.
- `TalentTab.dbc` defines the three trees per class; `Talent.dbc` defines ranks. The bot system's 26 PvE builds are generated from these via `scripts/generate_talent_builds.py`.
- `SkillLineAbility.dbc` maps spells to skill lines; bot spell population iterates this (see `.agents/rules/bots.md`).
- Classes learn most non-talent spells from trainers at specific levels; bots simulate this at spawn.
- Specs are emergent from talent point distribution. Don't bake "spec" into anywhere it doesn't already exist — the data model is talent points, not a spec enum. (The WNL dual-spec feature stores *talent sets*, hook-side; it does not add a spec concept to core data.)

## GUID system

`ObjectGuid` (`mangos-guid`) is a 64-bit value with two parts: high GUID (type tag: player, unit, item, gameobject, corpse, group…) and low GUID (counter within the type space).

- Player GUIDs and creature GUIDs are **not** interchangeable; code that assumes "this is a player" because the number is small is wrong.
- GUIDs are value types. Use them — not raw integers or references — to refer to objects across ticks.

## Opcodes and packets

- Opcodes (`SMSG_*` server-to-client, `CMSG_*` client-to-server) fill a fixed 828-slot table; `mangos-protocol` owns the wire types. For the legacy handler tables the port mirrors, see `Opcodes.h`/`Opcodes.cpp` in the deprecated C++ tree.
- Never assume a packet shape — read the existing handler and the server-side write site (Rust first, C++ oracle second).
- **Do not change packet shapes.** Anything the 1.12.1 client sends or receives has a fixed shape baked into the client binary, in every project phase.
- The client is not forgiving about packet ordering: many opcodes have implicit state transitions (auth session → authenticated → world opcodes valid). Don't reorder sends without testing client behavior.

## Combat and stats

- Defense, weapon skill, and resistance work via the **combat table** (miss / dodge / parry / block / glancing / crit / hit). Read the melee-outcome code before changing combat math.
- Threat: tank threat multipliers and healer threat splitting follow vanilla rules; `mangos-threat` owns the tables.
- Resilience does not exist in 1.12.1. Spell pushback does, and affects bot casters.

## Items and inventory

- 19 equipment slots; libram/totem/idol ride the ranged slot for paladin/shaman/druid. Item quality runs poor (gray) through legendary (orange); heirlooms do not exist.
- Bots equip items via the standard `character_inventory` / `item_instance` tables; guild-bot persistence relies on this.
- Item link suffix encoding (random enchants, `of the Bear`) lives in `item_enchantment_template`; the 1.12 link format differs slightly from retail.

## Auction House

- One AH per faction per major city, plus neutral Booty Bay / Gadgetzan / Everlook. Posting durations are 24h / 8h / 2h (no 48h in vanilla).
- The AH bot simulation uses 12 fake seller identities under account 99 (see [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md#auction-house-bot)).

## Common retail-vs-vanilla mistakes

- **Paladins**: Alliance only. No Crusader Strike (TBC). Seal-based DPS.
- **Druids**: Bear/Dire Bear is the tank form, Cat is DPS, Moonkin is a Balance talent.
- **Hunters**: Feed Pet exists; pet talent trees do not (WotLK).
- **Mounts**: trained at 40 (60%) and 60 (100%), ground only.
- **PvP**: honor ranks and the grind; WSG/AB/AV exist; no Arena, no rated BGs.

## Sources of truth

When you need to verify a mechanic, in priority order:

1. **Official Blizzard patch notes** — archived at WoW BlueTracker, Wayback Machine snapshots of the official WoW site
2. **`Spell.dbc` / `Talent.dbc` / etc.** — the client-side data. If the client has it, it's authoritative.
3. **wowhead.com/classic** — content scraped from 1.12 data; comments often reference pre-TBC behavior
4. **Vanilla WoW Wiki** (gamepedia archive)
5. **YouTube vanilla gameplay footage** — for animations and similar
6. **Wayback Machine on old fansites (Thottbot, Allakhazam)**

**Never trust private-server forum threads** for game mechanics. They mix retail, TBC, and vanilla freely and presuppose whatever that forum's server implemented.

## Anti-patterns

- Importing TBC+ mechanics or data structures into core game logic "for future-proofing" (hook-scoped WNL features behind the silent-client rule are the sanctioned exception)
- Hardcoding spell IDs without a comment naming the spell
- Assuming a class has a spell — go through the spell kit (bot AI) or a DBC lookup (game logic)
- Calling private-server forum claims "canonical behavior" without a primary source
- Comparing client-supplied strings to DBC strings without normalizing (DBC strings carry the extraction locale)
