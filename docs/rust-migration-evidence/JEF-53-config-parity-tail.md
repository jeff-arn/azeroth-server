# JEF-53 — Config-key parity tail (class-(3) close-out)

Slice 2 of 6 in the serial parity run; also closes JEF-51 (DynamicRespawn).
Sources: committed Slice 6 Gate 1 record (`TIER4-PROGRESS.md:1192-1258`),
config close-out classification (`TIER4-PROGRESS.md:1057-1113`), fresh
read-only droplet drift check 2026-12-01 (single `BatchMode` SSH read of
live `mangosd.conf`, non-secret keys only).

Fresh drift verdict: NO DRIFT vs the committed Gate 1 record.
`DynamicRespawn.*` all off, `OutdoorPvP.*.Enable=1`, `Spell.EffectDelay=400`,
`Rate.XP.*=1.4`, and every class-(3) value below matches the committed
record (all at fork code defaults except `Rate.XP.*` and
`Rate.Reputation.LowLevel.Kill`, both read by Rust).

## Class-(3) key table

Fork defaults from `vmangos/src/game/World.cpp` setConfig calls (code
defaults, not the `.dist` template). Rust behavior from
`vmangos-rs/crates/mangosd/src/lib.rs` `ServerConfig::from_config`
(read literal = configured value honored; fork-default constant = behavior
exists, key unread, constant equals fork default; absent = no Rust runtime).
Droplet values: committed Gate 1 record, confirmed by fresh read.

### Remaining Rate.* keys

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Rate.Damage.Fall` | 1.0 (`World.cpp:515`) | absent (no read; fork-default constant behavior) | 1 |
| `Rate.Focus` | 1.0 (`World.cpp:475`) | absent (fork-default constant behavior) | 1 |
| `Rate.Loyalty` | 1.0 (`World.cpp:476`) | absent (fork-default constant behavior) | 1 |
| `Rate.Mining.Amount` | 1.0 (`World.cpp:523`) | absent (fork-default constant behavior; comment-only mention in `mangos-map/src/loot.rs:2621`) | 1 |
| `Rate.Mining.Next` | 1.0 (`World.cpp:524`) | absent (fork-default constant behavior) | 1 |
| `Rate.Rage.Income` | 1.0 (`World.cpp:473`) | read literal (`lib.rs:716`) | 1 |
| `Rate.Reputation.Gain` | 1.0 (`World.cpp:493`) | read literal (`lib.rs:762`) | 1 |
| `Rate.Reputation.LowLevel.Kill` | 1.0 (`World.cpp:494`) | read literal (`lib.rs:763`) | 0.2 — non-default but READ, parity holds (EXPECTED) |
| `Rate.Reputation.LowLevel.Quest` | 1.0 (`World.cpp:495`) | absent (fork-default constant behavior) | 1 |
| `Rate.Talent` | 1.0 (`World.cpp:526`) | absent (fork-default constant behavior; comment-only in `mangos-entities/src/player.rs:330`) | 1 |
| `Rate.XP.Personal.Min` | 1.0 (`World.cpp:491`) | absent (fork-default constant behavior) | 1 |
| `Rate.XP.Personal.Max` | 1.0 (`World.cpp:492`) | absent (fork-default constant behavior) | 1 |

### Creature family / attack / stealth / threat scalars

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `CreatureFamilyAssistanceRadius` | 10.0 (`World.cpp:544`) | absent (fork-default constant behavior) | 10 |
| `CreatureFamilyFleeAssistanceRadius` | 30.0 (`World.cpp:545`) | absent (fork-default constant behavior) | 30 |
| `ThreatRadius` | 50.0 (`World.cpp:546`) | absent (fork-default constant behavior) | 50 |
| `MaxCreaturesAttackRadius` | 40.0 (`World.cpp:547`) | absent (fork-default constant behavior) | 40 |
| `MaxPlayersStealthDetectRange` | 30.0 (`World.cpp:548`) | absent (fork-default constant behavior) | 30 |
| `MaxCreaturesStealthDetectRange` | 30.0 (`World.cpp:549`) | absent (fork-default constant behavior) | 30 |
| `CreatureFamilyAssistanceDelay` | 1500 (`World.cpp:722`) | absent (comment-only in `mangos-map/src/scripts.rs:2553`) | 1500 |
| `CreatureFamilyFleeDelay` | 7000 (`World.cpp:723`) | absent (fork-default constant behavior) | 7000 |

### Chat flood / min-levels

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `ChatFlood.MessageCount` | 10 (`World.cpp:715`) | absent (fork-default constant behavior) | 10 |
| `ChatFlood.MessageDelay` | 1 (`World.cpp:716`) | absent (fork-default constant behavior) | 1 |
| `ChatFlood.MuteTime` | 10 (`World.cpp:717`) | absent (fork-default constant behavior) | 10 |
| `SayMinLevel` | 0 (`World.cpp:1024`) | absent (fork-default constant behavior) | 0 |
| `YellMinLevel` | 0 (`World.cpp:1025`) | absent (fork-default constant behavior) | 0 |
| `SayEmoteMinLevel` | 0 (`World.cpp:1026`) | absent (fork-default constant behavior) | 0 |

### Durability loss

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `DurabilityLoss.Enable` | true (`World.cpp:535`) | absent (comment-only in `mangos-map/src/death.rs:1001-1004`) | 1 |
| `DurabilityLossChance.Damage` | 0.5 (`World.cpp:536`) | absent (fork-default constant behavior) | 0.5 |

### Environmental / mirror timers

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `MirrorTimer.Fatigue.Max` | 60 (`World.cpp:795`) | absent (fork-default constant behavior) | 60 |
| `MirrorTimer.Breath.Max` | 60 (`World.cpp:796`) | absent (fork-default constant behavior) | 60 |
| `MirrorTimer.Environmental.Max` | 1 (`World.cpp:797`) | absent (fork-default constant behavior) | 1 |
| `EnvironmentalDamage.Min` | 605 (`World.cpp:798`) | absent (fork-default constant behavior) | 605 |
| `EnvironmentalDamage.Max` | 610 (`World.cpp:799`) | absent (fork-default constant behavior) | 610 |

### Corpse / bones timers

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Corpse.Decay.NORMAL` | 300 (`World.cpp:746`) | read literal (`lib.rs:684`) | 300 |
| `Corpse.Decay.ELITE` | 600 (`World.cpp:748`) | read literal (`lib.rs:685`) | 600 |
| `Corpse.Decay.RAREELITE` | 1200 (`World.cpp:749`) | read literal (`lib.rs:686`) | 1200 |
| `Corpse.Decay.WORLDBOSS` | 3600 (`World.cpp:750`) | read literal (`lib.rs:687`) | 3600 |
| `Corpse.Decay.RARE` | 900 (`World.cpp:747`) | read literal (`lib.rs:688`) | 900 |
| `Rate.Corpse.Decay.Looted` | 0.0 (`World.cpp:527`) | read literal (`lib.rs:705`) | 0.0 |
| `Bones.ExpireMinutes` | 60 (`World.cpp:744`) | absent (comment-only in `mangos-map/src/death.rs:1035`) | 60 |
| `Corpses.UpdateMinutes` | 20 (`World.cpp:745`) | absent (fork-default constant behavior) | 20 |

