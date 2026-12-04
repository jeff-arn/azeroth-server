//! Update-field metadata for build 5875 (1.12.1): the
//! `UpdateFieldData` shape, value types, visibility flags, per-type
//! flags arrays, and name/offset lookups.
//!
//! The row data itself lives in the generated [`crate::update_field_table`]
//! (324 rows; the sibling header's offset comments are stale for
//! CONTAINER/PLAYER and are never used as a source).
//!
//! Deviations forced by layering, same rule as `mangos-guid`:
//! [`update_field_flags`] returns `None` for [`TypeId::Object`], and the
//! caller decides the logging policy. The 5875 rows tile every block
//! completely (generator-asserted), and the Rust arrays zero-initialise,
//! which agrees on every covered offset.

use mangos_guid::TypeId;

use crate::update_field_table::{
    CONTAINER_END, CORPSE_END, DYNAMICOBJECT_END, GAMEOBJECT_END, PLAYER_END, UPDATE_FIELDS_5875,
    offsets,
};

/// Object-type bitmask. Distinct from [`TypeId`]: rows are keyed by mask,
/// objects carry a type id.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[repr(transparent)]
pub struct TypeMask(pub u8);

impl TypeMask {
    pub const OBJECT: Self = Self(0x01);
    pub const ITEM: Self = Self(0x02);
    pub const CONTAINER: Self = Self(0x04);
    /// Players also carry the unit bit.
    pub const UNIT: Self = Self(0x08);
    pub const PLAYER: Self = Self(0x10);
    pub const GAMEOBJECT: Self = Self(0x20);
    pub const DYNAMICOBJECT: Self = Self(0x40);
    pub const CORPSE: Self = Self(0x80);

    #[must_use]
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Any-bit test.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Bitwise union (`BitOr` cannot be `const` on stable, and the
    /// flags-array statics below are built in const context).
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for TypeMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Value types of update fields.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum UpdateFieldType {
    #[default]
    None = 0,
    Int = 1,
    TwoShort = 2,
    Float = 3,
    Guid = 4,
    Bytes = 5,
    Bytes2 = 6,
}

/// Visibility flags of update fields, a `u16` bitset.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct UpdateFieldFlags(pub u16);

impl UpdateFieldFlags {
    pub const NONE: u16 = 0x000;
    pub const PUBLIC: u16 = 0x001;
    pub const PRIVATE: u16 = 0x002;
    pub const OWNER_ONLY: u16 = 0x004;
    pub const UNK1: u16 = 0x008;
    pub const UNK2: u16 = 0x010;
    pub const SPECIAL_INFO: u16 = 0x020;
    pub const GROUP_ONLY: u16 = 0x040;
    pub const UNK5: u16 = 0x080;
    pub const DYNAMIC: u16 = 0x100;

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Any-bit test.
    #[must_use]
    pub const fn has(self, flag: u16) -> bool {
        self.0 & flag != 0
    }
}

/// One row of the generated table. `offset`/`size` are in 32-bit words.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateFieldData {
    pub object_type_mask: TypeMask,
    pub name: &'static str,
    pub offset: u16,
    pub size: u16,
    pub value_type: UpdateFieldType,
    pub flags: UpdateFieldFlags,
}

/// Fills a per-word flags array from every row whose mask intersects.
const fn setup_flags<const SIZE: usize>(mask: TypeMask) -> [u16; SIZE] {
    let mut flags = [0u16; SIZE];
    let mut row = 0;
    while row < UPDATE_FIELDS_5875.len() {
        let field = UPDATE_FIELDS_5875[row];
        row += 1;
        if !field.object_type_mask.intersects(mask) {
            continue;
        }
        let mut i = field.offset;
        while i < field.offset + field.size {
            flags[i as usize] = field.flags.raw();
            i += 1;
        }
    }
    flags
}

/// Per-word flags for container blocks.
pub static CONTAINER_FIELD_FLAGS: [u16; CONTAINER_END as usize] = setup_flags(
    TypeMask::OBJECT
        .union(TypeMask::ITEM)
        .union(TypeMask::CONTAINER),
);
/// Per-word flags for player blocks; also used for plain units.
pub static PLAYER_FIELD_FLAGS: [u16; PLAYER_END as usize] = setup_flags(
    TypeMask::OBJECT
        .union(TypeMask::UNIT)
        .union(TypeMask::PLAYER),
);
/// Per-word flags for gameobject blocks.
pub static GAMEOBJECT_FIELD_FLAGS: [u16; GAMEOBJECT_END as usize] =
    setup_flags(TypeMask::OBJECT.union(TypeMask::GAMEOBJECT));
/// Per-word flags for dynamicobject blocks.
pub static DYNAMICOBJECT_FIELD_FLAGS: [u16; DYNAMICOBJECT_END as usize] =
    setup_flags(TypeMask::OBJECT.union(TypeMask::DYNAMICOBJECT));
/// Per-word flags for corpse blocks.
pub static CORPSE_FIELD_FLAGS: [u16; CORPSE_END as usize] =
    setup_flags(TypeMask::OBJECT.union(TypeMask::CORPSE));

/// Per-word flags array for a type id. Returns `None` for
/// [`TypeId::Object`].
#[must_use]
pub fn update_field_flags(type_id: TypeId) -> Option<&'static [u16]> {
    match type_id {
        TypeId::Item | TypeId::Container => Some(&CONTAINER_FIELD_FLAGS),
        TypeId::Unit | TypeId::Player => Some(&PLAYER_FIELD_FLAGS),
        TypeId::GameObject => Some(&GAMEOBJECT_FIELD_FLAGS),
        TypeId::DynamicObject => Some(&DYNAMICOBJECT_FIELD_FLAGS),
        TypeId::Corpse => Some(&CORPSE_FIELD_FLAGS),
        TypeId::Object => None,
    }
}

