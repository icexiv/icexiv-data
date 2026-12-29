use icexiv_data::dat::gearset::{
    ENTRY_SIZE_LEGACY, ENTRY_SIZE_V6D, FILE_ID, HEADER_SIZE, INDEX_NONE, SLOT_COUNT,
    TRAILING_PADDING_SIZE, USER_SLOT_COUNT, VERSION_FACEWEAR_FLAG, VERSION_GLAMOUR_PLATE,
    VERSION_GLASSES, XOR_KEY, XOR_MARKER,
};
use icexiv_data::dat::{
    ADDON_CHARACTER, ADDON_EXP, ADDON_SYNTHESIS, AddonAnchor, AddonData, CommonDat, Error,
    FfxivCfg, GEARSET_FLAG_DISPLAY_FACEWEAR, GEARSET_FLAG_DISPLAY_HEADGEAR,
    GEARSET_FLAG_DISPLAY_WEAPON, GEARSET_FLAG_EXISTS, GEARSET_FLAG_HAS_EQUIP_MISMATCH,
    GEARSET_FLAG_VISOR_TOGGLED, GearsetData, GearsetEntry, GearsetEquipSlot, GearsetItem,
    HotbarCommandType, HotbarData, HotbarGridLayout, KeyModifiers, KeybindBinding, KeybindData,
    Limits, Shortcut, XivKeyCode, addon_name_crc, xor_bytes, xor_in_place,
};

fn build_synthetic_hotbar(entries: &[(u32, u8, u8, u8, HotbarCommandType)]) -> Vec<u8> {
    let payload_len = entries.len() * 8;
    let mut raw = Vec::with_capacity(16 + payload_len);
    raw.extend_from_slice(&0x0004_0002u32.to_le_bytes());
    raw.extend_from_slice(&(payload_len as u32).to_le_bytes());
    raw.extend_from_slice(&(payload_len as u32).to_le_bytes());
    raw.extend_from_slice(&0u32.to_le_bytes());
    for &(cmd_id, job_id, bar_id, slot_id, cmd_type) in entries {
        let mut slot = [0u8; 8];
        slot[0..4].copy_from_slice(&cmd_id.to_le_bytes());
        slot[4] = job_id;
        slot[5] = bar_id;
        slot[6] = slot_id;
        slot[7] = cmd_type.to_raw();
        xor_in_place(&mut slot, 0x31);
        raw.extend_from_slice(&slot);
    }
    raw
}

fn build_synthetic_keybind(entries: &[(&str, &str)], with_marker: bool) -> Vec<u8> {
    let mut plain = Vec::new();
    for &(name, val) in entries {
        plain.push(b'T');
        let name_len = (name.len() + 1) as u16;
        plain.extend_from_slice(&name_len.to_le_bytes());
        plain.extend_from_slice(name.as_bytes());
        plain.push(0);

        plain.push(b'C');
        let val_len = (val.len() + 1) as u16;
        plain.extend_from_slice(&val_len.to_le_bytes());
        plain.extend_from_slice(val.as_bytes());
        plain.push(0);
    }

    let mut raw = Vec::with_capacity(16 + usize::from(with_marker) + plain.len());
    raw.extend_from_slice(&0x0065_0003u32.to_le_bytes());
    raw.extend_from_slice(&0x6000u32.to_le_bytes());
    raw.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    raw.extend_from_slice(&0u32.to_le_bytes());
    if with_marker {
        raw.push(0xFF);
    }
    raw.extend_from_slice(&xor_bytes(&plain, 0x73));
    raw
}

#[allow(clippy::too_many_arguments)]
fn encode_addon_entry(
    name_crc: u32,
    x_pct: f32,
    y_pct: f32,
    scale: f32,
    flags: u32,
    width: u16,
    height: u16,
    anchor: u8,
    vis: u8,
) -> [u8; 32] {
    let mut buf = [0u8; 32];
    buf[0..4].copy_from_slice(&name_crc.to_le_bytes());
    buf[4..8].copy_from_slice(&x_pct.to_le_bytes());
    buf[8..12].copy_from_slice(&y_pct.to_le_bytes());
    buf[12..16].copy_from_slice(&scale.to_le_bytes());
    buf[16..20].copy_from_slice(&flags.to_le_bytes());
    buf[20..22].copy_from_slice(&width.to_le_bytes());
    buf[22..24].copy_from_slice(&height.to_le_bytes());
    buf[24] = anchor;
    buf[25] = vis;
    buf[27] = 255;
    buf
}

fn build_synthetic_addon(entries: &[[u8; 32]], current_layout: u16, with_hud: bool) -> Vec<u8> {
    let mut raw = vec![0u8; 0x70];
    raw[16..20].copy_from_slice(b"ADDN");
    raw[0x60..0x64].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    for entry in entries {
        raw.extend_from_slice(entry);
    }
    if with_hud && !entries.is_empty() {
        raw.extend_from_slice(&16u32.to_le_bytes());
        raw.extend_from_slice(&1u32.to_le_bytes());
        raw.extend_from_slice(&current_layout.to_le_bytes());
        raw.extend_from_slice(&4u16.to_le_bytes());
        raw.extend_from_slice(&0u32.to_le_bytes());
        for _ in 0..4 {
            raw.extend_from_slice(&[0u8; 0x40]);
            raw.extend_from_slice(&entries[0]);
        }
    }
    raw
}