### Movement extrapolation

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Movement.ExtrapolateChargePosition` | true (`World.cpp:964`) | absent (fork-default constant behavior) | 1 |
| `Movement.ExtrapolatePetPosition` | true (`World.cpp:965`) | absent (fork-default constant behavior) | 1 |

### Visibility in-flight / group-mode

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Visibility.Distance.InFlight` | 100.0 (`ObjectDefines.h:30` via `World.cpp:865`) | absent (fork-default constant behavior) | 100 |
| `Visibility.GroupMode` | 0 (`World.cpp:670`) | absent (fork-default constant behavior) | 0 |

### Spell.EffectDelay

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Spell.EffectDelay` | 400 (`World.cpp:978`) | absent (fork-default constant behavior; only `Spell.ProcDelay` is read, `lib.rs:764`) | 400 |

### Progression / PvP accurate toggles

| Key | Fork default | Rust behavior | Droplet |
|---|---|---|---|
| `Progression.AccuratePetStatistics` | true (`World.cpp:1078`) | absent (fork-default constant behavior) | 1 |
| `Progression.AccurateLFGAvailability` | true (`World.cpp:1079`) | absent (fork-default constant behavior) | 1 |
| `Progression.AccuratePVEEvents` | true (`World.cpp:1080`) | absent (fork-default constant behavior) | 1 |
| `Progression.NoRespecPriceDecay` | true (`World.cpp:1081`) | read literal (`lib.rs:732`) | 1 |
| `Progression.NoQuestXpToGold` | true (`World.cpp:1082`) | absent (fork-default constant behavior) | 1 |
| `Progression.RestoreDeletedItems` | true (`World.cpp:1083`) | absent (fork-default constant behavior) | 1 |
| `Progression.UnlinkedAuctionHouses` | true (`World.cpp:1084`) | read literal (`lib.rs:752`) | 1 |
| `PvP.AccurateEquipRequirements` | true (`World.cpp:1070`) | absent (fork-default constant behavior) | 1 |
| `PvP.AccuratePurchaseRequirements` | true (`World.cpp:1071`) | absent (fork-default constant behavior) | 1 |
| `PvP.AccurateTimeline` | true (`World.cpp:1072`) | read literal (`lib.rs:152`) | 1 |
| `PvP.AccurateRewards` | true (`World.cpp:1073`) | read literal (`lib.rs:154`) | 1 |

## DynamicRespawn (JEF-51 verdict)

Fresh droplet read: `DynamicRespawn.Range=-1`, `PercentPerPlayer=0`,
`MaxReductionRate=0`, `MinRespawnTime=0`, `AffectRespawnTimeBelow=0`,
`AffectLevelBelow=0`, `PlayersThreshold=0`, `PlayersMaxLevelDiff=0` — all off.
Fork defaults are all zero/off (`World.cpp:1005-1014`; `Creature.cpp:2571`
no-ops when disabled). Rust: zero `DynamicRespawn` literals anywhere in
`vmangos-rs/crates` (grep clean) — no respawn-reduction runtime exists, so
Rust is off by omission. Verdict: JEF-51 CLOSES as waiver 7
(`TIER4-CANARY-RUNBOOK.md:152-154`): stays OFF permanently unless the owner
enables it and it becomes a blocker, not a waiver. No code change.

## Per-divergence dispositions

Zero unjustified divergences. Every class-(3) key is either (a) read by
Rust (14 keys, configured value honored — includes the two non-default
droplet values `Rate.XP.*=1.4` and `Rate.Reputation.LowLevel.Kill=0.2`),
or (b) unread with the droplet value equal to the fork code default, so
the Rust fork-default-constant behavior matches the fork exactly (all
remaining ~35 keys). No key required a fix; no new waiver needed — the
existing runbook gate-1 classification (`TIER4-CANARY-RUNBOOK.md:85-97`)
covers this as parity-holds. No Rust code or test changes were needed or
made.
