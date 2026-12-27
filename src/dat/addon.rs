//! Parser for binary character `ADDON.DAT` UI layout files.
//!
//! Layout: a `0x70`-byte header with ASCII magic `"ADDN"` at offset `0x10..0x14`
//! and the default entry count `u32` at `0x60..0x64`, followed by 32-byte
//! [`AddonConfigEntry`] records and an optional HUD layout section containing
//! up to four layout tables.

use std::collections::HashMap;

use super::{Error, Limits};

const FORMAT: &str = "ADDON.DAT";

/// ASCII magic bytes at offset `0x10..0x14` of `ADDON.DAT`.
pub const MAGIC: &[u8; 4] = b"ADDN";
/// Fixed byte length of one `ADDON.DAT` window record.
pub const ENTRY_SIZE: usize = 32;

const DEFAULT_COUNT_OFFSET: usize = 0x60;
const DEFAULT_ENTRIES_OFFSET: usize = 0x70;
const HUD_SECTION_MIN_HEADER_SIZE: usize = 16;
const HUD_LAYOUT_HEADER_SIZE: usize = 0x40;

/// Common `ADDON.DAT` UI window names.
pub const ADDON_SYNTHESIS: &str = "Synthesis";
pub const ADDON_RECIPE_NOTE: &str = "RecipeNote";
pub const ADDON_PARAMETER_WIDGET: &str = "_ParameterWidget";
pub const ADDON_EXP: &str = "_Exp";
pub const ADDON_CHARACTER: &str = "Character";

/// Standard IEEE CRC32 of `"<addon_name>_a"`, matching `ADDON.DAT` entry hashes.
pub fn addon_name_crc(addon_name: &str) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(addon_name.as_bytes());
    hasher.update(b"_a");
    hasher.finalize()
}

/// Nine-grid window anchor (`0..=8`, row-major from top-left to bottom-right).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum AddonAnchor {
    TopLeft = 0,
    TopCenter = 1,
    TopRight = 2,
    MiddleLeft = 3,
    Center = 4,
    MiddleRight = 5,
    BottomLeft = 6,
    BottomCenter = 7,
    BottomRight = 8,
}

impl AddonAnchor {
    pub const fn try_from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopCenter),
            2 => Some(Self::TopRight),
            3 => Some(Self::MiddleLeft),
            4 => Some(Self::Center),
            5 => Some(Self::MiddleRight),
            6 => Some(Self::BottomLeft),
            7 => Some(Self::BottomCenter),
            8 => Some(Self::BottomRight),
            _ => None,
        }
    }

    pub const fn from_raw(raw: u8) -> Self {
        match Self::try_from_raw(raw) {
            Some(anchor) => anchor,
            None => Self::BottomRight,
        }
    }

    /// Normalized `(fx, fy)` anchor offset within a window box:
    /// `left = anchor_x - fx * width`, `top = anchor_y - fy * height`.
    pub const fn offset_factors(self) -> (f32, f32) {
        let col = (self as u8) % 3;
        let row = (self as u8) / 3;
        let fx = match col {
            0 => 0.0,
            1 => 0.5,
            _ => 1.0,
        };
        let fy = match row {
            0 => 0.0,
            1 => 0.5,
            _ => 1.0,
        };
        (fx, fy)
    }
}

/// Six standard hotbar grid arrangements encoded in bits `8..16` of
/// [`AddonConfigEntry::element_flags`] (`0x01..=0x06`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HotbarGridLayout {
    Grid1x12,
    Grid2x6,
    Grid3x4,
    Grid4x3,
    Grid6x2,
    Grid12x1,
}

impl HotbarGridLayout {
    pub const fn from_element_flags(flags: u32) -> Option<Self> {
        match (flags >> 8) & 0xFF {
            0x01 => Some(Self::Grid1x12),
            0x02 => Some(Self::Grid2x6),
            0x03 => Some(Self::Grid3x4),
            0x04 => Some(Self::Grid4x3),
            0x05 => Some(Self::Grid6x2),
            0x06 => Some(Self::Grid12x1),
            _ => None,
        }
    }