/// First exact-name match in table order.
#[must_use]
pub fn field_by_name(name: &str) -> Option<&'static UpdateFieldData> {
    UPDATE_FIELDS_5875.iter().find(|f| f.name == name)
}

/// First row whose mask intersects and whose `[offset, offset + size)`
/// covers `offset`.
#[must_use]
pub fn field_by_mask_and_offset(mask: TypeMask, offset: u16) -> Option<&'static UpdateFieldData> {
    UPDATE_FIELDS_5875.iter().find(|f| {
        f.object_type_mask.intersects(mask)
            && (offset == f.offset || (offset > f.offset && offset < f.offset + f.size))
    })
}

/// Maps a DB-script field index to this build's offsets. DB script commands
/// store field indexes in the fixed 5875 numbering; this crate is
/// 5875-only, so the mapped values equal the inputs — the table-driven
/// form is kept so a future build changes one function.
#[must_use]
pub const fn index_of_update_field_for_current_build(db_index: u32) -> u32 {
    let mapped = match db_index {
        9 => offsets::GAMEOBJECT_FLAGS,
        19 => offsets::GAMEOBJECT_DYN_FLAGS,
        46 => offsets::UNIT_FIELD_FLAGS,
        143 => offsets::UNIT_DYNAMIC_FLAGS,
        147 => offsets::UNIT_NPC_FLAGS,
        155 => offsets::UNIT_FIELD_RESISTANCES,
        156 => offsets::UNIT_FIELD_RESISTANCES + 1,
        157 => offsets::UNIT_FIELD_RESISTANCES + 2,
        158 => offsets::UNIT_FIELD_RESISTANCES + 3,
        159 => offsets::UNIT_FIELD_RESISTANCES + 4,
        160 => offsets::UNIT_FIELD_RESISTANCES + 5,
        161 => offsets::UNIT_FIELD_RESISTANCES + 6,
        165 => offsets::UNIT_FIELD_ATTACK_POWER,
        190 => offsets::PLAYER_FLAGS,
        _ => return db_index,
    };
    mapped as u32
}
