//! Bounded zero-copy readers for Win32 procedural grass zone tables
//! (`grass/grass_zone_data.gzd`) and per-cell grass/bush grid chunks
//! (`grass/{x:03}_{y:03}_{z:03}_{h|m|l}.ggd`).
//!
//! Layout and runtime consumption are verified against Win32 client
//! `2026.11.25.0000.0000` (`GrassZoneDataResourceHandle`,
//! `GrassGridDataResourceHandle`, and `grass.shpk`); see
//! `docs/provenance/grass.md` for RVA citations and retail corpus evidence.

use crate::tex::half_to_f32;
use std::fmt;

/// Global grass color gradation texture sampled by [`GrassInstance::color_uv`].
pub const COLOR_MAP_PATH: &str = "bgcommon/nature/grass/texture/-grass_color.tex";

/// Little-endian magic word for `grass_zone_data.gzd` (`b"dzg\0"`).
pub const GZD_MAGIC: u32 = 0x0067_7a64;
/// Minimum `.gzd` version accepted by the Win32 client (`2.0.5.0`).
pub const GZD_MIN_VERSION: u32 = 0x0200_0500;
/// `.gzd` version introducing the 3 trailing header floats at `+0x70..+0x7c` (`2.0.6.0`).
pub const GZD_V6_VERSION: u32 = 0x0200_0600;

/// Little-endian magic word for `.ggd` files on disk (`b" dgg"`).
pub const GGD_MAGIC: u32 = 0x6767_6420;
/// Alternate magic word initialized by the in-memory GGD constructor (`b"dgg\0"`).
pub const GGD_MAGIC_ALT: u32 = 0x0067_6764;
/// Little-endian magic word for each `.ggd` subchunk header (`b"dgs\0"`).
pub const SUBCHUNK_MAGIC: u32 = 0x0073_6764;

/// Maximum number of subchunks inside one `.ggd` file.
pub const MAX_SUBCHUNKS: usize = 8;
/// Number of procedural grass blade layers per zone/grid (`_grass1`..`_grass3`).
pub const GRASS_LAYER_COUNT: usize = 3;
/// Maximum number of bush/plant `.mdl` slots per `.ggd` subchunk.
pub const MAX_BUSH_SLOTS: usize = 32;
/// Fixed byte size of one packed grass/bush instance record in `.ggd`.
pub const INSTANCE_BYTES: usize = 26;

/// Client density/scale lookup table indexed by the 4-bit nibbles of
/// [`GrassGridData::density_nibbles`].
pub const DENSITY_SCALE_TABLE: [f32; 11] = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0];

const GZD_BASE_HEADER_BYTES: usize = 0x70;
const GZD_V6_HEADER_BYTES: usize = 0x7c;
const GZD_TEXTURE_NAME_BYTES: usize = 32;
const GZD_BUSH_PATH_BYTES: usize = 256;
const GZD_GRID_RECORD_BYTES: usize = 20;

const GGD_BASE_HEADER_BYTES: usize = 0x50;
const GGD_V5_HEADER_BYTES: usize = 0x60;
const GGD_DEFAULT_DENSITY_NIBBLES: u16 = 0x0555;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    UnsupportedVersion(u32),
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid grass data: {reason}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported grass data version {v:#010x}"),
            Self::BudgetExceeded(what) => write!(f, "grass {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_grid_records: usize,
    pub max_instances: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_grid_records: 65_536,
            max_instances: 262_144,
        }
    }
}

/// Grass grid quality tier encoded in the low byte of [`GrassGridRecord::grid_key`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum GrassQuality {
    High = 0,
    Medium = 1,
    Low = 2,
}

impl GrassQuality {
    pub const ALL: [Self; 3] = [Self::High, Self::Medium, Self::Low];

    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::High),
            1 => Some(Self::Medium),
            2 => Some(Self::Low),
            _ => None,
        }
    }

    /// Single-character filename suffix (`'h'`, `'m'`, or `'l'`).
    pub fn suffix_char(self) -> char {
        match self {
            Self::High => 'h',
            Self::Medium => 'm',
            Self::Low => 'l',
        }
    }
}

/// Format a `grass/grass_zone_data.gzd` SqPack path given a zone root
/// (for example `"bg/ffxiv/fst_f1/fld/f1f1"`).
pub fn zone_data_path(zone_root: &str) -> String {
    let trimmed = zone_root.trim_end_matches('/');
    if trimmed.is_empty() {
        "grass/grass_zone_data.gzd".to_owned()
    } else {
        format!("{trimmed}/grass/grass_zone_data.gzd")
    }
}

/// Return the `"…/grass"` directory prefix from a `"…/grass_zone_data.gzd"` path.
pub fn grass_dir_from_zone_data(gzd_path: &str) -> Option<&str> {
    gzd_path.strip_suffix("/grass_zone_data.gzd")
}

/// One 20-byte grid-cell index record inside `grass_zone_data.gzd`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassGridRecord {
    /// World-space bounding sphere center `(x, y, z)` in metres.
    pub center: [f32; 3],
    /// World-space bounding sphere radius in metres.
    pub radius: f32,
    /// Packed grid identifier: bytes `[quality, z, y, x]` in little-endian order.
    pub grid_key: u32,
}

impl GrassGridRecord {
    pub fn quality(self) -> Option<GrassQuality> {
        GrassQuality::from_byte((self.grid_key & 0xff) as u8)
    }

    pub fn z(self) -> u8 {
        ((self.grid_key >> 8) & 0xff) as u8
    }

    pub fn y(self) -> u8 {
        ((self.grid_key >> 16) & 0xff) as u8
    }

    pub fn x(self) -> u8 {
        ((self.grid_key >> 24) & 0xff) as u8
    }

    /// Relative `.ggd` filename (`"{x:03}_{y:03}_{z:03}_{h|m|l}.ggd"`).
    pub fn filename(self) -> Option<String> {
        let tier = self.quality()?.suffix_char();
        Some(format!(
            "{:03}_{:03}_{:03}_{tier}.ggd",
            self.x(),
            self.y(),
            self.z()
        ))
    }

