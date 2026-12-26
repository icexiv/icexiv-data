//! Parser for binary XOR-obfuscated character `KEYBIND.DAT` files.
//!
//! Layout: a 16-byte little-endian header whose `u32` at offset `8..12` gives
//! the payload length, an optional `0xFF` leading marker byte, and an XOR
//! `0x73` stream of `'T'` (name) / `'C'` (binding value) TLV record pairs.

use std::collections::BTreeMap;
use std::fmt;

use super::{Error, Limits, xor_bytes};

const FORMAT: &str = "KEYBIND.DAT";

/// Fixed byte length of the `KEYBIND.DAT` file header.
pub const HEADER_SIZE: usize = 16;
/// Single-byte XOR mask applied to `KEYBIND.DAT` TLV payloads.
pub const XOR_KEY: u8 = 0x73;

/// Modifier bitmask encoded in `KEYBIND.DAT` (`0x01` = Shift, `0x02` = Ctrl,
/// `0x04` = Alt).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KeyModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl KeyModifiers {
    pub const fn from_mask(mask: u8) -> Self {
        Self {
            shift: (mask & 0x01) != 0,
            ctrl: (mask & 0x02) != 0,
            alt: (mask & 0x04) != 0,
        }
    }

    pub const fn to_mask(self) -> u8 {
        (if self.shift { 0x01 } else { 0 })
            | (if self.ctrl { 0x02 } else { 0 })
            | (if self.alt { 0x04 } else { 0 })
    }

    pub const fn is_empty(self) -> bool {
        !self.shift && !self.ctrl && !self.alt
    }
}

/// FFXIV virtual key code stored as a hexadecimal byte in `KEYBIND.DAT`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct XivKeyCode(pub u8);

impl XivKeyCode {
    pub const NONE: Self = Self(0x00);

    pub const fn is_none(self) -> bool {
        self.0 == 0x00
    }

    /// Returns whether this code represents a mouse button (`0xA0..=0xA6`).
    pub const fn is_mouse_button(self) -> bool {
        matches!(self.0, 0xA0..=0xA6)
    }

    /// Returns whether this code represents a gamepad button (`0xA7..=0xB6`).
    pub const fn is_gamepad_button(self) -> bool {
        matches!(self.0, 0xA7..=0xB6)
    }

    /// Returns whether this code represents a non-empty keyboard key.
    pub const fn is_keyboard_key(self) -> bool {
        self.0 != 0 && !self.is_mouse_button() && !self.is_gamepad_button()
    }

    /// Human-readable display label for this key code.
    pub fn display_name(self) -> String {
        self.to_string()
    }
}

impl fmt::Display for XivKeyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.0 {
            0x00 => "None",
            0x08 => "Backspace",
            0x09 => "Tab",
            0x0D => "Enter",
            0x10 => "Shift",
            0x11 => "Ctrl",
            0x12 => "Alt",
            0x13 => "Pause",
            0x14 => "CapsLock",
            0x1B => "Esc",
            0x20 => "Space",
            0x21 => "PageUp",
            0x22 => "PageDown",
            0x23 => "End",
            0x24 => "Home",
            0x25 => "Left",
            0x26 => "Up",
            0x27 => "Right",
            0x28 => "Down",
            0x2C => "PrintScreen",
            0x2D => "Insert",
            0x2E => "Delete",
            b'0'..=b'9' | b'A'..=b'Z' => return write!(f, "{}", self.0 as char),
            0x60..=0x69 => return write!(f, "Num{}", self.0 - 0x60),
            0x6A => "Num*",
            0x6B => "Num+",
            0x6D => "Num-",
            0x6E => "Num.",
            0x6F => "Num/",
            0x70..=0x7B => return write!(f, "F{}", self.0 - 0x70 + 1),
            0x80 => "NumLock",
            0x81 => "ScrollLock",
            // Internal FFXIV OEM key mappings.
            0x82 => "=",
            0x83 => ",",
            0x84 => "-",
            0x85 => ".",
            0x86 => "/",
            0x87 => ";",
            0x88 => "`",
            0x89 => "[",
            0x8A => "\\",
            0x8B => "]",
            0x8C => "'",
            // Mouse buttons.
            0xA0 => "Mouse1",
            0xA1 => "Mouse3",
            0xA2 => "Mouse2",
            0xA3 => "Mouse4",
            0xA4 => "Mouse5",
            0xA5 => "Mouse6",
            0xA6 => "Mouse7",
            other => return write!(f, "0x{other:02X}"),
        };
        f.write_str(name)
    }
}

