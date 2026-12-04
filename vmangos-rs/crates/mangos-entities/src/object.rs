//! `Object` core state and client-update marking.
//!
//! This module owns identity, the update flag, the values store, and
//! the update-list lifecycle flags every entity carries.
//!
//! Layering: adding to / removing from the client-update and remove
//! lists touches the map (or the owning player, for items), which this
//! module does not own. The marking methods here therefore return the
//! **decision** ([`MarkEffect`] / [`DelayedEffects`]); the map layer
//! performs the list operation. Flag/timing semantics are kept: items
//! mark immediately, everything else goes through the delayed bit, and
//! `object_updated` is set at the same points.

use mangos_guid::{HighGuid, ObjectGuid, TypeId};
use mangos_protocol::update_data::ObjectUpdateFlags;
use mangos_protocol::update_field_table::offsets;
use mangos_protocol::update_fields::TypeMask;

use crate::values::Values;

/// Fallback object scale used when the scale word is zero; the
/// constant itself is 1.0.
pub const DEFAULT_OBJECT_SCALE: f32 = 1.0;

/// Delayed-action bits (see [`ObjectBase::execute_delayed_actions`]).
/// Queue for the client update list.
pub const DELAYED_MARK_CLIENT_UPDATE: u32 = 0x1;
/// Queue for the relocated list (map-side; recorded here, consumed by
/// the map layer).
pub const DELAYED_ADD_TO_RELOCATED_LIST: u32 = 0x2;
/// Queue for the remove list.
pub const DELAYED_ADD_TO_REMOVE_LIST: u32 = 0x4;

/// What a marking call decided; the map/player layer performs the
/// named list operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarkEffect {
    /// Value did not change.
    Unchanged,
    /// Changed, but the object is not in the world: the mark is
    /// dropped.
    NotInWorld,
    /// Changed and queued via the delayed-action bit; the list
    /// add happens in `execute_delayed_actions`.
    Delayed,
    /// Item/container fast path: add to the client update list
    /// now (only returned when this call actually queues it —
    /// repeat marks while already queued return [`Self::Queued`]).
    EnqueueNow,
    /// Changed, but already queued for update.
    Queued,
}

/// List operations owed after [`ObjectBase::execute_delayed_actions`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DelayedEffects {
    pub add_to_update_list: bool,
    pub add_to_remove_list: bool,
}

/// The `Object` base every entity carries: identity, update flag,
/// values store, and update-list lifecycle flags. Leaf types
/// construct it with their type id/mask/update-flag/word count; each
/// leaf stamps its own values.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // Independent boolean state flags by design
pub struct ObjectBase {
    type_id: TypeId,
    type_mask: TypeMask,
    update_flag: ObjectUpdateFlags,
    values: Values,
    pack_guid: Vec<u8>,
    in_world: bool,
    object_updated: bool,
    is_new_object: bool,
    deleted: bool,
    delayed_actions: u32,
}

impl ObjectBase {
    #[must_use]
    pub fn new(
        type_id: TypeId,
        type_mask: TypeMask,
        update_flag: ObjectUpdateFlags,
        values_count: u16,
    ) -> Self {
        Self {
            type_id,
            type_mask,
            update_flag,
            values: Values::new(values_count),
            pack_guid: Vec::new(),
            in_world: false,
            object_updated: false,
            is_new_object: false,
            deleted: false,
            delayed_actions: 0,
        }
    }

    /// Writes GUID + TYPE words and caches the packed GUID.
    /// `OBJECT_FIELD_ENTRY` is **not** written here (each `Create`
    /// writes it via `set_entry`).
    /// The returned mark effect covers both setter marks merged:
    /// pre-world objects report [`MarkEffect::NotInWorld`].
    pub fn create(&mut self, guid_low: u32, entry: u32, high: HighGuid) -> MarkEffect {
        let guid = ObjectGuid::with_entry(high, entry, guid_low);
        let mut effect = self.set_guid(offsets::OBJECT_FIELD_GUID, guid);
        effect = merge_effect(
            effect,
            self.set_u32(offsets::OBJECT_FIELD_TYPE, u32::from(self.type_mask.raw())),
        );
        self.pack_guid.clear();
        guid.write_packed(&mut self.pack_guid);
        effect
    }