    /// Full SqPack path given the zone's `grass` directory (with or without trailing `/`).
    pub fn path(self, grass_dir: &str) -> Option<String> {
        let name = self.filename()?;
        let trimmed = grass_dir.trim_end_matches('/');
        if trimmed.is_empty() {
            Some(name)
        } else {
            Some(format!("{trimmed}/{name}"))
        }
    }
}

/// Borrowed view over a validated `grass/grass_zone_data.gzd` file.
#[derive(Clone, Copy, Debug)]
pub struct GrassZoneData<'a> {
    bytes: &'a [u8],
    version: u32,
    counts: [usize; 3],
    grid_size: u8,
    bush_model_count: usize,
    v6_floats: [f32; 3],
    bush_offset: usize,
    grid_offsets: [usize; 3],
}

impl<'a> GrassZoneData<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let prefix = bytes
            .get(..8)
            .ok_or(Error::InvalidData("truncated GZD header"))?;
        let magic = read_u32(prefix, 0);
        if magic != GZD_MAGIC {
            return Err(Error::InvalidData("bad GZD magic"));
        }
        let version = read_u32(prefix, 4);
        if version < GZD_MIN_VERSION {
            return Err(Error::UnsupportedVersion(version));
        }
        let header = bytes
            .get(..GZD_BASE_HEADER_BYTES)
            .ok_or(Error::InvalidData("truncated GZD header"))?;
        let counts = [
            usize::from(read_u16(header, 8)),
            usize::from(read_u16(header, 10)),
            usize::from(read_u16(header, 12)),
        ];
        let total_grids = counts[0]
            .checked_add(counts[1])
            .and_then(|n| n.checked_add(counts[2]))
            .ok_or(Error::InvalidData("GZD grid count overflow"))?;
        if total_grids > limits.max_grid_records {
            return Err(Error::BudgetExceeded("grid record count"));
        }
        let grid_size = header[0x0e];
        let bush_model_count = usize::from(header[0x0f]);

        // Validate the three 32-byte texture stem slots.
        for i in 0..GRASS_LAYER_COUNT {
            let slot =
                &header[0x10 + i * GZD_TEXTURE_NAME_BYTES..0x10 + (i + 1) * GZD_TEXTURE_NAME_BYTES];
            cstr_utf8(slot).ok_or(Error::InvalidData("non-UTF-8 GZD grass texture name"))?;
        }

        let (bush_offset, v6_floats) = if version >= GZD_V6_VERSION {
            let ext = bytes
                .get(GZD_BASE_HEADER_BYTES..GZD_V6_HEADER_BYTES)
                .ok_or(Error::InvalidData("truncated GZD v6 header extension"))?;
            let floats = [read_f32(ext, 0), read_f32(ext, 4), read_f32(ext, 8)];
            if !floats.iter().all(|v| v.is_finite()) {
                return Err(Error::InvalidData("non-finite GZD v6 header float"));
            }
            (GZD_V6_HEADER_BYTES, floats)
        } else {
            (GZD_BASE_HEADER_BYTES, [1.0, 1.0, 1.0])
        };

        let bush_bytes = bush_model_count
            .checked_mul(GZD_BUSH_PATH_BYTES)
            .ok_or(Error::InvalidData("GZD bush table overflow"))?;
        let high_offset = bush_offset
            .checked_add(bush_bytes)
            .ok_or(Error::InvalidData("GZD offset overflow"))?;
        let med_offset = high_offset
            .checked_add(
                counts[0]
                    .checked_mul(GZD_GRID_RECORD_BYTES)
                    .ok_or(Error::InvalidData("GZD high grid table overflow"))?,
            )
            .ok_or(Error::InvalidData("GZD offset overflow"))?;
        let low_offset = med_offset
            .checked_add(
                counts[1]
                    .checked_mul(GZD_GRID_RECORD_BYTES)
                    .ok_or(Error::InvalidData("GZD medium grid table overflow"))?,
            )
            .ok_or(Error::InvalidData("GZD offset overflow"))?;
        let expected_len = low_offset
            .checked_add(
                counts[2]
                    .checked_mul(GZD_GRID_RECORD_BYTES)
                    .ok_or(Error::InvalidData("GZD low grid table overflow"))?,
            )
            .ok_or(Error::InvalidData("GZD file size overflow"))?;
        if bytes.len() != expected_len {
            return Err(Error::InvalidData(
                "GZD file length does not match header and tables",
            ));
        }

        for i in 0..bush_model_count {
            let start = bush_offset + i * GZD_BUSH_PATH_BYTES;
            cstr_utf8(&bytes[start..start + GZD_BUSH_PATH_BYTES])
                .ok_or(Error::InvalidData("non-UTF-8 GZD bush model path"))?;
        }

        let grid_offsets = [high_offset, med_offset, low_offset];
        for (tier_idx, (&start, &count)) in grid_offsets.iter().zip(counts.iter()).enumerate() {
            let expected_tier = tier_idx as u8;
            let table = &bytes[start..start + count * GZD_GRID_RECORD_BYTES];
            for rec in table.chunks_exact(GZD_GRID_RECORD_BYTES) {
                let cx = read_f32(rec, 0);
                let cy = read_f32(rec, 4);
                let cz = read_f32(rec, 8);
                let radius = read_f32(rec, 12);
                if !(cx.is_finite()
                    && cy.is_finite()
                    && cz.is_finite()
                    && radius.is_finite()
                    && radius >= 0.0)
                {
                    return Err(Error::InvalidData("invalid GZD grid bounding sphere"));
                }
                let key = read_u32(rec, 16);
                if (key & 0xff) as u8 != expected_tier {
                    return Err(Error::InvalidData(
                        "GZD grid record quality byte disagrees with tier table",
                    ));
                }
            }
        }

        Ok(Self {
            bytes,
            version,
            counts,
            grid_size,
            bush_model_count,
            v6_floats,
            bush_offset,
            grid_offsets,
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    /// Cell stride byte at `+0x0e` (32 metres across observed retail zones).
    pub fn grid_size(&self) -> u8 {
        self.grid_size
    }

    /// Three trailing header floats at `+0x70..+0x7c` for versions `>= 0x0200_0600`,
    /// or `[1.0, 1.0, 1.0]` for `0x0200_0500` (matching the client default).
    pub fn header_v6_floats(&self) -> [f32; 3] {
        self.v6_floats
    }

    /// Texture stem at header slot `layer` (`0..3`, e.g. `"_grass1"`).
    pub fn texture_stem(&self, layer: usize) -> Option<&'a str> {
        if layer >= GRASS_LAYER_COUNT {
            return None;
        }
        let start = 0x10 + layer * GZD_TEXTURE_NAME_BYTES;
        cstr_utf8(&self.bytes[start..start + GZD_TEXTURE_NAME_BYTES])
    }

    pub fn texture_stems(&self) -> [&'a str; GRASS_LAYER_COUNT] {
        [
            self.texture_stem(0).unwrap_or(""),
            self.texture_stem(1).unwrap_or(""),
            self.texture_stem(2).unwrap_or(""),
        ]
    }

    /// Format the zone sprite-sheet `.tex` path for `layer` (`0..3`), matching the
    /// client's `"{grass_dir}/{stem}.tex"` rule. Returns `None` if `layer >= 3` or
    /// the slot stem is empty.
    pub fn texture_path(&self, grass_dir: &str, layer: usize) -> Option<String> {
        let stem = self.texture_stem(layer)?;
        if stem.is_empty() {
            return None;
        }
        let trimmed = grass_dir.trim_end_matches('/');
        if trimmed.is_empty() {
            Some(format!("{stem}.tex"))
        } else {
            Some(format!("{trimmed}/{stem}.tex"))
        }
    }

    pub fn bush_model_count(&self) -> usize {
        self.bush_model_count
    }

    /// Bush/plant `.mdl` path referenced by subchunk `bush_counts[index]`.
    pub fn bush_model_path(&self, index: usize) -> Option<&'a str> {
        if index >= self.bush_model_count {
            return None;
        }
        let start = self.bush_offset + index * GZD_BUSH_PATH_BYTES;
        cstr_utf8(&self.bytes[start..start + GZD_BUSH_PATH_BYTES])
    }

    pub fn bush_model_paths(&self) -> impl ExactSizeIterator<Item = &'a str> + 'a {
        let bytes = self.bytes;
        let base = self.bush_offset;
        (0..self.bush_model_count).map(move |i| {
            let start = base + i * GZD_BUSH_PATH_BYTES;
            cstr_utf8(&bytes[start..start + GZD_BUSH_PATH_BYTES]).unwrap_or("")
        })
    }

    pub fn grid_count(&self, quality: GrassQuality) -> usize {
        self.counts[quality as usize]
    }

    pub fn total_grid_count(&self) -> usize {
        self.counts[0] + self.counts[1] + self.counts[2]
    }

    pub fn grid_record(&self, quality: GrassQuality, index: usize) -> Option<GrassGridRecord> {
        let tier = quality as usize;
        if index >= self.counts[tier] {
            return None;
        }
        let start = self.grid_offsets[tier] + index * GZD_GRID_RECORD_BYTES;
        Some(decode_grid_record(
            &self.bytes[start..start + GZD_GRID_RECORD_BYTES],
        ))
    }

    pub fn grid_records(
        &self,
        quality: GrassQuality,
    ) -> impl ExactSizeIterator<Item = GrassGridRecord> + 'a {
        let tier = quality as usize;
        let start = self.grid_offsets[tier];
        let count = self.counts[tier];
        let table = &self.bytes[start..start + count * GZD_GRID_RECORD_BYTES];
        (0..count).map(move |i| {
            let at = i * GZD_GRID_RECORD_BYTES;
            decode_grid_record(&table[at..at + GZD_GRID_RECORD_BYTES])
        })
    }
}

