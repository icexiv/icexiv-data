//! Zero-copy reader for Win32 extra skeleton tables (`*.est`).
//!
//! An `.est` file begins with a little-endian `u32` entry count `n`, followed by
//! `n` sorted 4-byte `(set: u16, race: u16)` keys (sorted ascending as
//! `u32 = (u32::from(race) << 16) | u32::from(set)`), followed by a parallel array
//! of `n` little-endian `u16` extra skeleton template IDs.

use std::fmt;

/// Canonical SqPack path for helmet/headgear extra skeletons.
pub const EXTRA_MET_PATH: &str = "chara/xls/charadb/extra_met.est";
/// Canonical SqPack path for body/chest extra skeletons.
pub const EXTRA_TOP_PATH: &str = "chara/xls/charadb/extra_top.est";
/// Canonical SqPack path for face extra skeletons.
pub const FACE_PATH: &str = "chara/xls/charadb/faceSkeletonTemplate.est";
/// Canonical SqPack path for hair extra skeletons.
pub const HAIR_PATH: &str = "chara/xls/charadb/hairSkeletonTemplate.est";

const HEADER_BYTES: usize = 4;
const KEY_BYTES: usize = 4;
const VALUE_BYTES: usize = 2;
const ENTRY_TOTAL_BYTES: usize = KEY_BYTES + VALUE_BYTES;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    AmbiguousEntry { race: u16, set: u16 },
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid EST data: {reason}"),
            Self::AmbiguousEntry { race, set } => {
                write!(f, "ambiguous EST entry for race {race}, set {set}")
            }
            Self::BudgetExceeded(what) => write!(f, "EST {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_entries: 1 << 20,
        }
    }
}

/// Which character extra skeleton table an `.est` file belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum EstKind {
    Face,
    Hair,
    Top,
    Met,
}

impl EstKind {
    pub const ALL: [Self; 4] = [Self::Face, Self::Hair, Self::Top, Self::Met];

    /// Canonical SqPack path for this table.
    pub fn table_path(self) -> &'static str {
        match self {
            Self::Face => FACE_PATH,
            Self::Hair => HAIR_PATH,
            Self::Top => EXTRA_TOP_PATH,
            Self::Met => EXTRA_MET_PATH,
        }
    }

    /// Directory slot name under `chara/human/c{race:04}/skeleton/{slot}/`.
    pub fn slot_name(self) -> &'static str {
        match self {
            Self::Face => "face",
            Self::Hair => "hair",
            Self::Top => "top",
            Self::Met => "met",
        }
    }

    /// Single-character skeleton ID prefix (`'f'`, `'h'`, `'t'`, `'m'`).
    pub fn prefix_char(self) -> char {
        match self {
            Self::Face => 'f',
            Self::Hair => 'h',
            Self::Top => 't',
            Self::Met => 'm',
        }
    }

    /// Format the referenced extra `.sklb` resource path for `(race, skeleton_id)`.
    pub fn skeleton_path(self, race: u16, skeleton_id: u16) -> String {
        let slot = self.slot_name();
        let prefix = self.prefix_char();
        format!(
            "chara/human/c{race:04}/skeleton/{slot}/{prefix}{skeleton_id:04}/skl_c{race:04}{prefix}{skeleton_id:04}.sklb"
        )
    }
}

/// One `(race, set) -> skeleton_id` mapping inside an `.est` table.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct EstEntry {
    pub race: u16,
    pub set: u16,
    pub skeleton_id: u16,
}

/// Borrowed view over a validated `.est` extra skeleton table.
#[derive(Clone, Copy, Debug)]
pub struct Est<'a> {
    bytes: &'a [u8],
    count: usize,
}

