//! Parser for binary XOR-obfuscated character `HOTBAR.DAT` files.
//!
//! Layout: a 16-byte little-endian header whose `u32` at offset `8..12` gives
//! the payload byte length, followed by 8-byte slot records obfuscated with
//! XOR `0x31`.

use super::{CommonDat, Error, Limits};

const FORMAT: &str = "HOTBAR.DAT";

/// Fixed byte length of the `HOTBAR.DAT` file header.
pub const HEADER_SIZE: usize = 16;
/// Single-byte XOR mask applied to `HOTBAR.DAT` slot payloads.
pub const XOR_KEY: u8 = 0x31;
/// Fixed byte length of one encoded hotbar slot record.
pub const SLOT_SIZE: usize = 8;

/// Command category stored in a `HOTBAR.DAT` slot (`HotbarSlotType`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HotbarCommandType {
    Empty,
    /// Action from the `Action` sheet.
    Action,
    Item,
    EventItem,
    Emote,
    Macro,
    /// Crafting action from the `CraftAction` sheet.
    CraftAction,
    GeneralAction,
    Other(u8),
}

impl HotbarCommandType {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Empty,
            1 => Self::Action,
            2 => Self::Item,
            3 => Self::EventItem,
            6 => Self::Emote,
            7 => Self::Macro,
            9 => Self::CraftAction,
            10 => Self::GeneralAction,
            other => Self::Other(other),
        }
    }

    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Empty => 0,
            Self::Action => 1,
            Self::Item => 2,
            Self::EventItem => 3,
            Self::Emote => 6,
            Self::Macro => 7,
            Self::CraftAction => 9,
            Self::GeneralAction => 10,
            Self::Other(v) => v,
        }
    }
}

/// One decoded 8-byte hotbar slot record (`<u32 u8 u8 u8 u8`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HotbarSlot {
    pub cmd_id: u32,
    /// `0` for shared bars, or an FFXIV `ClassJob` ID.
    pub class_job_id: u8,
    /// `0..=9` for standard hotbars 1..=10; `10..` for cross hotbars.
    pub hotbar_id: u8,
    /// `0..=11` for standard hotbar slots 1..=12.
    pub slot_id: u8,
    pub cmd_type: HotbarCommandType,
}

/// Parsed `HOTBAR.DAT` hotbar assignments.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HotbarData {
    pub slots: Vec<HotbarSlot>,
}

impl HotbarData {
    /// Decodes `HOTBAR.DAT` bytes using [`Limits::default`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    /// Decodes `HOTBAR.DAT` bytes while enforcing `limits`.
    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        if bytes.len() < HEADER_SIZE {
            return Err(Error::invalid(FORMAT, "truncated header"));
        }

        let data_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let end = HEADER_SIZE
            .checked_add(data_len)
            .ok_or_else(|| Error::invalid(FORMAT, "payload length overflow"))?;
        if end > bytes.len() {
            return Err(Error::invalid(
                FORMAT,
                "declared payload length exceeds input",
            ));
        }

        let payload = &bytes[HEADER_SIZE..end];
        let record_count = payload.len() / SLOT_SIZE;
        if record_count > limits.max_entries {
            return Err(Error::budget(FORMAT, "entries"));
        }

        let mut slots = Vec::new();
        for chunk in payload.chunks_exact(SLOT_SIZE) {
            let cmd_id = u32::from_le_bytes([
                chunk[0] ^ XOR_KEY,
                chunk[1] ^ XOR_KEY,
                chunk[2] ^ XOR_KEY,
                chunk[3] ^ XOR_KEY,
            ]);
            let class_job_id = chunk[4] ^ XOR_KEY;
            let hotbar_id = chunk[5] ^ XOR_KEY;
            let slot_id = chunk[6] ^ XOR_KEY;
            let cmd_type = HotbarCommandType::from_raw(chunk[7] ^ XOR_KEY);

            if cmd_id == 0 || cmd_type == HotbarCommandType::Empty {
                continue;
            }

            slots.push(HotbarSlot {
                cmd_id,
                class_job_id,
                hotbar_id,
                slot_id,
                cmd_type,
            });
        }

        Ok(Self { slots })
    }

    /// Resolves effective standard hotbar slots (`hotbar_id < 10`, `slot_id < 12`)
    /// for `class_job_id`, applying per-bar sharing flags from `common`.
    pub fn effective_slots_for_job(&self, class_job_id: u8, common: &CommonDat) -> Vec<HotbarSlot> {
        let mut out: Vec<HotbarSlot> = self
            .slots
            .iter()
            .copied()
            .filter(|s| {
                if s.hotbar_id >= 10 || s.slot_id >= 12 {
                    return false;
                }
                let expected_job = if common.is_hotbar_shared(s.hotbar_id) {
                    0
                } else {
                    class_job_id
                };
                s.class_job_id == expected_job
            })
            .collect();
        out.sort_by_key(|s| (s.hotbar_id, s.slot_id));
        out
    }
}
