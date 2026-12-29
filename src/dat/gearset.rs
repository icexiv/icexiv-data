//! Parser for binary XOR-obfuscated character `GEARSET.DAT` files
//! (`UserFileEvent`, `file_id = 5`).
//!
//! Layout:
//! - 16-byte little-endian `UserFileEvent` header: `file_id` (`u16`, `5`),
//!   `file_version` (`u16`), `max_payload_size` (`u32`), `actual_payload_size`
//!   (`u32`), and `reserved` (`u32`).
//! - Payload at offset `0x10`: leading `0xFF` codec marker followed by
//!   `actual_payload_size - 1` bytes XOR-obfuscated with `0x73`, followed by
//!   16 bytes of trailing zero padding (`45,689` bytes total on version `0x6e`).
//! - Decoded payload (`45,656` bytes on version `0x6e`):
//!   - 4-byte header: marker (`0x00`), `current_gearset_index` (`0..=99` or
//!     `0xFF`), `has_unsaved_changes` (`0` = synced, nonzero = unsynced), and
//!     1 padding byte.
//!   - Up to `101` fixed slots (`0..=99` user gearsets, `100` internal
//!     snapshot): `0x1c4` (452) bytes each on `file_version >= 0x6d`, `0x1c0`
//!     (448) bytes each on `< 0x6d`.

use super::{Error, Limits, xor_bytes};

const FORMAT: &str = "GEARSET.DAT";

/// Fixed byte length of the `UserFileEvent` file header.
pub const HEADER_SIZE: usize = 16;
/// Trailing zero-padding byte length appended after the payload on disk.
pub const TRAILING_PADDING_SIZE: usize = 16;
/// `UserFileEvent` file identifier for `GEARSET.DAT`.
pub const FILE_ID: u16 = 5;
/// File version `0x6e` (110) introducing the display-facewear entry flag.
pub const VERSION_FACEWEAR_FLAG: u16 = 0x6e;
/// File version `0x6d` (109) introducing `stain1_id` and `glasses_ids`
/// (expanding entry size from `0x1c0` to `0x1c4`).
pub const VERSION_GLASSES: u16 = 0x6d;
/// File version `0x6b` (107) introducing `glamour_plate_link`.
pub const VERSION_GLAMOUR_PLATE: u16 = 0x6b;
/// Leading codec marker byte at offset `0x10` before the XOR payload.
pub const XOR_MARKER: u8 = 0xFF;
/// Single-byte XOR mask applied to the `GEARSET.DAT` payload after byte `0x10`.
pub const XOR_KEY: u8 = 0x73;
/// Total number of fixed slots (`0..=99` user gearsets + `100` snapshot).
pub const SLOT_COUNT: usize = 101;
/// Number of user-accessible gearset slots (`0..=99`).
pub const USER_SLOT_COUNT: usize = 100;
/// Exclusive upper bound for valid user gearset indices (`0..100`).
pub const USER_SLOT_LIMIT: u8 = 100;
/// Sentinel value indicating no gearset index is selected or assigned.
pub const INDEX_NONE: u8 = 0xFF;
/// Number of equipment slots per gearset entry (`0` = MainHand .. `13` = SoulCrystal).
pub const ITEM_COUNT: usize = 14;
/// Fixed byte length of one encoded [`GearsetItem`] record (`0x1c`).
pub const ITEM_SIZE: usize = 0x1c;
/// Fixed byte length of one encoded [`GearsetEntry`] for `file_version >= 0x6d` (`0x1c4`).
pub const ENTRY_SIZE_V6D: usize = 0x1c4;
/// Fixed byte length of one encoded [`GearsetEntry`] for `file_version < 0x6d` (`0x1c0`).
pub const ENTRY_SIZE_LEGACY: usize = 0x1c0;
/// Fixed byte width of the null-terminated UTF-8 gearset name field (`0x30`).
pub const NAME_FIELD_SIZE: usize = 48;
/// Item ID offset marking a High Quality (HQ) item (`+1,000,000`).
pub const HQ_ITEM_ID_OFFSET: u32 = 1_000_000;
/// Item ID offset marking a Collectable item (`+500,000`).
pub const COLLECTABLE_ITEM_ID_OFFSET: u32 = 500_000;

