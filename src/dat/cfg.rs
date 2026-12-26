//! Parser for plain-text `FFXIV.cfg` client configuration files.

use std::collections::BTreeMap;

use super::{Error, Limits};

const FORMAT: &str = "FFXIV.cfg";

/// Parsed display and UI scaling configuration from `FFXIV.cfg`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FfxivCfg {
    pub language: Option<u32>,
    pub region: Option<u32>,
    pub ui_base_scale: u32,
    pub ui_high_scale: u32,
    pub ui_asset_type: u32,
    pub screen_width: u32,
    pub screen_height: u32,
    pub screen_mode: u32,
    pub raw_values: BTreeMap<String, String>,
}

impl Default for FfxivCfg {
    fn default() -> Self {
        Self {
            language: None,
            region: None,
            ui_base_scale: 2, // 100%
            ui_high_scale: 0, // 100%
            ui_asset_type: 0,
            screen_width: 1920,
            screen_height: 1080,
            screen_mode: 0,
            raw_values: BTreeMap::new(),
        }
    }
}

impl FfxivCfg {
    /// Parses `FFXIV.cfg` text using [`Limits::default`].
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::parse_with_limits(text, Limits::default())
    }

    /// Parses `FFXIV.cfg` text while enforcing `limits` on input bytes and
    /// stored key-value entries.
    pub fn parse_with_limits(text: &str, limits: Limits) -> Result<Self, Error> {
        if text.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }

        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut cfg = Self::default();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('<') {
                continue;
            }
            let Some((key, rest)) = trimmed.split_once(char::is_whitespace) else {
                continue;
            };
            let val = rest.trim_start();
            if val.is_empty() {
                continue;
            }

            if !cfg.raw_values.contains_key(key) && cfg.raw_values.len() >= limits.max_entries {
                return Err(Error::budget(FORMAT, "entries"));
            }
            cfg.raw_values.insert(key.to_owned(), val.to_owned());

            if let Ok(num) = val.parse::<u32>() {
                match key {
                    "Language" => cfg.language = Some(num),
                    "Region" => cfg.region = Some(num),
                    "UiBaseScale" => cfg.ui_base_scale = num,
                    "UiHighScale" => cfg.ui_high_scale = num,
                    "UiAssetType" => cfg.ui_asset_type = num,
                    "ScreenWidth" => cfg.screen_width = num,
                    "ScreenHeight" => cfg.screen_height = num,
                    "ScreenMode" => cfg.screen_mode = num,
                    _ => {}
                }
            }
        }
        Ok(cfg)
    }

    /// Parses UTF-8 `FFXIV.cfg` bytes using [`Limits::default`].
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_bytes_with_limits(bytes, Limits::default())
    }

    /// Parses UTF-8 `FFXIV.cfg` bytes while enforcing `limits`.
    pub fn parse_bytes_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        let text =
            std::str::from_utf8(bytes).map_err(|_| Error::invalid(FORMAT, "invalid UTF-8"))?;
        Self::parse_with_limits(text, limits)
    }

    /// Looks up a raw configuration value by key name.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.raw_values.get(key).map(String::as_str)
    }

    /// Base UI scale factor corresponding to `UiBaseScale` (`2` = 1.0).
    pub const fn ui_base_scale_factor(&self) -> f32 {
        match self.ui_base_scale {
            0 => 0.8,
            1 => 0.9,
            2 => 1.0,
            3 => 1.1,
            4 => 1.2,
            5 => 1.4,
            _ => 1.0,
        }
    }

    /// High-DPI UI scale multiplier corresponding to `UiHighScale`
    /// (`0` = 100%, `1` = 150%, `2` = 200%, `3` = 300%).
    pub const fn ui_high_scale_factor(&self) -> f32 {
        match self.ui_high_scale {
            0 => 1.0,
            1 => 1.5,
            2 => 2.0,
            3 => 3.0,
            _ => 1.0,
        }
    }
}
