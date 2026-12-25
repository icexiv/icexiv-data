//! Checked, byte-only parsing of little-endian SPM shader parameter tables.
//!
//! Supports version `0x0100_0000` tables such as `bg_shader_param.spm` (9x32),
//! `chara_shader_param.spm` (16x32) and `common_shader_param.spm` (14x32).
//! File offsets in the header are stored in 32-bit words.

use crate::binary::u32_at;
use std::fmt;

const VERSION: u32 = 0x0100_0000;
const HEADER_WORDS: usize = 8;

/// Row group key in `common/graphics/bg_shader_param.spm`.
pub const GROUP_BG: u32 = 0x2af7_f9b4;
/// Row group key in `common/graphics/chara_shader_param.spm`.
pub const GROUP_CHARA: u32 = 0xb9fd_fb6c;
/// Row group key in `common/graphics/common_shader_param.spm`.
pub const GROUP_COMMON: u32 = 0xa4d6_1674;

/// Observed SPM column identifier hashes (CRC32 with init 0, no final invert).
pub mod column {
    pub const LIGHTING_TYPE: u32 = 0xe800_1a59;
    pub const SUBSURFACE_PROFILE_ID: u32 = 0x8fb5_3404;
    pub const SUBSURFACE_WIDTH: u32 = 0xf30d_1232;
    pub const FUR_RATE: u32 = 0x4133_8e94;
    pub const SHEEN_ENABLE: u32 = 0xb1fe_bd21;
    pub const SHEEN_FLAG: u32 = 0xb786_7d05;
    pub const SHEEN_SCALE: u32 = 0x5c30_c2fc;
    pub const SUBSURFACE_MASK_FLAG: u32 = 0x9472_05d5;
    pub const HAIR_SCATTER_SHIFT: u32 = 0x671c_995b;
    pub const HAIR_SHIFT_R_DEG: u32 = 0xf33f_f064;
    pub const HAIR_SHIFT_TT_DEG: u32 = 0xa46a_47bb;
    pub const HAIR_SHIFT_TRT_DEG: u32 = 0xe0d2_4cb4;
    pub const FUR_LENGTH: u32 = 0x85dc_1e5c;
    pub const HAIR_SPECULAR_PRIMARY: u32 = 0x773a_d7fb;
    pub const HAIR_SPECULAR_SECONDARY: u32 = 0xa8c9_9005;
    pub const SUBSURFACE_POWER: u32 = 0xd49d_56bd;
}

