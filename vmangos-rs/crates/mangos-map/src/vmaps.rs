//! Runtime vmap collision host: static map trees plus placed world-model
//! instances, built on the `mangos-assets` vmap parser, plus the dynamic
//! gameobject tree (`DynamicMapTree`) fed by gameobject spawn/despawn.
//!
//! Tiles load lazily around query points instead of on grid activation,
//! and loaded tiles are never unloaded. Dynamic entries are keyed by
//! gameobject guid and replaced on re-insert, so despawn always drops
//! the model (no stale-model leak); the map tick reconciles orphaned
//! entries and refreshes collision-enable flags from live GO state.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use mangos_assets::gridmap::INVALID_HEIGHT_VALUE;
use mangos_assets::vmap::{
    AABox, Bih, MOD_M2, MapTreeFile, Mat3, ModelSpawn, Ray, Vec3, WorldModel, parse_tile_file,
};
use mangos_guid::ObjectGuid;
use mangos_world_data::gameobject_template::GameObjectInfo;

/// `SIZE_OF_GRIDS`.
#[allow(clippy::excessive_precision)]
const SIZE_OF_GRIDS: f32 = 533.333_33;
/// `0.5 * MAX_NUMBER_OF_GRIDS * SIZE_OF_GRIDS`
/// (`convertPositionToInternalRep` midpoint).
#[allow(clippy::excessive_precision)]
pub(crate) const INTERNAL_MID: f32 = 0.5 * 64.0 * 533.333_333_33;

/// `convertPositionToInternalRep` (self-inverse).
fn convert(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(INTERNAL_MID - x, INTERNAL_MID - y, z)
}

/// tile pair for a world position (same
/// derivation as `tile_pair`; vmtile
/// filenames print `(map, tx, ty)`).
#[allow(clippy::cast_possible_truncation)]
fn tile_pair(x: f32, y: f32) -> (i32, i32) {
    let tx = (32.0 - y / SIZE_OF_GRIDS) as i32;
    let ty = (32.0 - x / SIZE_OF_GRIDS) as i32;
    (tx, ty)
}

/// `ModelInstance`: one placed world model.
/// `setModelFlags` lands on the instance here
/// (the writes it onto the shared model per
/// spawn; per-file type consistency makes the
/// observable result identical).
struct ModelInstance {
    flags: u32,
    pos: Vec3,
    bound: Option<AABox>,
    inv_rot: Mat3,
    scale: f32,
    inv_scale: f32,
    model: Option<Arc<WorldModel>>,
    /// Spawn `adt_id` for the WMO area triple
    /// (`GetWMOAreaTableEntryByTripple`); 0 on
    /// dynamic entries (never area-queried).
    adt_id: u16,
}

impl ModelInstance {
    fn new(spawn: &ModelSpawn, model: Option<Arc<WorldModel>>) -> Self {
        // ModelInstance ctor: rotation degrees ->
        // radians in (y, x, z) component order.
        let rot = Mat3::from_euler_angles_zyx(
            std::f32::consts::PI * spawn.rot.y / 180.0,
            std::f32::consts::PI * spawn.rot.x / 180.0,
            std::f32::consts::PI * spawn.rot.z / 180.0,
        );
        Self {
            flags: spawn.flags,
            pos: spawn.pos,
            bound: spawn.bound,
            inv_rot: rot.inverse(),
            scale: spawn.scale,
            inv_scale: 1.0 / spawn.scale,
            model,
            adt_id: spawn.adt_id,
        }
    }

