use icexiv_data::dat::{
    ADDON_CHARACTER, ADDON_EXP, ADDON_SYNTHESIS, AddonAnchor, AddonData, CommonDat, Error,
    FfxivCfg, HotbarCommandType, HotbarData, HotbarGridLayout, KeyModifiers, KeybindBinding,
    KeybindData, Limits, Shortcut, XivKeyCode, addon_name_crc, xor_bytes, xor_in_place,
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

#[cfg(feature = "serde")]
#[test]
fn dat_types_implement_serde() {
    use icexiv_data::dat::{AddonConfigEntry, HotbarSlot};
    use serde::{Deserialize, Serialize};

    fn assert_serde<T: Serialize + for<'de> Deserialize<'de>>() {}

    assert_serde::<Limits>();
    assert_serde::<FfxivCfg>();
    assert_serde::<CommonDat>();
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
