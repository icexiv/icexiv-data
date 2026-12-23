//! Zero-copy reader for Win32 equipment gimmick parameters
//! (`chara/xls/equipmentparameter/gimmickparameter.gmp`).
//!
//! Used by helmet `/visor` animations: each sparse 8-byte record stores an
//! enabled bit, smooth/instant transition flag, three 10-bit rotation angles
//! in degrees, and a packed closed/open scalar byte (low/high nibbles divided
//! by 10). The 64-bit block presence bitmap occupies slot 0 of block 0 rather
//! than a separate file header; each present block stores 160 eight-byte slots.

use std::fmt;

/// Canonical SqPack path of the global equipment gimmick table.
pub const PATH: &str = "chara/xls/equipmentparameter/gimmickparameter.gmp";

/// Number of equipment set slots stored in each sparse block.
pub const BLOCK_SLOTS: usize = 160;
/// Byte stride of each gimmick slot (and of the leading bitmap in slot 0).
pub const SLOT_BYTES: usize = 8;
/// Maximum number of sparse blocks addressed by the 64-bit bitmap.
pub const MAX_BLOCKS: usize = 64;
/// Maximum valid equipment set index addressable by a GMP table (`64 * 160 - 1`).
pub const MAX_SET_ID: usize = MAX_BLOCKS * BLOCK_SLOTS - 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid GMP data: {reason}"),
            Self::BudgetExceeded(what) => write!(f, "GMP {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            // Maximum theoretical table size is 64 * 160 * 8 = 81,920 bytes.
            max_input_bytes: 128 * 1024,
        }
    }
}

/// Borrowed view over a validated `gimmickparameter.gmp` sparse table.
#[derive(Clone, Copy, Debug)]
pub struct Gmp<'a> {
    bytes: &'a [u8],
    blocks: u64,
}

impl<'a> Gmp<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let head = bytes
            .get(..SLOT_BYTES)
            .ok_or(Error::InvalidData("missing GMP block bitmap"))?;
        let blocks = u64::from_le_bytes(head.try_into().unwrap());
        let expected_len = (blocks.count_ones() as usize) * BLOCK_SLOTS * SLOT_BYTES;
        if blocks & 1 == 0 || bytes.len() != expected_len {
            return Err(Error::InvalidData("invalid GMP sparse block extent"));
        }
        Ok(Self { bytes, blocks })
    }

    /// 64-bit presence bitmap stored in slot 0 of block 0.
    pub fn block_bitmap(self) -> u64 {
        self.blocks
    }

    /// Number of sparse blocks present in this table.
    pub fn block_count(self) -> usize {
        self.blocks.count_ones() as usize
    }

    /// Look up raw slot `set`. Missing blocks and reserved slot 0 return `None`,
    /// distinct from stored empty records (`Some(Gimmick(0))`).
    pub fn entry(self, set: usize) -> Option<Gimmick> {
        let block = set / BLOCK_SLOTS;
        if set == 0 || block >= MAX_BLOCKS {
            return None;
        }
        let bit = 1u64 << block;
        if self.blocks & bit == 0 {
            return None;
        }
        let rank = (self.blocks & (bit - 1)).count_ones() as usize;
        let offset = (rank * BLOCK_SLOTS + (set % BLOCK_SLOTS)) * SLOT_BYTES;
        Some(Gimmick(u64::from_le_bytes(
            self.bytes[offset..offset + SLOT_BYTES].try_into().unwrap(),
        )))
    }

    /// Client lookup redirects set `0` to set `1`.
    pub fn lookup(self, set: u16) -> Option<Gimmick> {
        self.entry(usize::from(set.max(1)))
    }

    /// Iterate over every stored `(set_id, Gimmick)` pair across all present blocks,
    /// skipping reserved slot 0.
    pub fn entries(self) -> impl Iterator<Item = (u16, Gimmick)> + 'a {
        let bytes = self.bytes;
        let blocks = self.blocks;
        (0..MAX_BLOCKS)
            .filter(move |&block| (blocks & (1u64 << block)) != 0)
            .enumerate()
            .flat_map(move |(rank, block)| {
                let first_slot = usize::from(block == 0);
                (first_slot..BLOCK_SLOTS).map(move |slot| {
                    let set_id = (block * BLOCK_SLOTS + slot) as u16;
                    let offset = (rank * BLOCK_SLOTS + slot) * SLOT_BYTES;
                    let raw =
                        u64::from_le_bytes(bytes[offset..offset + SLOT_BYTES].try_into().unwrap());
                    (set_id, Gimmick(raw))
                })
            })
    }
}