    #[must_use]
    pub fn type_id(&self) -> TypeId {
        self.type_id
    }

    #[must_use]
    pub fn type_mask(&self) -> TypeMask {
        self.type_mask
    }

    /// True when the type mask intersects `mask`.
    #[must_use]
    pub fn is_type(&self, mask: TypeMask) -> bool {
        self.type_mask.intersects(mask)
    }

    #[must_use]
    pub fn update_flag(&self) -> ObjectUpdateFlags {
        self.update_flag
    }

    pub fn set_update_flag(&mut self, flags: ObjectUpdateFlags) {
        self.update_flag = flags;
    }

    #[must_use]
    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut Values {
        &mut self.values
    }

    /// Reads the GUID from the values words.
    ///
    /// # Panics
    ///
    /// Panics if the values block is smaller than 3 words (e.g.
    /// calling before `create` on a 0-word base).
    #[must_use]
    pub fn object_guid(&self) -> ObjectGuid {
        self.values.get_guid(offsets::OBJECT_FIELD_GUID)
    }

    /// Returns the GUID counter (low part).
    #[must_use]
    pub fn guid_low(&self) -> u32 {
        self.object_guid().counter()
    }

    /// Cached packed GUID bytes, set by [`Self::create`]. Empty until
    /// then.
    #[must_use]
    pub fn pack_guid(&self) -> &[u8] {
        &self.pack_guid
    }

    /// Reads the entry word.
    #[must_use]
    pub fn entry(&self) -> u32 {
        self.values.get_u32(offsets::OBJECT_FIELD_ENTRY)
    }

    /// Writes the entry word, running client-update marking.
    pub fn set_entry(&mut self, entry: u32) -> MarkEffect {
        self.set_u32(offsets::OBJECT_FIELD_ENTRY, entry)
    }

    /// Returns the object scale: a zero word means 1.0 (and is omitted
    /// from CREATE blocks, so the client agrees).
    #[allow(clippy::float_cmp)] // Exact float-word zero test is intentional
    #[must_use]
    pub fn object_scale(&self) -> f32 {
        let scale = self.values.get_f32(offsets::OBJECT_FIELD_SCALE_X);
        if scale == 0.0 {
            DEFAULT_OBJECT_SCALE
        } else {
            scale
        }
    }

    /// Writes the scale word, running client-update marking.
    pub fn set_object_scale(&mut self, scale: f32) -> MarkEffect {
        self.set_f32(offsets::OBJECT_FIELD_SCALE_X, scale)
    }

    #[must_use]
    pub fn is_in_world(&self) -> bool {
        self.in_world
    }

    #[must_use]
    pub fn is_new_object(&self) -> bool {
        self.is_new_object
    }

    /// Sets the new-object flag.
    pub fn set_is_new_object(&mut self, state: bool) {
        self.is_new_object = state;
    }

    #[must_use]
    pub fn is_deleted(&self) -> bool {
        self.deleted
    }

    pub fn set_deleted(&mut self) {
        self.deleted = true;
    }

    #[must_use]
    pub fn is_object_updated(&self) -> bool {
        self.object_updated
    }

    /// Enters the world; idempotent. Syncs the mirror (changes ride
    /// the CREATE block anyway).
    pub fn add_to_world(&mut self) {
        if self.in_world {
            return;
        }
        self.in_world = true;
        self.clear_update_mask(false);
    }

    /// Leaves the world. Returns `true` when the caller must remove
    /// the object from its client update list (a queued object
    /// cleared with removal requested).
    pub fn remove_from_world(&mut self) -> bool {
        let remove = self.clear_update_mask(true);
        self.in_world = false;
        remove
    }

    /// Mirror sync plus update-list bookkeeping. Returns `true` when
    /// `remove` was requested for a queued object (caller performs
    /// the removal).
    pub fn clear_update_mask(&mut self, remove: bool) -> bool {
        self.values.clear_update_mask();
        let mut must_remove = false;
        if self.object_updated {
            must_remove = remove;
            self.object_updated = false;
        }
        self.delayed_actions &= !DELAYED_MARK_CLIENT_UPDATE;
        must_remove
    }

