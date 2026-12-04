DROP PROCEDURE IF EXISTS add_migration;
DELIMITER ??
CREATE PROCEDURE `add_migration`()
BEGIN
DECLARE v INT DEFAULT 1;
SET v = (SELECT COUNT(*) FROM `migrations` WHERE `id`='20261204165348');
IF v = 0 THEN
INSERT INTO `migrations` VALUES ('20261204165348');

-- S8 (JEF-219) RS/SP dual specs: server-owned spec storage plus the
-- active-slot row. New tables only; no existing player-data row gains
-- a column (production phase). Resets and switches go through the
-- existing talent reset/learn paths and the character save — these
-- tables hold hook-private stored builds, never a second save of
-- live talents.

CREATE TABLE IF NOT EXISTS `wnl_character_spec` (
    `guid` INT UNSIGNED NOT NULL COMMENT 'character low guid',
    `spec_index` TINYINT UNSIGNED NOT NULL COMMENT '1-based slot',
    `name` VARCHAR(40) NOT NULL DEFAULT '',
    `talents` TEXT NOT NULL COMMENT 'v1:<talentId>:<rank>,... in character-save terms; empty = unspent spec',
    PRIMARY KEY (`guid`, `spec_index`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8;

CREATE TABLE IF NOT EXISTS `wnl_character_state` (
    `guid` INT UNSIGNED NOT NULL COMMENT 'character low guid',
    `active_spec` TINYINT UNSIGNED NOT NULL DEFAULT 1 COMMENT '1-based active slot',
    PRIMARY KEY (`guid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8;

-- End of migration.
END IF;
END??
DELIMITER ;
CALL add_migration();
DROP PROCEDURE IF EXISTS add_migration;