    /// `GameObjectModel::initialize` shape: yaw-only rotation,
    /// scaled bound re-derived from the model's rotated corners.
    /// `m2` sets `MOD_M2` (the caller's
    /// `CanAlwaysBreakLoS` + `.m2`-name arm).
    fn from_dynamic(
        pos: Vec3,
        yaw: f32,
        scale: f32,
        bound: AABox,
        flags: u32,
        model: Option<Arc<WorldModel>>,
    ) -> Self {
        let rot = Mat3::from_euler_angles_zyx(yaw, 0.0, 0.0);
        let scaled = AABox {
            lo: bound.lo * scale,
            hi: bound.hi * scale,
        };
        let corners = [
            (scaled.lo.x, scaled.lo.y, scaled.lo.z),
            (scaled.lo.x, scaled.lo.y, scaled.hi.z),
            (scaled.lo.x, scaled.hi.y, scaled.lo.z),
            (scaled.lo.x, scaled.hi.y, scaled.hi.z),
            (scaled.hi.x, scaled.lo.y, scaled.lo.z),
            (scaled.hi.x, scaled.lo.y, scaled.hi.z),
            (scaled.hi.x, scaled.hi.y, scaled.lo.z),
            (scaled.hi.x, scaled.hi.y, scaled.hi.z),
        ];
        let mut lo = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut hi = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (x, y, z) in corners {
            let c = rot.mul_vec(Vec3::new(x, y, z)) + pos;
            lo = Vec3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z));
            hi = Vec3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
        }
        Self {
            flags,
            pos,
            bound: Some(AABox { lo, hi }),
            inv_rot: rot.inverse(),
            scale,
            inv_scale: 1.0 / scale,
            model,
            adt_id: 0,
        }
    }

    /// `intersectRay`. A missing
    /// bound match the 's NaN default `AABox`
    /// (intersection time 0), i.e. no early-out.
    fn intersect_ray(
        &self,
        ray: &Ray,
        distance: &mut f32,
        stop_at_first: bool,
        ignore_m2: bool,
    ) -> bool {
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        if let Some(bound) = self.bound {
            let t = ray.intersection_time_aabox(bound);
            if t > *distance {
                return false;
            }
        }
        if ignore_m2 && self.flags & MOD_M2 != 0 {
            return false;
        }
        let p = self.inv_rot.mul_vec(ray.origin - self.pos) * self.inv_scale;
        let dir = self.inv_rot.mul_vec(ray.direction);
        let inv_ray = Ray::new(p, dir);
        let mut dist = *distance * self.inv_scale;
        let hit = model.intersect_ray(&inv_ray, &mut dist, stop_at_first, ignore_m2);
        if hit {
            *distance = dist * self.scale;
        }
        hit
    }

    /// `ModelInstance::intersectPoint` over one placed model:
    /// M2 files carry no area info; otherwise the point (in
    /// vmap-internal coords) is moved to model space and each
    /// group containing it is raycast straight down
    /// (`GroupModel::IsInsideObject`), keeping the nearest
    /// floor below. Group iteration replaces the `groupTree`
    /// point traversal, which only prunes: the hit set is
    /// identical. Returns the model-space hit with the
    /// triple + flags; the caller keeps the highest
    /// world-Z across instances like the `getAreaInfo`
    /// callback.
    fn intersect_point(&self, p: Vec3, out: &mut VmapAreaHit) -> bool {
        if self.flags & MOD_M2 != 0 {
            return false;
        }
        let Some(model) = self.model.as_ref() else {
            return false;
        };
        if let Some(bound) = self.bound {
            if !bound.contains(p) {
                return false;
            }
        }
        let p_model = self.inv_rot.mul_vec(p - self.pos) * self.inv_scale;
        let down = self.inv_rot.mul_vec(Vec3::new(0.0, 0.0, -1.0));
        let mut best = f32::INFINITY;
        let mut best_group: Option<(u32, u32)> = None;
        for group in model.group_models() {
            if !group.bound().contains(p_model) {
                continue;
            }
            let mut dist = f32::INFINITY;
            let ray = Ray::new(p_model, down);
            if group.intersect_ray(&ray, &mut dist, false) == 0 {
                continue;
            }
            if dist < best {
                best = dist;
                best_group = Some((group.mogp_flags(), group.wmo_id()));
            }
        }
        let Some((mogp_flags, group_id)) = best_group else {
            return false;
        };
        let model_ground = p_model + down * best;
        let world_z = (self.inv_rot.inverse().mul_vec(model_ground) * self.scale + self.pos).z;
        out.mogp_flags = mogp_flags;
        // WMO ids are DBC ids (small); the oracle stores them
        // in `int32` triple columns.
        out.root_id = i32::try_from(model.root_wmo_id()).unwrap_or(-1);
        out.group_id = i32::try_from(group_id).unwrap_or(-1);
        out.ground_z = world_z;
        true
    }
}

/// `AreaInfo` triple hit from the vmap area query
/// (`getAreaInfo`): WMO flags + `(root, adt, group)`
/// for `GetWMOAreaTableEntryByTripple`, plus the
/// ground Z under the query point.
#[derive(Clone, Copy, Debug)]
pub struct VmapAreaHit {
    /// `GetMogpFlags` (`IsOutdoorWMO` reads bit `0x8000`).
    pub mogp_flags: u32,
    /// Spawn `adt_id` (`m_NameSetID`).
    pub adt_id: i32,
    /// `RootWMOID` (`m_WMOID`).
    pub root_id: i32,
    /// Group WMO id (`GetWmoID`).
    pub group_id: i32,
    /// Highest model ground under the point.
    pub ground_z: f32,
}

/// `StaticMapTree`: prebuilt instance BIH plus
/// the lazily filled instance slots. All query
/// coordinates here are vmap-internal.
struct StaticMapTree {
    tiled: bool,
    tree: Bih,
    values: Vec<Option<ModelInstance>>,
    loaded_tiles: HashSet<(u32, u32)>,
}

impl StaticMapTree {
    /// `InitMap`: parse the `.vmtree`; non-tiled
    /// global spawns are materialized immediately
    /// (the 's fake tile load).
    fn init(
        data: &[u8],
        acquire: &mut impl FnMut(&str) -> Option<Arc<WorldModel>>,
    ) -> Option<Self> {
        let file = MapTreeFile::parse(data).ok()?;
        let count = file.tree.prim_count();
        let mut out = Self {
            tiled: file.tiled,
            tree: file.tree,
            values: (0..count).map(|_| None).collect(),
            loaded_tiles: HashSet::new(),
        };
        for (spawn, referenced) in &file.global_spawns {
            out.fill_spawn(spawn, *referenced, acquire);
        }
        Some(out)
    }

    fn fill_spawn(
        &mut self,
        spawn: &ModelSpawn,
        referenced: u32,
        acquire: &mut impl FnMut(&str) -> Option<Arc<WorldModel>>,
    ) {
        let slot = referenced as usize;
        if slot >= self.values.len() {
            return;
        }
        // first writer wins (`getUnloaded`
        // guard); failed acquires still occupy
        // the slot with a null model.
        if self.values[slot].is_none() {
            let model = acquire(&spawn.name);
            self.values[slot] = Some(ModelInstance::new(spawn, model));
        }
    }