/// Single keybind shortcut combining a key code and modifiers.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Shortcut {
    pub key: XivKeyCode,
    pub modifiers: KeyModifiers,
}

impl Shortcut {
    /// Parses a `<key_hex>.<mod_hex>` binding pair (for example `"31.02"`).
    /// Returns `None` for empty (`00.*`) or malformed pairs.
    pub fn parse_pair(pair: &str) -> Option<Self> {
        let (key_hex, mod_hex) = pair.trim().split_once('.')?;
        let key = u8::from_str_radix(key_hex, 16).ok()?;
        let mods = u8::from_str_radix(mod_hex, 16).ok()?;
        if key == 0 {
            return None;
        }
        Some(Self {
            key: XivKeyCode(key),
            modifiers: KeyModifiers::from_mask(mods),
        })
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.modifiers.alt {
            f.write_str("Alt+")?;
        }
        if self.modifiers.shift {
            f.write_str("Shift+")?;
        }
        write!(f, "{}", self.key)
    }
}

/// Primary and secondary bindings for a single `KEYBIND.DAT` command.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KeybindBinding {
    pub primary: Option<Shortcut>,
    pub secondary: Option<Shortcut>,
}

impl KeybindBinding {
    /// Prefers a keyboard shortcut, falling back to mouse or gamepad bindings.
    pub fn preferred_shortcut(&self) -> Option<Shortcut> {
        if let Some(s) = self.primary.filter(|s| s.key.is_keyboard_key()) {
            return Some(s);
        }
        if let Some(s) = self.secondary.filter(|s| s.key.is_keyboard_key()) {
            return Some(s);
        }
        self.primary.or(self.secondary)
    }

    /// Returns the first bound keyboard shortcut, excluding mouse and gamepad
    /// inputs.
    pub fn keyboard_shortcut(&self) -> Option<Shortcut> {
        self.primary
            .filter(|s| s.key.is_keyboard_key())
            .or_else(|| self.secondary.filter(|s| s.key.is_keyboard_key()))
    }
}

/// Parsed `KEYBIND.DAT` binding map.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KeybindData {
    pub bindings: BTreeMap<String, KeybindBinding>,
}

impl KeybindData {
    /// Decodes `KEYBIND.DAT` bytes using [`Limits::default`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    /// Decodes `KEYBIND.DAT` bytes while enforcing `limits`.
    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        if bytes.len() < HEADER_SIZE {
            return Err(Error::invalid(FORMAT, "truncated header"));
        }

        let data_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let min_end = HEADER_SIZE
            .checked_add(data_len)
            .ok_or_else(|| Error::invalid(FORMAT, "payload length overflow"))?;
        if min_end > bytes.len() {
            return Err(Error::invalid(
                FORMAT,
                "declared payload length exceeds input",
            ));
        }

        if bytes.len() == HEADER_SIZE {
            return Ok(Self::default());
        }

        // Retail files typically place a single 0xFF marker byte after the
        // 16-byte header before the XOR 0x73 TLV payload.
        let start = if bytes[HEADER_SIZE] == 0xFF {
            HEADER_SIZE + 1
        } else {
            HEADER_SIZE
        };
        let end = start.saturating_add(data_len).min(bytes.len());
        let decoded = xor_bytes(&bytes[start..end], XOR_KEY);

