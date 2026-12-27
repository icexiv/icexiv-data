use icexiv_data::sgb::{Asset, DependencyKind, Error, Limits, Sgb};
fn word(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn pointer(b: &mut [u8], at: usize, origin: usize, target: usize) {
    word(b, at, (target as i64 - origin as i64) as i32 as u32);
}
fn string(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
    b[at + v.len()] = 0;
}
fn fixture() -> Vec<u8> {
    let mut b = vec![0; 1024];
    b[..4].copy_from_slice(b"SGB1");
    word(&mut b, 4, 1024);
    word(&mut b, 8, 1);
    b[12..16].copy_from_slice(b"SCN1");
    word(&mut b, 16, 72);
    pointer(&mut b, 20, 20, 120);
    word(&mut b, 24, 1);
    word(&mut b, 120, 7);
    pointer(&mut b, 124, 120, 700);
    pointer(&mut b, 128, 120, 160);
    word(&mut b, 132, 2);
    pointer(&mut b, 160, 160, 200);
    pointer(&mut b, 164, 160, 500);
    for (p, id, name, table, count) in [(200, 11, 710, 260, 2), (500, 12, 720, 552, 0)] {
        word(&mut b, p, id);
        pointer(&mut b, p + 4, p, name);
        pointer(&mut b, p + 8, p, table);
        word(&mut b, p + 12, count);
    }
    pointer(&mut b, 260, 260, 400);
    pointer(&mut b, 264, 260, 300);
    for (p, typ, id) in [(400, 1, 21), (300, 6, 22)] {
        word(&mut b, p, typ);
        word(&mut b, p + 4, id);
        pointer(&mut b, p + 8, p, 730);
        for (i, v) in [2f32, 3., 4., 0., -0., 0., 1., 1., 1.]
            .into_iter()
            .enumerate()
        {
            word(&mut b, p + 12 + i * 4, v.to_bits());
        }
    }
    pointer(&mut b, 448, 400, 800);
    pointer(&mut b, 452, 400, 900);
    pointer(&mut b, 348, 300, 850);
    string(&mut b, 700, b"group");
    string(&mut b, 710, b"layer1");
    string(&mut b, 720, b"layer2");
    string(&mut b, 730, b"instance");
    string(&mut b, 800, b"bgcommon/model.mdl");
    string(&mut b, 850, b"bgcommon/child.sgb");
    string(&mut b, 940, b"bgcommon/DECOY.mdl");
    b
}
#[test]
fn nested_relative_tables_preserve_order_and_only_structural_dependencies() {
    let b = fixture();
    let f = Sgb::parse(&b).unwrap();
    assert_eq!(f.group.offset, 120);
    assert_eq!(f.group.id, 7);
    assert_eq!(f.group.name, b"group");
    assert_eq!(f.group.layers.len(), 2);
    assert!(f.group.layers[1].instances.is_empty());
    let i = &f.group.layers[0].instances[0];
    assert_eq!(i.offset, 400);
    assert_eq!(i.id, 21);
    assert_eq!(i.transform.translation, [2., 3., 4.]);
    assert_eq!(i.transform.rotation[1].to_bits(), (-0f32).to_bits());
    assert_eq!(i.transform.scale, [1.; 3]);
    assert_eq!(i.raw_header.len(), 48);
    assert!(
        matches!(i.asset,Asset::Background{model_path,collision_path}if model_path==b"bgcommon/model.mdl" && collision_path.is_empty())
    );
    let d = f.dependencies().collect::<Vec<_>>();
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].kind, DependencyKind::Model);
    assert_eq!(d[1].kind, DependencyKind::SharedGroup);
    assert_eq!(d[1].instance_offset, 300);
    assert_eq!(d[1].instance_index, 1);
    assert!(!d.iter().any(|d| d.path.windows(5).any(|w| w == b"DECOY")));
    assert_eq!(f.raw_bytes(), b);
}
#[test]
fn unknown_instances_are_retained_not_confirmed_asset_absence() {
    let mut b = fixture();
    word(&mut b, 400, 123456);
    let f = Sgb::parse(&b).unwrap();
    assert_eq!(f.other_instances().count(), 1);
    assert_eq!(f.dependencies().count(), 1);
    assert!(matches!(
        f.group.layers[0].instances[0].asset,
        Asset::Other(123456)
    ));
}
#[test]
fn signed_table_entries_and_controlled_noncontiguous_layout() {
    let mut b = fixture();
    pointer(&mut b, 208, 200, 680);
    pointer(&mut b, 680, 680, 400);
    pointer(&mut b, 684, 680, 300);
    let f = Sgb::parse(&b).unwrap();
    assert_eq!(f.group.layers[0].instances[0].offset, 400);
    assert_eq!(f.group.layers[0].instances[1].offset, 300);
    pointer(&mut b, 124, 120, 100);
    assert!(Sgb::parse(&b).is_err());
}
#[test]
fn structural_offsets_strings_profiles_and_budgets_are_checked() {
    let b = fixture();
    for n in 0..b.len() {
        assert!(Sgb::parse(&b[..n]).is_err());
    }
    for (at, v) in [
        (4, 100),
        (8, 2),
        (16, 0),
        (24, 2),
        (128, u32::MAX / 2),
        (260, u32::MAX / 2),
        (448, 20000),
        (412, f32::NAN.to_bits()),
    ] {
        let mut bad = b.clone();
        word(&mut bad, at, v);
        assert!(Sgb::parse(&bad).is_err());
    }
    let mut bad = b.clone();
    bad[800..].fill(b'a');
    assert!(Sgb::parse(&bad).is_err());
    for limits in [
        Limits {
            max_input_bytes: 0,
            ..Limits::default()
        },
        Limits {
            max_allocation_bytes: 0,
            ..Limits::default()
        },
        Limits {
            max_layers: 0,
            ..Limits::default()
        },
        Limits {
            max_instances: 0,
            ..Limits::default()
        },
        Limits {
            max_string_bytes: 0,
            ..Limits::default()
        },
        Limits {
            max_work: 0,
            ..Limits::default()
        },
    ] {
        assert!(matches!(
            Sgb::parse_with_limits(&b, limits),
            Err(Error::BudgetExceeded(_))
        ));
    }
    let mut state = 0x138ac1u32;
    for _ in 0..8192 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let mut data = b.clone();
        let at = state as usize % data.len();
        data[at] ^= (state >> 16) as u8;
        if let Ok(f) = Sgb::parse(&data) {
            let _ = f.dependencies().count();
            let _ = f.other_instances().count();
        }
    }
}

