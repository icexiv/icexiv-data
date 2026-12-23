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