#[test]
fn xor_helpers_roundtrip() {
    let original = b"HOTBAR_1_1\0".to_vec();
    let masked = xor_bytes(&original, 0x73);
    assert_ne!(masked, original);
    let mut restored = masked.clone();
    xor_in_place(&mut restored, 0x73);
    assert_eq!(restored, original);
}

#[test]
fn ffxiv_cfg_parse_text_bytes_and_scales() {
    let text = "\u{feff}<FINAL FANTASY XIV Config File>\r\n\
        Language\t4\r\n\
        Region\t4\r\n\
        UiBaseScale\t3\r\n\
        UiHighScale\t1\r\n\
        UiAssetType\t2\r\n\
        ScreenWidth\t2560\r\n\
        ScreenHeight\t1440\r\n\
        ScreenMode\t1\r\n\
        DisplayName\tNVIDIA GeForce RTX\r\n\
        SoloKeyWithoutValue\r\n";

    let cfg = FfxivCfg::parse(text).expect("parse cfg");
    assert_eq!(cfg.language, Some(4));
    assert_eq!(cfg.region, Some(4));
    assert_eq!(cfg.ui_base_scale, 3);
    assert_eq!(cfg.ui_high_scale, 1);
    assert_eq!(cfg.ui_asset_type, 2);
    assert_eq!((cfg.screen_width, cfg.screen_height), (2560, 1440));
    assert_eq!(cfg.screen_mode, 1);
    assert_eq!(cfg.get("DisplayName"), Some("NVIDIA GeForce RTX"));
    assert_eq!(cfg.get("SoloKeyWithoutValue"), None);
    assert_eq!(cfg.ui_base_scale_factor(), 1.1);
    assert_eq!(cfg.ui_high_scale_factor(), 1.5);

    let from_bytes = FfxivCfg::parse_bytes(text.as_bytes()).expect("parse cfg bytes");
    assert_eq!(from_bytes, cfg);

    for (raw, expected) in [
        (0, 0.8),
        (1, 0.9),
        (2, 1.0),
        (3, 1.1),
        (4, 1.2),
        (5, 1.4),
        (99, 1.0),
    ] {
        let c = FfxivCfg {
            ui_base_scale: raw,
            ..FfxivCfg::default()
        };
        assert_eq!(c.ui_base_scale_factor(), expected);
    }
    for (raw, expected) in [(0, 1.0), (1, 1.5), (2, 2.0), (3, 3.0), (42, 1.0)] {
        let c = FfxivCfg {
            ui_high_scale: raw,
            ..FfxivCfg::default()
        };
        assert_eq!(c.ui_high_scale_factor(), expected);
    }
}

#[test]
fn ffxiv_cfg_errors_and_limits() {
    assert_eq!(
        FfxivCfg::parse_bytes(&[0xFF, 0xFE]),
        Err(Error::InvalidData {
            format: "FFXIV.cfg",
            reason: "invalid UTF-8",
        })
    );

    let tight_input = Limits {
        max_input_bytes: 8,
        max_entries: 16,
    };
    assert_eq!(
        FfxivCfg::parse_with_limits("Language\t4\nRegion\t4\n", tight_input),
        Err(Error::BudgetExceeded {
            format: "FFXIV.cfg",
            what: "input",
        })
    );

    let tight_entries = Limits {
        max_input_bytes: 1024,
        max_entries: 1,
    };
    assert_eq!(
        FfxivCfg::parse_with_limits("Language\t4\nRegion\t4\n", tight_entries),
        Err(Error::BudgetExceeded {
            format: "FFXIV.cfg",
            what: "entries",
        })
    );
}

#[test]
fn common_dat_parse_and_errors() {
    let text = "\u{feff}<FINAL FANTASY XIV Character Config File>\r\n\
        HotbarLock\t1\r\n\
        HotbarCommon01\t0\r\n\
        HotbarCommon04\t0\r\n\
        HotbarCommon05\t1\r\n\
        HotbarCommon99\t1\r\n";

    let common = CommonDat::parse(text).expect("parse common");
    assert!(common.hotbar_lock);
    assert!(!common.is_hotbar_shared(0));
    assert!(!common.is_hotbar_shared(3));
    assert!(common.is_hotbar_shared(4));
    assert!(common.is_hotbar_shared(9));
    assert!(!common.is_hotbar_shared(10));

    assert_eq!(
        CommonDat::parse_bytes(text.as_bytes()).expect("parse common bytes"),
        common
    );
    assert_eq!(
        CommonDat::parse_bytes(&[0x80]),
        Err(Error::InvalidData {
            format: "COMMON.DAT",
            reason: "invalid UTF-8",
        })
    );
    assert_eq!(
        CommonDat::parse_with_limits(
            text,
            Limits {
                max_input_bytes: 10,
                max_entries: 10,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "COMMON.DAT",
            what: "input",
        })
    );
}