fn vfx_fixture() -> Vec<u8> {
    let mut b = vec![0; 1536];
    b[..4].copy_from_slice(b"SGB1");
    word(&mut b, 4, 1536);
    word(&mut b, 8, 1);
    b[12..16].copy_from_slice(b"SCN1");
    word(&mut b, 16, 72);
    pointer(&mut b, 20, 20, 120);
    word(&mut b, 24, 1);
    // Group at 120, layer table at 160, 1 layer at 200
    word(&mut b, 120, 1);
    pointer(&mut b, 124, 120, 1200);
    pointer(&mut b, 128, 120, 160);
    word(&mut b, 132, 1);
    pointer(&mut b, 160, 160, 200);
    // Layer at 200, instance table at 260, 5 VFX instances at 320, 416, 512, 608, 704
    word(&mut b, 200, 10);
    pointer(&mut b, 204, 200, 1210);
    pointer(&mut b, 208, 200, 260);
    word(&mut b, 212, 5);
    let offsets = [320usize, 416, 512, 608, 704];
    for (i, &off) in offsets.iter().enumerate() {
        pointer(&mut b, 260 + i * 4, 260, off);
        word(&mut b, off, 4); // typ = Vfx
        word(&mut b, off + 4, (i as u32 + 1) * 10); // id
        pointer(&mut b, off + 8, off, 1220);
        for (j, v) in [i as f32, 1.5, -2.0, 0.25, 0.5, 0.75, 1.0, 2.0, 3.0]
            .into_iter()
            .enumerate()
        {
            word(&mut b, off + 12 + j * 4, v.to_bits());
        }
    }
    // Instance 0 (off=320): is_auto_play=1, is_no_far_clip=0, custom color/fade/z_correct/speed
    pointer(&mut b, 320 + 48, 320, 1240);
    word(&mut b, 320 + 52, 0.25f32.to_bits());
    b[320 + 60..320 + 64].copy_from_slice(&[149, 255, 184, 255]);
    b[320 + 64] = 1;
    b[320 + 65] = 0;
    word(&mut b, 320 + 68, 10.0f32.to_bits());
    word(&mut b, 320 + 72, (-3.0f32).to_bits());
    word(&mut b, 320 + 76, 82.0f32.to_bits());
    word(&mut b, 320 + 80, 97.0f32.to_bits());
    word(&mut b, 320 + 84, 0.05f32.to_bits());
    word(&mut b, 320 + 88, 0.5f32.to_bits());

    // Instance 1 (off=416): is_auto_play=0, is_no_far_clip=1 (adjacent single-byte combo 0x00000100)
    pointer(&mut b, 416 + 48, 416, 1300);
    b[416 + 60..416 + 64].copy_from_slice(&[255, 255, 255, 255]);
    b[416 + 64] = 0;
    b[416 + 65] = 1;
    word(&mut b, 416 + 88, 1.0f32.to_bits());

    // Instance 2 (off=512): is_auto_play=1, is_no_far_clip=1 (adjacent single-byte combo 0x00000101)
    pointer(&mut b, 512 + 48, 512, 1360);
    b[512 + 60..512 + 64].copy_from_slice(&[255, 255, 255, 255]);
    b[512 + 64] = 1;
    b[512 + 65] = 1;
    word(&mut b, 512 + 88, 1.0f32.to_bits());

    // Instance 3 (off=608): is_auto_play=1, is_no_far_clip=0, +66=1 (0x00010001 u32)
    pointer(&mut b, 608 + 48, 608, 1360);
    b[608 + 60..608 + 64].copy_from_slice(&[255, 255, 255, 255]);
    b[608 + 64] = 1;
    b[608 + 65] = 0;
    b[608 + 66] = 1;
    word(&mut b, 608 + 88, 1.0f32.to_bits());

    // Instance 4 (off=704): empty path, is_auto_play=0, is_no_far_clip=0
    pointer(&mut b, 704 + 48, 704, 1420);
    b[704 + 60..704 + 64].copy_from_slice(&[255, 255, 255, 255]);
    word(&mut b, 704 + 88, 1.0f32.to_bits());

    string(&mut b, 1200, b"group");
    string(&mut b, 1210, b"vfx_layer");
    string(&mut b, 1220, b"vfx_inst");
    string(
        &mut b,
        1240,
        b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026bu.avfx",
    );
    string(
        &mut b,
        1300,
        b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026cu.avfx",
    );
    string(
        &mut b,
        1360,
        b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026_u.avfx",
    );
    string(&mut b, 1420, b"");
    b
}

