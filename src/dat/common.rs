//! Parser for plain-text character `COMMON.DAT` hotbar sharing settings.

use super::{Error, Limits};

const FORMAT: &str = "COMMON.DAT";

/// Parsed hotbar sharing and lock flags from `COMMON.DAT`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CommonDat {
    /// `HotbarCommon01..=10` (`true` = shared across jobs, `false` = job-specific).
    pub hotbar_common: [bool; 10],
    /// `HotbarLock` flag.
    pub hotbar_lock: bool,
}

impl Default for CommonDat {
    fn default() -> Self {
        Self {
            // Default FFXIV profile: bars 1-3 job-specific, bars 4-10 shared.
            hotbar_common: [
                false, false, false, true, true, true, true, true, true, true,
            ],
            hotbar_lock: false,
        }
    }
}

impl CommonDat {
    /// Parses `COMMON.DAT` text using [`Limits::default`].
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::parse_with_limits(text, Limits::default())
    }

    /// Parses `COMMON.DAT` text while enforcing `limits` on input bytes.
    pub fn parse_with_limits(text: &str, limits: Limits) -> Result<Self, Error> {
        if text.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }

        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut dat = Self::default();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('<') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let Some(key) = parts.next() else { continue };
            let Some(val) = parts.next() else { continue };
            let flag = val == "1";

            if key == "HotbarLock" {
                dat.hotbar_lock = flag;
            } else if let Some(suffix) = key.strip_prefix("HotbarCommon")
                && let Ok(idx_1_based) = suffix.parse::<usize>()
                && (1..=10).contains(&idx_1_based)
            {
                dat.hotbar_common[idx_1_based - 1] = flag;
            }
        }
        Ok(dat)
    }

    /// Parses UTF-8 `COMMON.DAT` bytes using [`Limits::default`].
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_bytes_with_limits(bytes, Limits::default())
    }

    /// Parses UTF-8 `COMMON.DAT` bytes while enforcing `limits`.
    pub fn parse_bytes_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        let text =
            std::str::from_utf8(bytes).map_err(|_| Error::invalid(FORMAT, "invalid UTF-8"))?;
        Self::parse_with_limits(text, limits)
    }

    /// Returns whether zero-based hotbar `bar_0_based` (`0..=9`) is shared.
    pub fn is_hotbar_shared(&self, bar_0_based: u8) -> bool {
        self.hotbar_common
            .get(usize::from(bar_0_based))
            .copied()
            .unwrap_or(false)
    }
}
