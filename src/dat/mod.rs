//! Pure parsers for FFXIV client configuration (`FFXIV.cfg`) and local
//! character save files (`COMMON.DAT`, `GEARSET.DAT`, `HOTBAR.DAT`,
//! `KEYBIND.DAT`, `ADDON.DAT`).
//!
//! All parsers operate strictly on in-memory `&[u8]` or `&str` inputs without
//! filesystem, OS environment, watcher, or async runtime dependencies. Input
//! sizes, record counts, offsets, and arithmetic are checked against explicit
//! [`Limits`].

pub mod addon;
pub mod cfg;
pub mod common;
pub mod gearset;
pub mod hotbar;
pub mod keybind;

pub use addon::{
    ADDON_CHARACTER, ADDON_EXP, ADDON_PARAMETER_WIDGET, ADDON_RECIPE_NOTE, ADDON_SYNTHESIS,
    AddonAnchor, AddonConfigEntry, AddonData, HotbarGridLayout, addon_name_crc,
};
pub use cfg::FfxivCfg;
pub use common::CommonDat;
pub use gearset::{
    GEARSET_FLAG_DISPLAY_FACEWEAR, GEARSET_FLAG_DISPLAY_HEADGEAR, GEARSET_FLAG_DISPLAY_WEAPON,
    GEARSET_FLAG_EXISTS, GEARSET_FLAG_HAS_EQUIP_MISMATCH, GEARSET_FLAG_VISOR_TOGGLED, GearsetData,
    GearsetEntry, GearsetEquipSlot, GearsetItem,
};
pub use hotbar::{HotbarCommandType, HotbarData, HotbarSlot};
pub use keybind::{KeyModifiers, KeybindBinding, KeybindData, Shortcut, XivKeyCode};

use std::fmt;

/// Errors returned while decoding FFXIV client configuration or `.DAT` files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidData {
        format: &'static str,
        reason: &'static str,
    },
    BudgetExceeded {
        format: &'static str,
        what: &'static str,
    },
}

impl Error {
    pub(crate) const fn invalid(format: &'static str, reason: &'static str) -> Self {
        Self::InvalidData { format, reason }
    }

    pub(crate) const fn budget(format: &'static str, what: &'static str) -> Self {
        Self::BudgetExceeded { format, what }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData { format, reason } => write!(f, "invalid {format} data: {reason}"),
            Self::BudgetExceeded { format, what } => write!(f, "{format} {what} budget exceeded"),
        }
    }
}

impl std::error::Error for Error {}

/// Resource limits enforced by `parse_with_limits` entry points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Limits {
    pub max_input_bytes: usize,
    pub max_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_entries: 262_144,
        }
    }
}

/// Applies a single-byte XOR mask to `bytes`, returning a newly allocated
/// buffer.
pub fn xor_bytes(bytes: &[u8], key: u8) -> Vec<u8> {
    bytes.iter().map(|&b| b ^ key).collect()
}

/// Applies a single-byte XOR mask to `bytes` in place.
pub fn xor_in_place(bytes: &mut [u8], key: u8) {
    for b in bytes {
        *b ^= key;
    }
}
