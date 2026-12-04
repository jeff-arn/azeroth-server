//! LE-explicit parsers for extracted client asset data:
//! [`gridmap`] (`.map` terrain tiles) and [`vmap`]
//! (`.vmo`/`.vmtree`/`.vmtile` collision geometry + BIH ray
//! queries). All multi-byte reads are explicit little-endian —
//! no native-order struct reads.

pub mod gridmap;
pub mod vmap;