/// [`GearsetEntry::flags`] bit 0: valid / occupied gearset slot.
pub const GEARSET_FLAG_EXISTS: u8 = 0x01;
/// [`GearsetEntry::flags`] bit 2: incomplete equip / equipment mismatch.
pub const GEARSET_FLAG_HAS_EQUIP_MISMATCH: u8 = 0x04;
/// [`GearsetEntry::flags`] bit 3: display headgear enabled.
pub const GEARSET_FLAG_DISPLAY_HEADGEAR: u8 = 0x08;
/// [`GearsetEntry::flags`] bit 4: display weapon when sheathed enabled.
pub const GEARSET_FLAG_DISPLAY_WEAPON: u8 = 0x10;
/// [`GearsetEntry::flags`] bit 5: visor toggled.
pub const GEARSET_FLAG_VISOR_TOGGLED: u8 = 0x20;
/// [`GearsetEntry::flags`] bit 6: display facewear / glasses enabled (`file_version >= 0x6e`).
pub const GEARSET_FLAG_DISPLAY_FACEWEAR: u8 = 0x40;

const DECODED_HEADER_SIZE: usize = 4;
const ITEM_FLAGS_MASK: u8 = 0x1f;

/// Equipment slot index inside [`GearsetEntry::items`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum GearsetEquipSlot {
    MainHand = 0,
    OffHand = 1,
    Head = 2,
    Body = 3,
    Hands = 4,
    /// Deprecated waist slot (zeroed in 6.0+ files).
    Waist = 5,
    Legs = 6,
    Feet = 7,
    Ears = 8,
    Neck = 9,
    Wrists = 10,
    RingRight = 11,
    RingLeft = 12,
    SoulCrystal = 13,
}

impl GearsetEquipSlot {
    /// Returns the zero-based index (`0..14`) inside [`GearsetEntry::items`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts a zero-based index (`0..14`) into a [`GearsetEquipSlot`].
    pub const fn try_from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::MainHand),
            1 => Some(Self::OffHand),
            2 => Some(Self::Head),
            3 => Some(Self::Body),
            4 => Some(Self::Hands),
            5 => Some(Self::Waist),
            6 => Some(Self::Legs),
            7 => Some(Self::Feet),
            8 => Some(Self::Ears),
            9 => Some(Self::Neck),
            10 => Some(Self::Wrists),
            11 => Some(Self::RingRight),
            12 => Some(Self::RingLeft),
            13 => Some(Self::SoulCrystal),
            _ => None,
        }
    }
}

/// One 28-byte (`0x1c`) equipment slot record inside a [`GearsetEntry`].
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GearsetItem {
    /// Raw item ID (`+1,000,000` for HQ, `+500,000` for Collectable).
    pub item_id: u32,
    /// Raw glamour item ID.
    pub glamour_id: u32,
    /// Dye channel 1 (`Stain`) ID.
    pub stain0_id: u8,
    /// Dye channel 2 (`Stain`) ID (`file_version >= 0x6d`; `0` on older versions).
    pub stain1_id: u8,
    /// Melded `Materia` row IDs (up to 5).
    pub materia: [u16; 5],
    /// Melded `Materia` tier/grade indices (up to 5).
    pub materia_grades: [u8; 5],
    /// Per-slot equip-diff flag bits (`& 0x1f`).
    pub flags: u8,
}

impl GearsetItem {
    /// Returns the base `Item` row ID with HQ (`+1,000,000`) and Collectable
    /// (`+500,000`) offsets stripped.
    pub const fn base_item_id(&self) -> u32 {
        self.item_id % COLLECTABLE_ITEM_ID_OFFSET
    }

    /// Returns the base glamour `Item` row ID with quality offsets stripped.
    pub const fn base_glamour_id(&self) -> u32 {
        self.glamour_id % COLLECTABLE_ITEM_ID_OFFSET
    }

    /// Returns `true` when `item_id` carries the HQ offset (`>= 1,000,000`).
    pub const fn is_hq(&self) -> bool {
        self.item_id >= HQ_ITEM_ID_OFFSET
    }

    /// Returns `true` when `item_id` carries the Collectable offset
    /// (`500,000..1,000,000`).
    pub const fn is_collectable(&self) -> bool {
        self.item_id >= COLLECTABLE_ITEM_ID_OFFSET && self.item_id < HQ_ITEM_ID_OFFSET
    }

    /// Returns `true` when no item is stored in this slot (`item_id == 0`).
    pub const fn is_empty(&self) -> bool {
        self.item_id == 0
    }
}

