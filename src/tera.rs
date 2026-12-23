//! Bounded zero-copy reader for Win32 `bgplate/terrain.tera` plate tables.
//!
//! A `terrain.tera` file begins with a 52-byte little-endian header:
//! - `+0x00`: version (`u32`, `0x0100_0003` / `[3, 0, 0, 1]`)
//! - `+0x04`: plate count (`u32`)
//! - `+0x08`: plate size in world metres (`u32`, non-zero)
//! - `+0x0c..+0x34`: 40 bytes of additional header metadata (preserved raw via [`Tera::header_tail`])
//!
//! Immediately following the header are `plate_count` 4-byte plate records
//! `(x: i16, z: i16)`. The zero-based plate record index corresponds to the
//! `bgplate/{index:04}.mdl` terrain plate mesh file.

use std::fmt;

/// Expected little-endian version word (`[3, 0, 0, 1]`).
pub const VERSION: u32 = 0x0100_0003;

const HEADER_BYTES: usize = 52;
const PLATE_RECORD_BYTES: usize = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    UnsupportedVersion(u32),
    DuplicatePlate { x: i16, z: i16 },
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid TERA data: {reason}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported TERA version {v:#010x}"),
            Self::DuplicatePlate { x, z } => {
                write!(f, "duplicate TERA plate coordinate ({x}, {z})")
            }
            Self::BudgetExceeded(what) => write!(f, "TERA {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_plates: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 4 * 1024 * 1024,
            max_plates: 65_536,
        }
    }
}

/// One terrain plate cell in signed grid coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Plate {
    /// Zero-based index into the plate table (matches `bgplate/{index:04}.mdl`).
    pub index: usize,
    /// Signed grid X coordinate (`i16`).
    pub x: i16,
    /// Signed grid Z coordinate (`i16`).
    pub z: i16,
}

impl Plate {
    /// Center of this plate in FFXIV `(x, z)` world coordinates, in metres.
    ///
    /// Cell `(0, 0)` covers `[0, plate_size]`, and cell `(-1, -1)` covers
    /// `[-plate_size, 0]`, so its center is `(-0.5 * plate_size, -0.5 * plate_size)`.
    pub fn center(&self, plate_size: u32) -> [f32; 2] {
        let size = plate_size as f32;
        [
            (f32::from(self.x) + 0.5) * size,
            (f32::from(self.z) + 0.5) * size,
        ]
    }

    /// World-space `[min, max]` `(x, z)` bounds of this plate, in metres.
    pub fn world_bounds(&self, plate_size: u32) -> ([f32; 2], [f32; 2]) {
        let size = i64::from(plate_size);
        let min_x = (i64::from(self.x) * size) as f32;
        let min_z = (i64::from(self.z) * size) as f32;
        let max_x = ((i64::from(self.x) + 1) * size) as f32;
        let max_z = ((i64::from(self.z) + 1) * size) as f32;
        ([min_x, min_z], [max_x, max_z])
    }

    /// Relative filename of the plate's MDL mesh (e.g. `"0000.mdl"`).
    pub fn model_filename(&self) -> String {
        format!("{:04}.mdl", self.index)
    }
}

/// Inclusive signed grid bounds across all plates in a [`Tera`] table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridBounds {
    pub min_x: i16,
    pub max_x: i16,
    pub min_z: i16,
    pub max_z: i16,
}

impl GridBounds {
    /// Number of grid columns spanned (`max_x - min_x + 1`).
    pub fn width_plates(&self) -> u32 {
        (i32::from(self.max_x) - i32::from(self.min_x) + 1) as u32
    }

    /// Number of grid rows spanned (`max_z - min_z + 1`).
    pub fn depth_plates(&self) -> u32 {
        (i32::from(self.max_z) - i32::from(self.min_z) + 1) as u32
    }

    /// Minimum `(x, z)` corner in FFXIV world metres.
    pub fn world_min(&self, plate_size: u32) -> [f32; 2] {
        let size = i64::from(plate_size);
        [
            (i64::from(self.min_x) * size) as f32,
            (i64::from(self.min_z) * size) as f32,
        ]
    }

    /// Maximum `(x, z)` corner in FFXIV world metres.
    pub fn world_max(&self, plate_size: u32) -> [f32; 2] {
        let size = i64::from(plate_size);
        [
            ((i64::from(self.max_x) + 1) * size) as f32,
            ((i64::from(self.max_z) + 1) * size) as f32,
        ]
    }
}

/// Format a `bgplate/{index:04}.mdl` SqPack path given a zone root (with or without trailing `/`).
///
/// For example, `bgplate_model_path("bg/ffxiv/fst_f1/twn/f1t2", 7)` returns
/// `"bg/ffxiv/fst_f1/twn/f1t2/bgplate/0007.mdl"`.
pub fn bgplate_model_path(zone_root: &str, plate_index: usize) -> String {
    let trimmed = zone_root.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("bgplate/{plate_index:04}.mdl")
    } else {
        format!("{trimmed}/bgplate/{plate_index:04}.mdl")
    }
}