#[test]
fn hotbar_parse_filtering_and_errors() {
    for raw in 0u8..=20 {
        assert_eq!(HotbarCommandType::from_raw(raw).to_raw(), raw);
    }

    let common = CommonDat::parse("HotbarCommon01\t0\nHotbarCommon02\t0\nHotbarCommon05\t1\n")
        .expect("common");

    let bytes = build_synthetic_hotbar(&[
        // Empty and zero-cmd entries must be skipped.
        (0, 8, 0, 1, HotbarCommandType::Action),
        (100001, 8, 0, 2, HotbarCommandType::Empty),
        // Valid job-specific entries for job 8 (bars 0 and 1).
        (19004, 8, 1, 0, HotbarCommandType::Action),
        (100001, 8, 0, 0, HotbarCommandType::CraftAction),
        // Different job on job-specific bar (excluded for job 8).
        (100015, 9, 0, 0, HotbarCommandType::CraftAction),
        // Shared bar 4 (job 0) included; job-8 entry on shared bar 4 excluded.
        (100002, 0, 4, 2, HotbarCommandType::CraftAction),
        (100003, 8, 4, 3, HotbarCommandType::CraftAction),
        // Cross hotbar (bar 10) and out-of-range slot (slot 12) excluded.
        (100004, 8, 10, 0, HotbarCommandType::CraftAction),
        (100005, 8, 0, 12, HotbarCommandType::CraftAction),
    ]);

    let hotbar = HotbarData::parse(&bytes).expect("parse hotbar");
    assert_eq!(hotbar.slots.len(), 7);

    let effective = hotbar.effective_slots_for_job(8, &common);
    assert_eq!(effective.len(), 3);
    assert_eq!((effective[0].hotbar_id, effective[0].slot_id), (0, 0));
    assert_eq!((effective[1].hotbar_id, effective[1].slot_id), (1, 0));
    assert_eq!((effective[2].hotbar_id, effective[2].slot_id), (4, 2));

    // Truncated header.
    assert_eq!(
        HotbarData::parse(&[0u8; 15]),
        Err(Error::InvalidData {
            format: "HOTBAR.DAT",
            reason: "truncated header",
        })
    );

    // Declared payload length exceeds input.
    let mut bad_len = vec![0u8; 16];
    bad_len[8..12].copy_from_slice(&32u32.to_le_bytes());
    assert_eq!(
        HotbarData::parse(&bad_len),
        Err(Error::InvalidData {
            format: "HOTBAR.DAT",
            reason: "declared payload length exceeds input",
        })
    );

    // Entry budget exceeded.
    assert_eq!(
        HotbarData::parse_with_limits(
            &bytes,
            Limits {
                max_input_bytes: 1024,
                max_entries: 2,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "HOTBAR.DAT",
            what: "entries",
        })
    );
}

#[test]
fn keybind_parse_lookups_and_errors() {
    let entries = [
        ("HOTBAR_1_1", "31.00,00.00,"),
        ("HOTBAR_2_1", "31.02,00.00,"),
        ("HOTBAR_3_1", "31.04,00.00,"),
        ("HOTBAR_3_0", "52.01,00.00,"),
        ("HOTBAR_1_A", "A0.00,70.00,"), // Mouse1 primary, F1 secondary -> prefers F1
        ("HOTBAR_1_B", "A2.00,00.00,"), // Mouse2 only -> fallback to Mouse2
        ("OK", "60.00,85.00,"),
        ("CANCEL", "1B.00,00.00,"),
        ("ESC", "1B.00,00.00,"),
        ("MENU_CRAFT", "4E.00,00.00,"),
        ("HOTBAR_CONTENTS_ACT_R", "58.07,00.00,"),
    ];

    for with_marker in [true, false] {
        let bytes = build_synthetic_keybind(&entries, with_marker);
        let kb = KeybindData::parse(&bytes).expect("parse keybind");

        assert_eq!(kb.hotbar_shortcut(0, 0).unwrap().to_string(), "1");
        assert_eq!(kb.hotbar_shortcut(1, 0).unwrap().to_string(), "Ctrl+1");
        assert_eq!(kb.hotbar_shortcut(2, 0).unwrap().to_string(), "Alt+1");
        assert_eq!(kb.hotbar_shortcut(2, 9).unwrap().to_string(), "Shift+R");
        assert_eq!(kb.hotbar_shortcut(0, 10).unwrap().to_string(), "F1");
        assert_eq!(kb.hotbar_shortcut(0, 11).unwrap().to_string(), "Mouse2");
        assert_eq!(kb.hotbar_binding(0, 11).unwrap().keyboard_shortcut(), None);
        assert_eq!(kb.confirm_shortcut().unwrap().to_string(), "Num0");
        assert_eq!(
            kb.confirm_binding().unwrap().secondary.unwrap().key,
            XivKeyCode(0x85)
        );
        assert_eq!(
            kb.confirm_binding()
                .unwrap()
                .secondary
                .unwrap()
                .key
                .display_name(),
            "."
        );
        assert_eq!(kb.cancel_shortcut().unwrap().to_string(), "Esc");
        assert_eq!(kb.escape_shortcut().unwrap().to_string(), "Esc");
        assert_eq!(kb.recipe_note_shortcut().unwrap().to_string(), "N");
        assert_eq!(
            kb.duty_action_2_shortcut().unwrap().to_string(),
            "Ctrl+Alt+Shift+X"
        );
    }

    // Header-only empty file (data_len == 0).
    let empty_header = [0u8; 16];
    let empty_kb = KeybindData::parse(&empty_header).expect("empty keybind");
    assert!(empty_kb.bindings.is_empty());

    // Modifiers & keycode edge cases.
    let mods = KeyModifiers::from_mask(0x07);
    assert_eq!(mods.to_mask(), 0x07);
    assert!(!mods.is_empty());
    assert!(KeyModifiers::default().is_empty());
    assert!(XivKeyCode::NONE.is_none());
    assert!(XivKeyCode(0xA0).is_mouse_button());
    assert!(XivKeyCode(0xA7).is_gamepad_button());
    assert!(!XivKeyCode(0xA7).is_keyboard_key());
    assert_eq!(XivKeyCode(0xFE).display_name(), "0xFE");
    assert_eq!(Shortcut::parse_pair("00.00"), None);
    assert_eq!(Shortcut::parse_pair("invalid"), None);
    assert_eq!(KeybindBinding::default().preferred_shortcut(), None);
    assert_eq!(KeybindData::hotbar_key_name(10, 0), None);
    assert_eq!(KeybindData::hotbar_key_name(0, 12), None);

    // Truncated header.
    assert_eq!(
        KeybindData::parse(&[0u8; 10]),
        Err(Error::InvalidData {
            format: "KEYBIND.DAT",
            reason: "truncated header",
        })
    );

    // Declared payload length exceeds input.
    let mut over_len = vec![0u8; 17];
    over_len[8..12].copy_from_slice(&100u32.to_le_bytes());
    over_len[16] = 0xFF;
    assert_eq!(
        KeybindData::parse(&over_len),
        Err(Error::InvalidData {
            format: "KEYBIND.DAT",
            reason: "declared payload length exceeds input",
        })
    );

    // Truncated TLV name.
    let mut bad_tlv = vec![0u8; 16];
    let plain_bad = [b'T', 20, 0, b'A'];
    bad_tlv[8..12].copy_from_slice(&(plain_bad.len() as u32).to_le_bytes());
    bad_tlv.push(0xFF);
    bad_tlv.extend_from_slice(&xor_bytes(&plain_bad, 0x73));
    assert_eq!(
        KeybindData::parse(&bad_tlv),
        Err(Error::InvalidData {
            format: "KEYBIND.DAT",
            reason: "TLV name exceeds payload",
        })
    );

    // Missing 'C' value tag.
    let mut missing_c = vec![0u8; 16];
    let plain_missing_c = [b'T', 2, 0, b'A', 0, b'X', 1, 0];
    missing_c[8..12].copy_from_slice(&(plain_missing_c.len() as u32).to_le_bytes());
    missing_c.push(0xFF);
    missing_c.extend_from_slice(&xor_bytes(&plain_missing_c, 0x73));
    assert_eq!(
        KeybindData::parse(&missing_c),
        Err(Error::InvalidData {
            format: "KEYBIND.DAT",
            reason: "missing TLV value tag 'C'",
        })
    );

    // Truncated TLV value.
    let mut bad_val = vec![0u8; 16];
    let plain_bad_val = [b'T', 2, 0, b'A', 0, b'C', 10, 0, b'3'];
    bad_val[8..12].copy_from_slice(&(plain_bad_val.len() as u32).to_le_bytes());
    bad_val.push(0xFF);
    bad_val.extend_from_slice(&xor_bytes(&plain_bad_val, 0x73));
    assert_eq!(
        KeybindData::parse(&bad_val),
        Err(Error::InvalidData {
            format: "KEYBIND.DAT",
            reason: "TLV value exceeds payload",
        })
    );

    // Entry budget exceeded.
    let valid = build_synthetic_keybind(&entries, true);
    assert_eq!(
        KeybindData::parse_with_limits(
            &valid,
            Limits {
                max_input_bytes: 1024,
                max_entries: 3,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "KEYBIND.DAT",
            what: "entries",
        })
    );
}