/// One gearset slot record decoded from `GEARSET.DAT` (`0x1c4` bytes on
/// `file_version >= 0x6d`, `0x1c0` bytes on `< 0x6d`).
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GearsetEntry {
    /// Slot index `0..=99`, or `0xFF` when empty / internal snapshot.
    pub id: u8,
    /// Gearset name (null-terminated UTF-8, up to 48 bytes on disk).
    pub name: String,
    /// FFXIV `ClassJob` row ID.
    pub class_job_id: u8,
    /// Linked glamour plate (`0` = unlinked, `1..=20` = plate index; `0` on `file_version < 0x6b`).
    pub glamour_plate_link: u8,
    /// Cached average item level.
    pub item_level: u16,
    /// Linked portrait/banner (`0` = unlinked, `1..=110` = portrait index + 1).
    pub banner_link: u8,
    /// Bitfield using `GEARSET_FLAG_*` constants.
    pub flags: u8,
    /// 14 equipment slots indexed by [`GearsetEquipSlot`].
    pub items: [GearsetItem; ITEM_COUNT],
    /// Facewear / glasses IDs (`file_version >= 0x6d`; `[0, 0]` on `< 0x6d`).
    pub glasses_ids: [u16; 2],
}

impl Default for GearsetEntry {
    fn default() -> Self {
        Self {
            id: INDEX_NONE,
            name: String::new(),
            class_job_id: 0,
            glamour_plate_link: 0,
            item_level: 0,
            banner_link: 0,
            flags: GEARSET_FLAG_DISPLAY_HEADGEAR | GEARSET_FLAG_DISPLAY_WEAPON,
            items: [GearsetItem::default(); ITEM_COUNT],
            glasses_ids: [0, 0],
        }
    }
}

impl GearsetEntry {
    pub const FLAG_EXISTS: u8 = GEARSET_FLAG_EXISTS;
    pub const FLAG_HAS_EQUIP_MISMATCH: u8 = GEARSET_FLAG_HAS_EQUIP_MISMATCH;
    pub const FLAG_DISPLAY_HEADGEAR: u8 = GEARSET_FLAG_DISPLAY_HEADGEAR;
    pub const FLAG_DISPLAY_WEAPON: u8 = GEARSET_FLAG_DISPLAY_WEAPON;
    pub const FLAG_VISOR_TOGGLED: u8 = GEARSET_FLAG_VISOR_TOGGLED;
    pub const FLAG_DISPLAY_FACEWEAR: u8 = GEARSET_FLAG_DISPLAY_FACEWEAR;

    /// Returns `true` when this slot holds an occupied gearset (`flags & 0x01 != 0`).
    pub const fn exists(&self) -> bool {
        (self.flags & Self::FLAG_EXISTS) != 0
    }

    /// Returns `true` when this gearset has an equipment mismatch (`flags & 0x04 != 0`).
    pub const fn has_equip_mismatch(&self) -> bool {
        (self.flags & Self::FLAG_HAS_EQUIP_MISMATCH) != 0
    }

    /// Returns `true` when display headgear is enabled (`flags & 0x08 != 0`).
    pub const fn display_headgear(&self) -> bool {
        (self.flags & Self::FLAG_DISPLAY_HEADGEAR) != 0
    }

    /// Returns `true` when display weapon when sheathed is enabled (`flags & 0x10 != 0`).
    pub const fn display_weapon(&self) -> bool {
        (self.flags & Self::FLAG_DISPLAY_WEAPON) != 0
    }

    /// Returns `true` when the visor toggle is active (`flags & 0x20 != 0`).
    pub const fn visor_toggled(&self) -> bool {
        (self.flags & Self::FLAG_VISOR_TOGGLED) != 0
    }

    /// Returns `true` when display facewear / glasses is enabled (`flags & 0x40 != 0`).
    pub const fn display_facewear(&self) -> bool {
        (self.flags & Self::FLAG_DISPLAY_FACEWEAR) != 0
    }

    /// Returns the equipment item at `slot`.
    pub const fn item(&self, slot: GearsetEquipSlot) -> &GearsetItem {
        &self.items[slot.index()]
    }

    /// Returns the MainHand equipment slot (`items[0]`).
    pub const fn main_hand(&self) -> &GearsetItem {
        &self.items[GearsetEquipSlot::MainHand.index()]
    }

    /// Returns the normalized MainHand base `Item` row ID (`main_hand().base_item_id()`).
    pub const fn main_hand_base_item_id(&self) -> u32 {
        self.main_hand().base_item_id()
    }

