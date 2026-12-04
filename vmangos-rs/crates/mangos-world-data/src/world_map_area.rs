//! `WorldMapArea.dbc` extents: world → zone (0..1) conversion and
//! static spawn zoning for the CP quest-pin family (design §7.1).
//!
//! The DBC row layout mirrors `WorldMapAreaEntry` in
//! `vmangos/src/game/Database/DBCStructure.h` (keyed by area id):
//! `map_id`, `area_id` (index), then `y1 = locLeft`, `y2 = locRight`,
//! `x1 = locTop`, `x2 = locBottom` in world units (= yards). The
//! conversion below is `Map2ZoneCoordinates` from
//! `vmangos/src/game/Database/DBCStores.cpp`, returning 0..1
//! fractions instead of 0..100 percents.

use std::collections::HashMap;

/// One `WorldMapArea.dbc` row: the world-space rectangle a zone map
/// covers. `left`/`right` bound world Y, `top`/`bottom` bound world X
/// (the client's axes are swapped relative to world space).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldMapArea {
    pub map_id: u32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// `WorldMapArea.dbc` rows by area id.
#[derive(Clone, Debug, Default)]
pub struct WorldMapAreas {
    by_area: HashMap<u32, WorldMapArea>,
}

impl WorldMapAreas {
    /// Builds the store from `(area_id, map_id, left, right, top, bottom)`
    /// rows. Callers map DBC/logger rows into this shape so this crate
    /// stays free of the DBC file format.
    #[must_use]
    pub fn from_entries(entries: impl IntoIterator<Item = (u32, u32, f32, f32, f32, f32)>) -> Self {
        Self {
            by_area: entries
                .into_iter()
                .map(|(area, map_id, left, right, top, bottom)| {
                    (
                        area,
                        WorldMapArea {
                            map_id,
                            left,
                            right,
                            top,
                            bottom,
                        },
                    )
                })
                .collect(),
        }
    }

    /// Test-fixture alias for [`Self::from_entries`].
    #[must_use]
    pub fn from_entries_for_tests(
        entries: impl IntoIterator<Item = (u32, u32, f32, f32, f32, f32)>,
    ) -> Self {
        Self::from_entries(entries)
    }

    /// Extents for an area id, if the DBC knows it. Instances and
    /// unknown zones have no row (design §7.1: send empty pins there
    /// rather than guessing).
    #[must_use]
    pub fn get(&self, area_id: u32) -> Option<WorldMapArea> {
        self.by_area.get(&area_id).copied()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.by_area.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_area.is_empty()
    }

    /// World → zone fractions (0..1) for a known area, or `None` when
    /// the row is missing or degenerate. This is `Map2ZoneCoordinates`
    /// (`DBCStores.cpp`) divided by 100: the x/y swap is the client's
    /// swapped map axes, so callers pass world `(x, y)` and receive
    /// zone `(x, y)`.
    #[must_use]
    pub fn world_to_zone(&self, area_id: u32, world_x: f32, world_y: f32) -> Option<(f32, f32)> {
        let area = self.get(area_id)?;
        if area.map_id == u32::MAX {
            return None;
        }
        let width = area.right - area.left;
        let height = area.bottom - area.top;
        if width == 0.0 || height == 0.0 {
            // Degenerate row (instances): unmapped by definition.
            return None;
        }
        let mut x = (world_x - area.top) / (height / 100.0);
        let mut y = (world_y - area.left) / (width / 100.0);
        std::mem::swap(&mut x, &mut y);
        Some((x / 100.0, y / 100.0))
    }