    /// Returns `(rows, cols)`.
    pub const fn dimensions(self) -> (u8, u8) {
        match self {
            Self::Grid1x12 => (1, 12),
            Self::Grid2x6 => (2, 6),
            Self::Grid3x4 => (3, 4),
            Self::Grid4x3 => (4, 3),
            Self::Grid6x2 => (6, 2),
            Self::Grid12x1 => (12, 1),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid1x12 => "1×12",
            Self::Grid2x6 => "2×6",
            Self::Grid3x4 => "3×4",
            Self::Grid4x3 => "4×3",
            Self::Grid6x2 => "6×2",
            Self::Grid12x1 => "12×1",
        }
    }

    /// Normalized `(pad_left, pad_right, pad_top, pad_bottom)` margins of the
    /// 12-slot icon grid inside the native `_ActionBar*` window frame at 100%
    /// logical UI scale (`ui/uld/actionbarcustom.uld`).
    pub const fn grid_padding_fractions(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Grid1x12 => (47.5 / 624.0, 36.5 / 624.0, 14.0 / 72.0, 14.0 / 72.0),
            Self::Grid2x6 => (47.5 / 331.0, 13.5 / 331.0, 11.5 / 121.0, 11.5 / 121.0),
            Self::Grid3x4 => (47.5 / 241.0, 13.5 / 241.0, 11.5 / 170.0, 11.5 / 170.0),
            Self::Grid4x3 => (13.5 / 162.0, 13.5 / 162.0, 11.5 / 260.0, 52.5 / 260.0),
            Self::Grid6x2 => (13.5 / 117.0, 13.5 / 117.0, 11.5 / 358.0, 52.5 / 358.0),
            Self::Grid12x1 => (14.0 / 72.0, 14.0 / 72.0, 27.5 / 618.0, 50.5 / 618.0),
        }
    }
}

/// One 32-byte `ADDON.DAT` window configuration record.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AddonConfigEntry {
    pub name_crc: u32,
    pub x_pct: f32,
    pub y_pct: f32,
    pub scale: f32,
    pub element_flags: u32,
    pub width: u16,
    pub height: u16,
    pub anchor: AddonAnchor,
    pub visibility: u8,
    pub flags_b3: u8,
    pub alpha: u8,
}

impl AddonConfigEntry {
    fn decode_one(chunk: &[u8]) -> Self {
        let name_crc = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let x_pct = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let y_pct = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
        let scale = f32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
        let element_flags = u32::from_le_bytes([chunk[16], chunk[17], chunk[18], chunk[19]]);
        let width = u16::from_le_bytes([chunk[20], chunk[21]]);
        let height = u16::from_le_bytes([chunk[22], chunk[23]]);
        let anchor = AddonAnchor::from_raw(chunk[24]);
        let visibility = chunk[25];
        let flags_b3 = chunk[26];
        let alpha = chunk[27];

        Self {
            name_crc,
            x_pct,
            y_pct,
            scale,
            element_flags,
            width,
            height,
            anchor,
            visibility,
            flags_b3,
            alpha,
        }
    }

    pub fn hotbar_layout(&self) -> Option<HotbarGridLayout> {
        HotbarGridLayout::from_element_flags(self.element_flags)
    }

    /// Returns `true` when the raw `visibility` byte is nonzero.
    pub fn is_hud_visible(&self) -> bool {
        self.visibility != 0
    }
}

/// Parsed `ADDON.DAT` containing the active default entry list and up to four
/// HUD layout snapshots.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "AddonDataRepr"))]
pub struct AddonData {
    pub default_entries: Vec<AddonConfigEntry>,
    pub hud_layouts: [Vec<AddonConfigEntry>; 4],
    pub current_hud_layout: usize,
    #[cfg_attr(feature = "serde", serde(skip))]
    by_crc: HashMap<u32, usize>,
}

#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct AddonDataRepr {
    default_entries: Vec<AddonConfigEntry>,
    hud_layouts: [Vec<AddonConfigEntry>; 4],
    current_hud_layout: usize,
}

