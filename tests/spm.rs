//! Synthetic SPM table parsing tests for BG (9x32), CHARA (16x32), and error cases.

use icexiv_data::spm::{
    CHARA_GPU_COLUMNS, Error, GROUP_BG, GROUP_CHARA, Spm, Value, ValueKind, column,
};

fn build_spm(
    cols: &[(u32, u32)],
    group_key: u32,
    row_count: usize,
    cells: &[(usize, usize, u32)],
) -> Vec<u8> {
    let col_off = 8usize;
    let row_off = col_off + cols.len() * 2;
    let data_off = row_off + row_count * 2;
    let total_words = data_off + row_count * cols.len();
    let mut words = vec![0u32; total_words];
    words[0] = 0x0100_0000;
    words[1] = (cols.len() as u32) | ((row_count as u32) << 8) | ((col_off as u32) << 16);
    words[2] = (row_off as u32) | ((data_off as u32) << 16);
    for (j, &(id, kind)) in cols.iter().enumerate() {
        words[col_off + 2 * j] = id;
        words[col_off + 2 * j + 1] = kind;
    }
    for i in 0..row_count {
        words[row_off + 2 * i] = group_key;
        words[row_off + 2 * i + 1] = i as u32;
    }
    for &(r, c, v) in cells {
        words[data_off + r * cols.len() + c] = v;
    }
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

#[test]
fn parses_bg_spm_9x32_and_extracts_typed_rows() {
    let cols = [
        (column::SUBSURFACE_PROFILE_ID, 1),
        (column::SUBSURFACE_WIDTH, 0),
        (column::SUBSURFACE_POWER, 0),
        (column::SUBSURFACE_MASK_FLAG, 0),
        (column::FUR_RATE, 0),
        (column::FUR_LENGTH, 0),
        (column::SHEEN_ENABLE, 0),
        (column::SHEEN_FLAG, 0),
        (column::SHEEN_SCALE, 0),
    ];
    let bytes = build_spm(
        &cols,
        GROUP_BG,
        32,
        &[
            (0, 2, 1.0f32.to_bits()),
            (0, 8, 1.0f32.to_bits()),
            (1, 1, 1.0f32.to_bits()),
            (1, 2, 1.0f32.to_bits()),
            (1, 3, 1.0f32.to_bits()),
            (1, 8, 1.0f32.to_bits()),
            (2, 4, 1.0f32.to_bits()),
            (2, 5, 1.0f32.to_bits()),
            (3, 6, 1.0f32.to_bits()),
        ],
    );
    assert_eq!(bytes.len(), 1512);
    let spm = Spm::parse(&bytes).unwrap();
    assert_eq!((spm.column_count(), spm.row_count()), (9, 32));
    assert_eq!(spm.column(0).unwrap().kind, ValueKind::Uint);
    assert_eq!(spm.column(1).unwrap().kind, ValueKind::Float);

    let r0 = spm.bg_row(0).unwrap();
    assert_eq!(r0.subsurface_width, 0.0);
    assert_eq!(r0.subsurface_power, 1.0);
    assert_eq!(r0.subsurface_mask_flag, 0.0);

    let r1 = spm.bg_row(1).unwrap();
    assert_eq!(r1.subsurface_profile_id, 0);
    assert_eq!(r1.subsurface_width, 1.0);
    assert_eq!(r1.subsurface_power, 1.0);
    assert_eq!(r1.subsurface_mask_flag, 1.0);
    assert_eq!(r1.sheen_scale, 1.0);

    let r2 = spm.bg_row(2).unwrap();
    assert_eq!((r2.fur_rate, r2.fur_length), (1.0, 1.0));

    let r3 = spm.bg_row(3).unwrap();
    assert_eq!(r3.sheen_enable, 1.0);
    assert_eq!(
        spm.row(3).unwrap().value(6).unwrap(),
        Value::Float(1.0)
    );
    assert!(spm.chara_table().is_err());
    assert_eq!(
        Spm::parse(&bytes[..bytes.len() - 1]).unwrap_err(),
        Error::InvalidData("truncated SPM data section")
    );
}

#[test]
fn parses_chara_spm_16x32_in_gpu_column_order_with_radian_shifts() {
    let cols: Vec<(u32, u32)> = CHARA_GPU_COLUMNS
        .iter()
        .enumerate()
        .map(|(k, &id)| {
            let kind = match k {
                0 => 2,
                1 => 1,
                _ => 0,
            };
            (id, kind)
        })
        .collect();
    let bytes = build_spm(
        &cols,
        GROUP_CHARA,
        32,
        &[
            (3, 0, 0x8b26_53b1),
            (3, 1, 5),
            (3, 9, 13.0f32.to_bits()),
            (3, 10, 14.0f32.to_bits()),
            (3, 11, 15.0f32.to_bits()),
            (15, 0, 0xec8b_7389),
            (15, 15, 1.3f32.to_bits()),
        ],
    );
    assert_eq!(bytes.len(), 2464);
    let spm = Spm::parse(&bytes).unwrap();
    let table = spm.chara_table().unwrap();
    assert_eq!(table[3][0], 1.0);
    assert_eq!(table[3][1], 5.0);
    assert!((table[3][9] - 13.0f32.to_radians()).abs() < 1e-6);
    assert!((table[3][10] - 14.0f32.to_radians()).abs() < 1e-6);
    assert!((table[3][11] - 15.0f32.to_radians()).abs() < 1e-6);
    assert_eq!(table[15][0], 3.0);
    assert_eq!(table[15][15], 1.3);
    assert!(spm.bg_row(0).is_err());
}

#[test]
fn rejects_bad_version_overlap_and_unknown_kind() {
    let mut bad_ver = vec![0u8; 64];
    bad_ver[0..4].copy_from_slice(&0x0200_0000u32.to_le_bytes());
    assert_eq!(
        Spm::parse(&bad_ver).unwrap_err(),
        Error::UnsupportedVersion(0x0200_0000)
    );

    let cols = [(column::SUBSURFACE_WIDTH, 9)];
    let bad_kind = build_spm(&cols, GROUP_BG, 1, &[]);
    assert_eq!(
        Spm::parse(&bad_kind).unwrap_err(),
        Error::UnsupportedValueKind(9)
    );
}