/// Derive a `bgplate/{index:04}.mdl` SqPack path from its sibling `.../terrain.tera` path.
///
/// Returns `None` if `tera_path` does not end with `"/terrain.tera"`.
pub fn plate_model_path_from_tera(tera_path: &str, plate_index: usize) -> Option<String> {
    let dir = tera_path.strip_suffix("/terrain.tera")?;
    Some(format!("{dir}/{plate_index:04}.mdl"))
}

/// Borrowed view over a validated `terrain.tera` table.
#[derive(Clone, Copy, Debug)]
pub struct Tera<'a> {
    bytes: &'a [u8],
    version: u32,
    plate_count: usize,
    plate_size: u32,
}

impl<'a> Tera<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let header = bytes
            .get(..HEADER_BYTES)
            .ok_or(Error::InvalidData("truncated TERA header"))?;
        let version = u32::from_le_bytes(header[0..4].try_into().unwrap());
        if version != VERSION {
            return Err(Error::UnsupportedVersion(version));
        }
        let plate_count = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        if plate_count > limits.max_plates {
            return Err(Error::BudgetExceeded("plate count"));
        }
        let plate_size = u32::from_le_bytes(header[8..12].try_into().unwrap());
        if plate_size == 0 {
            return Err(Error::InvalidData("zero plate size"));
        }
        let table_bytes = plate_count
            .checked_mul(PLATE_RECORD_BYTES)
            .ok_or(Error::InvalidData("plate table size overflow"))?;
        let expected_len = HEADER_BYTES
            .checked_add(table_bytes)
            .ok_or(Error::InvalidData("file size overflow"))?;
        if bytes.len() != expected_len {
            return Err(Error::InvalidData(
                "file length does not match header and plate table",
            ));
        }

        // Validate unique (x, z) coordinates without assuming ordering.
        if plate_count > 1 {
            let mut coords = Vec::new();
            coords
                .try_reserve_exact(plate_count)
                .map_err(|_| Error::BudgetExceeded("plate verification"))?;
            for rec in bytes[HEADER_BYTES..].chunks_exact(PLATE_RECORD_BYTES) {
                let x = i16::from_le_bytes([rec[0], rec[1]]);
                let z = i16::from_le_bytes([rec[2], rec[3]]);
                coords.push((x, z));
            }
            coords.sort_unstable();
            for pair in coords.windows(2) {
                if pair[0] == pair[1] {
                    return Err(Error::DuplicatePlate {
                        x: pair[0].0,
                        z: pair[0].1,
                    });
                }
            }
        }

        Ok(Self {
            bytes,
            version,
            plate_count,
            plate_size,
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn plate_count(&self) -> usize {
        self.plate_count
    }

    pub fn plate_size(&self) -> u32 {
        self.plate_size
    }

    /// Raw bytes `12..52` of the 52-byte header.
    pub fn header_tail(&self) -> &'a [u8; 40] {
        self.bytes[12..HEADER_BYTES].try_into().unwrap()
    }

    pub fn plate(&self, index: usize) -> Option<Plate> {
        if index >= self.plate_count {
            return None;
        }
        let at = HEADER_BYTES + index * PLATE_RECORD_BYTES;
        let rec = &self.bytes[at..at + PLATE_RECORD_BYTES];
        Some(Plate {
            index,
            x: i16::from_le_bytes([rec[0], rec[1]]),
            z: i16::from_le_bytes([rec[2], rec[3]]),
        })
    }

    pub fn plates(&self) -> impl ExactSizeIterator<Item = Plate> + 'a {
        let table = &self.bytes[HEADER_BYTES..];
        (0..self.plate_count).map(move |index| {
            let at = index * PLATE_RECORD_BYTES;
            Plate {
                index,
                x: i16::from_le_bytes([table[at], table[at + 1]]),
                z: i16::from_le_bytes([table[at + 2], table[at + 3]]),
            }
        })
    }

    /// Look up a plate's zero-based index by signed `(x, z)` grid coordinate.
    pub fn plate_index(&self, x: i16, z: i16) -> Option<usize> {
        self.plates()
            .find(|plate| plate.x == x && plate.z == z)
            .map(|plate| plate.index)
    }

    /// World-space `(x, z)` center of plate `index`, in metres.
    pub fn plate_center(&self, index: usize) -> Option<[f32; 2]> {
        self.plate(index).map(|plate| plate.center(self.plate_size))
    }

    /// Inclusive grid bounds across all plates, or `None` when `plate_count() == 0`.
    pub fn grid_bounds(&self) -> Option<GridBounds> {
        let mut iter = self.plates();
        let first = iter.next()?;
        let mut bounds = GridBounds {
            min_x: first.x,
            max_x: first.x,
            min_z: first.z,
            max_z: first.z,
        };
        for plate in iter {
            bounds.min_x = bounds.min_x.min(plate.x);
            bounds.max_x = bounds.max_x.max(plate.x);
            bounds.min_z = bounds.min_z.min(plate.z);
            bounds.max_z = bounds.max_z.max(plate.z);
        }
        Some(bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_tera(version: u32, plate_size: u32, cells: &[(i16, i16)]) -> Vec<u8> {
        let mut out = vec![0_u8; HEADER_BYTES];
        out[0..4].copy_from_slice(&version.to_le_bytes());
        out[4..8].copy_from_slice(&(cells.len() as u32).to_le_bytes());
        out[8..12].copy_from_slice(&plate_size.to_le_bytes());
        for &(x, z) in cells {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&z.to_le_bytes());
        }
        out
    }

    #[test]
    fn parses_negative_quadrant_grid_and_bounds() {
        let data = build_tera(VERSION, 128, &[(0, 0), (-1, 0), (-3, -2), (2, 1)]);
        let tera = Tera::parse(&data).unwrap();
        assert_eq!(tera.version(), VERSION);
        assert_eq!(tera.plate_count(), 4);
        assert_eq!(tera.plate_size(), 128);
        assert_eq!(tera.plate_center(0), Some([64.0, 64.0]));
        assert_eq!(tera.plate_center(1), Some([-64.0, 64.0]));
        assert_eq!(tera.plate_center(2), Some([-320.0, -192.0]));
        assert_eq!(tera.plate_index(-3, -2), Some(2));
        assert_eq!(tera.plate_index(9, 9), None);

        let p2 = tera.plate(2).unwrap();
        assert_eq!(p2.world_bounds(128), ([-384.0, -256.0], [-256.0, -128.0]));
        assert_eq!(p2.model_filename(), "0002.mdl");

        let bounds = tera.grid_bounds().unwrap();
        assert_eq!(
            bounds,
            GridBounds {
                min_x: -3,
                max_x: 2,
                min_z: -2,
                max_z: 1,
            }
        );
        assert_eq!((bounds.width_plates(), bounds.depth_plates()), (6, 4));
        assert_eq!(bounds.world_min(128), [-384.0, -256.0]);
        assert_eq!(bounds.world_max(128), [384.0, 256.0]);
    }

    #[test]
    fn formats_bgplate_model_paths() {
        assert_eq!(
            bgplate_model_path("bg/ffxiv/fst_f1/twn/f1t2", 7),
            "bg/ffxiv/fst_f1/twn/f1t2/bgplate/0007.mdl"
        );
        assert_eq!(
            bgplate_model_path("bg/ffxiv/fst_f1/twn/f1t2/", 123),
            "bg/ffxiv/fst_f1/twn/f1t2/bgplate/0123.mdl"
        );
        assert_eq!(
            plate_model_path_from_tera("bg/ffxiv/fst_f1/twn/f1t2/bgplate/terrain.tera", 0),
            Some("bg/ffxiv/fst_f1/twn/f1t2/bgplate/0000.mdl".to_owned())
        );
        assert_eq!(
            plate_model_path_from_tera("bg/ffxiv/fst_f1/twn/f1t2/other.tera", 0),
            None
        );
    }

    #[test]
    fn handles_empty_plate_table() {
        let data = build_tera(VERSION, 64, &[]);
        let tera = Tera::parse(&data).unwrap();
        assert_eq!(tera.plate_count(), 0);
        assert_eq!(tera.plate(0), None);
        assert_eq!(tera.grid_bounds(), None);
    }

    #[test]
    fn rejects_invalid_version_size_length_and_duplicates() {
        assert_eq!(
            Tera::parse(&build_tera(0x0100_0002, 128, &[])).unwrap_err(),
            Error::UnsupportedVersion(0x0100_0002)
        );
        assert!(matches!(
            Tera::parse(&build_tera(VERSION, 0, &[])),
            Err(Error::InvalidData(_))
        ));
        assert!(matches!(
            Tera::parse(&[0_u8; 51]),
            Err(Error::InvalidData(_))
        ));
        let mut extra = build_tera(VERSION, 128, &[(0, 0)]);
        extra.push(0);
        assert!(matches!(Tera::parse(&extra), Err(Error::InvalidData(_))));
        let mut short = build_tera(VERSION, 128, &[(0, 0)]);
        short.pop();
        assert!(matches!(Tera::parse(&short), Err(Error::InvalidData(_))));
        assert_eq!(
            Tera::parse(&build_tera(VERSION, 128, &[(-1, 2), (0, 0), (-1, 2)])).unwrap_err(),
            Error::DuplicatePlate { x: -1, z: 2 }
        );
        assert!(matches!(
            Tera::parse_with_limits(
                &build_tera(VERSION, 128, &[(0, 0), (1, 0)]),
                Limits {
                    max_plates: 1,
                    ..Limits::default()
                }
            ),
            Err(Error::BudgetExceeded(_))
        ));
    }
}