    /// The zone a static spawn at `(map_id, x, y)` belongs to: the
    /// smallest containing `WorldMapArea` row on that map, so cities
    /// nested inside their parent zone resolve to the city. `None`
    /// when no row contains the point.
    #[must_use]
    #[allow(clippy::float_cmp)] // exact equality IS the degenerate-row
    // test: zero-size DBC rows share identical bound bits.
    pub fn zone_at(&self, map_id: u32, x: f32, y: f32) -> Option<u32> {
        let mut best: Option<(u32, f32)> = None;
        for (area_id, area) in &self.by_area {
            if area.map_id != map_id {
                continue;
            }
            let (x_lo, x_hi) = min_max(area.top, area.bottom);
            let (y_lo, y_hi) = min_max(area.left, area.right);
            if x_lo == x_hi || y_lo == y_hi {
                continue;
            }
            if x < x_lo || x > x_hi || y < y_lo || y > y_hi {
                continue;
            }
            let size = (x_hi - x_lo) * (y_hi - y_lo);
            if best.is_none_or(|(_, best_size)| size < best_size) {
                best = Some((*area_id, size));
            }
        }
        best.map(|(area_id, _)| area_id)
    }
}

fn min_max(a: f32, b: f32) -> (f32, f32) {
    if a <= b { (a, b) } else { (b, a) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic Elwynn-shaped zone plus a nested city, mirroring the
    /// client's `ZONE_IDS` id space (12 = Elwynn, 1519 = Stormwind).
    /// Extents are world-unit rectangles; the zone test below keeps
    /// the width/height proportions of the client's `ZONE_SIZE` so
    /// yard math agrees with world-space distance.
    fn elwynn() -> WorldMapAreas {
        WorldMapAreas::from_entries_for_tests([
            // 3000 x 2000-unit parent zone (3:2, like the client's
            // `ZONE_SIZE` for Elwynn, so yard math agrees).
            (12, 0, -1500.0, 1500.0, -10000.0, -8000.0),
            // 500 x 500-unit city nested inside it.
            (1519, 0, -200.0, 300.0, -9200.0, -8700.0),
        ])
    }

    #[test]
    fn world_to_zone_matches_client_yard_math() {
        let areas = elwynn();
        // Two world points 300 units apart on world X.
        let (ax, ay) = areas.world_to_zone(12, -9000.0, 0.0).expect("elwynn");
        let (bx, by) = areas.world_to_zone(12, -8700.0, 0.0).expect("elwynn");
        assert!((0.0..=1.0).contains(&ax) && (0.0..=1.0).contains(&bx));
        // Client `Yards()`: dx fractions scaled by the zone width in
        // yards (world units are yards, so this must read 300).
        let yards = ((bx - ax).abs() * 3000.0).hypot((by - ay).abs() * 2000.0);
        assert!((yards - 300.0).abs() < 1.0, "yards {yards}");
        // Corner mapping: top-left world (top, left) is zone (0, 0).
        let (zx, zy) = areas.world_to_zone(12, -10000.0, -1500.0).expect("corner");
        assert!((zx - 0.0).abs() < 1e-4 && (zy - 0.0).abs() < 1e-4);
    }

    #[test]
    fn degenerate_or_unknown_area_is_none() {
        let areas = WorldMapAreas::from_entries_for_tests([
            (7, 0, 0.0, 0.0, 1.0, 2.0),
            (9, 1, 0.0, 5.0, 0.0, 5.0),
        ]);
        assert!(areas.world_to_zone(7, 1.0, 0.0).is_none());
        assert!(areas.world_to_zone(999, 1.0, 1.0).is_none());
        // Wrong-map rows never zone a point.
        assert_eq!(areas.zone_at(0, 2.0, 2.0), None);
    }

    #[test]
    fn zone_at_prefers_smallest_containing_area() {
        let areas = elwynn();
        // Inside the city rect: the city wins over the parent zone.
        assert_eq!(areas.zone_at(0, -8950.0, 0.0), Some(1519));
        // Inside Elwynn but outside the city: the parent zone.
        assert_eq!(areas.zone_at(0, -9500.0, -1500.0), Some(12));
        // Outside every row: unknown.
        assert_eq!(areas.zone_at(0, 30000.0, 30000.0), None);
    }
}
