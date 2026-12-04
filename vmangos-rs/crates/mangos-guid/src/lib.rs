//! `ObjectGuid` value semantics with the frozen 1.12.1 wire layout, plus the
//! packed-GUID variable-length codec (one mask byte, then each non-zero
//! little-endian byte in order).
//!
//! Layout (frozen by the 1.12.1 client, packets, and DB rows):
//! `u64 = high:16 << 48 | entry:24 << 24 | counter:24` for entry-bearing
//! highs, or `high:16 << 48 | counter:32` for the rest. Database columns
//! store only [`ObjectGuid::counter`].
//!
//! Deliberate deviations, forced by layering: [`GuidGenerator`] returns
//! `None` on overflow instead of stopping the server; the world layer
//! decides the shutdown policy. DB loading belongs to `mangos-db`: the
//! queries live there and this crate only seeds the freed pool from rows
//! the world layer hands it.

pub mod timer;

use std::collections::VecDeque;

/// The 16-bit high part of a GUID: discriminates players, creatures, items,
/// and the rest. A newtype rather than an enum because wire input can carry
/// any `u16`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct HighGuid(pub u16);

impl HighGuid {
    pub const ITEM: Self = Self(0x4000);
    /// Same wire value as [`Self::ITEM`]: containers share the item high bits.
    pub const CONTAINER: Self = Self(0x4000);
    pub const PLAYER: Self = Self(0x0000);
    pub const GAMEOBJECT: Self = Self(0xF110);
    pub const TRANSPORT: Self = Self(0xF120);
    pub const UNIT: Self = Self(0xF130);
    pub const PET: Self = Self(0xF140);
    pub const DYNAMIC_OBJECT: Self = Self(0xF100);
    pub const CORPSE: Self = Self(0xF101);
    pub const MO_TRANSPORT: Self = Self(0x1FC0);

    /// Whether this high carries an entry field: unknown highs default to
    /// entry-bearing.
    #[must_use]
    pub const fn has_entry(self) -> bool {
        !matches!(
            self,
            Self::ITEM | Self::PLAYER | Self::DYNAMIC_OBJECT | Self::CORPSE | Self::MO_TRANSPORT
        )
    }

    /// Largest counter this high can hand out: 24 bits for entry-bearing
    /// highs, 32 bits otherwise.
    #[must_use]
    pub const fn max_counter(self) -> u32 {
        if self.has_entry() {
            0x00FF_FFFF
        } else {
            0xFFFF_FFFF
        }
    }

    /// Short display name of this high part, used in GUID display strings.
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        match self {
            Self::ITEM => "Item",
            Self::PLAYER => "Player",
            Self::GAMEOBJECT => "Gameobject",
            Self::TRANSPORT => "Transport",
            Self::UNIT => "Creature",
            Self::PET => "Pet",
            Self::DYNAMIC_OBJECT => "DynObject",
            Self::CORPSE => "Corpse",
            Self::MO_TRANSPORT => "MoTransport",
            _ => "<unknown>",
        }
    }
}

/// The 1.12.1 object-type tag carried alongside a GUID.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum TypeId {
    Object = 0,
    Item = 1,
    Container = 2,
    Unit = 3,
    Player = 4,
    GameObject = 5,
    DynamicObject = 6,
    Corpse = 7,
}

impl TypeId {
    /// Maps a high part to its type tag. Transports have no dedicated arm
    /// and map to [`TypeId::Object`].
    #[must_use]
    pub const fn from_high(high: HighGuid) -> Self {
        match high {
            HighGuid::ITEM => Self::Item,
            HighGuid::UNIT | HighGuid::PET => Self::Unit,
            HighGuid::PLAYER => Self::Player,
            HighGuid::GAMEOBJECT | HighGuid::MO_TRANSPORT => Self::GameObject,
            HighGuid::DYNAMIC_OBJECT => Self::DynamicObject,
            HighGuid::CORPSE => Self::Corpse,
            _ => Self::Object,
        }
    }
}

/// A frozen-layout object GUID: `#[repr(transparent)]` over the raw `u64`
/// the client, packets, and DB rows already use.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct ObjectGuid(u64);

impl ObjectGuid {
    pub const EMPTY: Self = Self(0);