fn decode_grid_record(rec: &[u8]) -> GrassGridRecord {
    GrassGridRecord {
        center: [read_f32(rec, 0), read_f32(rec, 4), read_f32(rec, 8)],
        radius: read_f32(rec, 12),
        grid_key: read_u32(rec, 16),
    }
}

/// Decoded 26-byte grass blade or bush instance inside a `.ggd` subchunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassInstance {
    /// Local offset from [`GrassGridData::center`] in metres (encoded as 3 × IEEE-754 `f16`).
    pub local_position: [f32; 3],
    /// Unit quaternion `[x, y, z, w]` (encoded as 4 × IEEE-754 `f16`).
    pub rotation: [f32; 4],
    /// Vertical scale factor (`+0x0e` `f16`).
    pub scale_y: f32,
    /// Horizontal X/Z scale factor (`+0x10` `f16`).
    pub scale_xz: f32,
    /// UV coordinates sampling [`COLOR_MAP_PATH`] (`+0x12..+0x16` 2 × `f16`).
    pub color_uv: [f32; 2],
    /// Sprite-sheet tile index (`+0x16`); U offset is `atlas_index as f32 * 0.125`.
    /// Retail grass instances span `0..=9` (indices `< 8` index `bend_weights` / `bend_scales`).
    pub atlas_index: u8,
    /// Raw byte `+0x17`; normalized as `v / 255.0` into grass vertex `TEXCOORD0.z`
    /// and bush instance buffer `.z`.
    pub param_17: u8,
    /// Raw byte `+0x18`; normalized as `v / 255.0` and multiplied into tuft lateral
    /// offset/spread during grass vertex generation.
    pub offset_factor: u8,
    /// Raw byte `+0x19`; written verbatim into grass vertex `COLOR.r`.
    pub param_19: u8,
}

impl GrassInstance {
    /// World-space position in metres (`grid_center + local_position`).
    pub fn world_position(self, grid_center: [f32; 3]) -> [f32; 3] {
        [
            grid_center[0] + self.local_position[0],
            grid_center[1] + self.local_position[1],
            grid_center[2] + self.local_position[2],
        ]
    }

    /// Non-uniform 3D scale `[scale_xz, scale_y, scale_xz]`.
    pub fn scale(self) -> [f32; 3] {
        [self.scale_xz, self.scale_y, self.scale_xz]
    }

