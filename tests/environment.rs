use icexiv_data::{
    amb::{Amb, AmbientWeather, Error},
    lgb, lvb,
};

fn put(data: &mut [u8], at: usize, n: u32) {
    data[at..at + 4].copy_from_slice(&n.to_le_bytes());
}

fn weather() -> Vec<u8> {
    let mut b = vec![0; 172 + 4 * 112];
    b[..8].copy_from_slice(b"AMB\0\x01\0\0\0");
    put(&mut b, 40, (-0.25f32).to_bits());
    put(&mut b, 48, 3);
    put(&mut b, 168, 1);
    for (i, time) in [3600f32, 7200., 82800., 0.].into_iter().enumerate() {
        let at = 172 + i * 112;
        for j in 0..27 {
            put(&mut b, at + j * 4, ((i * 100 + j) as f32).to_bits());
        }
        put(&mut b, at + 108, time.to_bits());
    }
    b
}

#[test]
fn sparse_weather_has_nonuniform_keys_and_periodic_interpolation() {
    let mut bytes = weather();
    for big in [false, true] {
        if big {
            bytes[4..6].reverse();
            bytes[6] = 1;
            for word in bytes[8..].chunks_exact_mut(4) {
                word.reverse();
            }
        }
        assert!(matches!(Amb::parse(&bytes), Err(Error::UnsupportedHeader)));
        let a = AmbientWeather::parse(&bytes).unwrap();
        assert_eq!(a.sky_visibility[8], -0.25);
        assert_eq!(a.groups[0].sample_seconds(0.), Ok(None));
        let g = a.groups[1];
        assert_eq!(g.key(usize::MAX), None);
        assert_eq!(g.key(3), None);
        assert_eq!(g.key(2).unwrap().0, 82800.);
        for (t, value) in [
            (0., 100.),
            (3600., 0.),
            (5400., 50.),
            (7200., 100.),
            (45000., 150.),
            (82800., 200.),
            (84600., 150.),
        ] {
            for (j, c) in g
                .sample_seconds(t)
                .unwrap()
                .unwrap()
                .iter()
                .flatten()
                .enumerate()
            {
                assert_eq!(*c, value + j as f32);
            }
        }
        assert_eq!(
            a.groups[31].sample_seconds(86399.99).unwrap().unwrap()[2][8],
            326.
        );
        for t in [-1., 86400., f32::NAN, f32::INFINITY] {
            assert_eq!(g.sample_seconds(t), Err(Error::InvalidSeconds));
        }
    }
}