#[cfg(feature = "serde")]
impl From<AddonDataRepr> for AddonData {
    fn from(repr: AddonDataRepr) -> Self {
        let by_crc = build_crc_index(&repr.default_entries);
        Self {
            default_entries: repr.default_entries,
            hud_layouts: repr.hud_layouts,
            current_hud_layout: repr.current_hud_layout.min(3),
            by_crc,
        }
    }
}

fn build_crc_index(entries: &[AddonConfigEntry]) -> HashMap<u32, usize> {
    let mut by_crc = HashMap::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        if entry.name_crc != 0 {
            by_crc.insert(entry.name_crc, idx);
        }
    }
    by_crc
}

impl AddonData {
    /// Decodes `ADDON.DAT` bytes using [`Limits::default`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    /// Decodes `ADDON.DAT` bytes while enforcing `limits`.
    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        if bytes.len() < DEFAULT_ENTRIES_OFFSET {
            return Err(Error::invalid(FORMAT, "truncated header"));
        }
        if &bytes[16..20] != MAGIC {
            return Err(Error::invalid(FORMAT, "invalid ADDN magic"));
        }

        let entry_count = u32::from_le_bytes([
            bytes[DEFAULT_COUNT_OFFSET],
            bytes[DEFAULT_COUNT_OFFSET + 1],
            bytes[DEFAULT_COUNT_OFFSET + 2],
            bytes[DEFAULT_COUNT_OFFSET + 3],
        ]) as usize;
        if entry_count > limits.max_entries {
            return Err(Error::budget(FORMAT, "entries"));
        }

        let default_bytes = entry_count
            .checked_mul(ENTRY_SIZE)
            .ok_or_else(|| Error::invalid(FORMAT, "default entry table size overflow"))?;
        let default_end = DEFAULT_ENTRIES_OFFSET
            .checked_add(default_bytes)
            .ok_or_else(|| Error::invalid(FORMAT, "default entry table end overflow"))?;
        if default_end > bytes.len() {
            return Err(Error::invalid(FORMAT, "default entry table exceeds input"));
        }

        let default_entries: Vec<AddonConfigEntry> = bytes[DEFAULT_ENTRIES_OFFSET..default_end]
            .chunks_exact(ENTRY_SIZE)
            .map(AddonConfigEntry::decode_one)
            .collect();
        let by_crc = build_crc_index(&default_entries);

        // Optional HUD layout section: 16-byte header followed by up to 4
        // blocks of (0x40-byte header + N * 32-byte entries).
        let mut hud_layouts: [Vec<AddonConfigEntry>; 4] = Default::default();
        let mut current_hud_layout = 0usize;
        let mut total_entries = entry_count;

        if bytes.len() - default_end >= HUD_SECTION_MIN_HEADER_SIZE {
            let section_hdr_size = u32::from_le_bytes([
                bytes[default_end],
                bytes[default_end + 1],
                bytes[default_end + 2],
                bytes[default_end + 3],
            ]) as usize;
            let entries_per_layout = u32::from_le_bytes([
                bytes[default_end + 4],
                bytes[default_end + 5],
                bytes[default_end + 6],
                bytes[default_end + 7],
            ]) as usize;
            current_hud_layout =
                u16::from_le_bytes([bytes[default_end + 8], bytes[default_end + 9]]) as usize;
            let layout_count =
                u16::from_le_bytes([bytes[default_end + 10], bytes[default_end + 11]]) as usize;

            if section_hdr_size >= HUD_SECTION_MIN_HEADER_SIZE
                && entries_per_layout > 0
                && layout_count > 0
            {
                let mut cursor = default_end
                    .checked_add(section_hdr_size)
                    .ok_or_else(|| Error::invalid(FORMAT, "HUD layout section offset overflow"))?;
                let layout_data_bytes = entries_per_layout
                    .checked_mul(ENTRY_SIZE)
                    .ok_or_else(|| Error::invalid(FORMAT, "HUD layout entry size overflow"))?;
                let stride = HUD_LAYOUT_HEADER_SIZE
                    .checked_add(layout_data_bytes)
                    .ok_or_else(|| Error::invalid(FORMAT, "HUD layout stride overflow"))?;

                for layout in hud_layouts.iter_mut().take(layout_count.min(4)) {
                    let Some(next_cursor) = cursor.checked_add(stride) else {
                        return Err(Error::invalid(FORMAT, "HUD layout range overflow"));
                    };
                    if next_cursor > bytes.len() {
                        break;
                    }
                    total_entries = total_entries
                        .checked_add(entries_per_layout)
                        .ok_or_else(|| Error::budget(FORMAT, "entries"))?;
                    if total_entries > limits.max_entries {
                        return Err(Error::budget(FORMAT, "entries"));
                    }
                    let start = cursor + HUD_LAYOUT_HEADER_SIZE;
                    *layout = bytes[start..next_cursor]
                        .chunks_exact(ENTRY_SIZE)
                        .map(AddonConfigEntry::decode_one)
                        .collect();
                    cursor = next_cursor;
                }
            }
        }

