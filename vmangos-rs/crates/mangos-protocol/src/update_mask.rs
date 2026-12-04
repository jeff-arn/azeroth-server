//! A little-endian bitset over update-field word indices. Wire form
//! (written by the block builders in `mangos-entities`) is `u8`
//! block count followed by the `u32` blocks.
//!
//! Deviation: copy/assignment and `&=`/`|=` carry `has_data` here, so a
//! copied mask never reports "no data" while holding set bits.

/// Bitset over `count` field words, stored as
/// `ceil(count / 32)` `u32` blocks (bit `i` = byte `i >> 3`,
/// bit `i & 7`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UpdateMask {
    has_data: bool,
    count: u32,
    blocks: Vec<u32>,
}

impl UpdateMask {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// (Re)allocates zeroed blocks for `values_count` words.
    pub fn set_count(&mut self, values_count: u32) {
        self.count = values_count;
        self.blocks = vec![0; values_count.div_ceil(32) as usize];
        self.has_data = false;
    }

    /// Sets a bit.
    ///
    /// # Panics
    ///
    /// Panics if `index` is outside the allocated blocks (no silent
    /// out-of-bounds write).
    pub fn set_bit(&mut self, index: u32) {
        self.blocks[(index >> 5) as usize] |= 1 << (index & 0x1F);
        self.has_data = true;
    }

    /// Clears a bit without recomputing `has_data`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is outside the allocated blocks.
    pub fn unset_bit(&mut self, index: u32) {
        self.blocks[(index >> 5) as usize] &= !(1 << (index & 0x1F));
    }

    /// Tests a bit.
    ///
    /// # Panics
    ///
    /// Panics if `index` is outside the allocated blocks.
    #[must_use]
    pub fn get_bit(&self, index: u32) -> bool {
        self.blocks[(index >> 5) as usize] & (1 << (index & 0x1F)) != 0
    }

    /// Number of `u32` blocks.
    #[must_use]
    pub fn block_count(&self) -> u32 {
        self.blocks.len() as u32
    }

    /// Mask size in bytes.
    #[must_use]
    pub fn len_bytes(&self) -> u32 {
        self.block_count() << 2
    }

    /// Number of field words.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The raw `u32` blocks.
    #[must_use]
    pub fn blocks(&self) -> &[u32] {
        &self.blocks
    }

    /// Whether any bit is set (`unset_bit` does not recompute this).
    #[must_use]
    pub fn has_data(&self) -> bool {
        self.has_data
    }

    /// Clears all bits.
    pub fn clear(&mut self) {
        self.blocks.fill(0);
        self.has_data = false;
    }

    fn refresh_has_data(&mut self) {
        self.has_data = self.blocks.iter().any(|&b| b != 0);
    }
}

impl std::ops::BitAndAssign<&UpdateMask> for UpdateMask {
    /// Intersects in place; iterates this mask's blocks, so `other` must
    /// be at least as wide.
    fn bitand_assign(&mut self, other: &UpdateMask) {
        for (a, b) in self.blocks.iter_mut().zip(&other.blocks) {
            *a &= *b;
        }
        self.refresh_has_data();
    }
}

impl std::ops::BitOrAssign<&UpdateMask> for UpdateMask {
    /// Unions in place.
    fn bitor_assign(&mut self, other: &UpdateMask) {
        for (a, b) in self.blocks.iter_mut().zip(&other.blocks) {
            *a |= *b;
        }
        self.refresh_has_data();
    }
}