    /// Returns the OffHand equipment slot (`items[1]`).
    pub const fn off_hand(&self) -> &GearsetItem {
        &self.items[GearsetEquipSlot::OffHand.index()]
    }

    /// Returns the SoulCrystal equipment slot (`items[13]`).
    pub const fn soul_crystal(&self) -> &GearsetItem {
        &self.items[GearsetEquipSlot::SoulCrystal.index()]
    }
}

/// Parsed `GEARSET.DAT` character gearset table.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GearsetData {
    /// `UserFileEvent` file version (for example `0x6e` = 110).
    pub file_version: u16,
    /// Selected user gearset slot (`0..=99`), or `0xFF` when none/invalid.
    pub current_gearset_index: u8,
    /// `true` when equipped gear differs from `current_gearset_index`.
    pub has_unsaved_changes: bool,
    /// Decoded gearset slots (`0..=99` user gearsets, `100` internal snapshot).
    pub entries: Vec<GearsetEntry>,
}

impl Default for GearsetData {
    fn default() -> Self {
        Self {
            file_version: VERSION_FACEWEAR_FLAG,
            current_gearset_index: INDEX_NONE,
            has_unsaved_changes: false,
            entries: vec![GearsetEntry::default(); SLOT_COUNT],
        }
    }
}

impl GearsetData {
    /// Decodes `GEARSET.DAT` bytes using [`Limits::default`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Self::parse_with_limits(bytes, Limits::default())
    }

    /// Decodes `GEARSET.DAT` bytes while enforcing `limits`.
    pub fn parse_with_limits(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        if bytes.len() > limits.max_input_bytes {
            return Err(Error::budget(FORMAT, "input"));
        }
        if bytes.is_empty() {
            return Err(Error::invalid(FORMAT, "empty input"));
        }
        if bytes.len() < HEADER_SIZE + 1 {
            return Err(Error::invalid(FORMAT, "truncated header"));
        }

        let file_id = read_u16_le(bytes, 0x00);
        if file_id != FILE_ID {
            return Err(Error::invalid(FORMAT, "unexpected file ID"));
        }
        let file_version = read_u16_le(bytes, 0x02);
        let max_payload_size = read_u32_le(bytes, 0x04) as usize;
        let actual_payload_size = read_u32_le(bytes, 0x08) as usize;

        if actual_payload_size < 1 + DECODED_HEADER_SIZE {
            return Err(Error::invalid(FORMAT, "payload too small"));
        }
        if max_payload_size > 0 && actual_payload_size > max_payload_size {
            return Err(Error::invalid(
                FORMAT,
                "actual payload length exceeds max payload length",
            ));
        }

        let payload_end = HEADER_SIZE
            .checked_add(actual_payload_size)
            .ok_or_else(|| Error::invalid(FORMAT, "payload length overflow"))?;
        if payload_end > bytes.len() {
            return Err(Error::invalid(
                FORMAT,
                "declared payload length exceeds input",
            ));
        }

        let payload = &bytes[HEADER_SIZE..payload_end];
        if payload[0] != XOR_MARKER {
            return Err(Error::invalid(FORMAT, "missing 0xFF XOR marker"));
        }

        let entry_size = entry_size_for_version(file_version);
        let encoded_body = &payload[1..];
        let entries_bytes_len = encoded_body.len() - DECODED_HEADER_SIZE;
        let slot_count = (entries_bytes_len / entry_size).min(SLOT_COUNT);
        if slot_count == 0 {
            return Err(Error::invalid(
                FORMAT,
                "payload contains no gearset entries",
            ));
        }
        if slot_count > limits.max_entries {
            return Err(Error::budget(FORMAT, "entries"));
        }

        let needed_len = DECODED_HEADER_SIZE + slot_count * entry_size;
        let decoded = xor_bytes(&encoded_body[..needed_len], XOR_KEY);

        let raw_idx = decoded[1];
        let current_gearset_index = if raw_idx < USER_SLOT_LIMIT {
            raw_idx
        } else {
            INDEX_NONE
        };
        let has_unsaved_changes = decoded[2] != 0;

        let mut entries = Vec::with_capacity(slot_count);
        for slot in 0..slot_count {
            let start = DECODED_HEADER_SIZE + slot * entry_size;
            let raw = &decoded[start..start + entry_size];
            entries.push(parse_entry(raw, file_version));
        }

        Ok(Self {
            file_version,
            current_gearset_index,
            has_unsaved_changes,
            entries,
        })
    }

    /// Encodes this [`GearsetData`] into the on-disk `GEARSET.DAT` binary
    /// layout (`45,689` bytes for `file_version >= 0x6d`, `45,285` bytes for
    /// `file_version < 0x6d`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let entry_size = entry_size_for_version(self.file_version);
        let decoded_len = DECODED_HEADER_SIZE + SLOT_COUNT * entry_size;
        let payload_len = 1 + decoded_len;
        let total_len = HEADER_SIZE + payload_len + TRAILING_PADDING_SIZE;

        let mut decoded = vec![0u8; decoded_len];
        decoded[0] = 0x00;
        decoded[1] = if self.current_gearset_index < USER_SLOT_LIMIT {
            self.current_gearset_index
        } else {
            INDEX_NONE
        };
        decoded[2] = u8::from(self.has_unsaved_changes);
        decoded[3] = 0x00;

        let default_entry = GearsetEntry::default();
        for slot in 0..SLOT_COUNT {
            let entry = self.entries.get(slot).unwrap_or(&default_entry);
            let start = DECODED_HEADER_SIZE + slot * entry_size;
            write_entry(
                &mut decoded[start..start + entry_size],
                entry,
                self.file_version,
            );
        }

        let mut out = vec![0u8; total_len];
        out[0x00..0x02].copy_from_slice(&FILE_ID.to_le_bytes());
        out[0x02..0x04].copy_from_slice(&self.file_version.to_le_bytes());
        out[0x04..0x08].copy_from_slice(&(payload_len as u32).to_le_bytes());
        out[0x08..0x0c].copy_from_slice(&(payload_len as u32).to_le_bytes());
        out[0x0c..0x10].copy_from_slice(&0u32.to_le_bytes());
        out[HEADER_SIZE] = XOR_MARKER;
        for (dst, &src) in out[HEADER_SIZE + 1..HEADER_SIZE + payload_len]
            .iter_mut()
            .zip(decoded.iter())
        {
            *dst = src ^ XOR_KEY;
        }
        out
    }

    /// Returns the slice of user gearset slots (`0..100`), excluding the
    /// internal snapshot at slot `100`.
    pub fn user_gearsets(&self) -> &[GearsetEntry] {
        let len = self.entries.len().min(USER_SLOT_COUNT);
        &self.entries[..len]
    }

    /// Iterates over occupied user gearsets (`0..100` with [`GearsetEntry::exists`]).
    pub fn existing_gearsets(&self) -> impl Iterator<Item = &GearsetEntry> {
        self.user_gearsets().iter().filter(|e| e.exists())
    }

    /// Returns the user gearset slot at `slot` (`0..100`), if present.
    pub fn user_slot(&self, slot: usize) -> Option<&GearsetEntry> {
        self.user_gearsets().get(slot)
    }

    /// Returns the internal temporary snapshot slot (`slot 100`), if present.
    pub fn snapshot_slot(&self) -> Option<&GearsetEntry> {
        self.entries.get(USER_SLOT_COUNT)
    }

    /// Returns `true` when an active user gearset (`0..=99`) is selected with
    /// no unsaved equipment changes.
    pub const fn is_synced(&self) -> bool {
        !self.has_unsaved_changes && self.current_gearset_index < USER_SLOT_LIMIT
    }

    /// Returns the selected user gearset (`current_gearset_index`) if it exists,
    /// regardless of `has_unsaved_changes`.
    pub fn active_gearset(&self) -> Option<&GearsetEntry> {
        if self.current_gearset_index >= USER_SLOT_LIMIT {
            return None;
        }
        self.user_slot(usize::from(self.current_gearset_index))
            .filter(|e| e.exists())
    }

    /// Returns the active user gearset only when `is_synced()` holds and the
    /// entry has no equipment mismatch (`!has_equip_mismatch()`).
    pub fn synced_active_gearset(&self) -> Option<&GearsetEntry> {
        if !self.is_synced() {
            return None;
        }
        self.active_gearset().filter(|e| !e.has_equip_mismatch())
    }
}