    #[must_use]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Builds a GUID without an entry field; counter 0 collapses to the
    /// empty GUID.
    #[must_use]
    pub const fn new(high: HighGuid, counter: u32) -> Self {
        if counter == 0 {
            Self::EMPTY
        } else {
            Self(counter as u64 | ((high.0 as u64) << 48))
        }
    }

    /// Builds an entry-bearing GUID; counter 0 collapses to the empty GUID.
    /// Entry and counter are placed unmasked; callers must keep entry <
    /// 2^24 and counter within [`HighGuid::max_counter`].
    #[must_use]
    pub const fn with_entry(high: HighGuid, entry: u32, counter: u32) -> Self {
        if counter == 0 {
            Self::EMPTY
        } else {
            Self(counter as u64 | ((entry as u64) << 24) | ((high.0 as u64) << 48))
        }
    }

    /// Builds a GUID from a wire value, clamping player GUIDs to their low
    /// counter.
    #[must_use]
    pub const fn from_wire_raw(raw: u64) -> Self {
        Self(clamp_player_guid(raw))
    }

    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// The high part (top 16 bits).
    #[must_use]
    pub const fn high(self) -> HighGuid {
        HighGuid(((self.0 >> 48) & 0xFFFF) as u16)
    }

    /// The entry field (bits 24..48); 0 for non-entry highs.
    #[must_use]
    pub const fn entry(self) -> u32 {
        if self.high().has_entry() {
            ((self.0 >> 24) & 0x00FF_FFFF) as u32
        } else {
            0
        }
    }

    /// The counter: the low part DB columns store (24 bits with an entry,
    /// 32 bits without).
    #[must_use]
    pub const fn counter(self) -> u32 {
        counter_of(self.0, self.high().has_entry())
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub const fn is_creature(self) -> bool {
        matches!(self.high(), HighGuid::UNIT)
    }

    #[must_use]
    pub const fn is_pet(self) -> bool {
        matches!(self.high(), HighGuid::PET)
    }

    #[must_use]
    pub const fn is_creature_or_pet(self) -> bool {
        self.is_creature() || self.is_pet()
    }

    #[must_use]
    pub const fn is_player(self) -> bool {
        !self.is_empty() && matches!(self.high(), HighGuid::PLAYER)
    }

    #[must_use]
    pub const fn is_unit(self) -> bool {
        self.is_creature_or_pet() || self.is_player()
    }

    #[must_use]
    pub const fn is_item(self) -> bool {
        matches!(self.high(), HighGuid::ITEM)
    }

    #[must_use]
    pub const fn is_game_object(self) -> bool {
        matches!(self.high(), HighGuid::GAMEOBJECT)
    }

    #[must_use]
    pub const fn is_dynamic_object(self) -> bool {
        matches!(self.high(), HighGuid::DYNAMIC_OBJECT)
    }

    #[must_use]
    pub const fn is_corpse(self) -> bool {
        matches!(self.high(), HighGuid::CORPSE)
    }

    #[must_use]
    pub const fn is_transport(self) -> bool {
        matches!(self.high(), HighGuid::TRANSPORT)
    }

    #[must_use]
    pub const fn is_mo_transport(self) -> bool {
        matches!(self.high(), HighGuid::MO_TRANSPORT)
    }

    #[must_use]
    pub const fn type_id(self) -> TypeId {
        TypeId::from_high(self.high())
    }

    /// Display name of this GUID's type: `"None"` when empty.
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        if self.is_empty() {
            "None"
        } else {
            self.high().type_name()
        }
    }

    /// Appends the packed form: one mask byte, then each non-zero
    /// little-endian byte in order.
    pub fn write_packed(self, out: &mut Vec<u8>) {
        let start = out.len();
        out.push(0);
        let mut guid = self.0;
        let mut i = 0u8;
        while guid != 0 {
            if guid & 0xFF != 0 {
                out[start] |= 1 << i;
                out.push((guid & 0xFF) as u8);
            }
            guid >>= 8;
            i += 1;
        }
    }