    /// Sprite-sheet horizontal UV origin (`atlas_index * 0.125`).
    pub fn atlas_u_offset(self) -> f32 {
        f32::from(self.atlas_index) * 0.125
    }

    /// Normalized [`Self::param_17`] in `[0.0, 1.0]`.
    pub fn param_17_normalized(self) -> f32 {
        f32::from(self.param_17) / 255.0
    }

    /// Normalized [`Self::offset_factor`] in `[0.0, 1.0]`.
    pub fn offset_factor_normalized(self) -> f32 {
        f32::from(self.offset_factor) / 255.0
    }
}

fn decode_instance(rec: &[u8]) -> GrassInstance {
    GrassInstance {
        local_position: [
            half_to_f32(read_u16(rec, 0)),
            half_to_f32(read_u16(rec, 2)),
            half_to_f32(read_u16(rec, 4)),
        ],
        rotation: [
            half_to_f32(read_u16(rec, 6)),
            half_to_f32(read_u16(rec, 8)),
            half_to_f32(read_u16(rec, 10)),
            half_to_f32(read_u16(rec, 12)),
        ],
        scale_y: half_to_f32(read_u16(rec, 14)),
        scale_xz: half_to_f32(read_u16(rec, 16)),
        color_uv: [
            half_to_f32(read_u16(rec, 18)),
            half_to_f32(read_u16(rec, 20)),
        ],
        atlas_index: rec[22],
        param_17: rec[23],
        offset_factor: rec[24],
        param_19: rec[25],
    }
}

/// Exact-size iterator over decoded 26-byte [`GrassInstance`] records.
#[derive(Clone, Debug)]
pub struct GrassInstanceIter<'a> {
    chunks: std::slice::ChunksExact<'a, u8>,
}

impl Iterator for GrassInstanceIter<'_> {
    type Item = GrassInstance;

    fn next(&mut self) -> Option<Self::Item> {
        self.chunks.next().map(decode_instance)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.chunks.size_hint()
    }
}

impl ExactSizeIterator for GrassInstanceIter<'_> {}

#[derive(Clone, Copy, Debug)]
struct SubchunkMeta {
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    grass_counts: [u16; GRASS_LAYER_COUNT],
    bush_counts: [u16; MAX_BUSH_SLOTS],
    payload_offset: usize,
    payload_end: usize,
}

/// Borrowed view over one validated subchunk inside a [`GrassGridData`] file.
#[derive(Clone, Copy, Debug)]
pub struct GrassSubchunk<'a> {
    bytes: &'a [u8],
    index: usize,
    meta: SubchunkMeta,
}

impl<'a> GrassSubchunk<'a> {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn bounds_min(&self) -> [f32; 3] {
        self.meta.bounds_min
    }

    pub fn bounds_max(&self) -> [f32; 3] {
        self.meta.bounds_max
    }

    /// Number of packed grass blade instances per grass layer (`0..3`).
    pub fn grass_counts(&self) -> [u16; GRASS_LAYER_COUNT] {
        self.meta.grass_counts
    }

    /// Number of packed bush/plant instances per `.gzd` bush model slot (`0..32`).
    pub fn bush_counts(&self) -> [u16; MAX_BUSH_SLOTS] {
        self.meta.bush_counts
    }

    pub fn total_grass_instances(&self) -> usize {
        self.meta.grass_counts.iter().map(|&n| usize::from(n)).sum()
    }

    pub fn total_bush_instances(&self) -> usize {
        self.meta.bush_counts.iter().map(|&n| usize::from(n)).sum()
    }

    /// Iterator over grass blade instances for `layer` (`0..3`).
    pub fn grass_instances(&self, layer: usize) -> Option<GrassInstanceIter<'a>> {
        if layer >= GRASS_LAYER_COUNT {
            return None;
        }
        let skip: usize = self.meta.grass_counts[..layer]
            .iter()
            .map(|&n| usize::from(n))
            .sum();
        let count = usize::from(self.meta.grass_counts[layer]);
        let start = self.meta.payload_offset + skip * INSTANCE_BYTES;
        let end = start + count * INSTANCE_BYTES;
        Some(GrassInstanceIter {
            chunks: self.bytes[start..end].chunks_exact(INSTANCE_BYTES),
        })
    }

    /// Iterator over bush/plant instances for `bush_index` (`0..32`), indexing
    /// [`GrassZoneData::bush_model_path`].
    pub fn bush_instances(&self, bush_index: usize) -> Option<GrassInstanceIter<'a>> {
        if bush_index >= MAX_BUSH_SLOTS {
            return None;
        }
        let skip = self.total_grass_instances()
            + self.meta.bush_counts[..bush_index]
                .iter()
                .map(|&n| usize::from(n))
                .sum::<usize>();
        let count = usize::from(self.meta.bush_counts[bush_index]);
        let start = self.meta.payload_offset + skip * INSTANCE_BYTES;
        let end = start + count * INSTANCE_BYTES;
        Some(GrassInstanceIter {
            chunks: self.bytes[start..end].chunks_exact(INSTANCE_BYTES),
        })
    }

    /// Raw packed instance bytes for this subchunk (`total_instances * 26`).
    pub fn raw_instance_bytes(&self) -> &'a [u8] {
        &self.bytes[self.meta.payload_offset..self.meta.payload_end]
    }
}

/// Borrowed view over a validated `.ggd` procedural grass grid cell file.
#[derive(Clone, Copy, Debug)]
pub struct GrassGridData<'a> {
    bytes: &'a [u8],
    version: u32,
    subchunk_count: usize,
    density_nibbles: u16,
    offset_min: [f32; GRASS_LAYER_COUNT],
    offset_max: [f32; GRASS_LAYER_COUNT],
    angle_min: [f32; GRASS_LAYER_COUNT],
    angle_max: [f32; GRASS_LAYER_COUNT],
    center: [f32; 3],
    bend_weights: [u8; 8],
    bend_scales: [u8; 8],
    subchunks: [Option<SubchunkMeta>; MAX_SUBCHUNKS],
}