/// Decoded 8-byte equipment gimmick record (five payload bytes + three trailing bytes).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Gimmick(pub u64);

impl Gimmick {
    pub fn raw(self) -> u64 {
        self.0
    }

    /// Bit 0: whether the equipment set supports `/visor` toggling.
    pub fn enabled(self) -> bool {
        self.0 & 1 != 0
    }

    /// Bit 1: `true` for smooth interpolation, `false` for instant toggle.
    pub fn smooth(self) -> bool {
        self.0 & 2 != 0
    }

    /// Three 10-bit unsigned rotation angles in degrees (`bits 2..12`, `12..22`, `22..32`).
    pub fn degrees(self) -> [u16; 3] {
        [2, 12, 22].map(|shift| ((self.0 >> shift) & 0x3ff) as u16)
    }

    /// [`Self::degrees`] converted to radians.
    pub fn radians(self) -> [f32; 3] {
        self.degrees().map(|v| f32::from(v).to_radians())
    }

    /// Byte 4: packed closed (low nibble) / open (high nibble) scalar byte.
    pub fn scalar_byte(self) -> u8 {
        (self.0 >> 32) as u8
    }

    /// Visor glow/parameter scalar in closed (`open = false`) or open (`open = true`) state.
    pub fn scalar(self, open: bool) -> f32 {
        let pair = self.scalar_byte();
        f32::from(if open { pair >> 4 } else { pair & 0x0f }) / 10.0
    }

    /// Client angular speed in rad/s when [`Self::smooth`] is true, or `-1.0` for instant snap.
    pub fn angular_speed(self) -> f32 {
        if !self.smooth() {
            return -1.0;
        }
        (self.radians().into_iter().fold(0.0, f32::max) * 7.2).min(25.0)
    }

    /// Client scalar transition speed (units/s) when [`Self::smooth`] is true, or `-1.0` for snap.
    pub fn scalar_speed(self) -> f32 {
        if !self.smooth() {
            return -1.0;
        }
        (self.scalar(true) - self.scalar(false)).abs() / 0.14
    }

    /// Preserved trailing bytes `5..8` of the 8-byte record.
    pub fn reserved_bytes(self) -> [u8; 3] {
        let le = self.0.to_le_bytes();
        [le[5], le[6], le[7]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_gmp_boundaries_and_decoding() {
        let mut b = vec![0u8; BLOCK_SLOTS * SLOT_BYTES * 2];
        b[..8].copy_from_slice(&(1u64 | (1u64 << 63)).to_le_bytes());
        b[8] = 3;
        b[BLOCK_SLOTS * SLOT_BYTES] = 1;

        let table = Gmp::parse(&b).unwrap();
        assert_eq!(table.block_count(), 2);
        assert_eq!(table.entry(0), None);
        assert_eq!(table.lookup(0), Some(Gimmick(3)));
        assert_eq!(table.entry(159), Some(Gimmick(0)));
        assert_eq!(table.entry(160), None);
        assert_eq!(table.entry(63 * BLOCK_SLOTS), Some(Gimmick(1)));
        assert_eq!(table.entry(MAX_SET_ID), Some(Gimmick(0)));
        assert_eq!(table.entry(MAX_SET_ID + 1), None);
        assert_eq!(table.entry(usize::MAX), None);
        assert_eq!(table.entries().count(), 2 * BLOCK_SLOTS - 1);

        assert!(Gmp::parse(&b[..b.len() - 1]).is_err());
        assert!(Gmp::parse(&b[..7]).is_err());
        let mut no_block0 = vec![0u8; BLOCK_SLOTS * SLOT_BYTES];
        no_block0[..8].copy_from_slice(&2u64.to_le_bytes());
        assert!(Gmp::parse(&no_block0).is_err());

        let max = Gimmick(0xabcd_eff0_ffff_ffff);
        assert!(max.enabled());
        assert!(max.smooth());
        assert_eq!(max.degrees(), [1023; 3]);
        assert_eq!(max.angular_speed(), 25.0);
        assert_eq!(max.scalar(true), 1.5);
        assert_eq!(max.scalar(false), 0.0);
        assert_eq!(max.reserved_bytes(), [0xef, 0xcd, 0xab]);
    }
}