    /// ORs an action bit into the delayed-actions word.
    pub fn add_delayed_action(&mut self, action: u32) {
        self.delayed_actions |= action;
    }

    /// Decides the client-update effect for a just-changed value:
    /// items/containers enqueue immediately, everything else goes
    /// through the delayed bit, and out-of-world objects drop the mark.
    fn mark_for_client_update(&mut self) -> MarkEffect {
        if !self.in_world {
            return MarkEffect::NotInWorld;
        }
        if matches!(self.type_id, TypeId::Item | TypeId::Container) {
            if self.object_updated {
                MarkEffect::Queued
            } else {
                self.object_updated = true;
                MarkEffect::EnqueueNow
            }
        } else {
            self.add_delayed_action(DELAYED_MARK_CLIENT_UPDATE);
            MarkEffect::Delayed
        }
    }

    /// Runs owed delayed actions minus the list operations
    /// themselves. The relocated-list bit is map-internal and is left
    /// untouched here.
    pub fn execute_delayed_actions(&mut self) -> DelayedEffects {
        let mut effects = DelayedEffects::default();
        if self.delayed_actions & DELAYED_MARK_CLIENT_UPDATE != 0 {
            if self.in_world && !self.deleted && !self.object_updated {
                self.object_updated = true;
                effects.add_to_update_list = true;
            }
            self.delayed_actions &= !DELAYED_MARK_CLIENT_UPDATE;
        }
        if self.delayed_actions & DELAYED_ADD_TO_REMOVE_LIST != 0 {
            if !self.deleted && self.in_world {
                effects.add_to_remove_list = true;
            }
            self.delayed_actions &= !DELAYED_ADD_TO_REMOVE_LIST;
        }
        effects
    }

    /// Poisons the mirror word plus a delayed mark.
    ///
    /// # Panics
    ///
    /// Panics if `index` is out of range.
    pub fn force_values_update_at(&mut self, index: u16) {
        self.values.force_update_at(index);
        self.add_delayed_action(DELAYED_MARK_CLIENT_UPDATE);
    }
}