    /// Decodes the packed form without the player clamp. Returns the raw
    /// value and bytes consumed, or [`PackedGuidError::Truncated`] on
    /// truncated input.
    ///
    /// # Errors
    /// Returns [`PackedGuidError::Truncated`] if `bytes` ends before the
    /// mask's promised bytes.
    pub fn read_packed_raw(bytes: &[u8]) -> Result<(u64, usize), PackedGuidError> {
        let (&mark, rest) = bytes.split_first().ok_or(PackedGuidError::Truncated)?;
        let mut guid = 0u64;
        let mut consumed = 1usize;
        for i in 0..8 {
            if mark & (1 << i) != 0 {
                let &byte = rest.get(consumed - 1).ok_or(PackedGuidError::Truncated)?;
                guid |= u64::from(byte) << (i * 8);
                consumed += 1;
            }
        }
        Ok((guid, consumed))
    }

    /// [`Self::read_packed_raw`] plus the player clamp for untrusted wire
    /// input.
    ///
    /// # Errors
    /// Returns [`PackedGuidError::Truncated`] on truncated input.
    pub fn read_packed(bytes: &[u8]) -> Result<(Self, usize), PackedGuidError> {
        let (raw, consumed) = Self::read_packed_raw(bytes)?;
        Ok((Self::from_wire_raw(raw), consumed))
    }
}

impl From<ObjectGuid> for u64 {
    fn from(guid: ObjectGuid) -> Self {
        guid.0
    }
}

impl std::fmt::Display for ObjectGuid {
    /// Formats `"Type (Entry: N Guid: M)"`; player names are omitted because
    /// the world layer owns those lookups.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (", self.type_name())?;
        if self.high().has_entry() {
            let label = if self.is_pet() { "Petnumber" } else { "Entry" };
            write!(f, "{label}: {} ", self.entry())?;
        }
        write!(f, "Guid: {})", self.counter())
    }
}

/// Failure modes of packed-GUID decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedGuidError {
    /// Input ended before the mask byte's promised bytes arrived.
    Truncated,
}

impl std::fmt::Display for PackedGuidError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated packed GUID"),
        }
    }
}

impl std::error::Error for PackedGuidError {}

const fn counter_of(raw: u64, has_entry: bool) -> u32 {
    if has_entry {
        (raw & 0x00FF_FFFF) as u32
    } else {
        (raw & 0xFFFF_FFFF) as u32
    }
}

/// Reduces a player GUID from an untrusted packet to its low counter so
/// `low + k * (u32::MAX + 1)` cannot alias another hash bucket.
#[must_use]
pub const fn clamp_player_guid(raw: u64) -> u64 {
    if ((raw >> 48) & 0xFFFF) as u16 == HighGuid::PLAYER.0 {
        counter_of(raw, false) as u64
    } else {
        raw
    }
}

/// Counter allocator with freed-counter reuse (FIFO). Overflow yields `None`
/// instead of stopping the server, so the world layer decides the shutdown
/// policy.
#[derive(Debug)]
pub struct GuidGenerator {
    high: HighGuid,
    next: u32,
    freed: VecDeque<u32>,
}

impl GuidGenerator {
    /// Starts counters at 1; counter 0 is reserved for the empty GUID.
    #[must_use]
    pub fn new(high: HighGuid) -> Self {
        Self::with_start(high, 1)
    }

    #[must_use]
    pub fn with_start(high: HighGuid, start: u32) -> Self {
        Self {
            high,
            next: start,
            freed: VecDeque::new(),
        }
    }

    /// Resumes after the largest counter already in the DB. Returns `false`
    /// when `val == u32::MAX` (no room left to resume into).
    pub fn set_max_used(&mut self, val: u32) -> bool {
        if val == u32::MAX {
            return false;
        }
        self.next = val + 1;
        true
    }

    /// The next counter [`Self::generate`] will hand out.
    #[must_use]
    pub const fn next_after_max_used(&self) -> u32 {
        self.next
    }

    /// Returns a counter to the freed pool for reuse.
    pub fn free(&mut self, counter: u32) {
        self.freed.push_back(counter);
    }

    /// Hands out the next counter, reusing freed counters first (FIFO) even
    /// at the overflow threshold; `None` when exhausted.
    pub fn generate(&mut self) -> Option<u32> {
        if let Some(counter) = self.freed.pop_front() {
            return Some(counter);
        }
        if self.next >= self.high.max_counter() - 1 {
            return None;
        }
        let counter = self.next;
        self.next += 1;
        Some(counter)
    }

