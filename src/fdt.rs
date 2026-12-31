//! Pure-byte parser for FFXIV bitmap font index (`fcsv0100` / `.fdt`) files.
//!
//! An `.fdt` file indexes glyph atlas coordinates and kerning pairs for one
//! font size (for example `common/font/AXIS_14.fdt` or
//! `common/font/ChnAXIS_180.fdt`). All fields are little-endian except glyph
//! codepoints, which store a single character's UTF-8 byte sequence packed in
//! big-endian order inside a little-endian `u32` (leading `0x00` bytes are
//! padding).
//!
//! Binary layout:
//! - File header (32 bytes): magic `b"fcsv0100"`, `fthd_offset: u32`,
//!   `knhd_offset: u32`, and 16 trailing header bytes.
//! - `fthd` header (32 bytes at `fthd_offset`): magic `b"fthd"`,
//!   `font_count: u32`, `kern_count: u32`, `reserved: u32`, `tex_width: u16`,
//!   `tex_height: u16`, `size_pt: f32`, `line_height: u32`, `ascent: u32`.
//! - Glyph table (`font_count × 16` bytes immediately following `fthd`).
//! - Optional `knhd` block (at `knhd_offset`): magic `b"knhd"`, `count: u32`,
//!   8 reserved bytes, followed by `count × 16`-byte kerning entries.
//!
//! All parsing operates strictly on in-memory `&[u8]` slices with checked
//! offsets, arithmetic, and explicit [`Limits`].

use std::fmt;

/// 8-byte file magic at offset `0x00`.
pub const FILE_MAGIC: &[u8; 8] = b"fcsv0100";
/// 4-byte section magic for the font header (`fthd`).
pub const FTHD_MAGIC: &[u8; 4] = b"fthd";
/// 4-byte section magic for the kerning header (`knhd`).
pub const KNHD_MAGIC: &[u8; 4] = b"knhd";
/// Fixed byte length of the top-level file header.
pub const FILE_HEADER_SIZE: usize = 32;
/// Fixed byte length of the `fthd` header.
pub const FTHD_HEADER_SIZE: usize = 32;
/// Fixed byte length of the `knhd` header.
pub const KNHD_HEADER_SIZE: usize = 16;
/// Fixed byte length of each glyph record.
pub const GLYPH_ENTRY_SIZE: usize = 16;
/// Fixed byte length of each kerning record.
pub const KERNING_ENTRY_SIZE: usize = 16;

/// Errors returned while decoding an `.fdt` font index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData(&'static str),
    InvalidUtf8 { raw_codepoint: u32 },
    BudgetExceeded(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid FDT data: {reason}"),
            Self::InvalidUtf8 { raw_codepoint } => {
                write!(f, "invalid FDT UTF-8 codepoint {raw_codepoint:#010x}")
            }
            Self::BudgetExceeded(what) => write!(f, "FDT {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

/// Resource limits enforced by [`Fdt::parse_with_limits`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_glyphs: usize,
    pub max_kerning: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_glyphs: 262_144,
            max_kerning: 262_144,
        }
    }
}

/// Decoded file header offsets and `fthd` font metrics.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FontHeader {
    /// Byte offset of the `fthd` section relative to the start of the file.
    pub fthd_offset: u32,
    /// Byte offset of the `knhd` section relative to the start of the file.
    pub knhd_offset: u32,
    /// Declared number of glyph records in the `fthd` section.
    pub font_count: u32,
    /// Declared number of kerning records.
    pub kern_count: u32,
    /// Reserved `u32` at `fthd + 0x0C`.
    pub reserved: u32,
    /// Atlas texture width in pixels.
    pub tex_width: u16,
    /// Atlas texture height in pixels.
    pub tex_height: u16,
    /// Nominal point size.
    pub size_pt: f32,
    /// Line height in pixels.
    pub line_height: u32,
    /// Baseline ascent in pixels.
    pub ascent: u32,
}