#[test]
fn addon_parse_layouts_and_errors() {
    let raw_entries = [
        encode_addon_entry(
            addon_name_crc(ADDON_SYNTHESIS),
            50.0,
            20.0,
            1.0,
            0,
            480,
            380,
            AddonAnchor::TopCenter as u8,
            1,
        ),
        encode_addon_entry(
            addon_name_crc("_ActionBar"),
            50.0,
            95.0,
            1.0,
            0x0100,
            624,
            72,
            AddonAnchor::BottomCenter as u8,
            1,
        ),
        encode_addon_entry(
            addon_name_crc("_ActionBar04"),
            80.0,
            90.0,
            0.8,
            0x0504,
            117,
            358,
            AddonAnchor::BottomRight as u8,
            0,
        ),
        encode_addon_entry(
            addon_name_crc(ADDON_EXP),
            10.0,
            98.0,
            1.0,
            0,
            486,
            44,
            AddonAnchor::BottomLeft as u8,
            1,
        ),
        encode_addon_entry(
            addon_name_crc(ADDON_CHARACTER),
            30.0,
            40.0,
            1.0,
            0,
            736,
            622,
            AddonAnchor::Center as u8,
            1,
        ),
        // Zero CRC entry is preserved in default_entries but not indexed.
        encode_addon_entry(0, 0.0, 0.0, 1.0, 0, 0, 0, 0, 0),
    ];

    let bytes = build_synthetic_addon(&raw_entries, 2, true);
    let addon = AddonData::parse(&bytes).expect("parse addon");
    assert_eq!(addon.default_entries.len(), 6);
    assert_eq!(addon.current_hud_layout, 2);
    for layout in &addon.hud_layouts {
        assert_eq!(layout.len(), 1);
    }

    let syn = addon.get_by_name(ADDON_SYNTHESIS).expect("Synthesis");
    assert_eq!(syn.width, 480);
    assert_eq!(syn.anchor, AddonAnchor::TopCenter);
    assert_eq!(syn.anchor.offset_factors(), (0.5, 0.0));
    assert!(syn.is_hud_visible());
    assert_eq!(addon.get_by_crc(0), None);

    let bar0 = addon.action_bar(0).expect("bar 0");
    assert_eq!(bar0.hotbar_layout(), Some(HotbarGridLayout::Grid1x12));
    let bar4 = addon.action_bar(4).expect("bar 4");
    assert_eq!(bar4.hotbar_layout(), Some(HotbarGridLayout::Grid6x2));
    assert!(!bar4.is_hud_visible());
    assert_eq!(addon.action_bar(10), None);
    assert!(addon.exp_bar().is_some());
    assert!(addon.character_window().is_some());

    // Default-only file without HUD layout tail.
    let no_hud_bytes = build_synthetic_addon(&raw_entries, 0, false);
    let no_hud = AddonData::parse(&no_hud_bytes).expect("parse default-only addon");
    assert_eq!(no_hud.default_entries.len(), 6);
    assert!(no_hud.hud_layouts.iter().all(Vec::is_empty));

    // Anchor and grid layout helpers.
    assert_eq!(AddonAnchor::try_from_raw(8), Some(AddonAnchor::BottomRight));
    assert_eq!(AddonAnchor::try_from_raw(9), None);
    assert_eq!(AddonAnchor::from_raw(99), AddonAnchor::BottomRight);
    for (flag, layout, dims, label) in [
        (0x0100, HotbarGridLayout::Grid1x12, (1, 12), "1×12"),
        (0x0200, HotbarGridLayout::Grid2x6, (2, 6), "2×6"),
        (0x0300, HotbarGridLayout::Grid3x4, (3, 4), "3×4"),
        (0x0400, HotbarGridLayout::Grid4x3, (4, 3), "4×3"),
        (0x0500, HotbarGridLayout::Grid6x2, (6, 2), "6×2"),
        (0x0600, HotbarGridLayout::Grid12x1, (12, 1), "12×1"),
    ] {
        assert_eq!(HotbarGridLayout::from_element_flags(flag), Some(layout));
        assert_eq!(layout.dimensions(), dims);
        assert_eq!(layout.label(), label);
        let (pl, pr, pt, pb) = layout.grid_padding_fractions();
        assert!(pl >= 0.0 && pr >= 0.0 && pt >= 0.0 && pb >= 0.0);
        assert!(pl + pr < 1.0 && pt + pb < 1.0);
    }
    assert_eq!(HotbarGridLayout::from_element_flags(0x0700), None);

    // Truncated header.
    assert_eq!(
        AddonData::parse(&[0u8; 0x6F]),
        Err(Error::InvalidData {
            format: "ADDON.DAT",
            reason: "truncated header",
        })
    );

    // Wrong magic.
    let mut bad_magic = vec![0u8; 0x70];
    bad_magic[16..20].copy_from_slice(b"NOPE");
    assert_eq!(
        AddonData::parse(&bad_magic),
        Err(Error::InvalidData {
            format: "ADDON.DAT",
            reason: "invalid ADDN magic",
        })
    );

    // Default entry table exceeds input.
    let mut bad_count = vec![0u8; 0x70];
    bad_count[16..20].copy_from_slice(b"ADDN");
    bad_count[0x60..0x64].copy_from_slice(&10u32.to_le_bytes());
    assert_eq!(
        AddonData::parse(&bad_count),
        Err(Error::InvalidData {
            format: "ADDON.DAT",
            reason: "default entry table exceeds input",
        })
    );

    // Entry budget exceeded in HUD layout section.
    assert_eq!(
        AddonData::parse_with_limits(
            &bytes,
            Limits {
                max_input_bytes: 1024 * 1024,
                max_entries: 7,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "ADDON.DAT",
            what: "entries",
        })
    );

    // Entry count overflow against relaxed entry limit (exercises checked_mul).
    let mut overflow_entries = vec![0u8; 0x70];
    overflow_entries[16..20].copy_from_slice(b"ADDN");
    overflow_entries[0x60..0x64].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(AddonData::parse(&overflow_entries).is_err());

    // HUD layout section offset/stride overflow must not panic.
    let mut bad_hud = build_synthetic_addon(&raw_entries, 0, false);
    bad_hud.extend_from_slice(&u32::MAX.to_le_bytes()); // section_hdr_size
    bad_hud.extend_from_slice(&u32::MAX.to_le_bytes()); // entries_per_layout
    bad_hud.extend_from_slice(&0u16.to_le_bytes());
    bad_hud.extend_from_slice(&4u16.to_le_bytes());
    bad_hud.extend_from_slice(&0u32.to_le_bytes());
    let _ = AddonData::parse(&bad_hud);
}

