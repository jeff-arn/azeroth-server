//! The per-object values word array + mirror.
//!
//! Every object carries a fixed-size `u32` word store plus a same-size
//! **mirror** holding last-broadcast state. This module owns the store,
//! the mirror, and the mask builders over them.
//!
//! - One `u32` word array plus a same-size **mirror** ("last
//!   broadcast" state). Dirty = `mirror[i] != words[i]`; the mirror
//!   is global, not per-viewer — dirtiness is consumed once per tick
//!   for all viewers, and late viewers depend on CREATE blocks.
//! - Setters write only on change and report it (`bool` return).
//!   Marking for client update needs world/map state and lives in the
//!   entity layer — callers must mark on `true`.
//! - [`Values::set_u64`] poisons both mirror halves with `value + 1`
//!   so both GUID halves always reach the wire (works around a client
//!   bug that drops zero halves).
//! - Bounds: out-of-range indexes panic via slice indexing
//!   (documented per method). Byte/short offsets require `< 4` /
//!   `< 2` and panic otherwise — a deliberate deviation from the legacy
//!   setters, which admitted offset 4 into UB (unreachable in practice).
//! - Float comparison in setters is `!=`, so NaN always reports changed.

use mangos_guid::ObjectGuid;
use mangos_protocol::update_mask::UpdateMask;

/// Word store plus last-broadcast mirror, sized by the leaf type's
/// `*_END` at construction; both halves start zeroed.
#[derive(Clone, Debug)]
pub struct Values {
    words: Box<[u32]>,
    mirror: Box<[u32]>,
}

impl Values {
    /// Zeroed store of `count` words.
    #[must_use]
    pub fn new(count: u16) -> Self {
        Self {
            words: vec![0; count as usize].into_boxed_slice(),
            mirror: vec![0; count as usize].into_boxed_slice(),
        }
    }

    /// Number of words in the store.
    #[must_use]
    pub fn count(&self) -> u16 {
        self.words.len() as u16
    }

    /// Raw words; create-block building sends the nonzero ones.
    #[must_use]
    pub fn words(&self) -> &[u32] {
        &self.words
    }

    /// Raw mirror words.
    #[must_use]
    pub fn mirror(&self) -> &[u32] {
        &self.mirror
    }

    /// Any word differs from its mirror (a values block
    /// would be non-empty).
    #[must_use]
    pub fn has_changes(&self) -> bool {
        self.words != self.mirror
    }

    /// Copies words over the mirror. The client-update-list removal
    /// half belongs to the entity layer.
    pub fn clear_update_mask(&mut self) {
        self.mirror.copy_from_slice(&self.words);
    }