#[test]
fn weather_rejects_bad_headers_lengths_nonfinite_and_ambiguous_keys() {
    let bytes = weather();
    for n in 0..bytes.len() {
        assert!(AmbientWeather::parse(&bytes[..n]).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert_eq!(
        AmbientWeather::parse(&extra).unwrap_err(),
        Error::InvalidLength
    );
    for i in [0, 4, 6, 7] {
        let mut b = bytes.clone();
        b[i] = 2;
        assert_eq!(
            AmbientWeather::parse(&b).unwrap_err(),
            Error::UnsupportedHeader
        );
    }
    for (at, bits, error) in [
        (44, u32::MAX, Error::InvalidLength),
        (8, f32::NAN.to_bits(), Error::NonFiniteCoefficient),
        (
            bytes.len() - 8,
            f32::NEG_INFINITY.to_bits(),
            Error::NonFiniteCoefficient,
        ),
        (280, 86400f32.to_bits(), Error::InvalidSeconds),
        (280, (-1f32).to_bits(), Error::InvalidSeconds),
        (280, f32::NAN.to_bits(), Error::InvalidSeconds),
        (392, 3600f32.to_bits(), Error::InvalidSeconds),
        (392, 0, Error::InvalidSeconds),
    ] {
        let mut b = bytes.clone();
        put(&mut b, at, bits);
        assert_eq!(AmbientWeather::parse(&b).unwrap_err(), error);
    }
    let mut empty = bytes[..172].to_vec();
    empty[44..].fill(0);
    assert!(
        AmbientWeather::parse(&empty)
            .unwrap()
            .groups
            .iter()
            .all(|g| g.record_count() == 0)
    );
}

#[test]
fn external_lgb_paths_share_table_origin() {
    let mut b = [0; 72];
    b[..4].copy_from_slice(b"LVB1");
    b[12..16].copy_from_slice(b"SCN1");
    for (i, v) in [
        (4, 72),
        (8, 1),
        (16, 72),
        (40, 28),
        (44, 2),
        (48, 8),
        (52, 14),
    ] {
        put(&mut b, i, v);
    }
    b[56..68].copy_from_slice(b"a.lgb\0b.lgb\0");
    assert_eq!(
        lvb::layer_group_paths(&b)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap(),
        ["a.lgb", "b.lgb"]
    );
    put(&mut b, 52, 100);
    assert!(lvb::layer_group_paths(&b).unwrap().nth(1).unwrap().is_err());
    put(&mut b, 44, u32::MAX);
    assert!(lvb::layer_group_paths(&b).is_err());
}

#[test]
fn environment_uses_instance_relative_paths_and_keeps_layer_flags() {
    let mut b = [0; 280];
    b[..4].copy_from_slice(b"LGB1");
    b[12..16].copy_from_slice(b"LGP1");
    for (i, v) in [
        (4, 280),
        (8, 1),
        (16, 24),
        (28, 16),
        (32, 1),
        (36, 4),
        (40, 33),
        (48, 52),
        (52, 2),
        (56, 1),
        (64, 257),
        (92, 8),
        (96, 92),
        (100, 13),
        (104, 54),
        (112, 1f32.to_bits()),
        (132, 2f32.to_bits()),
        (144, 3f32.to_bits()),
        (148, 160),
        (152, 42),
        (156, 2),
        (160, 0x6401),
        (164, 100f32.to_bits()),
        (168, 2000),
        (184, 47),
        (188, 42),
        (232, 82),
        (236, 88),
    ] {
        put(&mut b, i, v);
    }
    b[260..278].copy_from_slice(b"local\0a.amb\0a.tex\0");
    let e = lgb::environment(&b).unwrap();
    let s = e.spaces[0];
    let l = e.locations[0];
    assert_eq!((s.layer_id, s.active, s.festival_id), (33, true, 257));
    assert_eq!(
        (
            s.transform.translation[0],
            s.transform.rotation[2],
            s.transform.scale[2]
        ),
        (1., 2., 3.)
    );
    assert_eq!((s.bound_instance_id, s.envb, s.essb), (l.id, "local", ""));
    assert_eq!(
        (s.shape, s.priority, s.effective_range, s.interpolation_time),
        (2, 100, 100., 2000)
    );
    assert_eq!((l.amb, l.tex), ("a.amb", "a.tex"));
    for (i, v) in [
        (4, 1),
        (16, 1),
        (32, u32::MAX),
        (36, 0x80000000),
        (52, u32::MAX),
        (96, 175),
        (112, f32::NAN.to_bits()),
        (164, f32::INFINITY.to_bits()),
        (232, 999),
    ] {
        let mut bad = b;
        put(&mut bad, i, v);
        assert!(lgb::environment(&bad).is_err(), "{i}");
    }
    b[277..].fill(1);
    assert!(lgb::environment(&b).is_err());
}

#[cfg(feature = "local")]
#[test]
#[ignore = "requires installed Win32 SqPack (set XIV_GAME_DIR)"]
fn retail_sqpack_envb_and_tera_full_regression() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime")
        .block_on(retail_sqpack_envb_and_tera_full_regression_async());
}

#[cfg(feature = "local")]
async fn retail_sqpack_envb_and_tera_full_regression_async() {
    use icexiv_data::{
        envb::{
            Envb, TRACK_7, TRACK_14, TRACK_AUXILIARY_LIGHTING, TRACK_CLOUD, TRACK_COLOR_GRADING,
            TRACK_DUST, TRACK_GLARE, TRACK_GLOBAL_LIGHTING, TRACK_HEIGHT_FOG, TRACK_RAIN,
            TRACK_SNOW, TRACK_STARFIELD, TRACK_TONE_MAPPING, TRACK_WEATHER_VFX, TRACK_WIND,
        },
        excel::{Excel, Language, Value},
        sqpack::{SqPack, local::Local},
        tera::{Tera, plate_model_path_from_tera},
    };
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    let game_dir = std::env::var_os("XIV_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/azurice/LinuxGames/ffxiv/game"));
    let sqpack_dir = game_dir.join("sqpack");
    let pack = SqPack::new(Local::new(&sqpack_dir).await.expect("open local sqpack"))
        .with_max_read_bytes(Some(64 << 20));

    let sheet = pack
        .open_sheet("TerritoryType")
        .await
        .expect("open TerritoryType");
    let mut bg_paths = BTreeSet::new();
    let mut pages = sheet.pages(Language::None).expect("TerritoryType pages");
    while let Some(exd) = pages.next().await.expect("read TerritoryType page") {
        for row in exd.rows() {
            for col in 0..sheet.header().columns().len() {
                if let Ok(Value::String(s)) = row.field(col)
                    && let Ok(s) = std::str::from_utf8(s)
                    && s.contains("/level/")
                {
                    bg_paths.insert(s.to_owned());
                }
            }
        }
    }
    assert!(
        bg_paths.len() > 400,
        "expected hundreds of TerritoryType bg paths, got {}",
        bg_paths.len()
    );

    let mut envb_paths = BTreeSet::new();
    let mut tera_paths = BTreeSet::new();
    for bg in &bg_paths {
        let lvb_path = format!("bg/{bg}.lvb");
        if let Ok(bytes) = pack.read(&lvb_path).await
            && let Ok(refs) = lvb::environment_refs(&bytes)
        {
            for r in refs.flatten() {
                if r.envb.ends_with(".envb") {
                    envb_paths.insert(r.envb.to_owned());
                }
            }
        }
        if let Some((zone_root, _)) = bg.split_once("/level/") {
            tera_paths.insert(format!("bg/{zone_root}/bgplate/terrain.tera"));
        }
    }

    // 1. Full TERA scan across all TerritoryType zones.
    let mut tera_parsed = 0usize;
    let mut total_plates = 0usize;
    let mut negative_quadrant_maps = 0usize;
    for path in &tera_paths {
        let Ok(bytes) = pack.read(path).await else {
            continue;
        };
        let tera =
            Tera::parse(&bytes).unwrap_or_else(|e| panic!("TERA parse failed for {path}: {e}"));
        tera_parsed += 1;
        total_plates += tera.plate_count();
        if let Some(bounds) = tera.grid_bounds() {
            if bounds.min_x < 0 || bounds.min_z < 0 {
                negative_quadrant_maps += 1;
            }
            assert!(bounds.width_plates() >= 1 && bounds.depth_plates() >= 1);
            let p0 = tera.plate(0).expect("plate 0");
            assert_eq!(tera.plate_index(p0.x, p0.z), Some(0));
            let mdl = plate_model_path_from_tera(path, 0).expect("mdl path");
            assert!(mdl.ends_with("/bgplate/0000.mdl"));
        }
    }
    assert!(
        tera_parsed >= 400,
        "expected >= 400 retail terrain.tera files, got {tera_parsed}"
    );
    assert!(negative_quadrant_maps > 0 && total_plates > 10_000);

    // Spot-check Gridania New Gridania terrain.tera (f1t2).
    let f1t2_tera_bytes = pack
        .read("bg/ffxiv/fst_f1/twn/f1t2/bgplate/terrain.tera")
        .await
        .expect("read f1t2 terrain.tera");
    let f1t2_tera = Tera::parse(&f1t2_tera_bytes).expect("parse f1t2 terrain.tera");
    assert_eq!(f1t2_tera.plate_size(), 64);
    assert_eq!(f1t2_tera.plate_count(), 234);
    let f1t2_bounds = f1t2_tera.grid_bounds().expect("f1t2 bounds");
    assert_eq!((f1t2_bounds.min_x, f1t2_bounds.max_x), (-11, 11));
    assert_eq!((f1t2_bounds.min_z, f1t2_bounds.max_z), (-13, 8));

    // 2. Full ENVB scan across all TerritoryType LVB references, decoding every track 0..=14.
    let mut envb_parsed = 0usize;
    let mut total_keys = 0usize;
    let mut vfx_paths_seen = 0usize;
    for path in &envb_paths {
        let Ok(bytes) = pack.read(path).await else {
            continue;
        };
        let env =
            Envb::parse(&bytes).unwrap_or_else(|e| panic!("ENVB parse failed for {path}: {e}"));
        envb_parsed += 1;
        for ei in 0..env.environment_count() {
            let secs = env
                .sections(ei)
                .unwrap_or_else(|e| panic!("sections failed for {path} env {ei}: {e}"));
            for sec in secs {
                let sec = sec.unwrap_or_else(|e| panic!("section failed for {path}: {e}"));
                for tr in sec.tracks() {
                    let tr = tr.unwrap_or_else(|e| panic!("track failed for {path}: {e}"));
                    for ki in 0..tr.key_count() {
                        total_keys += 1;
                        match tr.id {
                            TRACK_GLOBAL_LIGHTING => {
                                tr.global_lighting(ki)
                                    .unwrap_or_else(|e| panic!("{path} T0 k{ki}: {e}"));
                                tr.global_lighting_extension(ki)
                                    .unwrap_or_else(|e| panic!("{path} T0 ext k{ki}: {e}"));
                            }
                            TRACK_AUXILIARY_LIGHTING => {
                                tr.auxiliary_lighting(ki)
                                    .unwrap_or_else(|e| panic!("{path} T1 k{ki}: {e}"));
                            }
                            TRACK_CLOUD => {
                                tr.cloud(ki)
                                    .unwrap_or_else(|e| panic!("{path} T2 k{ki}: {e}"));
                            }
                            TRACK_RAIN => {
                                tr.rain(ki)
                                    .unwrap_or_else(|e| panic!("{path} T3 k{ki}: {e}"));
                            }
                            TRACK_SNOW => {
                                tr.snow(ki)
                                    .unwrap_or_else(|e| panic!("{path} T4 k{ki}: {e}"));
                            }
                            TRACK_DUST => {
                                tr.dust(ki)
                                    .unwrap_or_else(|e| panic!("{path} T5 k{ki}: {e}"));
                            }
                            TRACK_WIND => {
                                tr.wind(ki)
                                    .unwrap_or_else(|e| panic!("{path} T6 k{ki}: {e}"));
                            }
                            TRACK_7 => {
                                tr.track7(ki)
                                    .unwrap_or_else(|e| panic!("{path} T7 k{ki}: {e}"));
                            }
                            TRACK_GLARE => {
                                tr.glare(ki)
                                    .unwrap_or_else(|e| panic!("{path} T8 k{ki}: {e}"));
                            }
                            TRACK_TONE_MAPPING => {
                                tr.tone_mapping(ki)
                                    .unwrap_or_else(|e| panic!("{path} T9 k{ki}: {e}"));
                            }
                            TRACK_COLOR_GRADING => {
                                tr.color_grading(ki)
                                    .unwrap_or_else(|e| panic!("{path} T10 k{ki}: {e}"));
                            }
                            TRACK_WEATHER_VFX => {
                                let vfx = tr
                                    .weather_vfx(ki)
                                    .unwrap_or_else(|e| panic!("{path} T11 k{ki}: {e}"));
                                for p in vfx.effect_paths() {
                                    let s =
                                        p.unwrap_or_else(|e| panic!("{path} T11 path k{ki}: {e}"));
                                    if !s.is_empty() {
                                        vfx_paths_seen += 1;
                                    }
                                }
                            }
                            TRACK_STARFIELD => {
                                tr.starfield(ki)
                                    .unwrap_or_else(|e| panic!("{path} T12 k{ki}: {e}"));
                                tr.starfield_moon(ki)
                                    .unwrap_or_else(|e| panic!("{path} T12 moon k{ki}: {e}"));
                            }
                            TRACK_HEIGHT_FOG => {
                                tr.height_fog(ki)
                                    .unwrap_or_else(|e| panic!("{path} T13 k{ki}: {e}"));
                            }
                            TRACK_14 => {
                                tr.track14(ki)
                                    .unwrap_or_else(|e| panic!("{path} T14 k{ki}: {e}"));
                            }
                            other => panic!("unexpected ENVB track id {other} in {path}"),
                        }
                    }
                }
            }
        }
    }
    assert!(
        envb_parsed >= 500,
        "expected >= 500 retail ENVB files, got {envb_parsed}"
    );
    assert!(total_keys > 50_000 && vfx_paths_seen > 0);

    // 3. Spot-check Gridania (genv_f1t2.envb) weather 1/7/15 and Shirogane (genv_e1h1.envb).
    let f1t2_bytes = pack
        .read("bgcommon/env/global/ffxiv_genv/genv_fst_f1/genv_f1_twn/genv_f1t2.envb")
        .await
        .expect("read genv_f1t2.envb");
    let f1t2 = Envb::parse(&f1t2_bytes).expect("parse genv_f1t2.envb");
    let mut checked_rain = false;
    let mut checked_snow = false;
    let mut checked_clear_dust = false;
    for sec in f1t2.sections(0).expect("f1t2 sections") {
        let sec = sec.expect("f1t2 section");
        for tr in sec.tracks() {
            let tr = tr.expect("f1t2 track");
            match (sec.owner_id, tr.id) {
                (1, TRACK_DUST) => {
                    let dust = tr.dust(0).expect("f1t2 clear dust");
                    assert!((dust.density - 0.001).abs() < 1e-6);
                    assert_eq!((dust.speed, dust.size, dust.texture_index), (1.0, 3.0, 2));
                    checked_clear_dust = true;
                }
                (7, TRACK_RAIN) => {
                    let rain = tr.rain(0).expect("f1t2 rain");
                    assert!((rain.density - 0.6).abs() < 1e-4);
                    assert!((rain.speed - 10.0).abs() < 1e-4);
                    assert!((rain.size - 0.75).abs() < 1e-4);
                    assert_eq!(rain.texture_index, 0);
                    checked_rain = true;
                }
                (7, TRACK_WIND) => {
                    let wind = tr.wind(0).expect("f1t2 rain wind");
                    assert_eq!(wind.speed, 15.0);
                    assert!(wind.v007.is_some());
                }
                (7, TRACK_WEATHER_VFX) => {
                    let vfx = tr.weather_vfx(0).expect("f1t2 rain vfx");
                    assert_eq!(
                        vfx.effect_path(1).expect("rain avfx"),
                        "bgcommon/nature/vfx/eff/we_rain01n_o.avfx"
                    );
                }
                (15, TRACK_SNOW) => {
                    let snow = tr.snow(0).expect("f1t2 snow");
                    assert!((snow.density - 0.15).abs() < 1e-4);
                    assert!((snow.speed - 1.0).abs() < 1e-4);
                    assert!((snow.size - 3.0).abs() < 1e-4);
                    assert_eq!(snow.texture_index, 0);
                    checked_snow = true;
                }
                (15, TRACK_WEATHER_VFX) => {
                    let vfx = tr.weather_vfx(0).expect("f1t2 snow vfx");
                    assert_eq!(
                        vfx.effect_path(1).expect("snow avfx"),
                        "bgcommon/nature/vfx/eff/we_snow01n_o.avfx"
                    );
                }
                (1, TRACK_COLOR_GRADING) => {
                    let cg = tr.color_grading(0).expect("f1t2 color grading");
                    assert!((cg.saturation - (-0.3)).abs() < 1e-6);
                    assert!(cg.v007.is_some());
                }
                _ => {}
            }
        }
    }
    assert!(checked_rain && checked_snow && checked_clear_dust);

    let e1h1_bytes = pack
        .read("bgcommon/env/global/ffxiv_genv/genv_est_e1/genv_e1_hou/genv_e1h1.envb")
        .await
        .expect("read genv_e1h1.envb");
    let e1h1 = Envb::parse(&e1h1_bytes).expect("parse genv_e1h1.envb");
    let mut e1h1_rain = false;
    for sec in e1h1.sections(0).expect("e1h1 sections") {
        let sec = sec.expect("e1h1 section");
        for tr in sec.tracks() {
            let tr = tr.expect("e1h1 track");
            if sec.owner_id == 7 && tr.id == TRACK_RAIN {
                let rain = tr.rain(0).expect("e1h1 rain");
                assert!((rain.density - 0.6).abs() < 1e-4);
                assert!((rain.speed - 10.0).abs() < 1e-4);
                assert!((rain.size - 0.75).abs() < 1e-4);
                e1h1_rain = true;
            }
        }
    }
    assert!(e1h1_rain);

    eprintln!(
        "retail regression OK: envb={envb_parsed} (keys={total_keys}, vfx_paths={vfx_paths_seen}), tera={tera_parsed} (plates={total_plates}, neg_quadrant_maps={negative_quadrant_maps})"
    );
}