/// One 16-byte glyph record from the `fthd` table.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Glyph {
    /// Decoded Unicode scalar value.
    pub codepoint: char,
    /// Raw little-endian `u32` holding the big-endian packed UTF-8 bytes.
    pub raw_codepoint: u32,
    /// Legacy Shift-JIS code stored alongside UTF-8.
    pub sjis: u16,
    /// Packed texture sheet and channel index (`sheet = tex_idx / 4 + 1`,
    /// `channel = tex_idx % 4`).
    pub tex_idx: u16,
    /// Horizontal pixel coordinate of the glyph in the atlas texture.
    pub u: u16,
    /// Vertical pixel coordinate of the glyph in the atlas texture.
    pub v: u16,
    /// Glyph bitmap width in pixels.
    pub w: u8,
    /// Glyph bitmap height in pixels.
    pub h: u8,
    /// Signed advance delta added to `w`.
    pub next_offset: i8,
    /// Signed vertical baseline offset (`y_offset`).
    pub current_offset: i8,
}

impl Glyph {
    /// One-based atlas texture sheet index (`tex_idx / 4 + 1`).
    pub const fn sheet(self) -> u16 {
        self.tex_idx / 4 + 1
    }

    /// Zero-based RGBA channel index (`tex_idx % 4`: `0` = R, `1` = G,
    /// `2` = B, `3` = A).
    pub const fn channel(self) -> u8 {
        (self.tex_idx % 4) as u8
    }

    /// Horizontal cursor advance in pixels (`w as i32 + next_offset as i32`).
    pub const fn advance_x(self) -> i32 {
        self.w as i32 + self.next_offset as i32
    }

    /// Signed vertical offset in pixels (alias for [`Self::current_offset`]).
    pub const fn y_offset(self) -> i8 {
        self.current_offset
    }
}

/// One 16-byte kerning pair record from the `knhd` table.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KerningEntry {
    /// Decoded left character of the pair.
    pub left: char,
    /// Decoded right character of the pair.
    pub right: char,
    /// Raw packed UTF-8 `u32` for `left`.
    pub raw_left: u32,
    /// Raw packed UTF-8 `u32` for `right`.
    pub raw_right: u32,
    /// Legacy Shift-JIS code for `left`.
    pub sjis1: u16,
    /// Legacy Shift-JIS code for `right`.
    pub sjis2: u16,
    /// Signed horizontal kerning offset applied before `right`.
    pub right_offset: i16,
    /// High 16 bits at `+0x0E..0x10` (in Win32 files this carries the sign
    /// extension of `right_offset`, i.e. `0xFFFF` for negative offsets and
    /// `0x0000` for non-negative offsets).
    pub pad: u16,
}

impl KerningEntry {
    /// Reconstructs the 32-bit little-endian signed value formed by
    /// `right_offset` (low 16 bits) and `pad` (high 16 bits).
    pub const fn right_offset_i32(self) -> i32 {
        (((self.pad as u32) << 16) | (self.right_offset as u16 as u32)) as i32
    }
}

/// Parsed FFXIV `.fdt` (`fcsv0100`) bitmap font index.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Fdt {
    header: FontHeader,
    glyphs: Vec<Glyph>,
    kerning: Vec<KerningEntry>,
    #[cfg_attr(feature = "serde", serde(default))]
    glyphs_sorted: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    kerning_sorted: bool,
}

/// Parses an `.fdt` byte slice using [`Limits::default`].
pub fn parse(bytes: &[u8]) -> Result<Fdt, Error> {
    Fdt::parse(bytes)
}

/// Parses an `.fdt` byte slice while enforcing `limits`.
pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Fdt, Error> {
    Fdt::parse_with_limits(bytes, limits)
}

/// Decodes an FDT packed UTF-8 codepoint word into a single Unicode `char`.
///
/// The word's big-endian bytes carry one UTF-8 character right-aligned with
/// leading `0x00` bytes. `0` decodes to `'\0'`. Multi-character byte sequences
/// and invalid UTF-8 sequences return [`Error::InvalidUtf8`].
pub fn decode_packed_utf8(raw_codepoint: u32) -> Result<char, Error> {
    if raw_codepoint == 0 {
        return Ok('\0');
    }
    let be = raw_codepoint.to_be_bytes();
    let first_non_zero = be
        .iter()
        .position(|&b| b != 0)
        .expect("non-zero u32 has at least one non-zero byte");
    let slice = &be[first_non_zero..];
    let text = std::str::from_utf8(slice).map_err(|_| Error::InvalidUtf8 { raw_codepoint })?;
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => Ok(ch),
        _ => Err(Error::InvalidUtf8 { raw_codepoint }),
    }
}