    /// Poisons the mirror so the word broadcasts. The entity layer
    /// owns the delayed mark.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn force_update_at(&mut self, index: u16) {
        self.mirror[index as usize] = self.words[index as usize].wrapping_add(1);
    }

    /// Syncs one mirror word to its value word (used when sending a
    /// single public value update directly).
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn sync_mirror_word(&mut self, index: u16) {
        self.mirror[index as usize] = self.words[index as usize];
    }

    /// Parses exactly `count` space-separated integers (`atol`
    /// semantics per token). Returns `false` without writing on a
    /// token-count mismatch; the mirror is not touched.
    pub fn load_values(&mut self, data: &str) -> bool {
        let tokens: Vec<&str> = data.split(' ').filter(|t| !t.is_empty()).collect();
        if tokens.len() != self.words.len() {
            return false;
        }
        for (i, tok) in tokens.iter().enumerate() {
            self.words[i] = atol(tok);
        }
        true
    }

    /// Loads `count` tokens at `start`, poisoning each mirror word
    /// with `+1` so the range broadcasts. Empty input or a
    /// token-count mismatch is a silent no-op.
    ///
    /// # Panics
    ///
    /// Panics if the target range leaves the store.
    pub fn load_into_data_field(&mut self, data: &str, start: u32, count: u32) {
        if data.is_empty() {
            return;
        }
        let tokens: Vec<&str> = data.split(' ').filter(|t| !t.is_empty()).collect();
        if tokens.len() != count as usize {
            return;
        }
        for (i, tok) in tokens.iter().enumerate() {
            let idx = (start as usize) + i;
            self.words[idx] = strtoul(tok);
            self.mirror[idx] = self.words[idx].wrapping_add(1);
        }
    }

    /// Reads word `index` as `u32`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[must_use]
    pub fn get_u32(&self, index: u16) -> u32 {
        self.words[index as usize]
    }

    /// Reads word `index` as `i32` (bit reinterpret).
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[must_use]
    pub fn get_i32(&self, index: u16) -> i32 {
        i32::from_ne_bytes(self.get_u32(index).to_ne_bytes())
    }

    /// Reads two LE words at `index` as `u64`.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    #[must_use]
    pub fn get_u64(&self, index: u16) -> u64 {
        assert!(
            (index as usize) + 1 < self.words.len(),
            "u64 value index {index} out of range"
        );
        u64::from(self.words[index as usize]) | (u64::from(self.words[index as usize + 1]) << 32)
    }

    /// Reads two words at `index` as an `ObjectGuid`. Note: reads the
    /// raw words with no player clamp.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    #[must_use]
    pub fn get_guid(&self, index: u16) -> ObjectGuid {
        ObjectGuid::from_raw(self.get_u64(index))
    }

    /// Reads word `index` as `f32` (bit reinterpret).
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[must_use]
    pub fn get_f32(&self, index: u16) -> f32 {
        f32::from_bits(self.get_u32(index))
    }

    /// Reads byte lane `offset` (0..4) of word `index`,
    /// little-endian.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    #[must_use]
    pub fn get_byte(&self, index: u16, offset: u8) -> u8 {
        assert!(offset < 4, "byte offset {offset} out of range");
        (self.get_u32(index) >> (u32::from(offset) * 8)) as u8
    }

    /// Reads 16-bit lane `offset` (0..2) of word `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 2`.
    #[must_use]
    pub fn get_u16(&self, index: u16, offset: u8) -> u16 {
        assert!(offset < 2, "short offset {offset} out of range");
        (self.get_u32(index) >> (u32::from(offset) * 16)) as u16
    }

    /// Reads 16-bit lane `offset` of word `index` as `i16`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 2`.
    #[must_use]
    pub fn get_i16(&self, index: u16, offset: u8) -> i16 {
        i16::from_ne_bytes(self.get_u16(index, offset).to_ne_bytes())
    }

    /// True when any bit of `flag` is set in word `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[must_use]
    pub fn has_flag(&self, index: u16, flag: u32) -> bool {
        self.get_u32(index) & flag != 0
    }

    /// True when byte lane `offset` of word `index` intersects `flag`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    #[must_use]
    pub fn has_byte_flag(&self, index: u16, offset: u8, flag: u8) -> bool {
        self.get_byte(index, offset) & flag != 0
    }

    /// True when 16-bit half `high_part` of word `index` intersects
    /// `flag`. The flag parameter is `u8`, narrower than the setters'.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[must_use]
    pub fn has_short_flag(&self, index: u16, high_part: bool, flag: u8) -> bool {
        self.get_u16(index, u8::from(high_part)) & u16::from(flag) != 0
    }

    /// True when any bit of `flag` is set in the `u64` at `index`.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    #[must_use]
    pub fn has_flag64(&self, index: u16, flag: u64) -> bool {
        self.get_u64(index) & flag != 0
    }

    /// Writes word `index`. Returns `true` when the word changed
    /// (callers mark for client update on `true`).
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_u32(&mut self, index: u16, value: u32) -> bool {
        let word = &mut self.words[index as usize];
        if *word == value {
            return false;
        }
        *word = value;
        true
    }

    /// Writes word `index` as `i32` (bit reinterpret). Returns `true`
    /// when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_i32(&mut self, index: u16, value: i32) -> bool {
        self.set_u32(index, u32::from_ne_bytes(value.to_ne_bytes()))
    }

    /// Writes both words of the `u64` at `index` and poisons both
    /// mirror halves (`+1`) so the pair always broadcasts together.
    /// Returns `true` when the value changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn set_u64(&mut self, index: u16, value: u64) -> bool {
        if self.get_u64(index) == value {
            return false;
        }
        let i = index as usize;
        let first = value as u32;
        let second = (value >> 32) as u32;
        self.words[i] = first;
        self.words[i + 1] = second;
        self.mirror[i] = first.wrapping_add(1);
        self.mirror[i + 1] = second.wrapping_add(1);
        true
    }

    /// Writes the `u64` at `index` from an `ObjectGuid`. Returns
    /// `true` when the value changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn set_guid(&mut self, index: u16, value: ObjectGuid) -> bool {
        self.set_u64(index, value.raw())
    }

    /// Writes word `index` as `f32` with `!=` comparison, so NaN
    /// always counts as changed. Returns `true` when it changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[allow(clippy::float_cmp)] // Exact `!=` is intentional: NaN must count as changed
    pub fn set_f32(&mut self, index: u16, value: f32) -> bool {
        if self.get_f32(index) == value {
            return false;
        }
        self.words[index as usize] = value.to_bits();
        true
    }

    /// Writes byte lane `offset` of word `index`. Returns `true`
    /// when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4` (asserts
    /// like the getter; offset 4 is rejected instead of admitted).
    pub fn set_byte(&mut self, index: u16, offset: u8, value: u8) -> bool {
        assert!(offset < 4, "byte offset {offset} out of range");
        let shift = u32::from(offset) * 8;
        if ((self.words[index as usize] >> shift) as u8) == value {
            return false;
        }
        let word = &mut self.words[index as usize];
        *word &= !(0xFFu32 << shift);
        *word |= u32::from(value) << shift;
        true
    }

    /// Writes 16-bit lane `offset` of word `index`. Returns `true`
    /// when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 2`.
    pub fn set_u16(&mut self, index: u16, offset: u8, value: u16) -> bool {
        assert!(offset < 2, "short offset {offset} out of range");
        let shift = u32::from(offset) * 16;
        if ((self.words[index as usize] >> shift) as u16) == value {
            return false;
        }
        let word = &mut self.words[index as usize];
        *word &= !(0xFFFFu32 << shift);
        *word |= u32::from(value) << shift;
        true
    }

    /// Writes 16-bit lane `offset` of word `index` as `i16`. Returns
    /// `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 2`.
    pub fn set_i16(&mut self, index: u16, offset: u8, value: i16) -> bool {
        self.set_u16(index, offset, u16::from_ne_bytes(value.to_ne_bytes()))
    }

    /// Writes `value` clamped at 0 (NaN passes through, since
    /// `value < 0` is false for NaN). Returns `true` when it changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_stat_f32(&mut self, index: u16, value: f32) -> bool {
        self.set_f32(index, if value < 0.0 { 0.0 } else { value })
    }

    /// Writes `value` clamped at 0. Returns `true` when it changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_stat_i32(&mut self, index: u16, value: i32) -> bool {
        self.set_u32(index, if value < 0 { 0 } else { value as u32 })
    }

    /// Reads the word as `i32`, adds `val` (subtracts when `apply` is
    /// false) with wrapping, clamps at 0, and writes it back. Returns
    /// `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_u32(&mut self, index: u16, val: i32, apply: bool) -> bool {
        let mut cur = self.get_i32(index);
        cur = cur.wrapping_add(if apply { val } else { val.wrapping_neg() });
        if cur < 0 {
            cur = 0;
        }
        self.set_u32(index, u32::from_ne_bytes(cur.to_ne_bytes()))
    }

    /// Adds `val` to the word (subtracts when `apply` is false) with
    /// wrapping. Returns `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_i32(&mut self, index: u16, val: i32, apply: bool) -> bool {
        let cur = self
            .get_i32(index)
            .wrapping_add(if apply { val } else { val.wrapping_neg() });
        self.set_i32(index, cur)
    }

    /// Adds `val` to the float word (subtracts when `apply` is
    /// false). Returns `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_signed_f32(&mut self, index: u16, val: f32, apply: bool) -> bool {
        let cur = self.get_f32(index) + if apply { val } else { -val };
        self.set_f32(index, cur)
    }

    /// Signed float mod clamped at 0. Returns `true` when the word
    /// changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_positive_f32(&mut self, index: u16, val: f32, apply: bool) -> bool {
        let mut cur = self.get_f32(index) + if apply { val } else { -val };
        if cur < 0.0 {
            cur = 0.0;
        }
        self.set_f32(index, cur)
    }

    /// Multiplies the float word by `(100 + val) / 100` (or its inverse
    /// when `apply` is false); a `-100%` mod is rewritten to `-99.9%`
    /// before applying. Returns `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    #[allow(clippy::float_cmp)] // Exact `-100.0` test is intentional (rewritten to `-99.9`)
    pub fn apply_percent_mod_f32(&mut self, index: u16, val: f32, apply: bool) -> bool {
        let val = if val == -100.0 { -99.9 } else { val };
        let cur = self.get_f32(index)
            * if apply {
                (100.0 + val) / 100.0
            } else {
                100.0 / (100.0 + val)
            };
        self.set_f32(index, cur)
    }

    /// ORs `flag` into word `index`. Returns `true` when the word
    /// changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_flag(&mut self, index: u16, flag: u32) -> bool {
        let new = self.get_u32(index) | flag;
        self.set_u32(index, new)
    }

    /// Clears `flag` bits in word `index`. Returns `true` when the
    /// word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn remove_flag(&mut self, index: u16, flag: u32) -> bool {
        let new = self.get_u32(index) & !flag;
        self.set_u32(index, new)
    }

    /// Toggles `flag` bits in word `index`. Returns `true` when the
    /// word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn toggle_flag(&mut self, index: u16, flag: u32) -> bool {
        if self.has_flag(index, flag) {
            self.remove_flag(index, flag)
        } else {
            self.set_flag(index, flag)
        }
    }

    /// Sets `flag` when `apply` is true, clears it otherwise. Returns
    /// `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_flag(&mut self, index: u16, flag: u32, apply: bool) -> bool {
        if apply {
            self.set_flag(index, flag)
        } else {
            self.remove_flag(index, flag)
        }
    }

    /// Sets `flag` bits in byte lane `offset`; no-op returning `false`
    /// when the flag byte already intersects.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    pub fn set_byte_flag(&mut self, index: u16, offset: u8, flag: u8) -> bool {
        if self.has_byte_flag(index, offset, flag) {
            return false;
        }
        let shift = u32::from(offset) * 8;
        self.words[index as usize] |= u32::from(flag) << shift;
        true
    }

    /// Clears `flag` bits in byte lane `offset`; no-op returning
    /// `false` when already clear.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    pub fn remove_byte_flag(&mut self, index: u16, offset: u8, flag: u8) -> bool {
        if !self.has_byte_flag(index, offset, flag) {
            return false;
        }
        let shift = u32::from(offset) * 8;
        self.words[index as usize] &= !(u32::from(flag) << shift);
        true
    }

    /// Toggles `flag` bits in byte lane `offset`. Returns `true` when
    /// the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    pub fn toggle_byte_flag(&mut self, index: u16, offset: u8, flag: u8) -> bool {
        if self.has_byte_flag(index, offset, flag) {
            self.remove_byte_flag(index, offset, flag)
        } else {
            self.set_byte_flag(index, offset, flag)
        }
    }

    /// Sets `flag` in byte lane `offset` when `apply` is true, clears
    /// it otherwise (`flag` truncates to a byte). Returns `true` when
    /// the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range or `offset >= 4`.
    pub fn apply_mod_byte_flag(&mut self, index: u16, offset: u8, flag: u32, apply: bool) -> bool {
        if apply {
            self.set_byte_flag(index, offset, flag as u8)
        } else {
            self.remove_byte_flag(index, offset, flag as u8)
        }
    }

    /// Sets `flag` bits in 16-bit half `high_part`; no-op returning
    /// `false` when already intersecting.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn set_short_flag(&mut self, index: u16, high_part: bool, flag: u16) -> bool {
        let shift = if high_part { 16 } else { 0 };
        if (self.words[index as usize] >> shift) as u16 & flag != 0 {
            return false;
        }
        self.words[index as usize] |= u32::from(flag) << shift;
        true
    }

    /// Clears `flag` bits in 16-bit half `high_part`; no-op returning
    /// `false` when already clear.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn remove_short_flag(&mut self, index: u16, high_part: bool, flag: u16) -> bool {
        let shift = if high_part { 16 } else { 0 };
        if (self.words[index as usize] >> shift) as u16 & flag == 0 {
            return false;
        }
        self.words[index as usize] &= !(u32::from(flag) << shift);
        true
    }

    /// Toggles `flag` bits in 16-bit half `high_part`. Returns `true`
    /// when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn toggle_short_flag(&mut self, index: u16, high_part: bool, flag: u8) -> bool {
        if self.has_short_flag(index, high_part, flag) {
            self.remove_short_flag(index, high_part, u16::from(flag))
        } else {
            self.set_short_flag(index, high_part, u16::from(flag))
        }
    }

    /// Sets `flag` in 16-bit half `high_part` when `apply` is true,
    /// clears it otherwise (`flag` truncates to 16 bits). Returns
    /// `true` when the word changed.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn apply_mod_short_flag(
        &mut self,
        index: u16,
        high_part: bool,
        flag: u32,
        apply: bool,
    ) -> bool {
        if apply {
            self.set_short_flag(index, high_part, flag as u16)
        } else {
            self.remove_short_flag(index, high_part, flag as u16)
        }
    }

    /// ORs `flag` into the `u64` at `index`. Returns `true` when it
    /// changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn set_flag64(&mut self, index: u16, flag: u64) -> bool {
        let new = self.get_u64(index) | flag;
        self.set_u64(index, new)
    }

    /// Clears `flag` bits in the `u64` at `index`. Returns `true` when
    /// it changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn remove_flag64(&mut self, index: u16, flag: u64) -> bool {
        let new = self.get_u64(index) & !flag;
        self.set_u64(index, new)
    }

    /// Toggles `flag` bits in the `u64` at `index`. Returns `true`
    /// when it changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn toggle_flag64(&mut self, index: u16, flag: u64) -> bool {
        if self.has_flag64(index, flag) {
            self.remove_flag64(index, flag)
        } else {
            self.set_flag64(index, flag)
        }
    }

    /// Sets `flag` in the `u64` at `index` when `apply` is true,
    /// clears it otherwise. Returns `true` when it changed.
    ///
    /// # Panics
    ///
    /// Panics unless `index + 1 < count`.
    pub fn apply_mod_flag64(&mut self, index: u16, flag: u64, apply: bool) -> bool {
        if apply {
            self.set_flag64(index, flag)
        } else {
            self.remove_flag64(index, flag)
        }
    }

    /// Builds the create-block mask: bit set iff the word is nonzero
    /// and its field flags intersect `visible`. `flags` is the
    /// per-type flags array (`update_field_flags`).
    ///
    /// # Panics
    ///
    /// Panics if `flags` is shorter than the store.
    #[must_use]
    pub fn create_bits(&self, flags: &[u16], visible: u16) -> UpdateMask {
        let mut mask = UpdateMask::new();
        mask.set_count(u32::from(self.count()));
        for (i, &word) in self.words.iter().enumerate() {
            if word != 0 && flags[i] & visible != 0 {
                mask.set_bit(i as u32);
            }
        }
        mask
    }

    /// Builds the update-block mask: bit set iff the word differs from
    /// the mirror and is visible.
    ///
    /// # Panics
    ///
    /// Panics if `flags` is shorter than the store.
    #[must_use]
    pub fn update_bits(&self, flags: &[u16], visible: u16) -> UpdateMask {
        let mut mask = UpdateMask::new();
        mask.set_count(u32::from(self.count()));
        for (i, &word) in self.words.iter().enumerate() {
            if self.mirror[i] != word && flags[i] & visible != 0 {
                mask.set_bit(i as u32);
            }
        }
        mask
    }

    /// Adds mask bits for every field carrying `flag`, skipping zero
    /// words unless `including_empty`.
    ///
    /// # Panics
    ///
    /// Panics if `flags` is shorter than the store, or if `mask`
    /// is narrower.
    pub fn mark_fields_with_flag(
        &self,
        mask: &mut UpdateMask,
        flags: &[u16],
        flag: u16,
        including_empty: bool,
    ) {
        for (i, &word) in self.words.iter().enumerate() {
            if (including_empty || word != 0) && flags[i] & flag != 0 {
                mask.set_bit(i as u32);
            }
        }
    }
}