#[test]
fn gearset_v6e_roundtrip_items_and_helpers() {
    let mut gs = GearsetData {
        file_version: VERSION_FACEWEAR_FLAG,
        current_gearset_index: 23,
        has_unsaved_changes: false,
        entries: vec![GearsetEntry::default(); SLOT_COUNT],
    };

    let wvr = &mut gs.entries[23];
    wvr.id = 23;
    wvr.name = "裁衣匠 751".to_string();
    wvr.class_job_id = 13;
    wvr.glamour_plate_link = 8;
    wvr.item_level = 751;
    wvr.banner_link = 12;
    wvr.flags = GEARSET_FLAG_EXISTS
        | GEARSET_FLAG_DISPLAY_HEADGEAR
        | GEARSET_FLAG_DISPLAY_WEAPON
        | GEARSET_FLAG_VISOR_TOGGLED
        | GEARSET_FLAG_DISPLAY_FACEWEAR;
    wvr.items[GearsetEquipSlot::MainHand.index()] = GearsetItem {
        item_id: 1_049_153,
        glamour_id: 1_039_830,
        stain0_id: 42,
        stain1_id: 7,
        materia: [41771, 41772, 41773, 0, 0],
        materia_grades: [11, 11, 10, 0, 0],
        flags: 0x08,
    };
    wvr.items[GearsetEquipSlot::OffHand.index()].item_id = 49_342;
    wvr.items[GearsetEquipSlot::Head.index()].item_id = 1_047_184;
    wvr.items[GearsetEquipSlot::Body.index()].item_id = 547_185;
    wvr.items[GearsetEquipSlot::SoulCrystal.index()].item_id = 10_342;
    wvr.glasses_ids = [101, 202];

    // Populate internal snapshot slot 100 to verify user_gearsets() vs snapshot_slot().
    gs.entries[100].id = INDEX_NONE;
    gs.entries[100].class_job_id = 22;
    gs.entries[100].flags = GEARSET_FLAG_EXISTS;
    gs.entries[100].items[0].item_id = 1_049_252;

    let raw = gs.to_bytes();
    assert_eq!(raw.len(), 45_689);
    assert_eq!(u16::from_le_bytes([raw[0], raw[1]]), FILE_ID);
    assert_eq!(u16::from_le_bytes([raw[2], raw[3]]), VERSION_FACEWEAR_FLAG);
    assert_eq!(u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]), 0xb259);
    assert_eq!(
        u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]),
        0xb259
    );
    assert_eq!(u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]), 0);
    assert_eq!(raw[HEADER_SIZE], XOR_MARKER);
    assert!(
        raw[raw.len() - TRAILING_PADDING_SIZE..]
            .iter()
            .all(|&b| b == 0)
    );

    let parsed = GearsetData::parse(&raw).expect("parse v6e GEARSET.DAT");
    assert_eq!(parsed, gs);
    assert_eq!(parsed.user_gearsets().len(), USER_SLOT_COUNT);
    assert_eq!(parsed.existing_gearsets().count(), 1);
    assert_eq!(parsed.user_slot(100), None);
    assert!(parsed.is_synced());

    let snap = parsed.snapshot_slot().expect("snapshot slot 100");
    assert_eq!(snap.class_job_id, 22);
    assert_eq!(snap.main_hand_base_item_id(), 49_252);

    let active = parsed
        .synced_active_gearset()
        .expect("synced active gearset");
    assert_eq!(active.id, 23);
    assert_eq!(active.name, "裁衣匠 751");
    assert_eq!(active.class_job_id, 13);
    assert_eq!(active.glamour_plate_link, 8);
    assert_eq!(active.item_level, 751);
    assert_eq!(active.banner_link, 12);
    assert!(active.exists());
    assert!(!active.has_equip_mismatch());
    assert!(active.display_headgear());
    assert!(active.display_weapon());
    assert!(active.visor_toggled());
    assert!(active.display_facewear());

    assert_eq!(active.main_hand().item_id, 1_049_153);
    assert_eq!(active.main_hand().base_item_id(), 49_153);
    assert_eq!(active.main_hand_base_item_id(), 49_153);
    assert!(active.main_hand().is_hq());
    assert!(!active.main_hand().is_collectable());
    assert!(!active.main_hand().is_empty());
    assert_eq!(active.main_hand().base_glamour_id(), 39_830);
    assert_eq!(active.main_hand().stain0_id, 42);
    assert_eq!(active.main_hand().stain1_id, 7);
    assert_eq!(active.main_hand().materia, [41771, 41772, 41773, 0, 0]);
    assert_eq!(active.main_hand().materia_grades, [11, 11, 10, 0, 0]);
    assert_eq!(active.main_hand().flags, 0x08);

    assert_eq!(active.off_hand().base_item_id(), 49_342);
    assert!(!active.off_hand().is_hq());
    assert!(!active.off_hand().is_collectable());

    let head = active.item(GearsetEquipSlot::Head);
    assert_eq!(head.base_item_id(), 47_184);
    assert!(head.is_hq());
    assert!(!head.is_collectable());

    let body = active.item(GearsetEquipSlot::Body);
    assert_eq!(body.base_item_id(), 47_185);
    assert!(!body.is_hq());
    assert!(body.is_collectable());

    assert!(active.item(GearsetEquipSlot::Waist).is_empty());
    assert_eq!(active.soul_crystal().base_item_id(), 10_342);
    assert_eq!(active.glasses_ids, [101, 202]);

    for idx in 0..14 {
        let slot = GearsetEquipSlot::try_from_index(idx).expect("valid slot");
        assert_eq!(slot.index(), idx);
    }
    assert_eq!(GearsetEquipSlot::try_from_index(14), None);
}