impl<'a> GrassGridData<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let base = bytes
            .get(..GGD_BASE_HEADER_BYTES)
            .ok_or(Error::InvalidData("truncated GGD header"))?;
        let magic = read_u32(base, 0);
        if magic != GGD_MAGIC && magic != GGD_MAGIC_ALT {
            return Err(Error::InvalidData("bad GGD magic"));
        }
        let version = read_u32(base, 4);
        let subchunk_count = usize::from(read_u16(base, 8));
        if subchunk_count > MAX_SUBCHUNKS {
            return Err(Error::InvalidData("GGD subchunk count exceeds 8"));
        }
        let raw_nibbles = read_u16(base, 10);
        let density_nibbles = if version <= 0x0200_0700 {
            GGD_DEFAULT_DENSITY_NIBBLES
        } else {
            raw_nibbles
        };

        let mut offsets = [0usize; MAX_SUBCHUNKS];
        for (i, slot) in offsets.iter_mut().enumerate() {
            *slot = read_u32(base, 0x0c + i * 4) as usize;
        }

        let offset_min = [
            half_to_f32(read_u16(base, 0x2c)),
            half_to_f32(read_u16(base, 0x2e)),
            half_to_f32(read_u16(base, 0x30)),
        ];
        let offset_max = [
            half_to_f32(read_u16(base, 0x32)),
            half_to_f32(read_u16(base, 0x34)),
            half_to_f32(read_u16(base, 0x36)),
        ];
        let angle_min = [
            half_to_f32(read_u16(base, 0x38)),
            half_to_f32(read_u16(base, 0x3a)),
            half_to_f32(read_u16(base, 0x3c)),
        ];
        let angle_max = [
            half_to_f32(read_u16(base, 0x3e)),
            half_to_f32(read_u16(base, 0x40)),
            half_to_f32(read_u16(base, 0x42)),
        ];
        let center = [
            read_f32(base, 0x44),
            read_f32(base, 0x48),
            read_f32(base, 0x4c),
        ];
        if !offset_min
            .iter()
            .chain(offset_max.iter())
            .chain(angle_min.iter())
            .chain(angle_max.iter())
            .chain(center.iter())
            .all(|v| v.is_finite())
        {
            return Err(Error::InvalidData("non-finite float in GGD header"));
        }

        let (header_len, bend_weights, bend_scales) = if version >= 0x0200_0500 {
            let ext = bytes
                .get(GGD_BASE_HEADER_BYTES..GGD_V5_HEADER_BYTES)
                .ok_or(Error::InvalidData("truncated GGD v5 header extension"))?;
            let w: [u8; 8] = ext[0..8].try_into().unwrap();
            let s: [u8; 8] = ext[8..16].try_into().unwrap();
            (GGD_V5_HEADER_BYTES, w, s)
        } else {
            (GGD_BASE_HEADER_BYTES, [0; 8], [0; 8])
        };

        let subchunk_header_len = if version >= 0x0200_0700 || version == 0x0200_0402 {
            0x64
        } else if version == 0x0200_0600 || version == 0x0200_0401 {
            0x44
        } else {
            0x40
        };

        let mut subchunks = [None; MAX_SUBCHUNKS];
        let mut total_instances = 0usize;
        let mut occupied_ranges: [(usize, usize); MAX_SUBCHUNKS] = [(0, 0); MAX_SUBCHUNKS];

        for i in 0..subchunk_count {
            let off = offsets[i];
            if off < header_len {
                return Err(Error::InvalidData("GGD subchunk offset overlaps header"));
            }
            let sub = bytes
                .get(off..)
                .and_then(|s| s.get(..subchunk_header_len))
                .ok_or(Error::InvalidData("truncated GGD subchunk header"))?;
            if read_u32(sub, 0) != SUBCHUNK_MAGIC {
                return Err(Error::InvalidData("bad GGD subchunk magic"));
            }
            let bounds_min = [read_f32(sub, 4), read_f32(sub, 8), read_f32(sub, 12)];
            let bounds_max = [read_f32(sub, 16), read_f32(sub, 20), read_f32(sub, 24)];
            for axis in 0..3 {
                if !(bounds_min[axis].is_finite()
                    && bounds_max[axis].is_finite()
                    && bounds_min[axis] <= bounds_max[axis])
                {
                    return Err(Error::InvalidData("invalid GGD subchunk bounds"));
                }
            }

            let mut grass_counts = [0u16; GRASS_LAYER_COUNT];
            let mut bush_counts = [0u16; MAX_BUSH_SLOTS];
            match subchunk_header_len {
                0x64 => {
                    for (j, dst) in grass_counts.iter_mut().enumerate() {
                        *dst = read_u16(sub, 0x1c + j * 2);
                    }
                    for (j, dst) in bush_counts.iter_mut().enumerate() {
                        *dst = read_u16(sub, 0x22 + j * 2);
                    }
                }
                0x44 => {
                    for (j, dst) in grass_counts.iter_mut().enumerate() {
                        *dst = read_u16(sub, 0x1c + j * 2);
                    }
                    for (j, dst) in bush_counts[..16].iter_mut().enumerate() {
                        *dst = read_u16(sub, 0x22 + j * 2);
                    }
                }
                _ => {
                    grass_counts[0] = read_u16(sub, 0x1c);
                    grass_counts[1] = read_u16(sub, 0x1e);
                    for (j, dst) in bush_counts[..16].iter_mut().enumerate() {
                        *dst = read_u16(sub, 0x20 + j * 2);
                    }
                }
            }

            let sub_instances = grass_counts
                .iter()
                .chain(bush_counts.iter())
                .try_fold(0usize, |acc, &n| acc.checked_add(usize::from(n)))
                .ok_or(Error::InvalidData("GGD instance count overflow"))?;
            total_instances = total_instances
                .checked_add(sub_instances)
                .ok_or(Error::InvalidData("GGD total instance count overflow"))?;
            if total_instances > limits.max_instances {
                return Err(Error::BudgetExceeded("instance count"));
            }

            let payload_offset = off
                .checked_add(subchunk_header_len)
                .ok_or(Error::InvalidData("GGD subchunk offset overflow"))?;
            let payload_bytes = sub_instances
                .checked_mul(INSTANCE_BYTES)
                .ok_or(Error::InvalidData("GGD payload byte overflow"))?;
            let payload_end = payload_offset
                .checked_add(payload_bytes)
                .ok_or(Error::InvalidData("GGD payload end overflow"))?;
            let payload = bytes
                .get(payload_offset..payload_end)
                .ok_or(Error::InvalidData("truncated GGD instance payload"))?;

            // Validate that every decoded half-float inside every instance is finite.
            for rec in payload.chunks_exact(INSTANCE_BYTES) {
                for half_idx in 0..11 {
                    if !half_to_f32(read_u16(rec, half_idx * 2)).is_finite() {
                        return Err(Error::InvalidData("non-finite half-float in GGD instance"));
                    }
                }
            }

            // Ensure subchunks do not overlap each other.
            for &(prev_start, prev_end) in &occupied_ranges[..i] {
                if off < prev_end && prev_start < payload_end {
                    return Err(Error::InvalidData("overlapping GGD subchunks"));
                }
            }
            occupied_ranges[i] = (off, payload_end);
            subchunks[i] = Some(SubchunkMeta {
                bounds_min,
                bounds_max,
                grass_counts,
                bush_counts,
                payload_offset,
                payload_end,
            });
        }

        Ok(Self {
            bytes,
            version,
            subchunk_count,
            density_nibbles,
            offset_min,
            offset_max,
            angle_min,
            angle_max,
            center,
            bend_weights,
            bend_scales,
            subchunks,
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn subchunk_count(&self) -> usize {
        self.subchunk_count
    }

    /// Packed 4-bit density scale indices for the 3 grass layers (`0x0555` for `version <= 0x0200_0700`).
    pub fn density_nibbles(&self) -> u16 {
        self.density_nibbles
    }

    /// Decoded per-layer density scales from [`DENSITY_SCALE_TABLE`].
    /// Out-of-range nibbles (`>= 11`) fall back to `1.0`.
    pub fn layer_density_scales(&self) -> [f32; GRASS_LAYER_COUNT] {
        let lookup = |shift: u32| -> f32 {
            let idx = usize::from((self.density_nibbles >> shift) & 0x0f);
            DENSITY_SCALE_TABLE.get(idx).copied().unwrap_or(1.0)
        };
        [lookup(0), lookup(4), lookup(8)]
    }

    /// Minimum lateral tuft offset per grass layer (`+0x2c..+0x32`).
    pub fn offset_min(&self) -> [f32; GRASS_LAYER_COUNT] {
        self.offset_min
    }

    /// Maximum lateral tuft offset per grass layer (`+0x32..+0x38`).
    pub fn offset_max(&self) -> [f32; GRASS_LAYER_COUNT] {
        self.offset_max
    }

    /// Minimum crossed-quad Y rotation angle in radians per grass layer (`+0x38..+0x3e`).
    pub fn angle_min(&self) -> [f32; GRASS_LAYER_COUNT] {
        self.angle_min
    }

    /// Maximum crossed-quad Y rotation angle in radians per grass layer (`+0x3e..+0x44`).
    pub fn angle_max(&self) -> [f32; GRASS_LAYER_COUNT] {
        self.angle_max
    }

    /// World-space grid origin `(x, y, z)` in metres added to each instance's local position.
    pub fn center(&self) -> [f32; 3] {
        self.center
    }

    /// Raw per-atlas-slot (`0..8`) bend weight bytes (`+0x50..+0x58`).
    pub fn bend_weights_raw(&self) -> [u8; 8] {
        self.bend_weights
    }

    /// Raw per-atlas-slot (`0..8`) bend scale bytes (`+0x58..+0x60`).
    pub fn bend_scales_raw(&self) -> [u8; 8] {
        self.bend_scales
    }

    /// Normalized per-atlas-slot bend weights (`raw / 255.0`).
    pub fn bend_weights(&self) -> [f32; 8] {
        self.bend_weights.map(|v| f32::from(v) / 255.0)
    }

    /// Decoded per-atlas-slot bend length scales (`1.0 + (raw / 255.0) * 0.5`).
    pub fn bend_scales(&self) -> [f32; 8] {
        self.bend_scales.map(|v| 1.0 + (f32::from(v) / 255.0) * 0.5)
    }

    pub fn subchunk(&self, index: usize) -> Option<GrassSubchunk<'a>> {
        let meta = (*self.subchunks.get(index)?)?;
        Some(GrassSubchunk {
            bytes: self.bytes,
            index,
            meta,
        })
    }

    pub fn subchunks(&self) -> impl ExactSizeIterator<Item = GrassSubchunk<'a>> + 'a {
        let bytes = self.bytes;
        let metas = self.subchunks;
        (0..self.subchunk_count).map(move |index| GrassSubchunk {
            bytes,
            index,
            meta: metas[index].expect("validated subchunk metadata"),
        })
    }

    pub fn total_grass_instances(&self) -> usize {
        self.subchunks()
            .map(|sub| sub.total_grass_instances())
            .sum()
    }

    pub fn total_bush_instances(&self) -> usize {
        self.subchunks().map(|sub| sub.total_bush_instances()).sum()
    }
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    f32::from_bits(read_u32(b, off))
}