/// Encodes a Unicode `char` into its FDT packed UTF-8 `u32` representation.
pub fn encode_packed_utf8(ch: char) -> u32 {
    let mut utf8 = [0u8; 4];
    let encoded = ch.encode_utf8(&mut utf8).as_bytes();
    let mut be = [0u8; 4];
    be[4 - encoded.len()..].copy_from_slice(encoded);
    u32::from_be_bytes(be)
}

impl Fdt {
    /// Parses an `.fdt` byte slice using [`Limits::default`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    /// Parses an `.fdt` byte slice while enforcing `limits`.
    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::BudgetExceeded("input"));
        }

        let file_hdr = bytes
            .get(..FILE_HEADER_SIZE)
            .ok_or(Error::InvalidData("truncated file header"))?;
        if &file_hdr[..8] != FILE_MAGIC {
            return Err(Error::InvalidData("invalid file magic"));
        }

        let fthd_offset = read_u32_le(file_hdr, 8);
        let knhd_offset = read_u32_le(file_hdr, 12);

        let fthd_offset_usize = usize::try_from(fthd_offset)
            .map_err(|_| Error::InvalidData("fthd offset out of range"))?;
        if fthd_offset_usize < FILE_HEADER_SIZE {
            return Err(Error::InvalidData("fthd offset overlaps file header"));
        }
        let fthd_end = fthd_offset_usize
            .checked_add(FTHD_HEADER_SIZE)
            .ok_or(Error::InvalidData("fthd header range overflow"))?;
        let fthd_hdr = bytes
            .get(fthd_offset_usize..fthd_end)
            .ok_or(Error::InvalidData("truncated fthd header"))?;
        if &fthd_hdr[..4] != FTHD_MAGIC {
            return Err(Error::InvalidData("invalid fthd magic"));
        }

        let font_count = read_u32_le(fthd_hdr, 4);
        let kern_count = read_u32_le(fthd_hdr, 8);
        let reserved = read_u32_le(fthd_hdr, 12);
        let tex_width = read_u16_le(fthd_hdr, 16);
        let tex_height = read_u16_le(fthd_hdr, 18);
        let size_pt = f32::from_le_bytes([fthd_hdr[20], fthd_hdr[21], fthd_hdr[22], fthd_hdr[23]]);
        let line_height = read_u32_le(fthd_hdr, 24);
        let ascent = read_u32_le(fthd_hdr, 28);

        let header = FontHeader {
            fthd_offset,
            knhd_offset,
            font_count,
            kern_count,
            reserved,
            tex_width,
            tex_height,
            size_pt,
            line_height,
            ascent,
        };

        let font_count_usize =
            usize::try_from(font_count).map_err(|_| Error::BudgetExceeded("glyphs"))?;
        if font_count_usize > limits.max_glyphs {
            return Err(Error::BudgetExceeded("glyphs"));
        }
        let glyph_table_len = font_count_usize
            .checked_mul(GLYPH_ENTRY_SIZE)
            .ok_or(Error::InvalidData("glyph table size overflow"))?;
        let glyph_end = fthd_end
            .checked_add(glyph_table_len)
            .ok_or(Error::InvalidData("glyph table range overflow"))?;
        let glyph_bytes = bytes
            .get(fthd_end..glyph_end)
            .ok_or(Error::InvalidData("truncated glyph table"))?;

        let mut glyphs = Vec::with_capacity(font_count_usize);
        let mut glyphs_sorted = true;
        let mut prev_cp: Option<char> = None;
        let (glyph_records, _) = glyph_bytes.as_chunks::<GLYPH_ENTRY_SIZE>();
        for rec in glyph_records {
            let raw_codepoint = read_u32_le(rec, 0);
            let codepoint = decode_packed_utf8(raw_codepoint)?;
            if let Some(prev) = prev_cp
                && codepoint < prev
            {
                glyphs_sorted = false;
            }
            prev_cp = Some(codepoint);
            glyphs.push(Glyph {
                codepoint,
                raw_codepoint,
                sjis: read_u16_le(rec, 4),
                tex_idx: read_u16_le(rec, 6),
                u: read_u16_le(rec, 8),
                v: read_u16_le(rec, 10),
                w: rec[12],
                h: rec[13],
                next_offset: rec[14] as i8,
                current_offset: rec[15] as i8,
            });
        }

        let kern_count_usize =
            usize::try_from(kern_count).map_err(|_| Error::BudgetExceeded("kerning"))?;
        if kern_count_usize > limits.max_kerning {
            return Err(Error::BudgetExceeded("kerning"));
        }

        let knhd_offset_usize = usize::try_from(knhd_offset)
            .map_err(|_| Error::InvalidData("knhd offset out of range"))?;

        let (kerning, kerning_sorted) =
            if knhd_offset_usize == 0 || knhd_offset_usize == bytes.len() {
                if kern_count != 0 {
                    return Err(Error::InvalidData(
                        "missing knhd section for non-zero kern_count",
                    ));
                }
                (Vec::new(), true)
            } else {
                if knhd_offset_usize < FILE_HEADER_SIZE {
                    return Err(Error::InvalidData("knhd offset overlaps file header"));
                }
                if knhd_offset_usize > bytes.len() {
                    return Err(Error::InvalidData("knhd offset exceeds input"));
                }
                let knhd_hdr_end = knhd_offset_usize
                    .checked_add(KNHD_HEADER_SIZE)
                    .ok_or(Error::InvalidData("knhd header range overflow"))?;
                let knhd_hdr = bytes
                    .get(knhd_offset_usize..knhd_hdr_end)
                    .ok_or(Error::InvalidData("truncated knhd header"))?;
                if &knhd_hdr[..4] != KNHD_MAGIC {
                    return Err(Error::InvalidData("invalid knhd magic"));
                }
                let knhd_count = read_u32_le(knhd_hdr, 4);
                if knhd_count != kern_count {
                    return Err(Error::InvalidData(
                        "knhd count does not match fthd kern_count",
                    ));
                }

                let kern_table_len = kern_count_usize
                    .checked_mul(KERNING_ENTRY_SIZE)
                    .ok_or(Error::InvalidData("kerning table size overflow"))?;
                let knhd_end = knhd_hdr_end
                    .checked_add(kern_table_len)
                    .ok_or(Error::InvalidData("kerning table range overflow"))?;
                if fthd_offset_usize < knhd_end && knhd_offset_usize < glyph_end {
                    return Err(Error::InvalidData("fthd and knhd sections overlap"));
                }
                let kern_bytes = bytes
                    .get(knhd_hdr_end..knhd_end)
                    .ok_or(Error::InvalidData("truncated kerning table"))?;

                let mut kerning = Vec::with_capacity(kern_count_usize);
                let mut kerning_sorted = true;
                let mut prev_pair: Option<(char, char)> = None;
                let (kern_records, _) = kern_bytes.as_chunks::<KERNING_ENTRY_SIZE>();
                for rec in kern_records {
                    let raw_left = read_u32_le(rec, 0);
                    let raw_right = read_u32_le(rec, 4);
                    let left = decode_packed_utf8(raw_left)?;
                    let right = decode_packed_utf8(raw_right)?;
                    let pair = (left, right);
                    if let Some(prev) = prev_pair
                        && pair < prev
                    {
                        kerning_sorted = false;
                    }
                    prev_pair = Some(pair);
                    kerning.push(KerningEntry {
                        left,
                        right,
                        raw_left,
                        raw_right,
                        sjis1: read_u16_le(rec, 8),
                        sjis2: read_u16_le(rec, 10),
                        right_offset: i16::from_le_bytes([rec[12], rec[13]]),
                        pad: read_u16_le(rec, 14),
                    });
                }
                (kerning, kerning_sorted)
            };

        Ok(Self {
            header,
            glyphs,
            kerning,
            glyphs_sorted,
            kerning_sorted,
        })
    }

    /// Returns the parsed file and `fthd` header metadata.
    pub fn header(&self) -> &FontHeader {
        &self.header
    }

    /// Returns all glyph records in file order.
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    /// Returns all kerning pair records in file order.
    pub fn kerning_entries(&self) -> &[KerningEntry] {
        &self.kerning
    }

    /// Returns the number of glyph records.
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    /// Returns the number of kerning pair records.
    pub fn kerning_count(&self) -> usize {
        self.kerning.len()
    }

    /// Atlas texture width in pixels.
    pub fn tex_width(&self) -> u16 {
        self.header.tex_width
    }

    /// Atlas texture height in pixels.
    pub fn tex_height(&self) -> u16 {
        self.header.tex_height
    }

    /// Nominal font size in points.
    pub fn size_pt(&self) -> f32 {
        self.header.size_pt
    }

    /// Line height in pixels.
    pub fn line_height(&self) -> u32 {
        self.header.line_height
    }

    /// Baseline ascent in pixels.
    pub fn ascent(&self) -> u32 {
        self.header.ascent
    }

    /// Maximum one-based texture sheet index referenced by any glyph (`0` if
    /// the font contains no glyphs).
    pub fn sheet_count(&self) -> u16 {
        self.glyphs.iter().map(|g| g.sheet()).max().unwrap_or(0)
    }

    /// Looks up the glyph record for `ch`.
    ///
    /// Uses `O(log n)` binary search when the table is sorted by codepoint
    /// (the standard layout) and falls back to linear search otherwise. If a
    /// codepoint appears more than once in the table, the first matching record
    /// in file order is returned.
    pub fn glyph(&self, ch: char) -> Option<&Glyph> {
        if self.glyphs_sorted {
            let idx = self.glyphs.partition_point(|g| g.codepoint < ch);
            self.glyphs.get(idx).filter(|g| g.codepoint == ch)
        } else {
            self.glyphs.iter().find(|g| g.codepoint == ch)
        }
    }

    /// Looks up the kerning record for `(left, right)`.
    ///
    /// Uses `O(log n)` binary search when the kerning table is sorted by
    /// `(left, right)` and falls back to linear search otherwise.
    pub fn kerning_entry(&self, left: char, right: char) -> Option<&KerningEntry> {
        if self.kerning_sorted {
            let key = (left, right);
            let idx = self.kerning.partition_point(|k| (k.left, k.right) < key);
            self.kerning.get(idx).filter(|k| (k.left, k.right) == key)
        } else {
            self.kerning
                .iter()
                .find(|k| k.left == left && k.right == right)
        }
    }

    /// Looks up the signed kerning adjustment for `(left, right)`.
    pub fn kerning(&self, left: char, right: char) -> Option<i16> {
        self.kerning_entry(left, right).map(|k| k.right_offset)
    }

    /// Returns the signed kerning adjustment for `(left, right)`, or `0` if
    /// no kerning pair is defined.
    pub fn kerning_or_zero(&self, left: char, right: char) -> i16 {
        self.kerning(left, right).unwrap_or(0)
    }
}

fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_utf8_roundtrip_all_widths() {
        for ch in ['\0', ' ', 'A', '~', 'é', 'Ω', '艾', '光', '戰', '𠀀', '🦀'] {
            let raw = encode_packed_utf8(ch);
            assert_eq!(decode_packed_utf8(raw), Ok(ch));
        }
        assert_eq!(encode_packed_utf8('A'), 0x0000_0041);
        assert_eq!(encode_packed_utf8('é'), 0x0000_C3A9);
        assert_eq!(encode_packed_utf8('艾'), 0x00E8_89BE);
        assert_eq!(encode_packed_utf8('𠀀'), 0xF0A0_8080);
    }

    #[test]
    fn packed_utf8_rejects_invalid_sequences() {
        for bad in [
            0x0000_0080, // bare continuation byte
            0x0000_00FF, // invalid byte
            0x0000_C080, // overlong NUL
            0x00ED_A080, // UTF-16 surrogate U+D800
            0x0000_4142, // two ASCII chars "AB"
            0x0000_4100, // "A\0"
            0xF580_8080, // > U+10FFFF
        ] {
            assert_eq!(
                decode_packed_utf8(bad),
                Err(Error::InvalidUtf8 { raw_codepoint: bad })
            );
        }
    }
}