const fn entry_size_for_version(file_version: u16) -> usize {
    if file_version < VERSION_GLASSES {
        ENTRY_SIZE_LEGACY
    } else {
        ENTRY_SIZE_V6D
    }
}

fn parse_entry(raw: &[u8], file_version: u16) -> GearsetEntry {
    let id = raw[0x00];
    let name_bytes = &raw[0x01..0x01 + NAME_FIELD_SIZE];
    let nul_pos = name_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(name_bytes.len());
    let name = String::from_utf8_lossy(&name_bytes[..nul_pos]).into_owned();
    let class_job_id = raw[0x31];
    let glamour_plate_link = if file_version < VERSION_GLAMOUR_PLATE {
        0
    } else {
        raw[0x32]
    };
    let item_level = read_u16_le(raw, 0x34);
    let banner_link = raw[0x36];
    let mut flags = raw[0x37];
    if file_version < VERSION_FACEWEAR_FLAG {
        flags &= !GEARSET_FLAG_DISPLAY_FACEWEAR;
    }

    let mut items = [GearsetItem::default(); ITEM_COUNT];
    for (idx, item) in items.iter_mut().enumerate() {
        let base = 0x38 + idx * ITEM_SIZE;
        let it = &raw[base..base + ITEM_SIZE];
        let mut materia = [0u16; 5];
        for (m_idx, m) in materia.iter_mut().enumerate() {
            *m = read_u16_le(it, 0x0a + m_idx * 2);
        }
        let mut materia_grades = [0u8; 5];
        materia_grades.copy_from_slice(&it[0x14..0x19]);
        *item = GearsetItem {
            item_id: read_u32_le(it, 0x00),
            glamour_id: read_u32_le(it, 0x04),
            stain0_id: it[0x08],
            stain1_id: if file_version < VERSION_GLASSES {
                0
            } else {
                it[0x09]
            },
            materia,
            materia_grades,
            flags: it[0x19] & ITEM_FLAGS_MASK,
        };
    }

    let glasses_ids = if raw.len() >= ENTRY_SIZE_V6D {
        [read_u16_le(raw, 0x1c0), read_u16_le(raw, 0x1c2)]
    } else {
        [0, 0]
    };

    GearsetEntry {
        id,
        name,
        class_job_id,
        glamour_plate_link,
        item_level,
        banner_link,
        flags,
        items,
        glasses_ids,
    }
}

