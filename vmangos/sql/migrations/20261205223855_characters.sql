-- JEF-240 (one-time repair): rebuild legacy zeroed spell charges.
--
-- Background: before JEF-235, actor-side item creation hardcoded the
-- `item_instance.charges` text to all zeros instead of initializing it
-- from the prototype (oracle `Item::Create`,
-- `vmangos/src/game/Objects/Item.cpp:218-219`). Rows created by those
-- paths stay zeroed in `characters.item_instance` and still sell for
-- 0 copper: the sell-charge scaling (`ItemHandler.cpp:571-584`,
-- mirrored at `vmangos-rs/crates/mangos-map/src/vendor.rs:1186-1202`)
-- multiplies the price by remaining/proto charges for the first spell
-- with `spellid != 0 && spellcharges < 0`, so a zeroed row prices at 0.
-- JEF-235 fixed creation going forward (`ItemPrototype::fresh_charges_text`,
-- `vmangos-rs/crates/mangos-world-data/src/item_prototype.rs:195-210`);
-- this script repairs the pre-fix rows. It is NOT schema evolution:
-- after a dev-phase reset there are no legacy rows and the guarded
-- UPDATE below matches nothing, so the base schema is untouched.
--
-- Scope of the UPDATE (all three must hold):
--   1. The row is zeroed: `charges` is NULL, empty, or all five slots
--      zero (`'0 0 0 0 0'`, trailing space tolerated). Both spellings
--      parse to all-zero through the sell path (`split_whitespace`
--      with `unwrap_or(0)`), so both sell for 0 today.
--   2. The effective prototype row (max `patch <= 10`, i.e. the 1.12
--      target the server loader uses at
--      `item_prototype.rs:312-315`; `WowPatch` 1.12 = 10 per
--      `vmangos/run/etc/mangosd.conf.example`) has at least one spell
--      with `spellid_N != 0 AND spellcharges_N < 0` -- exactly the
--      condition the sell scaling keys on. Protos with only zero or
--      positive charges sell in full regardless and are left alone.
--   3. Only fully-zeroed rows match, so partially-consumed rows (real
--      play state via `TakeCastItem`, oracle `Spell.cpp:5166-5213`)
--      are never touched. A surviving all-zeroed row of a
--      negative-charge proto cannot arise from legitimate play on the
--      fixed build (an expendable item at zero charges loses a count
--      or is destroyed instead of surviving zeroed), so the blast
--      radius is the legacy population. Fully-consumed POSITIVE-charge
--      items also read all-zero and DO survive, which is why the
--      negative-charge condition (2) matters: those rows keep whatever
--      the player earned through use.
--
-- The SET writes exactly what a fresh creation writes
-- (`CONCAT(spellcharges_1..5, ' ')` === `fresh_charges_text()`:
-- space-separated with trailing space, matching the oracle save
-- format `Item.cpp:282-285`).
--
-- RUNBOOK (droplet, no auto-apply: migrations are gated, not executed,
-- by the server boot check):
--   1. Backup first: `scripts/backup-db.sh` (nightly cron also covers
--      this, but take a fresh one).
--   2. mysql -u mangos -p characters < <this file>
--      (the `mangos.` qualifier below assumes the world DB on the same
--      server is named `mangos`, per `.agents/rules/database.md`).
--   3. Expected output: PRE count N (>0 on a legacy DB), POST count 0,
--      POST sample empty. If POST is nonzero, do NOT re-run blindly --
--      inspect the sample (patch skew or a proto whose charges changed
--      across patches) and file a follow-up instead.
--   4. Spot-check one repaired row in game: sell it, expect full price.
--
-- PRE-FLIGHT (read-only): how many rows the repair will touch.
SELECT COUNT(*) AS jef240_zeroed_before
FROM `item_instance` AS `ii`
JOIN `mangos`.`item_template` AS `it`
  ON `it`.`entry` = `ii`.`item_id`
WHERE TRIM(COALESCE(`ii`.`charges`, '')) IN ('', '0 0 0 0 0')
  AND `it`.`patch` = (
    SELECT MAX(`t2`.`patch`)
    FROM `mangos`.`item_template` AS `t2`
    WHERE `t2`.`entry` = `it`.`entry`
      AND `t2`.`patch` <= 10
  )
  AND (
    (`it`.`spellid_1` <> 0 AND `it`.`spellcharges_1` < 0)
    OR (`it`.`spellid_2` <> 0 AND `it`.`spellcharges_2` < 0)
    OR (`it`.`spellid_3` <> 0 AND `it`.`spellcharges_3` < 0)
    OR (`it`.`spellid_4` <> 0 AND `it`.`spellcharges_4` < 0)
    OR (`it`.`spellid_5` <> 0 AND `it`.`spellcharges_5` < 0)
  );