        Ok(Self {
            default_entries,
            hud_layouts,
            current_hud_layout: current_hud_layout.min(3),
            by_crc,
        })
    }

    /// Looks up a default entry by its raw CRC32 hash.
    pub fn get_by_crc(&self, name_crc: u32) -> Option<&AddonConfigEntry> {
        self.by_crc
            .get(&name_crc)
            .and_then(|&idx| self.default_entries.get(idx))
    }

    /// Looks up a default entry by window name without the `_a` suffix
    /// (for example `"Synthesis"`, `"RecipeNote"`, `"_ActionBar"`).
    pub fn get_by_name(&self, name: &str) -> Option<&AddonConfigEntry> {
        self.get_by_crc(addon_name_crc(name))
    }

    /// Returns the `ADDON.DAT` window name for zero-based standard hotbar
    /// `bar_0_based` (`0..=9`).
    pub const fn action_bar_addon_name(bar_0_based: u8) -> Option<&'static str> {
        match bar_0_based {
            0 => Some("_ActionBar"),
            1 => Some("_ActionBar01"),
            2 => Some("_ActionBar02"),
            3 => Some("_ActionBar03"),
            4 => Some("_ActionBar04"),
            5 => Some("_ActionBar05"),
            6 => Some("_ActionBar06"),
            7 => Some("_ActionBar07"),
            8 => Some("_ActionBar08"),
            9 => Some("_ActionBar09"),
            _ => None,
        }
    }

    /// Looks up the default entry for zero-based standard hotbar `bar_0_based` (`0..=9`).
    pub fn action_bar(&self, bar_0_based: u8) -> Option<&AddonConfigEntry> {
        let name = Self::action_bar_addon_name(bar_0_based)?;
        self.get_by_name(name)
    }

    /// Looks up the experience bar widget (`_Exp`).
    pub fn exp_bar(&self) -> Option<&AddonConfigEntry> {
        self.get_by_name(ADDON_EXP)
    }

    /// Looks up the character window (`Character`).
    pub fn character_window(&self) -> Option<&AddonConfigEntry> {
        self.get_by_name(ADDON_CHARACTER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_approx(actual: f32, expected: f32, label: &str) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "{label}: expected {expected}, got {actual}"
        );
    }

    #[test]
    fn hotbar_grid_padding_fractions_match_actionbarcustom_uld_geometry() {
        struct Case {
            layout: HotbarGridLayout,
            win_w: f32,
            win_h: f32,
            grid_w: f32,
            grid_h: f32,
            cell_w: f32,
            cell_h: f32,
            slot0: (f32, f32),
            slot11: (f32, f32),
        }

        let cases = [
            Case {
                layout: HotbarGridLayout::Grid1x12,
                win_w: 624.0,
                win_h: 72.0,
                grid_w: 540.0,
                grid_h: 44.0,
                cell_w: 45.0,
                cell_h: 44.0,
                slot0: (70.0, 36.0),
                slot11: (565.0, 36.0),
            },
            Case {
                layout: HotbarGridLayout::Grid2x6,
                win_w: 331.0,
                win_h: 121.0,
                grid_w: 270.0,
                grid_h: 98.0,
                cell_w: 45.0,
                cell_h: 49.0,
                slot0: (70.0, 36.0),
                slot11: (295.0, 85.0),
            },
            Case {
                layout: HotbarGridLayout::Grid3x4,
                win_w: 241.0,
                win_h: 170.0,
                grid_w: 180.0,
                grid_h: 147.0,
                cell_w: 45.0,
                cell_h: 49.0,
                slot0: (70.0, 36.0),
                slot11: (205.0, 134.0),
            },
            Case {
                layout: HotbarGridLayout::Grid4x3,
                win_w: 162.0,
                win_h: 260.0,
                grid_w: 135.0,
                grid_h: 196.0,
                cell_w: 45.0,
                cell_h: 49.0,
                slot0: (36.0, 36.0),
                slot11: (126.0, 183.0),
            },
            Case {
                layout: HotbarGridLayout::Grid6x2,
                win_w: 117.0,
                win_h: 358.0,
                grid_w: 90.0,
                grid_h: 294.0,
                cell_w: 45.0,
                cell_h: 49.0,
                slot0: (36.0, 36.0),
                slot11: (81.0, 281.0),
            },
            Case {
                layout: HotbarGridLayout::Grid12x1,
                win_w: 72.0,
                win_h: 618.0,
                grid_w: 44.0,
                grid_h: 540.0,
                cell_w: 44.0,
                cell_h: 45.0,
                slot0: (36.0, 50.0),
                slot11: (36.0, 545.0),
            },
        ];

        for case in cases {
            let (rows, cols) = case.layout.dimensions();
            let (pl, pr, pt, pb) = case.layout.grid_padding_fractions();
            let grid_left = case.win_w * pl;
            let grid_top = case.win_h * pt;
            let grid_w = case.win_w * (1.0 - pl - pr);
            let grid_h = case.win_h * (1.0 - pt - pb);
            let cell_w = grid_w / f32::from(cols);
            let cell_h = grid_h / f32::from(rows);
            let slot0_x = grid_left + 0.5 * cell_w;
            let slot0_y = grid_top + 0.5 * cell_h;
            let slot11_x = grid_left + (f32::from(cols) - 0.5) * cell_w;
            let slot11_y = grid_top + (f32::from(rows) - 0.5) * cell_h;
            let name = case.layout.label();

            assert_approx(grid_w, case.grid_w, &format!("{name} grid_w"));
            assert_approx(grid_h, case.grid_h, &format!("{name} grid_h"));
            assert_approx(cell_w, case.cell_w, &format!("{name} cell_w"));
            assert_approx(cell_h, case.cell_h, &format!("{name} cell_h"));
            assert_approx(slot0_x, case.slot0.0, &format!("{name} slot0.x"));
            assert_approx(slot0_y, case.slot0.1, &format!("{name} slot0.y"));
            assert_approx(slot11_x, case.slot11.0, &format!("{name} slot11.x"));
            assert_approx(slot11_y, case.slot11.1, &format!("{name} slot11.y"));

            if cols > 1 {
                let dx = (slot11_x - slot0_x) / f32::from(cols - 1);
                assert_approx(dx, case.cell_w, &format!("{name} dx"));
            }
            if rows > 1 {
                let dy = (slot11_y - slot0_y) / f32::from(rows - 1);
                assert_approx(dy, case.cell_h, &format!("{name} dy"));
            }
        }
    }
}

#[cfg(all(test, feature = "serde"))]
mod serde_tests {
    use super::*;

    #[test]
    fn addon_data_repr_rebuilds_crc_index_and_clamps_layout() {
        let entry = AddonConfigEntry {
            name_crc: addon_name_crc(ADDON_SYNTHESIS),
            x_pct: 50.0,
            y_pct: 20.0,
            scale: 1.0,
            element_flags: 0,
            width: 480,
            height: 380,
            anchor: AddonAnchor::TopCenter,
            visibility: 1,
            flags_b3: 0,
            alpha: 255,
        };
        let zero_entry = AddonConfigEntry {
            name_crc: 0,
            ..entry
        };
        let data = AddonData::from(AddonDataRepr {
            default_entries: vec![zero_entry, entry],
            hud_layouts: Default::default(),
            current_hud_layout: 9,
        });
        assert_eq!(data.current_hud_layout, 3);
        assert_eq!(data.get_by_crc(0), None);
        assert_eq!(data.get_by_name(ADDON_SYNTHESIS), Some(&entry));
    }
}