fn cstr_utf8(slot: &[u8]) -> Option<&str> {
    let end = slot.iter().position(|&b| b == 0).unwrap_or(slot.len());
    std::str::from_utf8(&slot[..end]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f32_to_half(v: f32) -> u16 {
        let bits = v.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let exp = ((bits >> 23) & 0xff) as i32;
        let frac = bits & 0x007f_ffff;
        if exp == 0 {
            return sign;
        }
        if exp == 0xff {
            return sign | 0x7c00 | if frac != 0 { 1 } else { 0 };
        }
        let half_exp = exp - 127 + 15;
        if half_exp <= 0 {
            return sign;
        }
        if half_exp >= 31 {
            return sign | 0x7c00;
        }
        sign | ((half_exp as u16) << 10) | ((frac >> 13) as u16)
    }

    fn build_gzd(
        version: u32,
        bushes: &[&str],
        tiers: [&[GrassGridRecord]; 3],
        v6_floats: [f32; 3],
    ) -> Vec<u8> {
        let header_len = if version >= GZD_V6_VERSION {
            GZD_V6_HEADER_BYTES
        } else {
            GZD_BASE_HEADER_BYTES
        };
        let mut out = vec![0u8; header_len];
        out[0..4].copy_from_slice(&GZD_MAGIC.to_le_bytes());
        out[4..8].copy_from_slice(&version.to_le_bytes());
        out[8..10].copy_from_slice(&(tiers[0].len() as u16).to_le_bytes());
        out[10..12].copy_from_slice(&(tiers[1].len() as u16).to_le_bytes());
        out[12..14].copy_from_slice(&(tiers[2].len() as u16).to_le_bytes());
        out[14] = 32;
        out[15] = bushes.len() as u8;
        for (i, stem) in ["_grass1", "_grass2", "_grass3"].into_iter().enumerate() {
            let start = 0x10 + i * 32;
            out[start..start + stem.len()].copy_from_slice(stem.as_bytes());
        }
        if version >= GZD_V6_VERSION {
            for (i, f) in v6_floats.into_iter().enumerate() {
                out[0x70 + i * 4..0x74 + i * 4].copy_from_slice(&f.to_le_bytes());
            }
        }
        for path in bushes {
            let mut slot = [0u8; GZD_BUSH_PATH_BYTES];
            slot[..path.len()].copy_from_slice(path.as_bytes());
            out.extend_from_slice(&slot);
        }
        for tier in tiers {
            for rec in tier {
                for f in rec.center {
                    out.extend_from_slice(&f.to_le_bytes());
                }
                out.extend_from_slice(&rec.radius.to_le_bytes());
                out.extend_from_slice(&rec.grid_key.to_le_bytes());
            }
        }
        out
    }

    fn encode_instance(inst: GrassInstance) -> [u8; INSTANCE_BYTES] {
        let mut out = [0u8; INSTANCE_BYTES];
        let halves = [
            inst.local_position[0],
            inst.local_position[1],
            inst.local_position[2],
            inst.rotation[0],
            inst.rotation[1],
            inst.rotation[2],
            inst.rotation[3],
            inst.scale_y,
            inst.scale_xz,
            inst.color_uv[0],
            inst.color_uv[1],
        ];
        for (i, v) in halves.into_iter().enumerate() {
            out[i * 2..i * 2 + 2].copy_from_slice(&f32_to_half(v).to_le_bytes());
        }
        out[22] = inst.atlas_index;
        out[23] = inst.param_17;
        out[24] = inst.offset_factor;
        out[25] = inst.param_19;
        out
    }

    fn build_ggd(version: u32, inst: GrassInstance, bush_inst: GrassInstance) -> Vec<u8> {
        let header_len = if version >= 0x0200_0500 {
            GGD_V5_HEADER_BYTES
        } else {
            GGD_BASE_HEADER_BYTES
        };
        let mut out = vec![0u8; header_len];
        out[0..4].copy_from_slice(&GGD_MAGIC.to_le_bytes());
        out[4..8].copy_from_slice(&version.to_le_bytes());
        out[8..10].copy_from_slice(&1u16.to_le_bytes());
        out[10..12].copy_from_slice(&0x0654u16.to_le_bytes());
        out[12..16].copy_from_slice(&(header_len as u32).to_le_bytes());
        let hparams = [
            0.0, 0.0, 0.5, 0.5, 0.25, 2.0, 0.0, 0.0, 0.0, 0.125, 0.25, 1.0,
        ];
        for (i, v) in hparams.into_iter().enumerate() {
            out[0x2c + i * 2..0x2e + i * 2].copy_from_slice(&f32_to_half(v).to_le_bytes());
        }
        for (i, v) in [-100.0f32, 10.0, 50.0].into_iter().enumerate() {
            out[0x44 + i * 4..0x48 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        if version >= 0x0200_0500 {
            out[0x50..0x58].fill(63);
            out[0x58..0x60].fill(255);
        }

        let sub_len = if version >= 0x0200_0700 || version == 0x0200_0402 {
            0x64
        } else if version == 0x0200_0600 || version == 0x0200_0401 {
            0x44
        } else {
            0x40
        };
        let mut sub = vec![0u8; sub_len];
        sub[0..4].copy_from_slice(&SUBCHUNK_MAGIC.to_le_bytes());
        for (i, v) in [-110.0f32, 5.0, 40.0, -90.0, 20.0, 60.0]
            .into_iter()
            .enumerate()
        {
            sub[4 + i * 4..8 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        sub[0x1c..0x1e].copy_from_slice(&1u16.to_le_bytes()); // grass layer 0: 1 instance
        if sub_len == 0x40 {
            sub[0x20..0x22].copy_from_slice(&1u16.to_le_bytes()); // bush slot 0: 1 instance
        } else {
            sub[0x22..0x24].copy_from_slice(&1u16.to_le_bytes()); // bush slot 0: 1 instance
        }
        out.extend_from_slice(&sub);
        out.extend_from_slice(&encode_instance(inst));
        out.extend_from_slice(&encode_instance(bush_inst));
        out
    }

    #[test]
    fn parses_gzd_v5_and_v6_and_formats_paths() {
        let h = [GrassGridRecord {
            center: [-670.0, 56.0, -222.0],
            radius: 28.0,
            grid_key: (1 << 24) | (3 << 16) | (10 << 8),
        }];
        let m = [GrassGridRecord {
            center: [-670.0, 56.0, -222.0],
            radius: 28.0,
            grid_key: (1 << 24) | (3 << 16) | (10 << 8) | 1,
        }];
        let l = [GrassGridRecord {
            center: [-670.0, 56.0, -222.0],
            radius: 28.0,
            grid_key: (1 << 24) | (3 << 16) | (10 << 8) | 2,
        }];
        let data = build_gzd(
            GZD_V6_VERSION,
            &["bg/ffxiv/fst_f1/fld/f1f1/bgparts/f1f1_p1_plan1.mdl"],
            [&h, &m, &l],
            [1.0, 1.25, 0.75],
        );
        let gzd = GrassZoneData::parse(&data).unwrap();
        assert_eq!(gzd.version(), GZD_V6_VERSION);
        assert_eq!(gzd.grid_size(), 32);
        assert_eq!(gzd.header_v6_floats(), [1.0, 1.25, 0.75]);
        assert_eq!(gzd.texture_stems(), ["_grass1", "_grass2", "_grass3"]);
        assert_eq!(
            gzd.texture_path("bg/ffxiv/fst_f1/fld/f1f1/grass", 0)
                .as_deref(),
            Some("bg/ffxiv/fst_f1/fld/f1f1/grass/_grass1.tex")
        );
        assert_eq!(
            gzd.bush_model_paths().collect::<Vec<_>>(),
            ["bg/ffxiv/fst_f1/fld/f1f1/bgparts/f1f1_p1_plan1.mdl"]
        );
        let rec = gzd.grid_record(GrassQuality::High, 0).unwrap();
        assert_eq!((rec.x(), rec.y(), rec.z()), (1, 3, 10));
        assert_eq!(rec.filename().as_deref(), Some("001_003_010_h.ggd"));
        assert_eq!(
            rec.path("bg/ffxiv/fst_f1/fld/f1f1/grass/").as_deref(),
            Some("bg/ffxiv/fst_f1/fld/f1f1/grass/001_003_010_h.ggd")
        );
        assert_eq!(
            zone_data_path("bg/ffxiv/fst_f1/fld/f1f1"),
            "bg/ffxiv/fst_f1/fld/f1f1/grass/grass_zone_data.gzd"
        );
        assert_eq!(
            grass_dir_from_zone_data("bg/ffxiv/fst_f1/fld/f1f1/grass/grass_zone_data.gzd"),
            Some("bg/ffxiv/fst_f1/fld/f1f1/grass")
        );

        let v5 = build_gzd(GZD_MIN_VERSION, &[], [&h, &[], &[]], [0.0; 3]);
        let gzd5 = GrassZoneData::parse(&v5).unwrap();
        assert_eq!(gzd5.header_v6_floats(), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn parses_ggd_versions_and_instances() {
        let grass = GrassInstance {
            local_position: [2.0, 1.5, -3.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale_y: 1.0,
            scale_xz: 2.0,
            color_uv: [0.5, 0.25],
            atlas_index: 3,
            param_17: 255,
            offset_factor: 127,
            param_19: 1,
        };
        let bush = GrassInstance {
            local_position: [-4.0, 0.5, 6.0],
            rotation: [0.0, 1.0, 0.0, 0.0],
            scale_y: 1.5,
            scale_xz: 1.5,
            color_uv: [0.25, 0.75],
            atlas_index: 0,
            param_17: 128,
            offset_factor: 0,
            param_19: 0,
        };
        for ver in [0x0200_0400, 0x0200_0600, 0x0200_0700, 0x0200_0800] {
            let bytes = build_ggd(ver, grass, bush);
            let ggd = GrassGridData::parse(&bytes).unwrap();
            assert_eq!(ggd.version(), ver);
            assert_eq!(ggd.center(), [-100.0, 10.0, 50.0]);
            if ver <= 0x0200_0700 {
                assert_eq!(ggd.density_nibbles(), 0x0555);
                assert_eq!(ggd.layer_density_scales(), [1.0, 1.0, 1.0]);
            } else {
                assert_eq!(ggd.density_nibbles(), 0x0654);
                assert_eq!(ggd.layer_density_scales(), [0.8, 1.0, 1.2]);
            }
            if ver >= 0x0200_0500 {
                assert_eq!(ggd.bend_weights_raw(), [63; 8]);
                assert_eq!(ggd.bend_scales(), [1.5; 8]);
            } else {
                assert_eq!(ggd.bend_weights_raw(), [0; 8]);
                assert_eq!(ggd.bend_scales(), [1.0; 8]);
            }
            assert_eq!(ggd.total_grass_instances(), 1);
            assert_eq!(ggd.total_bush_instances(), 1);
            let sub = ggd.subchunk(0).unwrap();
            let g = sub.grass_instances(0).unwrap().next().unwrap();
            assert_eq!(g.world_position(ggd.center()), [-98.0, 11.5, 47.0]);
            assert_eq!(g.scale(), [2.0, 1.0, 2.0]);
            assert_eq!(g.atlas_u_offset(), 0.375);
            assert_eq!(g.param_17_normalized(), 1.0);
            let b = sub.bush_instances(0).unwrap().next().unwrap();
            assert_eq!(b.world_position(ggd.center()), [-104.0, 10.5, 56.0]);
        }
    }

    #[test]
    fn rejects_malformed_gzd_and_ggd() {
        let mut bad_ver = build_gzd(GZD_MIN_VERSION, &[], [&[], &[], &[]], [1.0; 3]);
        bad_ver[4..8].copy_from_slice(&0x0200_0400u32.to_le_bytes());
        assert_eq!(
            GrassZoneData::parse(&bad_ver).unwrap_err(),
            Error::UnsupportedVersion(0x0200_0400)
        );

        let valid_gzd = build_gzd(GZD_V6_VERSION, &[], [&[], &[], &[]], [1.0; 3]);
        for end in 0..valid_gzd.len() {
            assert!(GrassZoneData::parse(&valid_gzd[..end]).is_err());
        }

        let dummy = GrassInstance {
            local_position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale_y: 1.0,
            scale_xz: 1.0,
            color_uv: [0.0; 2],
            atlas_index: 0,
            param_17: 0,
            offset_factor: 0,
            param_19: 0,
        };
        let valid_ggd = build_ggd(0x0200_0800, dummy, dummy);
        for end in 0..valid_ggd.len() {
            assert!(GrassGridData::parse(&valid_ggd[..end]).is_err());
        }
        assert!(matches!(
            GrassGridData::parse_with_limits(
                &valid_ggd,
                Limits {
                    max_instances: 1,
                    ..Limits::default()
                }
            ),
            Err(Error::BudgetExceeded(_))
        ));
    }
}