macro_rules! marked_setter {
    ($(#[$doc:meta])* $name:ident, $inner:ident ( $($a:ident: $t:ty),* $(,)? )) => {
        $(#[$doc])*
        pub fn $name(&mut self, index: u16 $(, $a: $t)*) -> MarkEffect {
            if self.values.$inner(index $(, $a)*) {
                self.mark_for_client_update()
            } else {
                MarkEffect::Unchanged
            }
        }
    };
}

// Object-level setters: each forwards to the Values store and runs
// client-update marking on change.
// Bounds/offset panics are those of the underlying Values methods.
impl ObjectBase {
    marked_setter!(
        /// Writes word `index`; marks for client update on change.
        set_u32, set_u32(value: u32)
    );
    marked_setter!(
        /// Writes word `index` as `i32`; marks for client update on change.
        set_i32, set_i32(value: i32)
    );
    marked_setter!(
        /// Writes the `u64` at `index`; marks for client update on change.
        set_u64, set_u64(value: u64)
    );
    marked_setter!(
        /// Writes the GUID at `index`; marks for client update on change.
        set_guid, set_guid(value: ObjectGuid)
    );
    marked_setter!(
        /// Writes word `index` as `f32`; marks for client update on change.
        set_f32, set_f32(value: f32)
    );
    marked_setter!(
        /// Writes byte lane `offset`; marks for client update on change.
        set_byte, set_byte(offset: u8, value: u8)
    );
    marked_setter!(
        /// Writes 16-bit lane `offset`; marks for client update on change.
        set_u16, set_u16(offset: u8, value: u16)
    );
    marked_setter!(
        /// Writes 16-bit lane `offset` as `i16`; marks for client update on change.
        set_i16, set_i16(offset: u8, value: i16)
    );
    marked_setter!(
        /// Writes `value` clamped at 0; marks for client update on change.
        set_stat_f32, set_stat_f32(value: f32)
    );
    marked_setter!(
        /// Writes `value` clamped at 0; marks for client update on change.
        set_stat_i32, set_stat_i32(value: i32)
    );
    marked_setter!(
        /// Applies the `u32` mod; marks for client update on change.
        apply_mod_u32, apply_mod_u32(val: i32, apply: bool)
    );
    marked_setter!(
        /// Applies the `i32` mod; marks for client update on change.
        apply_mod_i32, apply_mod_i32(val: i32, apply: bool)
    );
    marked_setter!(
        /// Applies the signed float mod; marks for client update on change.
        apply_mod_signed_f32, apply_mod_signed_f32(val: f32, apply: bool)
    );
    marked_setter!(
        /// Applies the positive float mod; marks for client update on change.
        apply_mod_positive_f32, apply_mod_positive_f32(val: f32, apply: bool)
    );
    marked_setter!(
        /// Applies the percent float mod; marks for client update on change.
        apply_percent_mod_f32, apply_percent_mod_f32(val: f32, apply: bool)
    );
    marked_setter!(
        /// Sets `flag` bits; marks for client update on change.
        set_flag, set_flag(flag: u32)
    );
    marked_setter!(
        /// Clears `flag` bits; marks for client update on change.
        remove_flag, remove_flag(flag: u32)
    );
    marked_setter!(
        /// Toggles `flag` bits; marks for client update on change.
        toggle_flag, toggle_flag(flag: u32)
    );
    marked_setter!(
        /// Sets/clears `flag` by `apply`; marks for client update on change.
        apply_mod_flag, apply_mod_flag(flag: u32, apply: bool)
    );
    marked_setter!(
        /// Sets byte-lane `flag` bits; marks for client update on change.
        set_byte_flag, set_byte_flag(offset: u8, flag: u8)
    );
    marked_setter!(
        /// Clears byte-lane `flag` bits; marks for client update on change.
        remove_byte_flag, remove_byte_flag(offset: u8, flag: u8)
    );
    marked_setter!(
        /// Toggles byte-lane `flag` bits; marks for client update on change.
        toggle_byte_flag, toggle_byte_flag(offset: u8, flag: u8)
    );
    marked_setter!(
        /// Sets/clears byte-lane `flag` by `apply`; marks for client update on change.
        apply_mod_byte_flag, apply_mod_byte_flag(offset: u8, flag: u32, apply: bool)
    );
    marked_setter!(
        /// Sets 16-bit-half `flag` bits; marks for client update on change.
        set_short_flag, set_short_flag(high_part: bool, flag: u16)
    );
    marked_setter!(
        /// Clears 16-bit-half `flag` bits; marks for client update on change.
        remove_short_flag, remove_short_flag(high_part: bool, flag: u16)
    );
    marked_setter!(
        /// Toggles 16-bit-half `flag` bits; marks for client update on change.
        toggle_short_flag, toggle_short_flag(high_part: bool, flag: u8)
    );
    marked_setter!(
        /// Sets/clears 16-bit-half `flag` by `apply`; marks for client update on change.
        apply_mod_short_flag, apply_mod_short_flag(high_part: bool, flag: u32, apply: bool)
    );
    marked_setter!(
        /// Sets `flag` bits of the `u64` pair; marks for client update on change.
        set_flag64, set_flag64(flag: u64)
    );
    marked_setter!(
        /// Clears `flag` bits of the `u64` pair; marks for client update on change.
        remove_flag64, remove_flag64(flag: u64)
    );
    marked_setter!(
        /// Toggles `flag` bits of the `u64` pair; marks for client update on change.
        toggle_flag64, toggle_flag64(flag: u64)
    );
    marked_setter!(
        /// Sets/clears `flag` of the `u64` pair by `apply`; marks for client update on change.
        apply_mod_flag64, apply_mod_flag64(flag: u64, apply: bool)
    );
}

fn merge_effect(a: MarkEffect, b: MarkEffect) -> MarkEffect {
    use MarkEffect::{Delayed, EnqueueNow, NotInWorld, Queued, Unchanged};
    match (a, b) {
        (EnqueueNow, _) | (_, EnqueueNow) => EnqueueNow,
        (Delayed, _) | (_, Delayed) => Delayed,
        (Queued, _) | (_, Queued) => Queued,
        (NotInWorld, _) | (_, NotInWorld) => NotInWorld,
        (Unchanged, Unchanged) => Unchanged,
    }
}