#[test]
fn gearset_legacy_versions_and_flag_masking() {
    // Version 0x6c (< 0x6d): 448-byte entries, zeroed stain1_id and glasses_ids,
    // bit 6 of flags cleared.
    let mut legacy_v6c = GearsetData {
        file_version: VERSION_GLASSES - 1,
        current_gearset_index: 5,
        has_unsaved_changes: false,
        entries: vec![GearsetEntry::default(); SLOT_COUNT],
    };
    let entry = &mut legacy_v6c.entries[5];
    entry.id = 5;
    entry.name = "CRP Legacy".to_string();
    entry.class_job_id = 8;
    entry.glamour_plate_link = 4;
    entry.flags = GEARSET_FLAG_EXISTS | GEARSET_FLAG_DISPLAY_FACEWEAR;
    entry.items[0].item_id = 1_038_737;
    entry.items[0].stain0_id = 12;
    entry.items[0].stain1_id = 99;
    entry.items[0].flags = 0xFF; // upper 3 bits must be masked to 0x1f
    entry.glasses_ids = [11, 22];

    let raw_v6c = legacy_v6c.to_bytes();
    assert_eq!(
        raw_v6c.len(),
        HEADER_SIZE + 1 + 4 + SLOT_COUNT * ENTRY_SIZE_LEGACY + TRAILING_PADDING_SIZE
    );
    // Inject non-zero stain1_id and bit 6 directly into the raw encoded payload to
    // verify the decoder itself clears them for < 0x6d / < 0x6e.
    let mut tampered_v6c = raw_v6c.clone();
    let entry5_decoded_off = 4 + 5 * ENTRY_SIZE_LEGACY;
    tampered_v6c[HEADER_SIZE + 1 + entry5_decoded_off + 0x37] ^= GEARSET_FLAG_DISPLAY_FACEWEAR;
    tampered_v6c[HEADER_SIZE + 1 + entry5_decoded_off + 0x38 + 0x09] ^= 77;
    tampered_v6c[HEADER_SIZE + 1 + entry5_decoded_off + 0x38 + 0x19] ^= 0xE0;

    let parsed_v6c = GearsetData::parse(&tampered_v6c).expect("parse v6c");
    let active_v6c = parsed_v6c.synced_active_gearset().expect("active v6c");
    assert_eq!(active_v6c.name, "CRP Legacy");
    assert_eq!(active_v6c.glamour_plate_link, 4);
    assert_eq!(active_v6c.main_hand_base_item_id(), 38_737);
    assert_eq!(active_v6c.main_hand().stain0_id, 12);
    assert_eq!(active_v6c.main_hand().stain1_id, 0);
    assert_eq!(active_v6c.main_hand().flags, 0x1f);
    assert_eq!(active_v6c.glasses_ids, [0, 0]);
    assert!(!active_v6c.display_facewear());

    // Version 0x6d: 452-byte entries keep stain1_id & glasses_ids, but clear bit 6 (< 0x6e).
    let mut v6d = GearsetData {
        file_version: VERSION_GLASSES,
        current_gearset_index: 1,
        has_unsaved_changes: false,
        entries: vec![GearsetEntry::default(); SLOT_COUNT],
    };
    v6d.entries[1].id = 1;
    v6d.entries[1].flags = GEARSET_FLAG_EXISTS | GEARSET_FLAG_DISPLAY_FACEWEAR;
    v6d.entries[1].items[0].stain1_id = 33;
    v6d.entries[1].glasses_ids = [7, 8];
    let raw_v6d = v6d.to_bytes();
    assert_eq!(
        raw_v6d.len(),
        HEADER_SIZE + 1 + 4 + SLOT_COUNT * ENTRY_SIZE_V6D + TRAILING_PADDING_SIZE
    );
    let parsed_v6d = GearsetData::parse(&raw_v6d).expect("parse v6d");
    let active_v6d = parsed_v6d.synced_active_gearset().expect("active v6d");
    assert_eq!(active_v6d.main_hand().stain1_id, 33);
    assert_eq!(active_v6d.glasses_ids, [7, 8]);
    assert!(!active_v6d.display_facewear());

    // Version < 0x6b resets glamour_plate_link to 0.
    let mut v6a = GearsetData {
        file_version: VERSION_GLAMOUR_PLATE - 1,
        current_gearset_index: 0,
        has_unsaved_changes: false,
        entries: vec![GearsetEntry::default(); SLOT_COUNT],
    };
    v6a.entries[0].id = 0;
    v6a.entries[0].flags = GEARSET_FLAG_EXISTS;
    v6a.entries[0].glamour_plate_link = 9;
    let mut raw_v6a = v6a.to_bytes();
    raw_v6a[HEADER_SIZE + 1 + 4 + 0x32] ^= 9;
    let parsed_v6a = GearsetData::parse(&raw_v6a).expect("parse v6a");
    assert_eq!(parsed_v6a.entries[0].glamour_plate_link, 0);
}