    /// `LoadMapTile` (no unload counterpart).
    fn load_tile(
        &mut self,
        dir: &std::path::Path,
        map_id: u32,
        tile_x: u32,
        tile_y: u32,
        acquire: &mut impl FnMut(&str) -> Option<Arc<WorldModel>>,
    ) {
        if !self.loaded_tiles.insert((tile_x, tile_y)) {
            return;
        }
        if !self.tiled {
            return;
        }
        let path = dir.join(format!("{map_id:03}_{tile_x:02}_{tile_y:02}.vmtile"));
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let Ok(spawns) = parse_tile_file(&bytes) else {
            return;
        };
        for (spawn, referenced) in &spawns {
            self.fill_spawn(spawn, *referenced, acquire);
        }
    }

    /// `getIntersectionTime` over
    /// loaded instances; shrinks `max_dist` on hit.
    fn get_intersection_time(
        &self,
        ray: &Ray,
        max_dist: &mut f32,
        stop_at_first: bool,
        ignore_m2: bool,
    ) -> bool {
        let mut first = false;
        let values = &self.values;
        self.tree.intersect_ray(
            ray,
            &mut |entry, dist| {
                let hit = values
                    .get(entry as usize)
                    .and_then(Option::as_ref)
                    .is_some_and(|inst| inst.intersect_ray(ray, dist, stop_at_first, ignore_m2));
                first = first || hit;
                hit
            },
            max_dist,
            stop_at_first,
        );
        first
    }

    /// `isInLineOfSight`.
    fn is_in_line_of_sight(&self, pos1: Vec3, pos2: Vec3, ignore_m2: bool) -> bool {
        let dir = pos2 - pos1;
        let mut max_dist = dir.length();
        if max_dist < 1e-10 {
            return true;
        }
        let unit = dir * (1.0 / max_dist);
        let ray = Ray::new(pos1, unit);
        !self.get_intersection_time(&ray, &mut max_dist, true, ignore_m2)
    }

    /// `getObjectHitPos`: on hit,
    /// the point on src→dest at hit distance plus
    /// `modify_dist`, clamped at the source for a
    /// negative modify overshoot.
    fn get_object_hit_pos(&self, src: Vec3, dest: Vec3, modify_dist: f32) -> Option<Vec3> {
        let dir = dest - src;
        let mut max_dist = dir.length();
        if max_dist < 1e-10 {
            return None;
        }
        let unit = dir * (1.0 / max_dist);
        let ray = Ray::new(src, unit);
        if !self.get_intersection_time(&ray, &mut max_dist, false, false) {
            return None;
        }
        let mut at = max_dist + modify_dist;
        if at < 0.0 {
            at = 0.0;
        }
        Some(src + unit * at)
    }

    /// `getHeight`: vertical ray,
    /// +inf on miss.
    fn get_height(&self, pos: Vec3, max_search_dist: f32) -> f32 {
        let (dir, sign) = if max_search_dist >= 0.0 {
            (Vec3::new(0.0, 0.0, -1.0), -1.0)
        } else {
            (Vec3::new(0.0, 0.0, 1.0), 1.0)
        };
        let ray = Ray::new(pos, dir);
        let mut dist = max_search_dist.abs();
        if self.get_intersection_time(&ray, &mut dist, false, false) {
            pos.z + sign * dist
        } else {
            f32::INFINITY
        }
    }
}

/// One `temp_gameobject_models` row: display id to
/// (`GameobjectModelData`) model file + model-space bounds.
#[derive(Clone)]
struct DynamicModelData {
    name: String,
    bound: AABox,
}

/// Parse the extractor-written `temp_gameobject_models` list
/// (`GameobjectModelData` rows: display id, name length,
/// name bytes, min/max corners). A corrupt row stops the
/// load (`TileAssembler` logs and breaks the same way);
/// rows are skipped when the model file is absent.
fn parse_dynamic_model_list(data: &[u8]) -> HashMap<u32, DynamicModelData> {
    let mut out = HashMap::new();
    let mut cursor = data;
    while cursor.len() >= 8 {
        let (id_bytes, rest) = cursor.split_at(4);
        let (len_bytes, rest) = rest.split_at(4);
        let display_id = u32::from_le_bytes(id_bytes.try_into().unwrap_or([0; 4]));
        let name_len = u32::from_le_bytes(len_bytes.try_into().unwrap_or([0; 4])) as usize;
        if name_len >= 500 || rest.len() < name_len + 24 {
            break;
        }
        let (name_bytes, rest) = rest.split_at(name_len);
        let (v1_bytes, rest) = rest.split_at(12);
        let (v2_bytes, rest) = rest.split_at(12);
        let f = |b: &[u8], i: usize| {
            f32::from_le_bytes(b[i * 4..(i + 1) * 4].try_into().unwrap_or([0; 4]))
        };
        let v1 = Vec3::new(f(v1_bytes, 0), f(v1_bytes, 1), f(v1_bytes, 2));
        let v2 = Vec3::new(f(v2_bytes, 0), f(v2_bytes, 1), f(v2_bytes, 2));
        if let Ok(name) = std::str::from_utf8(name_bytes) {
            out.insert(
                display_id,
                DynamicModelData {
                    name: name.to_owned(),
                    bound: AABox { lo: v1, hi: v2 },
                },
            );
        }
        cursor = rest;
    }
    out
}