        let mut bindings = BTreeMap::new();
        let mut pos = 0usize;
        while pos + 3 <= decoded.len() {
            if decoded[pos] != b'T' {
                break;
            }
            let name_len = u16::from_le_bytes([decoded[pos + 1], decoded[pos + 2]]) as usize;
            pos += 3;
            let name_end = pos
                .checked_add(name_len)
                .ok_or_else(|| Error::invalid(FORMAT, "TLV name length overflow"))?;
            if name_end > decoded.len() {
                return Err(Error::invalid(FORMAT, "TLV name exceeds payload"));
            }
            let name_bytes = trim_nul(&decoded[pos..name_end]);
            let name = String::from_utf8_lossy(name_bytes).into_owned();
            pos = name_end;

            if pos + 3 > decoded.len() || decoded[pos] != b'C' {
                return Err(Error::invalid(FORMAT, "missing TLV value tag 'C'"));
            }
            let val_len = u16::from_le_bytes([decoded[pos + 1], decoded[pos + 2]]) as usize;
            pos += 3;
            let val_end = pos
                .checked_add(val_len)
                .ok_or_else(|| Error::invalid(FORMAT, "TLV value length overflow"))?;
            if val_end > decoded.len() {
                return Err(Error::invalid(FORMAT, "TLV value exceeds payload"));
            }
            let val_bytes = trim_nul(&decoded[pos..val_end]);
            let val_str = String::from_utf8_lossy(val_bytes);
            pos = val_end;

            if !bindings.contains_key(&name) && bindings.len() >= limits.max_entries {
                return Err(Error::budget(FORMAT, "entries"));
            }

            let mut parts = val_str.split(',');
            let primary = parts.next().and_then(Shortcut::parse_pair);
            let secondary = parts.next().and_then(Shortcut::parse_pair);
            bindings.insert(name, KeybindBinding { primary, secondary });
        }

        Ok(Self { bindings })
    }

    /// Returns the `KEYBIND.DAT` key name for zero-based standard hotbar
    /// `(bar_0_based, slot_0_based)` (for example `(0, 0) -> "HOTBAR_1_1"`,
    /// `(0, 10) -> "HOTBAR_1_A"`).
    pub fn hotbar_key_name(bar_0_based: u8, slot_0_based: u8) -> Option<String> {
        if bar_0_based >= 10 || slot_0_based >= 12 {
            return None;
        }
        let slot_ch = match slot_0_based {
            0..=8 => (b'1' + slot_0_based) as char,
            9 => '0',
            10 => 'A',
            11 => 'B',
            _ => unreachable!(),
        };
        Some(format!("HOTBAR_{}_{slot_ch}", bar_0_based + 1))
    }

    /// Looks up the binding for a zero-based standard hotbar slot.
    pub fn hotbar_binding(&self, bar_0_based: u8, slot_0_based: u8) -> Option<KeybindBinding> {
        let key = Self::hotbar_key_name(bar_0_based, slot_0_based)?;
        self.bindings.get(&key).copied()
    }

    /// Looks up the preferred shortcut for a zero-based standard hotbar slot.
    pub fn hotbar_shortcut(&self, bar_0_based: u8, slot_0_based: u8) -> Option<Shortcut> {
        self.hotbar_binding(bar_0_based, slot_0_based)?
            .preferred_shortcut()
    }

    pub fn confirm_binding(&self) -> Option<KeybindBinding> {
        for key in ["OK", "MENU_CONFIRM", "CONFIRM"] {
            if let Some(b) = self.bindings.get(key).copied()
                && (b.primary.is_some() || b.secondary.is_some())
            {
                return Some(b);
            }
        }
        None
    }

    pub fn confirm_shortcut(&self) -> Option<Shortcut> {
        self.confirm_binding()?.preferred_shortcut()
    }

    pub fn cancel_binding(&self) -> Option<KeybindBinding> {
        self.bindings.get("CANCEL").copied()
    }

    pub fn cancel_shortcut(&self) -> Option<Shortcut> {
        self.cancel_binding()?.preferred_shortcut()
    }

    pub fn escape_binding(&self) -> Option<KeybindBinding> {
        self.bindings.get("ESC").copied()
    }

    pub fn escape_shortcut(&self) -> Option<Shortcut> {
        self.escape_binding()?.preferred_shortcut()
    }

    pub fn recipe_note_binding(&self) -> Option<KeybindBinding> {
        for key in ["MENU_CRAFT", "RECIPE_NOTE"] {
            if let Some(b) = self.bindings.get(key).copied()
                && (b.primary.is_some() || b.secondary.is_some())
            {
                return Some(b);
            }
        }
        None
    }

    pub fn recipe_note_shortcut(&self) -> Option<Shortcut> {
        self.recipe_note_binding()?.preferred_shortcut()
    }

    pub fn duty_action_2_shortcut(&self) -> Option<Shortcut> {
        for key in [
            "HOTBAR_CONTENTS_ACT_R",
            "CONTENT_ACTION_2",
            "CONTENTS_ACTION_2",
        ] {
            if let Some(s) = self.bindings.get(key).and_then(|b| b.preferred_shortcut()) {
                return Some(s);
            }
        }
        None
    }
}

fn trim_nul(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    &bytes[..end]
}