/// GPU column order for `chara_shader_param.spm` (16 columns).
pub const CHARA_GPU_COLUMNS: [u32; 16] = [
    column::LIGHTING_TYPE,
    column::SUBSURFACE_PROFILE_ID,
    column::SUBSURFACE_WIDTH,
    column::FUR_RATE,
    column::SHEEN_ENABLE,
    column::SHEEN_FLAG,
    column::SHEEN_SCALE,
    column::SUBSURFACE_MASK_FLAG,
    column::HAIR_SCATTER_SHIFT,
    column::HAIR_SHIFT_R_DEG,
    column::HAIR_SHIFT_TT_DEG,
    column::HAIR_SHIFT_TRT_DEG,
    column::FUR_LENGTH,
    column::HAIR_SPECULAR_PRIMARY,
    column::HAIR_SPECULAR_SECONDARY,
    column::SUBSURFACE_POWER,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    UnsupportedVersion(u32),
    UnsupportedValueKind(u32),
    OutOfBounds(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid SPM data: {reason}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported SPM version {v:#x}"),
            Self::UnsupportedValueKind(k) => write!(f, "unsupported SPM column kind {k}"),
            Self::OutOfBounds(what) => write!(f, "SPM {what} out of bounds"),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueKind {
    Float,
    Uint,
    Hash,
}

impl ValueKind {
    fn from_raw(raw: u32) -> Result<Self> {
        match raw {
            0 => Ok(Self::Float),
            1 => Ok(Self::Uint),
            2 => Ok(Self::Hash),
            _ => Err(Error::UnsupportedValueKind(raw)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Float(f32),
    Uint(u32),
    Hash(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Column {
    pub id: u32,
    pub kind: ValueKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RowMeta {
    pub group_key: u32,
    pub id: u32,
}

/// Typed row fields extracted from `bg_shader_param.spm`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgShaderType {
    pub id: u32,
    pub subsurface_profile_id: u32,
    pub subsurface_width: f32,
    pub subsurface_power: f32,
    pub subsurface_mask_flag: f32,
    pub fur_rate: f32,
    pub fur_length: f32,
    pub sheen_enable: f32,
    pub sheen_flag: f32,
    pub sheen_scale: f32,
}

/// Borrowed, validated SPM parameter table.
#[derive(Clone, Copy, Debug)]
pub struct Spm<'a> {
    data: &'a [u8],
    column_count: usize,
    row_count: usize,
    column_offset_words: usize,
    row_offset_words: usize,
    data_offset_words: usize,
}

fn word_at(data: &[u8], word_index: usize) -> Result<u32> {
    let byte_offset = word_index
        .checked_mul(4)
        .ok_or(Error::InvalidData("word offset overflow"))?;
    u32_at(data, byte_offset).map_err(Error::InvalidData)
}

impl<'a> Spm<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        if data.len() < HEADER_WORDS * 4 {
            return Err(Error::InvalidData("truncated header"));
        }
        let version = word_at(data, 0)?;
        if version != VERSION {
            return Err(Error::UnsupportedVersion(version));
        }
        let column_count = usize::from(data[4]);
        let row_count = usize::from(data[5]);
        if column_count == 0 || row_count == 0 {
            return Err(Error::InvalidData("zero column or row count"));
        }
        let w1 = word_at(data, 1)?;
        let w2 = word_at(data, 2)?;
        let column_offset_words = (w1 >> 16) as usize;
        let row_offset_words = (w2 & 0xffff) as usize;
        let data_offset_words = (w2 >> 16) as usize;

        let col_end = column_offset_words
            .checked_add(
                column_count
                    .checked_mul(2)
                    .ok_or(Error::InvalidData("column table overflow"))?,
            )
            .ok_or(Error::InvalidData("column table overflow"))?;
        let row_end = row_offset_words
            .checked_add(
                row_count
                    .checked_mul(2)
                    .ok_or(Error::InvalidData("row table overflow"))?,
            )
            .ok_or(Error::InvalidData("row table overflow"))?;
        let cell_count = row_count
            .checked_mul(column_count)
            .ok_or(Error::InvalidData("data table overflow"))?;
        let data_end = data_offset_words
            .checked_add(cell_count)
            .ok_or(Error::InvalidData("data table overflow"))?;

        if column_offset_words < HEADER_WORDS
            || row_offset_words < col_end
            || data_offset_words < row_end
        {
            return Err(Error::InvalidData("overlapping SPM sections"));
        }
        let required_bytes = data_end
            .checked_mul(4)
            .ok_or(Error::InvalidData("SPM byte length overflow"))?;
        if data.len() < required_bytes {
            return Err(Error::InvalidData("truncated SPM data section"));
        }

        // Validate all column kinds up front so indexed reads are infallible.
        for j in 0..column_count {
            let kind = word_at(data, column_offset_words + 2 * j + 1)?;
            ValueKind::from_raw(kind)?;
        }

        Ok(Self {
            data,
            column_count,
            row_count,
            column_offset_words,
            row_offset_words,
            data_offset_words,
        })
    }

    pub fn column_count(&self) -> usize {
        self.column_count
    }

    pub fn row_count(&self) -> usize {
        self.row_count
    }

    pub fn column(&self, index: usize) -> Result<Column> {
        if index >= self.column_count {
            return Err(Error::OutOfBounds("column"));
        }
        let id = word_at(self.data, self.column_offset_words + 2 * index)?;
        let kind = ValueKind::from_raw(word_at(
            self.data,
            self.column_offset_words + 2 * index + 1,
        )?)?;
        Ok(Column { id, kind })
    }

    pub fn column_index(&self, id: u32) -> Option<usize> {
        (0..self.column_count)
            .find(|&j| word_at(self.data, self.column_offset_words + 2 * j).is_ok_and(|h| h == id))
    }

    pub fn row_meta(&self, index: usize) -> Result<RowMeta> {
        if index >= self.row_count {
            return Err(Error::OutOfBounds("row"));
        }
        let group_key = word_at(self.data, self.row_offset_words + 2 * index)?;
        let id = word_at(self.data, self.row_offset_words + 2 * index + 1)?;
        Ok(RowMeta { group_key, id })
    }

    pub fn row(&self, index: usize) -> Result<Row<'a>> {
        let meta = self.row_meta(index)?;
        Ok(Row {
            table: *self,
            index,
            meta,
        })
    }

    pub fn row_by_id(&self, id: u32) -> Option<Row<'a>> {
        (0..self.row_count)
            .filter_map(|i| self.row(i).ok())
            .find(|r| r.meta.id == id)
    }

    /// Extract typed `bg_shader_param.spm` fields for the given shader type ID.
    pub fn bg_row(&self, id: u32) -> Result<BgShaderType> {
        let row = self
            .row_by_id(id)
            .ok_or(Error::OutOfBounds("BG shader type id"))?;
        if row.meta.group_key != GROUP_BG {
            return Err(Error::InvalidData("row is not a BG shader parameter group"));
        }
        let f = |col_id: u32| -> Result<f32> {
            let v = row
                .float_by_id(col_id)
                .ok_or(Error::InvalidData("missing float column in BG SPM"))?;
            if !v.is_finite() {
                return Err(Error::InvalidData("non-finite float in BG SPM"));
            }
            Ok(v)
        };
        let subsurface_profile_id = row
            .uint_by_id(column::SUBSURFACE_PROFILE_ID)
            .ok_or(Error::InvalidData("missing profile id column in BG SPM"))?;
        Ok(BgShaderType {
            id,
            subsurface_profile_id,
            subsurface_width: f(column::SUBSURFACE_WIDTH)?,
            subsurface_power: f(column::SUBSURFACE_POWER)?,
            subsurface_mask_flag: f(column::SUBSURFACE_MASK_FLAG)?,
            fur_rate: f(column::FUR_RATE)?,
            fur_length: f(column::FUR_LENGTH)?,
            sheen_enable: f(column::SHEEN_ENABLE)?,
            sheen_flag: f(column::SHEEN_FLAG)?,
            sheen_scale: f(column::SHEEN_SCALE)?,
        })
    }

    /// Decode `chara_shader_param.spm` (16x32) into the client GPU column order,
    /// converting the three hair shift angle columns (9..=11) from degrees to radians.
    pub fn chara_table(&self) -> Result<[[f32; 16]; 32]> {
        if self.column_count != 16 || self.row_count != 32 {
            return Err(Error::InvalidData("expected 16x32 CHARA SPM table"));
        }
        let mut mapping = [0usize; 16];
        let mut seen_cols = 0u16;
        for (j, target) in mapping.iter_mut().enumerate() {
            let col = self.column(j)?;
            let pos = CHARA_GPU_COLUMNS
                .iter()
                .position(|&h| h == col.id)
                .ok_or(Error::InvalidData("unknown CHARA SPM column hash"))?;
            if seen_cols & (1 << pos) != 0 {
                return Err(Error::InvalidData("duplicate CHARA SPM column hash"));
            }
            seen_cols |= 1 << pos;
            *target = pos;
        }
        let mut table = [[0.0f32; 16]; 32];
        let mut seen_rows = 0u32;
        for i in 0..32 {
            let row = self.row(i)?;
            if row.meta.group_key != GROUP_CHARA {
                return Err(Error::InvalidData(
                    "row is not a CHARA shader parameter group",
                ));
            }
            let id = row.meta.id as usize;
            let dst = table
                .get_mut(id)
                .ok_or(Error::OutOfBounds("CHARA row id"))?;
            if seen_rows & (1 << id) != 0 {
                return Err(Error::InvalidData("duplicate CHARA row id"));
            }
            seen_rows |= 1 << id;
            for (j, &k) in mapping.iter().enumerate() {
                let raw = row.raw_word(j)?;
                let kind = self.column(j)?.kind;
                let mut val = match (k, kind) {
                    (0, ValueKind::Hash) => match raw {
                        0 | 0x4177_21bb => 0.0,
                        0x8b26_53b1 => 1.0,
                        0x56f1_6fcb => 2.0,
                        0xec8b_7389 => 3.0,
                        _ => return Err(Error::InvalidData("unknown CHARA lighting type hash")),
                    },
                    (1, ValueKind::Uint) => raw as f32,
                    (2.., ValueKind::Float) => f32::from_bits(raw),
                    _ => return Err(Error::InvalidData("unexpected CHARA column kind")),
                };
                if (9..=11).contains(&k) {
                    val = val.to_radians();
                }
                if !val.is_finite() {
                    return Err(Error::InvalidData("non-finite value in CHARA SPM"));
                }
                dst[k] = val;
            }
        }
        Ok(table)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    table: Spm<'a>,
    index: usize,
    meta: RowMeta,
}

impl<'a> Row<'a> {
    pub fn group_key(self) -> u32 {
        self.meta.group_key
    }

    pub fn id(self) -> u32 {
        self.meta.id
    }

    pub fn raw_word(self, column_index: usize) -> Result<u32> {
        if column_index >= self.table.column_count {
            return Err(Error::OutOfBounds("column"));
        }
        let word_index =
            self.table.data_offset_words + self.index * self.table.column_count + column_index;
        word_at(self.table.data, word_index)
    }

    pub fn value(self, column_index: usize) -> Result<Value> {
        let col = self.table.column(column_index)?;
        let raw = self.raw_word(column_index)?;
        Ok(match col.kind {
            ValueKind::Float => Value::Float(f32::from_bits(raw)),
            ValueKind::Uint => Value::Uint(raw),
            ValueKind::Hash => Value::Hash(raw),
        })
    }

    pub fn float_by_id(self, col_id: u32) -> Option<f32> {
        let idx = self.table.column_index(col_id)?;
        match self.value(idx).ok()? {
            Value::Float(v) => Some(v),
            _ => None,
        }
    }

    pub fn uint_by_id(self, col_id: u32) -> Option<u32> {
        let idx = self.table.column_index(col_id)?;
        match self.value(idx).ok()? {
            Value::Uint(v) => Some(v),
            _ => None,
        }
    }

    pub fn hash_by_id(self, col_id: u32) -> Option<u32> {
        let idx = self.table.column_index(col_id)?;
        match self.value(idx).ok()? {
            Value::Hash(v) => Some(v),
            _ => None,
        }
    }
}