impl<'a> Est<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    pub fn parse_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }
        let head = bytes
            .get(..HEADER_BYTES)
            .ok_or(Error::InvalidData("truncated EST header"))?;
        let count = u32::from_le_bytes(head.try_into().unwrap()) as usize;
        if count > limits.max_entries {
            return Err(Error::BudgetExceeded("entry count"));
        }
        let body_bytes = count
            .checked_mul(ENTRY_TOTAL_BYTES)
            .ok_or(Error::InvalidData("EST table size overflow"))?;
        let expected_len = HEADER_BYTES
            .checked_add(body_bytes)
            .ok_or(Error::InvalidData("EST file size overflow"))?;
        if bytes.len() != expected_len {
            return Err(Error::InvalidData(
                "EST file length does not match entry count",
            ));
        }

        let keys = &bytes[HEADER_BYTES..HEADER_BYTES + count * KEY_BYTES];
        let vals = &bytes[HEADER_BYTES + count * KEY_BYTES..];
        let mut prev: Option<(u32, u16)> = None;
        for (i, (k_bytes, v_bytes)) in keys
            .chunks_exact(KEY_BYTES)
            .zip(vals.chunks_exact(VALUE_BYTES))
            .enumerate()
        {
            let key = u32::from_le_bytes(k_bytes.try_into().unwrap());
            let id = u16::from_le_bytes(v_bytes.try_into().unwrap());
            if let Some((prev_key, prev_id)) = prev {
                if key < prev_key {
                    return Err(Error::InvalidData("unordered EST key table"));
                }
                if key == prev_key && id != prev_id {
                    let _ = i;
                    return Err(Error::AmbiguousEntry {
                        race: (key >> 16) as u16,
                        set: (key & 0xffff) as u16,
                    });
                }
            }
            prev = Some((key, id));
        }

        Ok(Self { bytes, count })
    }

    pub fn len(self) -> usize {
        self.count
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }

    fn key_at(self, index: usize) -> u32 {
        let off = HEADER_BYTES + index * KEY_BYTES;
        u32::from_le_bytes(self.bytes[off..off + KEY_BYTES].try_into().unwrap())
    }

    fn value_at(self, index: usize) -> u16 {
        let off = HEADER_BYTES + self.count * KEY_BYTES + index * VALUE_BYTES;
        u16::from_le_bytes(self.bytes[off..off + VALUE_BYTES].try_into().unwrap())
    }

    pub fn get(self, index: usize) -> Option<EstEntry> {
        if index >= self.count {
            return None;
        }
        let key = self.key_at(index);
        Some(EstEntry {
            race: (key >> 16) as u16,
            set: (key & 0xffff) as u16,
            skeleton_id: self.value_at(index),
        })
    }

    pub fn entries(self) -> impl ExactSizeIterator<Item = EstEntry> + 'a {
        (0..self.count).map(move |index| self.get(index).unwrap())
    }

    /// Binary-search for `(race, set)`, returning the stored `skeleton_id` if present
    /// (including `Some(0)` if explicitly stored as zero).
    pub fn lookup_raw(self, race: u16, set: u16) -> Option<u16> {
        let target = (u32::from(race) << 16) | u32::from(set);
        let (mut lo, mut hi) = (0usize, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.key_at(mid) < target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo < self.count && self.key_at(lo) == target {
            Some(self.value_at(lo))
        } else {
            None
        }
    }

    /// Look up `(race, set)` and return a non-zero extra skeleton template ID.
    pub fn lookup(self, race: u16, set: u16) -> Option<u16> {
        self.lookup_raw(race, set).filter(|&id| id != 0)
    }

    /// Look up `(race, set)` and format its extra `.sklb` resource path if non-zero.
    pub fn skeleton_path(self, kind: EstKind, race: u16, set: u16) -> Option<String> {
        let id = self.lookup(race, set)?;
        Some(kind.skeleton_path(race, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_est(entries: &[(u16, u16, u16)]) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + entries.len() * 6);
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for &(race, set, _) in entries {
            out.extend_from_slice(&set.to_le_bytes());
            out.extend_from_slice(&race.to_le_bytes());
        }
        for &(_, _, id) in entries {
            out.extend_from_slice(&id.to_le_bytes());
        }
        out
    }

    #[test]
    fn parses_sorted_est_and_formats_skeleton_paths() {
        let data = build_est(&[(101, 2, 0), (101, 5, 42), (101, 5, 42), (201, 1, 7)]);
        let est = Est::parse(&data).unwrap();
        assert_eq!(est.len(), 4);
        assert_eq!(est.lookup_raw(101, 2), Some(0));
        assert_eq!(est.lookup(101, 2), None);
        assert_eq!(est.lookup(101, 5), Some(42));
        assert_eq!(est.lookup(101, 99), None);
        assert_eq!(
            est.skeleton_path(EstKind::Met, 101, 5).as_deref(),
            Some("chara/human/c0101/skeleton/met/m0042/skl_c0101m0042.sklb")
        );
        assert_eq!(
            est.skeleton_path(EstKind::Hair, 201, 1).as_deref(),
            Some("chara/human/c0201/skeleton/hair/h0007/skl_c0201h0007.sklb")
        );
    }

    #[test]
    fn rejects_unordered_ambiguous_or_truncated_est() {
        let unordered = build_est(&[(201, 1, 7), (101, 2, 3)]);
        assert!(matches!(Est::parse(&unordered), Err(Error::InvalidData(_))));

        let ambiguous = build_est(&[(101, 5, 1), (101, 5, 2)]);
        assert_eq!(
            Est::parse(&ambiguous).unwrap_err(),
            Error::AmbiguousEntry { race: 101, set: 5 }
        );

        let valid = build_est(&[(101, 5, 1)]);
        for end in 0..valid.len() {
            assert!(Est::parse(&valid[..end]).is_err());
        }
        assert!(matches!(
            Est::parse_with_limits(
                &valid,
                Limits {
                    max_entries: 0,
                    ..Limits::default()
                }
            ),
            Err(Error::BudgetExceeded(_))
        ));
    }
}