SELECT `ii`.`guid`, `ii`.`item_id`, `ii`.`owner_guid`, `ii`.`charges`,
  CONCAT(`it`.`spellcharges_1`, ' ', `it`.`spellcharges_2`, ' ',
         `it`.`spellcharges_3`, ' ', `it`.`spellcharges_4`, ' ',
         `it`.`spellcharges_5`, ' ') AS `repaired_to`
FROM `item_instance` AS `ii`
JOIN `mangos`.`item_template` AS `it`
  ON `it`.`entry` = `ii`.`item_id`
WHERE TRIM(COALESCE(`ii`.`charges`, '')) IN ('', '0 0 0 0 0')
  AND `it`.`patch` = (
    SELECT MAX(`t2`.`patch`)
    FROM `mangos`.`item_template` AS `t2`
    WHERE `t2`.`entry` = `it`.`entry`
      AND `t2`.`patch` <= 10
  )
  AND (
    (`it`.`spellid_1` <> 0 AND `it`.`spellcharges_1` < 0)
    OR (`it`.`spellid_2` <> 0 AND `it`.`spellcharges_2` < 0)
    OR (`it`.`spellid_3` <> 0 AND `it`.`spellcharges_3` < 0)
    OR (`it`.`spellid_4` <> 0 AND `it`.`spellcharges_4` < 0)
    OR (`it`.`spellid_5` <> 0 AND `it`.`spellcharges_5` < 0)
  )
LIMIT 50;
DROP PROCEDURE IF EXISTS add_migration;
DELIMITER ??
CREATE PROCEDURE `add_migration`()
BEGIN
DECLARE v INT DEFAULT 1;
SET v = (SELECT COUNT(*) FROM `migrations` WHERE `id`='20261205223855');
IF v=0 THEN
INSERT INTO `migrations` VALUES ('20261205223855');
-- JEF-240 one-time repair: rebuild legacy zeroed charges from the
-- effective prototype row. Idempotent: re-running matches zero rows
-- (repaired rows no longer satisfy the zeroed predicate, and the
-- guard above records the id), so this is a safe no-op after a reset
-- or a second apply.
UPDATE `item_instance` AS `ii`
JOIN `mangos`.`item_template` AS `it`
  ON `it`.`entry` = `ii`.`item_id`
SET `ii`.`charges` = CONCAT(
  `it`.`spellcharges_1`, ' ',
  `it`.`spellcharges_2`, ' ',
  `it`.`spellcharges_3`, ' ',
  `it`.`spellcharges_4`, ' ',
  `it`.`spellcharges_5`, ' ')
WHERE TRIM(COALESCE(`ii`.`charges`, '')) IN ('', '0 0 0 0 0')
  AND `it`.`patch` = (
    SELECT MAX(`t2`.`patch`)
    FROM `mangos`.`item_template` AS `t2`
    WHERE `t2`.`entry` = `it`.`entry`
      AND `t2`.`patch` <= 10
  )
  AND (
    (`it`.`spellid_1` <> 0 AND `it`.`spellcharges_1` < 0)
    OR (`it`.`spellid_2` <> 0 AND `it`.`spellcharges_2` < 0)
    OR (`it`.`spellid_3` <> 0 AND `it`.`spellcharges_3` < 0)
    OR (`it`.`spellid_4` <> 0 AND `it`.`spellcharges_4` < 0)
    OR (`it`.`spellid_5` <> 0 AND `it`.`spellcharges_5` < 0)
  );
END IF;
END??
DELIMITER ;
CALL add_migration();
DROP PROCEDURE IF EXISTS add_migration;
-- POST-FLIGHT: expect 0 remaining (same predicate as the repair).
SELECT COUNT(*) AS jef240_zeroed_after
FROM `item_instance` AS `ii`
JOIN `mangos`.`item_template` AS `it`
  ON `it`.`entry` = `ii`.`item_id`
WHERE TRIM(COALESCE(`ii`.`charges`, '')) IN ('', '0 0 0 0 0')
  AND `it`.`patch` = (
    SELECT MAX(`t2`.`patch`)
    FROM `mangos`.`item_template` AS `t2`
    WHERE `t2`.`entry` = `it`.`entry`
      AND `t2`.`patch` <= 10
  )
  AND (
    (`it`.`spellid_1` <> 0 AND `it`.`spellcharges_1` < 0)
    OR (`it`.`spellid_2` <> 0 AND `it`.`spellcharges_2` < 0)
    OR (`it`.`spellid_3` <> 0 AND `it`.`spellcharges_3` < 0)
    OR (`it`.`spellid_4` <> 0 AND `it`.`spellcharges_4` < 0)
    OR (`it`.`spellid_5` <> 0 AND `it`.`spellcharges_5` < 0)
  );