/// One dynamic-tree entry (`GameObjectModel`): the placed
/// instance plus its collision switch (`collision_enabled`,
/// the `UpdateCollisionState` arm).
struct DynamicEntry {
    instance: ModelInstance,
    collision_enabled: bool,
}

/// Per-map vmap host (`VMapManager2` instance-tree
/// scope): lazy tree init, lazy 3×3 tile loading
/// around query endpoints, model file cache.
/// Public API takes world coordinates; the 's
/// enable gates apply (`vmap.enableLOS` /
/// `vmap.enableHeight`).
pub struct VmapHost {
    map_id: u32,
    dir: Option<PathBuf>,
    tree: Option<StaticMapTree>,
    tree_failed: bool,
    models: HashMap<String, Option<Arc<WorldModel>>>,
    enable_los: bool,
    enable_height: bool,
    /// Lazily parsed `temp_gameobject_models` rows by display
    /// id (`None` until the first dynamic insert; a missing or
    /// unreadable list parses to empty, failing open like a
    /// missing tile).
    dynamic_models: Option<HashMap<u32, DynamicModelData>>,
    /// Live gameobject collision models by guid
    /// (`DynamicMapTree`).
    dynamic: HashMap<ObjectGuid, DynamicEntry>,
}

impl VmapHost {
    #[must_use]
    pub fn new(map_id: u32) -> Self {
        Self {
            map_id,
            dir: None,
            tree: None,
            tree_failed: false,
            models: HashMap::new(),
            enable_los: false,
            enable_height: false,
            dynamic_models: None,
            dynamic: HashMap::new(),
        }
    }

    pub fn set_dir(&mut self, dir: Option<PathBuf>, enable_los: bool, enable_height: bool) {
        self.dir = dir;
        self.enable_los = enable_los;
        self.enable_height = enable_height;
        self.tree = None;
        self.tree_failed = false;
        self.models.clear();
        self.dynamic_models = None;
    }

    #[must_use]
    pub const fn los_enabled(&self) -> bool {
        self.enable_los
    }

    #[must_use]
    pub const fn height_enabled(&self) -> bool {
        self.enable_height
    }

    /// Cached `.vmo` acquire shared by static spawns and
    /// dynamic gameobject models.
    fn acquire_model(&mut self, name: &str) -> Option<Arc<WorldModel>> {
        if let Some(hit) = self.models.get(name) {
            return hit.clone();
        }
        let loaded = self.dir.as_ref().and_then(|dir| {
            let bytes = std::fs::read(dir.join(format!("{name}.vmo"))).ok()?;
            WorldModel::parse(&bytes).ok().map(Arc::new)
        });
        self.models.insert(name.to_owned(), loaded.clone());
        loaded
    }

    fn ensure_tree(&mut self) -> Option<&mut StaticMapTree> {
        if self.tree.is_none() && !self.tree_failed {
            let path = self
                .dir
                .as_ref()
                .map(|dir| dir.join(format!("{:03}.vmtree", self.map_id)));
            let data = path.and_then(|p| std::fs::read(p).ok());
            let mut acquire = |name: &str| self.acquire_model(name);
            let tree = data.and_then(|bytes| StaticMapTree::init(&bytes, &mut acquire));
            match tree {
                Some(t) => self.tree = Some(t),
                None => self.tree_failed = true,
            }
        }
        self.tree.as_mut()
    }