#[test]
fn gearset_unsaved_mismatch_index_clamping_and_utf8_name_truncation() {
    let mut gs = GearsetData {
        current_gearset_index: 2,
        has_unsaved_changes: true,
        ..Default::default()
    };
    gs.entries[2].id = 2;
    gs.entries[2].class_job_id = 13;
    gs.entries[2].flags = GEARSET_FLAG_EXISTS;
    gs.entries[2].items[0].item_id = 49_153;
    // 20 CJK characters = 60 UTF-8 bytes (> 47 byte capacity).
    gs.entries[2].name = "裁".repeat(20);

    let parsed = GearsetData::parse(&gs.to_bytes()).expect("parse unsaved");
    assert!(!parsed.is_synced());
    let active = parsed.active_gearset().expect("active even when unsaved");
    // 47 / 3 = 15 CJK chars = 45 bytes, cleanly truncated on UTF-8 boundary.
    assert_eq!(active.name, "裁".repeat(15));
    assert!(parsed.synced_active_gearset().is_none());

    // Equip mismatch suppresses synced_active_gearset even when has_unsaved_changes == false.
    gs.has_unsaved_changes = false;
    gs.entries[2].flags = GEARSET_FLAG_EXISTS | GEARSET_FLAG_HAS_EQUIP_MISMATCH;
    let parsed_mismatch = GearsetData::parse(&gs.to_bytes()).expect("parse mismatch");
    assert!(parsed_mismatch.is_synced());
    assert!(
        parsed_mismatch
            .active_gearset()
            .unwrap()
            .has_equip_mismatch()
    );
    assert!(parsed_mismatch.synced_active_gearset().is_none());

    // current_gearset_index = 0xFF yields no active gearset and !is_synced().
    let none_gs = GearsetData::default();
    let parsed_none = GearsetData::parse(&none_gs.to_bytes()).expect("parse default");
    assert_eq!(parsed_none.current_gearset_index, INDEX_NONE);
    assert!(!parsed_none.is_synced());
    assert!(parsed_none.active_gearset().is_none());
    assert!(parsed_none.synced_active_gearset().is_none());

    // Raw current_gearset_index > 99 (for example 100 or 200) clamps to 0xFF.
    for raw_index in [100u8, 150u8, 254u8] {
        let mut raw = GearsetData::default().to_bytes();
        raw[HEADER_SIZE + 1 + 1] = raw_index ^ XOR_KEY;
        let clamped = GearsetData::parse(&raw).expect("parse clamped index");
        assert_eq!(clamped.current_gearset_index, INDEX_NONE);
        assert!(!clamped.is_synced());
        assert!(clamped.active_gearset().is_none());
    }
}