fn write_entry(raw: &mut [u8], entry: &GearsetEntry, file_version: u16) {
    raw[0x00] = entry.id;
    let copy_len = truncate_utf8_len(&entry.name, NAME_FIELD_SIZE - 1);
    raw[0x01..0x01 + copy_len].copy_from_slice(&entry.name.as_bytes()[..copy_len]);
    raw[0x01 + copy_len] = 0;
    raw[0x31] = entry.class_job_id;
    raw[0x32] = if file_version < VERSION_GLAMOUR_PLATE {
        0
    } else {
        entry.glamour_plate_link
    };
    raw[0x33] = 0;
    raw[0x34..0x36].copy_from_slice(&entry.item_level.to_le_bytes());
    raw[0x36] = entry.banner_link;
    raw[0x37] = if file_version < VERSION_FACEWEAR_FLAG {
        entry.flags & !GEARSET_FLAG_DISPLAY_FACEWEAR
    } else {
        entry.flags
    };

    for (idx, item) in entry.items.iter().enumerate() {
        let base = 0x38 + idx * ITEM_SIZE;
        let it = &mut raw[base..base + ITEM_SIZE];
        it[0x00..0x04].copy_from_slice(&item.item_id.to_le_bytes());
        it[0x04..0x08].copy_from_slice(&item.glamour_id.to_le_bytes());
        it[0x08] = item.stain0_id;
        it[0x09] = if file_version < VERSION_GLASSES {
            0
        } else {
            item.stain1_id
        };
        for (m_idx, &m) in item.materia.iter().enumerate() {
            let off = 0x0a + m_idx * 2;
            it[off..off + 2].copy_from_slice(&m.to_le_bytes());
        }
        it[0x14..0x19].copy_from_slice(&item.materia_grades);
        it[0x19] = item.flags & ITEM_FLAGS_MASK;
        it[0x1a] = 0;
        it[0x1b] = 0;
    }

    if raw.len() >= ENTRY_SIZE_V6D {
        raw[0x1c0..0x1c2].copy_from_slice(&entry.glasses_ids[0].to_le_bytes());
        raw[0x1c2..0x1c4].copy_from_slice(&entry.glasses_ids[1].to_le_bytes());
    }
}

fn truncate_utf8_len(s: &str, max_bytes: usize) -> usize {
    if s.len() <= max_bytes {
        return s.len();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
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