    /// Load the 3×3 tiles around a world position
    /// ( loads on grid activation; queries here
    /// only originate near active objects).
    fn ensure_tiles(&mut self, x: f32, y: f32) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        let (tx, ty) = tile_pair(x, y);
        let mut models = std::mem::take(&mut self.models);
        let mut acquire = |name: &str| -> Option<Arc<WorldModel>> {
            if let Some(hit) = models.get(name) {
                return hit.clone();
            }
            let loaded = {
                let bytes = std::fs::read(dir.join(format!("{name}.vmo"))).ok()?;
                WorldModel::parse(&bytes).ok().map(Arc::new)
            };
            models.insert(name.to_owned(), loaded.clone());
            loaded
        };
        if let Some(tree) = self.tree.as_mut() {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (gx, gy) = (tx + dx, ty + dy);
                    if (0..64).contains(&gx) && (0..64).contains(&gy) {
                        #[allow(clippy::cast_sign_loss)]
                        tree.load_tile(&dir, self.map_id, gx as u32, gy as u32, &mut acquire);
                    }
                }
            }
        }
        self.models = models;
    }

    fn prepare(&mut self, points: &[(f32, f32)]) -> Option<&StaticMapTree> {
        self.ensure_tree()?;
        for &(x, y) in points {
            self.ensure_tiles(x, y);
        }
        self.tree.as_ref()
    }

    /// Lazily parsed `temp_gameobject_models` rows (empty when
    /// the list is missing, failing open like a missing tile).
    fn dynamic_model_list(&mut self) -> &HashMap<u32, DynamicModelData> {
        if self.dynamic_models.is_none() {
            let rows = self
                .dir
                .as_ref()
                .and_then(|dir| std::fs::read(dir.join("temp_gameobject_models")).ok())
                .map(|bytes| parse_dynamic_model_list(&bytes))
                .unwrap_or_default();
            self.dynamic_models = Some(rows);
        }
        self.dynamic_models.as_ref().expect("filled above")
    }

    /// `GameObjectModel::construct` + `Map::InsertGameObjectModel`:
    /// build the collision entry for one gameobject and file it by
    /// guid (re-insert replaces, so a respawned guid never leaves a
    /// stale model behind). Template-excluded types (button/goober
    /// `losOK`, server-only), unknown display ids, and zero-bound
    /// models are skipped exactly like the oracle's `nullptr`
    /// returns. `enabled` is the `UpdateCollisionState` arm
    /// (chest: loot `GO_READY`, else `GO_STATE_READY`); the map
    /// tick refreshes it from live state. Returns false when no
    /// entry was filed.
    #[allow(clippy::too_many_arguments)] // world coords ride one call like the query halves
    pub fn insert_dynamic_go(
        &mut self,
        guid: ObjectGuid,
        info: &GameObjectInfo,
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        scale: f32,
        enabled: bool,
    ) -> bool {
        let Some(instance) = self.build_dynamic_instance(info, x, y, z, yaw, scale) else {
            return false;
        };
        self.dynamic.insert(
            guid,
            DynamicEntry {
                instance,
                collision_enabled: enabled,
            },
        );
        true
    }

    /// `GameObjectModel::construct` without the map filing:
    /// `None` exactly on the oracle's `nullptr` returns
    /// (losOK/server-only exclusion, unknown display id,
    /// zero-bound model).
    #[allow(clippy::too_many_arguments)] // world coords ride one call like the query halves
    fn build_dynamic_instance(
        &mut self,
        info: &GameObjectInfo,
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        scale: f32,
    ) -> Option<ModelInstance> {
        if info.los_ok_excluded() || info.is_server_only() {
            return None;
        }
        let row = self.dynamic_model_list().get(&info.display_id).cloned()?;
        // Exact bitwise compare: the extractor writes the
        // `AABox::zero` sentinel bit-exact, like the oracle's
        // `mdl_box == AABox::zero()`.
        let zero = row.bound.lo.x.to_bits() == row.bound.hi.x.to_bits()
            && row.bound.lo.y.to_bits() == row.bound.hi.y.to_bits()
            && row.bound.lo.z.to_bits() == row.bound.hi.z.to_bits();
        if zero {
            return None;
        }
        let mut flags = 0;
        // Case-sensitive like the oracle's `name.find(".m2")`
        // (`GameObjectModel::initialize`).
        #[allow(clippy::case_sensitive_file_extension_comparisons)]
        if row.name.ends_with(".m2") && !info.can_always_break_los() {
            flags |= MOD_M2;
        }
        let model = self.acquire_model(&row.name);
        Some(ModelInstance::from_dynamic(
            Vec3::new(x, y, z),
            yaw,
            scale,
            row.bound,
            flags,
            model,
        ))
    }

    /// `Map::RemoveGameObjectModel`: drop the guid's entry.
    /// Missing guids are a no-op (despawn races a tick
    /// reconcile that already dropped it).
    pub fn remove_dynamic_go(&mut self, guid: ObjectGuid) -> bool {
        self.dynamic.remove(&guid).is_some()
    }

    /// `GameObjectModel::Relocate` + re-insert: the S12 transport
    /// seam calls this when a colliding gameobject moves.
    /// Eligibility is position-independent, so an entry that
    /// filed before files again with the same inputs.
    #[allow(clippy::too_many_arguments)] // world coords ride one call like the query halves
    pub fn relocate_dynamic_go(
        &mut self,
        guid: ObjectGuid,
        info: &GameObjectInfo,
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        scale: f32,
    ) -> bool {
        let Some(enabled) = self.dynamic.get(&guid).map(|entry| entry.collision_enabled) else {
            return false;
        };
        // Build before replacing: a failed rebuild keeps the
        // live entry instead of dropping collision.
        let Some(instance) = self.build_dynamic_instance(info, x, y, z, yaw, scale) else {
            return false;
        };
        self.dynamic.insert(
            guid,
            DynamicEntry {
                instance,
                collision_enabled: enabled,
            },
        );
        true
    }

    /// Refresh one entry's `UpdateCollisionState` switch.
    /// Returns false when the guid holds no entry (the map
    /// tick drops such orphans instead of re-adding them).
    pub fn refresh_dynamic_go(&mut self, guid: ObjectGuid, enabled: bool) -> bool {
        if let Some(entry) = self.dynamic.get_mut(&guid) {
            entry.collision_enabled = enabled;
            true
        } else {
            false
        }
    }

    /// Dynamic guids currently filed (tick reconcile input).
    #[must_use]
    pub fn dynamic_guids(&self) -> Vec<ObjectGuid> {
        self.dynamic.keys().copied().collect()
    }

    /// `DynamicMapTree::isInLineOfSight` over world coordinates:
    /// every collision-enabled entry raycast in turn (linear
    /// scan replaces the `RegularGrid`, which only prunes —
    /// same hit set).
    #[allow(clippy::too_many_arguments)] // endpoint triples ride one call like the public halves
    fn dynamic_los(
        &self,
        x1: f32,
        y1: f32,
        z1: f32,
        x2: f32,
        y2: f32,
        z2: f32,
        ignore_m2: bool,
    ) -> bool {
        let dir = Vec3::new(x2 - x1, y2 - y1, z2 - z1);
        let max_dist = dir.length();
        if max_dist < 1e-10 {
            return true;
        }
        let ray = Ray::new(Vec3::new(x1, y1, z1), dir * (1.0 / max_dist));
        for entry in self.dynamic.values() {
            if !entry.collision_enabled {
                continue;
            }
            let mut dist = max_dist;
            if entry
                .instance
                .intersect_ray(&ray, &mut dist, true, ignore_m2)
            {
                return false;
            }
        }
        true
    }

    /// `Map::GetDynamicObjectHitPos` (`DynamicMapTree::
    /// getObjectHitPos`): nearest dynamic hit from src toward
    /// `dest` (already the static hit when the static half
    /// ran first), plus `modify_dist`, clamped at the source
    /// on negative overshoot. M2 is never ignored here.
    fn dynamic_hit_pos(&self, src: Vec3, dest: Vec3, modify_dist: f32) -> Option<Vec3> {
        let dir = dest - src;
        let full = dir.length();
        if full < 1e-10 {
            return None;
        }
        let unit = dir * (1.0 / full);
        let ray = Ray::new(src, unit);
        let mut nearest = full;
        let mut hit = false;
        for entry in self.dynamic.values() {
            if !entry.collision_enabled {
                continue;
            }
            let mut reach = nearest;
            if entry.instance.intersect_ray(&ray, &mut reach, false, false) {
                nearest = reach;
                hit = true;
            }
        }
        if !hit {
            return None;
        }
        let mut at = nearest + modify_dist;
        if at < 0.0 {
            at = 0.0;
        }
        Some(src + unit * at)
    }

    /// `Map::GetDynamicTreeHeight` (`DynamicMapTree::getHeight`):
    /// straight-down ray; the hit height or `-inf` on miss.
    /// M2 is never ignored here.
    fn dynamic_height(&self, x: f32, y: f32, z: f32, max_search_dist: f32) -> f32 {
        let ray = Ray::new(Vec3::new(x, y, z), Vec3::new(0.0, 0.0, -1.0));
        let mut nearest = max_search_dist;
        let mut hit = false;
        for entry in self.dynamic.values() {
            if !entry.collision_enabled {
                continue;
            }
            let mut dist = nearest;
            if entry.instance.intersect_ray(&ray, &mut dist, false, false) {
                nearest = dist;
                hit = true;
            }
        }
        if hit { z - nearest } else { f32::NEG_INFINITY }
    }

    /// `StaticMapTree::getAreaInfo` over resident tiles: the
    /// WMO flags + `(root, adt, group)` triple with the
    /// highest model ground under the point (world coords in,
    /// like `getAreaInfo`'s caller-side conversion). `None`
    /// when the calc is disabled, the tree is absent, or no
    /// loaded instance contains the point.
    pub fn vmap_area_info(&mut self, x: f32, y: f32, z: f32) -> Option<VmapAreaHit> {
        if !self.enable_los && !self.enable_height {
            return None;
        }
        let p = convert(x, y, z);
        let tree = self.prepare(&[(x, y)])?;
        let mut out = VmapAreaHit {
            mogp_flags: 0,
            adt_id: 0,
            root_id: -1,
            group_id: -1,
            ground_z: f32::NEG_INFINITY,
        };
        let mut hit = false;
        for instance in tree.values.iter().flatten() {
            let mut one = VmapAreaHit {
                mogp_flags: 0,
                adt_id: i32::from(instance.adt_id),
                root_id: -1,
                group_id: -1,
                ground_z: f32::NEG_INFINITY,
            };
            if !instance.intersect_point(p, &mut one) {
                continue;
            }
            // Per-instance `getAreaInfo` callback: the triple
            // follows the latest hitting instance; the ground
            // (and its adt) only moves up.
            out.mogp_flags = one.mogp_flags;
            out.root_id = one.root_id;
            out.group_id = one.group_id;
            if one.ground_z > out.ground_z {
                out.ground_z = one.ground_z;
                out.adt_id = one.adt_id;
            }
            hit = true;
        }
        hit.then_some(out)
    }

    /// `getHeight`: `INVALID_HEIGHT_VALUE`
    /// when height calc is disabled, no tree, or
    /// no hit within search distance.
    #[must_use]
    pub fn vmap_height(&mut self, x: f32, y: f32, z: f32, max_search: f32) -> f32 {
        if !self.enable_height {
            return INVALID_HEIGHT_VALUE;
        }
        let Some(tree) = self.prepare(&[(x, y)]) else {
            return INVALID_HEIGHT_VALUE;
        };
        let h = tree.get_height(convert(x, y, z), max_search);
        if h < f32::INFINITY {
            h
        } else {
            INVALID_HEIGHT_VALUE
        }
    }

    /// `Map::GetDynamicTreeHeight`: straight-down dynamic height
    /// (`INVALID_HEIGHT_VALUE` on miss or when disabled).
    /// The `Map::GetHeight` max lives with the height caller.
    #[must_use]
    pub fn dynamic_tree_height(&self, x: f32, y: f32, z: f32, max_search_dist: f32) -> f32 {
        if !self.enable_height {
            return INVALID_HEIGHT_VALUE;
        }
        let h = self.dynamic_height(x, y, z, max_search_dist);
        if h > f32::NEG_INFINITY {
            h
        } else {
            INVALID_HEIGHT_VALUE
        }
    }

    /// Resident-tile check for the read-only LOS
    /// probe: every 3x3 tile around both endpoints
    /// (the footprint `prepare` loads) must already
    /// be loaded. Non-tiled trees carry all spawns
    /// globally, so no per-tile residency applies.
    fn tiles_resident(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> bool {
        let Some(tree) = self.tree.as_ref() else {
            return false;
        };
        if !tree.tiled {
            return true;
        }
        for (x, y) in [(x1, y1), (x2, y2)] {
            let (tx, ty) = tile_pair(x, y);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (gx, gy) = (tx + dx, ty + dy);
                    if !(0..64).contains(&gx) || !(0..64).contains(&gy) {
                        continue;
                    }
                    #[allow(clippy::cast_sign_loss)]
                    if !tree.loaded_tiles.contains(&(gx as u32, gy as u32)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Read-only `isInLineOfSight` over resident tiles.
    /// Script-condition evaluation runs under `&self`
    /// (the loot ladder relies on a `&self` precompute
    /// pattern), where lazy tile loading is unavailable.
    /// Returns `Some(hit)` when the LOS calc is disabled,
    /// the tree is absent, or every needed tile is
    /// resident; `None` when a needed tile is not
    /// resident yet. Callers fail open (clear) on `None`,
    /// exactly like a missing tile: the oracle answers
    /// `true` when no tree covers the map
    /// (`VMapManager2.cpp:138`), and unloaded slots never
    /// report hits (`GameObjectModel.cpp:152`
    /// `!collision_enabled` arm, via the `MapTree.cpp:425`
    /// / `:535` unload bookkeeping; `MapTree.cpp:201` is
    /// the raycast entry), so an absent tile reads clear.
    /// The dynamic tree is always resident (in-memory
    /// entries), so it ANDs in here exactly like the
    /// mutating path (`CheckDynamicTreeLoS`).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn is_in_line_of_sight_loaded(
        &self,
        x1: f32,
        y1: f32,
        z1: f32,
        x2: f32,
        y2: f32,
        z2: f32,
        ignore_m2: bool,
    ) -> Option<bool> {
        if !self.enable_los {
            return Some(true);
        }
        // The dynamic half runs even when the static tree is
        // absent (the oracle calls both halves independently);
        // only a missing *resident* static tile reports `None`.
        let mut clear = true;
        if let Some(tree) = self.tree.as_ref() {
            if !self.tiles_resident(x1, y1, x2, y2) {
                return None;
            }
            let p1 = convert(x1, y1, z1);
            let p2 = convert(x2, y2, z2);
            if p1 != p2 {
                clear = tree.is_in_line_of_sight(p1, p2, ignore_m2);
            }
        }
        // `Map::isInLineOfSight`: static AND dynamic
        // (`checkDynLos`, always on here).
        Some(clear && self.dynamic_los(x1, y1, z1, x2, y2, z2, ignore_m2))
    }

    /// `Map::isInLineOfSight` (`VMapManager2::isInLineOfSight`
    /// AND `CheckDynamicTreeLoS`): static AND dynamic.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn is_in_line_of_sight(
        &mut self,
        x1: f32,
        y1: f32,
        z1: f32,
        x2: f32,
        y2: f32,
        z2: f32,
        ignore_m2: bool,
    ) -> bool {
        if !self.enable_los {
            return true;
        }
        // The dynamic half runs even when the static tree is
        // absent (the oracle calls both halves independently).
        let mut clear = true;
        if let Some(tree) = self.prepare(&[(x1, y1), (x2, y2)]) {
            let p1 = convert(x1, y1, z1);
            let p2 = convert(x2, y2, z2);
            if p1 != p2 {
                clear = tree.is_in_line_of_sight(p1, p2, ignore_m2);
            }
        }
        clear && self.dynamic_los(x1, y1, z1, x2, y2, z2, ignore_m2)
    }

    /// `Map::GetLosHitPosition`: static half first
    /// (`getObjectHitPos`), then the dynamic half from the
    /// source toward the static hit. `None` when neither
    /// hits (destination unchanged). The dynamic half runs
    /// even when the static tree is absent, like the oracle.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn get_object_hit_pos(
        &mut self,
        x1: f32,
        y1: f32,
        z1: f32,
        x2: f32,
        y2: f32,
        z2: f32,
        modify_dist: f32,
    ) -> Option<(f32, f32, f32)> {
        if !self.enable_los {
            return None;
        }
        let src = Vec3::new(x1, y1, z1);
        let mut dest = Vec3::new(x2, y2, z2);
        let mut hit = false;
        if let Some(tree) = self.prepare(&[(x1, y1), (x2, y2)]) {
            if let Some(static_hit) =
                tree.get_object_hit_pos(convert(x1, y1, z1), convert(x2, y2, z2), modify_dist)
            {
                let out = convert(static_hit.x, static_hit.y, static_hit.z);
                dest = Vec3::new(out.x, out.y, out.z);
                hit = true;
            }
        }
        if let Some(dynamic_hit) = self.dynamic_hit_pos(src, dest, modify_dist) {
            dest = dynamic_hit;
            hit = true;
        }
        hit.then_some((dest.x, dest.y, dest.z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Data-driven host check against the bench
    /// vmap extract (map 0, Goldshire tiles):
    /// the largest building bound near Goldshire
    /// must block a chord through its center,
    /// report a hit position between the
    /// endpoints, and give a model height above
    /// its footprint; open ocean stays clear.
    #[test]
    #[ignore = "needs MANGOS_VMAPS_DIR bench data"]
    fn bench_vmap_host_queries() {
        let dir = PathBuf::from(std::env::var_os("MANGOS_VMAPS_DIR").expect("MANGOS_VMAPS_DIR"));
        let mut host = VmapHost::new(0);
        host.set_dir(Some(dir), true, true);
        assert!(host.prepare(&[(-9456.0, 43.0)]).is_some(), "tree loads");
        let (filled, candidates) = {
            let tree = host.tree.as_ref().expect("tree");
            let filled = tree.values.iter().filter(|v| v.is_some()).count();
            // Building-sized bounds only: zone-scale
            // WMOs have open air at bound mid-height.
            let mut candidates: Vec<AABox> = tree
                .values
                .iter()
                .flatten()
                .filter(|inst| inst.model.is_some())
                .filter_map(|inst| inst.bound)
                .filter(|b| {
                    let fp = (b.hi.x - b.lo.x).min(b.hi.y - b.lo.y);
                    (8.0..=60.0).contains(&fp) && (4.0..=40.0).contains(&(b.hi.z - b.lo.z))
                })
                .collect();
            candidates.sort_by(|a, b| {
                let sa = (a.hi.x - a.lo.x).min(a.hi.y - a.lo.y);
                let sb = (b.hi.x - b.lo.x).min(b.hi.y - b.lo.y);
                sb.total_cmp(&sa)
            });
            (filled, candidates)
        };
        assert!(filled > 50, "instances loaded: {filled}");
        assert!(!candidates.is_empty(), "building-sized bounds exist");
        // A near-floor chord through a walled
        // building's center must block for at least
        // one candidate (some bounds are open
        // structures like gazebos/bridges).
        let mut verified: Option<AABox> = None;
        for b in candidates.iter().take(24) {
            let c_i = Vec3::new(
                f32::midpoint(b.lo.x, b.hi.x),
                f32::midpoint(b.lo.y, b.hi.y),
                b.lo.z + 2.0,
            );
            let c = convert(c_i.x, c_i.y, c_i.z);
            let along_x = (b.hi.x - b.lo.x) >= (b.hi.y - b.lo.y);
            let half = if along_x {
                (b.hi.x - b.lo.x) * 0.5
            } else {
                (b.hi.y - b.lo.y) * 0.5
            };
            let (ax, ay) = if along_x {
                (half + 12.0, 0.0)
            } else {
                (0.0, half + 12.0)
            };
            if !host.is_in_line_of_sight(c.x - ax, c.y - ay, c.z, c.x + ax, c.y + ay, c.z, false) {
                verified = Some(*b);
                break;
            }
        }
        let b = verified.expect("some building near Goldshire blocks its floor chord");
        // Same near-floor chord for the hit-pos and
        // height assertions (convert flips signs,
        // extents preserved).
        let center_i = Vec3::new(
            f32::midpoint(b.lo.x, b.hi.x),
            f32::midpoint(b.lo.y, b.hi.y),
            b.lo.z + 2.0,
        );
        let c = convert(center_i.x, center_i.y, center_i.z);
        let along_x = (b.hi.x - b.lo.x) >= (b.hi.y - b.lo.y);
        let half = if along_x {
            (b.hi.x - b.lo.x) * 0.5
        } else {
            (b.hi.y - b.lo.y) * 0.5
        };
        let (ax, ay) = if along_x {
            (half + 12.0, 0.0)
        } else {
            (0.0, half + 12.0)
        };
        let (x1, y1, x2, y2) = (c.x - ax, c.y - ay, c.x + ax, c.y + ay);
        assert!(
            !host.is_in_line_of_sight(x1, y1, c.z, x2, y2, c.z, false),
            "chord through the building must be blocked"
        );
        let (hx, hy, _hz) = host
            .get_object_hit_pos(x1, y1, c.z, x2, y2, c.z, -1.0)
            .expect("hit position");
        let along = if along_x { hx } else { hy };
        let (lo_e, hi_e) = if along_x { (x1, x2) } else { (y1, y2) };
        assert!(
            along > lo_e && along < hi_e,
            "hit {along} must lie between {lo_e} and {hi_e}"
        );
        // Height over the footprint from far above
        // lands on the model, not below its base.
        let h = host.vmap_height(c.x, c.y, c.z + 200.0, 400.0);
        assert!(
            h > INVALID_HEIGHT_VALUE && h >= b.lo.z - 1.0,
            "model height {h} vs bound base {}",
            b.lo.z
        );
        // Open ocean west of Westfall: clear LoS,
        // no model height.
        assert!(host.is_in_line_of_sight(-11_000.0, 800.0, 100.0, -10_980.0, 800.0, 100.0, false));
        assert!(
            (host.vmap_height(-11_000.0, 800.0, 100.0, 500.0) - INVALID_HEIGHT_VALUE).abs()
                < f32::EPSILON
        );
        println!("LIVE-VMAP-PASS filled={filled}");
    }
}