#[test]
fn gearset_errors_and_limits() {
    assert_eq!(
        GearsetData::parse(&[]),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "empty input",
        })
    );
    assert_eq!(
        GearsetData::parse(&[0u8; 10]),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "truncated header",
        })
    );
    assert_eq!(
        GearsetData::parse(&[0u8; 16]),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "truncated header",
        })
    );

    let valid = GearsetData::default().to_bytes();

    // Wrong file_id.
    let mut bad_id = valid.clone();
    bad_id[0..2].copy_from_slice(&4u16.to_le_bytes());
    assert_eq!(
        GearsetData::parse(&bad_id),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "unexpected file ID",
        })
    );

    // actual_payload_size too small (< 5).
    let mut small_payload = valid.clone();
    small_payload[8..12].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(
        GearsetData::parse(&small_payload),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "payload too small",
        })
    );

    // actual_payload_size > max_payload_size.
    let mut exceeds_max = valid.clone();
    exceeds_max[4..8].copy_from_slice(&100u32.to_le_bytes());
    exceeds_max[8..12].copy_from_slice(&200u32.to_le_bytes());
    assert_eq!(
        GearsetData::parse(&exceeds_max),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "actual payload length exceeds max payload length",
        })
    );

    // Truncated payload mid-write.
    assert_eq!(
        GearsetData::parse(&valid[..1000]),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "declared payload length exceeds input",
        })
    );

    // Corrupt XOR marker at offset 0x10.
    let mut bad_marker = valid.clone();
    bad_marker[HEADER_SIZE] = 0x00;
    assert_eq!(
        GearsetData::parse(&bad_marker),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "missing 0xFF XOR marker",
        })
    );

    // Valid marker + 4-byte header, but fewer bytes than one full entry.
    let mut zero_entries = vec![0u8; HEADER_SIZE + 1 + 4 + 16];
    zero_entries[0..2].copy_from_slice(&FILE_ID.to_le_bytes());
    zero_entries[2..4].copy_from_slice(&VERSION_FACEWEAR_FLAG.to_le_bytes());
    zero_entries[4..8].copy_from_slice(&(1u32 + 4 + 16).to_le_bytes());
    zero_entries[8..12].copy_from_slice(&(1u32 + 4 + 16).to_le_bytes());
    zero_entries[HEADER_SIZE] = XOR_MARKER;
    assert_eq!(
        GearsetData::parse(&zero_entries),
        Err(Error::InvalidData {
            format: "GEARSET.DAT",
            reason: "payload contains no gearset entries",
        })
    );

    // Input budget exceeded.
    assert_eq!(
        GearsetData::parse_with_limits(
            &valid,
            Limits {
                max_input_bytes: 1024,
                max_entries: 1024,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "GEARSET.DAT",
            what: "input",
        })
    );

    // Entries budget exceeded.
    assert_eq!(
        GearsetData::parse_with_limits(
            &valid,
            Limits {
                max_input_bytes: 1024 * 1024,
                max_entries: 10,
            },
        ),
        Err(Error::BudgetExceeded {
            format: "GEARSET.DAT",
            what: "entries",
        })
    );
}

#[cfg(feature = "serde")]
#[test]
fn dat_types_implement_serde() {
    use icexiv_data::dat::{AddonConfigEntry, HotbarSlot};
    use serde::{Deserialize, Serialize};

    fn assert_serde<T: Serialize + for<'de> Deserialize<'de>>() {}

    assert_serde::<Limits>();
    assert_serde::<FfxivCfg>();
    assert_serde::<CommonDat>();
    assert_serde::<GearsetEquipSlot>();
    assert_serde::<GearsetItem>();
    assert_serde::<GearsetEntry>();
    assert_serde::<GearsetData>();
    assert_serde::<HotbarCommandType>();
    assert_serde::<HotbarSlot>();
    assert_serde::<HotbarData>();
    assert_serde::<KeyModifiers>();
    assert_serde::<XivKeyCode>();
    assert_serde::<Shortcut>();
    assert_serde::<KeybindBinding>();
    assert_serde::<KeybindData>();
    assert_serde::<AddonAnchor>();
    assert_serde::<HotbarGridLayout>();
    assert_serde::<AddonConfigEntry>();
    assert_serde::<AddonData>();
}