/// C `atol` as used by `LoadValues`: optional sign + decimal prefix,
/// no digits = 0, result wrapped into `u32` on assignment.
fn atol(tok: &str) -> u32 {
    let (neg, digits) = parse_decimal_prefix(tok);
    let mag = digits as u32;
    if neg { mag.wrapping_neg() } else { mag }
}

/// C `strtoul(..., 10)` as used by `_LoadIntoDataField`: optional
/// sign + decimal prefix; a negative result wraps modulo 2^32
/// (the C++ stores into `uint32`; 64-bit `unsigned long` overflow
/// behaviour is unreachable from DB data and not replicated).
fn strtoul(tok: &str) -> u32 {
    atol(tok)
}

/// Shared prefix parse: skips leading ASCII whitespace (`atol`
/// does; tokens are pre-split so this only matters for tabs),
/// one optional `+`/`-`, then decimal digits. Returns
/// (negative, magnitude) with magnitude saturating at `u32::MAX`
/// growth via `i64` headroom.
fn parse_decimal_prefix(tok: &str) -> (bool, u64) {
    let bytes = tok.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut mag: u64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        mag = mag
            .saturating_mul(10)
            .saturating_add(u64::from(bytes[i] - b'0'));
        i += 1;
    }
    (neg, mag)
}
