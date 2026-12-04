DROP PROCEDURE IF EXISTS add_migration;
DELIMITER ??
CREATE PROCEDURE `add_migration`()
BEGIN
DECLARE v INT DEFAULT 1;
SET v = (SELECT COUNT(*) FROM `migrations` WHERE `id`='20261204162506');
IF v = 0 THEN
INSERT INTO `migrations` VALUES ('20261204162506');

-- S7 (JEF-218) AC achievements, points only: server truth for earned /
-- progress plus the realm-wide first-claim table. New tables only;
-- no existing player-data row gains a column (production phase).

CREATE TABLE IF NOT EXISTS `wnl_achievement_earned` (
    `guid` INT UNSIGNED NOT NULL,
    `achievement_id` INT UNSIGNED NOT NULL,
    `earned_at` INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'unix seconds; 0 = backfilled, true moment unknowable',
    PRIMARY KEY (`guid`, `achievement_id`),
    KEY `idx_achievement` (`achievement_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8;

CREATE TABLE IF NOT EXISTS `wnl_achievement_progress` (
    `guid` INT UNSIGNED NOT NULL,
    `kind` TINYINT UNSIGNED NOT NULL DEFAULT 0 COMMENT '0 = achievement, 1 = sub-criterion',
    `id` INT UNSIGNED NOT NULL,
    `value` INT UNSIGNED NOT NULL DEFAULT 0,
    `goal` INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (`guid`, `kind`, `id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8;

CREATE TABLE IF NOT EXISTS `wnl_realm_first` (
    `achievement_id` INT UNSIGNED NOT NULL,
    `guid` INT UNSIGNED NOT NULL,
    `name` VARCHAR(24) NOT NULL DEFAULT '',
    `earned_at` INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'unix seconds of the winning earn',
    PRIMARY KEY (`achievement_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8;

-- End of migration.
END IF;
END??
DELIMITER ;
CALL add_migration();
DROP PROCEDURE IF EXISTS add_migration;