#[test]
fn vfx_instances_decode_all_fields_single_byte_flags_and_dependencies() {
    let b = vfx_fixture();
    let f = Sgb::parse(&b).unwrap();
    assert_eq!(f.other_instances().count(), 0);

    let insts = &f.group.layers[0].instances;
    assert_eq!(insts.len(), 5);
    assert_eq!(insts[0].transform.translation, [0.0, 1.5, -2.0]);
    assert_eq!(insts[0].transform.rotation, [0.25, 0.5, 0.75]);
    assert_eq!(insts[0].transform.scale, [1.0, 2.0, 3.0]);
    assert_eq!(
        insts[0].asset,
        Asset::Vfx {
            path: b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026bu.avfx",
            soft_particle_fade_range: 0.25,
            color: [149, 255, 184, 255],
            is_auto_play: true,
            is_no_far_clip: false,
            fade_near_start: 10.0,
            fade_near_end: -3.0,
            fade_far_start: 82.0,
            fade_far_end: 97.0,
            z_correct: 0.05,
            speed: 0.5,
        }
    );

    assert!(matches!(
        insts[1].asset,
        Asset::Vfx {
            path: b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026cu.avfx",
            is_auto_play: false,
            is_no_far_clip: true,
            speed,
            ..
        } if speed == 1.0
    ));
    assert!(matches!(
        insts[2].asset,
        Asset::Vfx {
            path: b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026_u.avfx",
            is_auto_play: true,
            is_no_far_clip: true,
            ..
        }
    ));
    assert!(matches!(
        insts[3].asset,
        Asset::Vfx {
            path: b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026_u.avfx",
            is_auto_play: true,
            is_no_far_clip: false,
            ..
        }
    ));
    assert!(matches!(
        insts[4].asset,
        Asset::Vfx {
            path: b"",
            is_auto_play: false,
            is_no_far_clip: false,
            ..
        }
    ));

    // Non-empty VFX dependencies retain order and multiplicity; empty path omitted.
    let deps = f.dependencies().collect::<Vec<_>>();
    assert_eq!(deps.len(), 4);
    assert!(deps.iter().all(|d| d.kind == DependencyKind::Vfx));
    assert_eq!(deps[0].instance_id, 10);
    assert_eq!(deps[0].instance_offset, 320);
    assert_eq!(
        deps[0].path,
        b"bgcommon/hou/common/vfx_hou_ind1/eff/igene_1026bu.avfx"
    );
    assert_eq!(deps[1].instance_id, 20);
    assert_eq!(deps[1].instance_offset, 416);
    assert_eq!(deps[2].instance_id, 30);
    assert_eq!(deps[2].instance_offset, 512);
    assert_eq!(deps[3].instance_id, 40);
    assert_eq!(deps[3].instance_offset, 608);
    assert_eq!(deps[2].path, deps[3].path);
}

#[test]
fn vfx_instances_validate_bounds_strings_and_finite_floats() {
    let b = vfx_fixture();
    // Non-finite floats at every VFX float field offset must fail.
    for foff in [52usize, 68, 72, 76, 80, 84, 88] {
        for bits in [f32::NAN.to_bits(), f32::INFINITY.to_bits()] {
            let mut bad = b.clone();
            word(&mut bad, 320 + foff, bits);
            assert!(Sgb::parse(&bad).is_err(), "expected error at +{foff}");
        }
    }
    // Out-of-bounds VFX asset path offset must fail.
    let mut bad_path = b.clone();
    word(&mut bad_path, 320 + 48, 20_000);
    assert!(Sgb::parse(&bad_path).is_err());

    // Instance ending before 96 bytes must fail (e.g. only 92 bytes remaining).
    let mut short = b.clone();
    let short_off = short.len() - 92;
    pointer(&mut short, 260, 260, short_off);
    word(&mut short, short_off, 4);
    word(&mut short, short_off + 4, 99);
    // Point name and asset path to a valid NUL byte within the 92-byte tail.
    word(&mut short, short_off + 8, 91);
    word(&mut short, short_off + 48, 91);
    assert!(Sgb::parse(&short).is_err());
}