    /// Reserves 100 counters, returning `(first, last)` with `last` exclusive
    /// (the next counter after the block); `None` when fewer than 100 remain.
    pub fn generate_range(&mut self) -> Option<(u32, u32)> {
        const RANGE: u32 = 100;
        if self.next >= self.high.max_counter() - RANGE {
            return None;
        }
        let first = self.next;
        self.next += RANGE;
        Some((first, self.next))
    }

    /// Seeds the freed pool from the ascending-sorted set of counters already
    /// used in the DB (gap scan). Call after [`Self::set_max_used`] with
    /// the table's max. `used` must be sorted ascending and duplicate-free,
    /// as the `ORDER BY` query returns it; values are consumed window by
    /// window:
    /// - window size `max(pool_size * 2, 1000)`, windows start at 1;
    /// - a window with no used counters stops the scan entirely;
    /// - only gaps *between* consecutive used counters in a window
    ///   are collected — the tail after a window's last row is not;
    /// - scanning stops when the pool is full or when a window's
    ///   upper bound reaches `next`.
    ///
    /// The DB queries themselves live in the world layer (`mangos-db`).
    /// Returns how many counters were seeded.
    pub fn seed_freed_from_used(&mut self, used: &[u32], pool_size: u32) -> usize {
        if pool_size == 0 {
            return 0;
        }
        let pool_size = pool_size as usize;
        let window = (pool_size * 2).max(1000) as u32;
        let mut seeded = 0usize;
        let mut lower: u32 = 1;
        'scan: loop {
            let upper = lower - 1 + window;
            let rows: Vec<u32> = used
                .iter()
                .copied()
                .filter(|g| (lower..=upper).contains(g))
                .collect();
            if rows.is_empty() {
                break;
            }
            let mut last = lower - 1;
            for current in rows {
                for gap in (last + 1)..current {
                    self.freed.push_back(gap);
                    seeded += 1;
                    if self.freed.len() >= pool_size {
                        break 'scan;
                    }
                }
                last = current;
            }
            lower += window;
            if upper >= self.next {
                break;
            }
        }
        seeded
    }
}

#[cfg(test)]
mod gap_scan_tests {
    use super::*;

    fn seeded_pool(genr: &GuidGenerator) -> Vec<u32> {
        genr.freed.iter().copied().collect()
    }

    #[test]
    fn gaps_between_used_counters_are_seeded() {
        let mut genr = GuidGenerator::new(HighGuid::PLAYER);
        assert!(genr.set_max_used(10));
        let n = genr.seed_freed_from_used(&[1, 2, 5, 10], 100);
        assert_eq!(n, 6);
        assert_eq!(seeded_pool(&genr), vec![3, 4, 6, 7, 8, 9]);
    }

    #[test]
    fn tail_after_last_row_in_window_is_not_collected() {
        let mut genr = GuidGenerator::new(HighGuid::PLAYER);
        assert!(genr.set_max_used(2000));
        // Window is 1000 (pool 100 -> 2*100 < 1000). Used ends at 3;
        // gaps 4..=1000 are the window tail and must NOT be seeded.
        let n = genr.seed_freed_from_used(&[1, 3], 100);
        assert_eq!(n, 1);
        assert_eq!(seeded_pool(&genr), vec![2]);
    }

    #[test]
    fn empty_window_stops_scan() {
        let mut genr = GuidGenerator::new(HighGuid::PLAYER);
        assert!(genr.set_max_used(5000));
        // Window 1 (1..=1000) has rows; window 2 (1001..=2000) is
        // empty -> scan ends, rows in later windows never examined.
        let n = genr.seed_freed_from_used(&[2, 3000, 3002], 100);
        assert_eq!(n, 1);
        assert_eq!(seeded_pool(&genr), vec![1]);
    }

    #[test]
    fn pool_size_caps_seeding() {
        let mut genr = GuidGenerator::new(HighGuid::PLAYER);
        assert!(genr.set_max_used(10));
        let n = genr.seed_freed_from_used(&[10], 3);
        assert_eq!(n, 3);
        assert_eq!(seeded_pool(&genr), vec![1, 2, 3]);
        assert_eq!(genr.generate(), Some(1));
    }

    #[test]
    fn zero_pool_disables_seeding() {
        let mut genr = GuidGenerator::new(HighGuid::PLAYER);
        assert!(genr.set_max_used(10));
        assert_eq!(genr.seed_freed_from_used(&[5], 0), 0);
        assert_eq!(genr.generate(), Some(11));
    }
}
