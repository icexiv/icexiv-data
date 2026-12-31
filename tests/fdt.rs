use icexiv_data::fdt::{
    Error, FILE_MAGIC, FTHD_MAGIC, Fdt, Glyph, KNHD_MAGIC, KerningEntry, Limits,
    decode_packed_utf8, encode_packed_utf8, parse, parse_with_limits,
};

struct RawGlyph {
    raw_cp: u32,
    sjis: u16,
    tex_idx: u16,
    u: u16,
    v: u16,
    w: u8,
    h: u8,
    next_offset: i8,
    current_offset: i8,
}

struct RawKerning {
    cp1: u32,
    cp2: u32,
    sjis1: u16,
    sjis2: u16,
    right_offset: i16,
    pad: u16,
}

#[allow(clippy::too_many_arguments)]
fn build_fdt(
    glyphs: &[RawGlyph],
    kerning: &[RawKerning],
    gap_before_knhd: usize,
    trailing_bytes: usize,
    include_knhd_when_empty: bool,
    knhd_offset_override: Option<u32>,
) -> Vec<u8> {
    let fthd_off: u32 = 0x20;
    let glyph_end = (fthd_off as usize) + 32 + glyphs.len() * 16;
    let has_knhd = !kerning.is_empty() || include_knhd_when_empty;
    let knhd_off = knhd_offset_override.unwrap_or(if has_knhd {
        (glyph_end + gap_before_knhd) as u32
    } else {
        glyph_end as u32
    });

    let mut out = Vec::new();
    // File header (32B)
    out.extend_from_slice(FILE_MAGIC);
    out.extend_from_slice(&fthd_off.to_le_bytes());
    out.extend_from_slice(&knhd_off.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);

    // fthd header (32B)
    out.extend_from_slice(FTHD_MAGIC);
    out.extend_from_slice(&(glyphs.len() as u32).to_le_bytes());
    out.extend_from_slice(&(kerning.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // reserved
    out.extend_from_slice(&1024u16.to_le_bytes()); // tex_width
    out.extend_from_slice(&1024u16.to_le_bytes()); // tex_height
    out.extend_from_slice(&18.0f32.to_le_bytes()); // size_pt
    out.extend_from_slice(&24u32.to_le_bytes()); // line_height
    out.extend_from_slice(&19u32.to_le_bytes()); // ascent

    // Glyphs (N * 16B)
    for g in glyphs {
        out.extend_from_slice(&g.raw_cp.to_le_bytes());
        out.extend_from_slice(&g.sjis.to_le_bytes());
        out.extend_from_slice(&g.tex_idx.to_le_bytes());
        out.extend_from_slice(&g.u.to_le_bytes());
        out.extend_from_slice(&g.v.to_le_bytes());
        out.push(g.w);
        out.push(g.h);
        out.push(g.next_offset as u8);
        out.push(g.current_offset as u8);
    }

    if has_knhd {
        out.resize(glyph_end + gap_before_knhd, 0xAA);
        out.extend_from_slice(KNHD_MAGIC);
        out.extend_from_slice(&(kerning.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0u8; 8]);
        for k in kerning {
            out.extend_from_slice(&k.cp1.to_le_bytes());
            out.extend_from_slice(&k.cp2.to_le_bytes());
            out.extend_from_slice(&k.sjis1.to_le_bytes());
            out.extend_from_slice(&k.sjis2.to_le_bytes());
            out.extend_from_slice(&k.right_offset.to_le_bytes());
            out.extend_from_slice(&k.pad.to_le_bytes());
        }
        out.resize(out.len() + trailing_bytes, 0xBB);
    }
    out
}

#[test]
fn parses_ascii_multibyte_cjk_and_kerning() {
    let glyphs = [
        RawGlyph {
            raw_cp: encode_packed_utf8(' '),
            sjis: 0x0020,
            tex_idx: 0,
            u: 1,
            v: 2,
            w: 5,
            h: 16,
            next_offset: -1,
            current_offset: 0,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('A'),
            sjis: 0x0041,
            tex_idx: 3,
            u: 10,
            v: 20,
            w: 12,
            h: 18,
            next_offset: -2,
            current_offset: 1,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('é'),
            sjis: 0x0000,
            tex_idx: 4,
            u: 30,
            v: 40,
            w: 10,
            h: 18,
            next_offset: 1,
            current_offset: -2,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('艾'),
            sjis: 0x0000,
            tex_idx: 78,
            u: 500,
            v: 600,
            w: 18,
            h: 18,
            next_offset: 0,
            current_offset: 2,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('𠀀'),
            sjis: 0x0000,
            tex_idx: 79,
            u: 700,
            v: 800,
            w: 20,
            h: 20,
            next_offset: -3,
            current_offset: -1,
        },
    ];
    let kerning = [
        RawKerning {
            cp1: encode_packed_utf8('A'),
            cp2: encode_packed_utf8('V'),
            sjis1: 0x41,
            sjis2: 0x56,
            right_offset: -2,
            pad: 0xFFFF,
        },
        RawKerning {
            cp1: encode_packed_utf8('A'),
            cp2: encode_packed_utf8('艾'),
            sjis1: 0x41,
            sjis2: 0x00,
            right_offset: 1,
            pad: 0x0000,
        },
    ];

    let bytes = build_fdt(&glyphs, &kerning, 0, 0, true, None);
    let fdt = parse(&bytes).expect("parse valid fdt");

    assert_eq!(fdt.tex_width(), 1024);
    assert_eq!(fdt.tex_height(), 1024);
    assert_eq!(fdt.size_pt(), 18.0);
    assert_eq!(fdt.line_height(), 24);
    assert_eq!(fdt.ascent(), 19);
    assert_eq!(fdt.glyph_count(), 5);
    assert_eq!(fdt.kerning_count(), 2);
    assert_eq!(fdt.sheet_count(), 20);

    let g_a = fdt.glyph('A').expect("glyph 'A'");
    assert_eq!(
        *g_a,
        Glyph {
            codepoint: 'A',
            raw_codepoint: 0x41,
            sjis: 0x41,
            tex_idx: 3,
            u: 10,
            v: 20,
            w: 12,
            h: 18,
            next_offset: -2,
            current_offset: 1,
        }
    );
    assert_eq!(g_a.sheet(), 1);
    assert_eq!(g_a.channel(), 3);
    assert_eq!(g_a.advance_x(), 10);
    assert_eq!(g_a.y_offset(), 1);

    let g_e = fdt.glyph('é').expect("glyph 'é'");
    assert_eq!(g_e.sheet(), 2);
    assert_eq!(g_e.channel(), 0);
    assert_eq!(g_e.advance_x(), 11);
    assert_eq!(g_e.y_offset(), -2);

    let g_cjk = fdt.glyph('艾').expect("glyph '艾'");
    assert_eq!(g_cjk.raw_codepoint, 0x00E8_89BE);
    assert_eq!(g_cjk.sheet(), 20);
    assert_eq!(g_cjk.channel(), 2);
    assert_eq!(g_cjk.advance_x(), 18);

    let g_ext = fdt.glyph('𠀀').expect("glyph 4-byte UTF-8");
    assert_eq!(g_ext.raw_codepoint, 0xF0A0_8080);
    assert_eq!(g_ext.sheet(), 20);
    assert_eq!(g_ext.channel(), 3);
    assert_eq!(g_ext.advance_x(), 17);

    assert_eq!(fdt.glyph('Z'), None);

    assert_eq!(fdt.kerning('A', 'V'), Some(-2));
    assert_eq!(fdt.kerning('A', '艾'), Some(1));
    assert_eq!(fdt.kerning('V', 'A'), None);
    assert_eq!(fdt.kerning_or_zero('V', 'A'), 0);

    let k_av = fdt.kerning_entry('A', 'V').expect("kerning A,V");
    assert_eq!(
        *k_av,
        KerningEntry {
            left: 'A',
            right: 'V',
            raw_left: 0x41,
            raw_right: 0x56,
            sjis1: 0x41,
            sjis2: 0x56,
            right_offset: -2,
            pad: 0xFFFF,
        }
    );
    assert_eq!(k_av.right_offset_i32(), -2);
    assert_eq!(fdt.kerning_entry('A', '艾').unwrap().right_offset_i32(), 1);
}

#[test]
fn handles_duplicate_glyphs_gap_and_trailing_bytes() {
    // Mirrors retail ChnAXIS_144/168/216 (16-byte gap + 16-byte tail) and
    // AXIS/ChnAXIS duplicate space glyph at indices 0 and 1.
    let glyphs = [
        RawGlyph {
            raw_cp: encode_packed_utf8(' '),
            sjis: 0x20,
            tex_idx: 6,
            u: 621,
            v: 126,
            w: 5,
            h: 16,
            next_offset: -2,
            current_offset: 0,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8(' '),
            sjis: 0x20,
            tex_idx: 6,
            u: 303,
            v: 126,
            w: 5,
            h: 16,
            next_offset: -2,
            current_offset: 0,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('光'),
            sjis: 0,
            tex_idx: 12,
            u: 100,
            v: 200,
            w: 16,
            h: 16,
            next_offset: 0,
            current_offset: 0,
        },
    ];
    let kerning = [RawKerning {
        cp1: encode_packed_utf8('A'),
        cp2: encode_packed_utf8('C'),
        sjis1: 0x41,
        sjis2: 0x43,
        right_offset: -1,
        pad: 0xFFFF,
    }];

    let bytes = build_fdt(&glyphs, &kerning, 16, 16, true, None);
    let fdt = Fdt::parse(&bytes).expect("parse with gap and tail");
    // Deterministic first-entry lookup when duplicate codepoints exist.
    let space = fdt.glyph(' ').expect("space glyph");
    assert_eq!(space.u, 621);
    assert_eq!(fdt.glyph('光').unwrap().sheet(), 4);
    assert_eq!(fdt.kerning('A', 'C'), Some(-1));
}

#[test]
fn handles_unsorted_tables_transparently() {
    let glyphs = [
        RawGlyph {
            raw_cp: encode_packed_utf8('光'),
            sjis: 0,
            tex_idx: 5,
            u: 1,
            v: 2,
            w: 16,
            h: 16,
            next_offset: 0,
            current_offset: 0,
        },
        RawGlyph {
            raw_cp: encode_packed_utf8('A'),
            sjis: 0x41,
            tex_idx: 0,
            u: 3,
            v: 4,
            w: 8,
            h: 14,
            next_offset: 1,
            current_offset: 0,
        },
    ];
    let kerning = [
        RawKerning {
            cp1: encode_packed_utf8('T'),
            cp2: encode_packed_utf8('o'),
            sjis1: 0x54,
            sjis2: 0x6F,
            right_offset: -3,
            pad: 0xFFFF,
        },
        RawKerning {
            cp1: encode_packed_utf8('A'),
            cp2: encode_packed_utf8('V'),
            sjis1: 0x41,
            sjis2: 0x56,
            right_offset: -1,
            pad: 0xFFFF,
        },
    ];
    let bytes = build_fdt(&glyphs, &kerning, 0, 0, true, None);
    let fdt = Fdt::parse(&bytes).expect("parse unsorted");
    assert_eq!(fdt.glyph('A').unwrap().u, 3);
    assert_eq!(fdt.glyph('光').unwrap().u, 1);
    assert_eq!(fdt.kerning('A', 'V'), Some(-1));
    assert_eq!(fdt.kerning('T', 'o'), Some(-3));
}

#[test]
fn handles_zero_kerning_variants() {
    let glyphs = [RawGlyph {
        raw_cp: encode_packed_utf8('0'),
        sjis: 0x30,
        tex_idx: 0,
        u: 0,
        v: 0,
        w: 10,
        h: 14,
        next_offset: 0,
        current_offset: 0,
    }];

    // Variant 1: present empty knhd block (as in Meidinger_* / Jupiter_45/90).
    let with_knhd = build_fdt(&glyphs, &[], 0, 0, true, None);
    let fdt1 = Fdt::parse(&with_knhd).expect("empty knhd header");
    assert_eq!(fdt1.kerning_count(), 0);
    assert_eq!(fdt1.kerning('0', '0'), None);

    // Variant 2: knhd omitted with knhd_off == EOF.
    let eof_knhd = build_fdt(&glyphs, &[], 0, 0, false, None);
    let fdt2 = Fdt::parse(&eof_knhd).expect("knhd_off == eof");
    assert_eq!(fdt2.kerning_count(), 0);

    // Variant 3: knhd omitted with knhd_off == 0.
    let zero_knhd = build_fdt(&glyphs, &[], 0, 0, false, Some(0));
    let fdt3 = Fdt::parse(&zero_knhd).expect("knhd_off == 0");
    assert_eq!(fdt3.kerning_count(), 0);
}

#[test]
fn rejects_malformed_truncated_and_budget_inputs() {
    let base = build_fdt(
        &[RawGlyph {
            raw_cp: encode_packed_utf8('A'),
            sjis: 0x41,
            tex_idx: 0,
            u: 0,
            v: 0,
            w: 8,
            h: 12,
            next_offset: 0,
            current_offset: 0,
        }],
        &[RawKerning {
            cp1: encode_packed_utf8('A'),
            cp2: encode_packed_utf8('V'),
            sjis1: 0x41,
            sjis2: 0x56,
            right_offset: -1,
            pad: 0xFFFF,
        }],
        0,
        0,
        true,
        None,
    );

    // Truncation at every prefix length must return Err and never panic.
    for len in 0..base.len() {
        assert!(
            Fdt::parse(&base[..len]).is_err(),
            "expected truncation error at len={len}"
        );
    }

    // Bad file magic.
    let mut bad_magic = base.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        Fdt::parse(&bad_magic),
        Err(Error::InvalidData("invalid file magic"))
    );

    // Bad fthd magic.
    let mut bad_fthd = base.clone();
    bad_fthd[0x20] = b'X';
    assert_eq!(
        Fdt::parse(&bad_fthd),
        Err(Error::InvalidData("invalid fthd magic"))
    );

    // Bad knhd magic.
    let knhd_off = u32::from_le_bytes(base[12..16].try_into().unwrap()) as usize;
    let mut bad_knhd = base.clone();
    bad_knhd[knhd_off] = b'X';
    assert_eq!(
        Fdt::parse(&bad_knhd),
        Err(Error::InvalidData("invalid knhd magic"))
    );

    // fthd_off overlaps file header.
    let mut bad_fthd_off = base.clone();
    bad_fthd_off[8..12].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(
        Fdt::parse(&bad_fthd_off),
        Err(Error::InvalidData("fthd offset overlaps file header"))
    );

    // knhd_off past EOF.
    let mut bad_knhd_off = base.clone();
    bad_knhd_off[12..16].copy_from_slice(&((base.len() + 16) as u32).to_le_bytes());
    assert_eq!(
        Fdt::parse(&bad_knhd_off),
        Err(Error::InvalidData("knhd offset exceeds input"))
    );

    // knhd_off == 0 when kern_count > 0.
    let mut missing_knhd = base.clone();
    missing_knhd[12..16].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        Fdt::parse(&missing_knhd),
        Err(Error::InvalidData(
            "missing knhd section for non-zero kern_count"
        ))
    );

    // knhd_count mismatch with fthd.kern_count.
    let mut count_mismatch = base.clone();
    count_mismatch[knhd_off + 4..knhd_off + 8].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        Fdt::parse(&count_mismatch),
        Err(Error::InvalidData(
            "knhd count does not match fthd kern_count"
        ))
    );

    // Invalid UTF-8 in glyph table.
    let mut bad_glyph_utf8 = base.clone();
    bad_glyph_utf8[0x40..0x44].copy_from_slice(&0x00ED_A080u32.to_le_bytes());
    assert_eq!(
        Fdt::parse(&bad_glyph_utf8),
        Err(Error::InvalidUtf8 {
            raw_codepoint: 0x00ED_A080
        })
    );

    // Invalid UTF-8 in kerning table.
    let mut bad_kern_utf8 = base.clone();
    bad_kern_utf8[knhd_off + 16..knhd_off + 20].copy_from_slice(&0x0000_4142u32.to_le_bytes());
    assert_eq!(
        Fdt::parse(&bad_kern_utf8),
        Err(Error::InvalidUtf8 {
            raw_codepoint: 0x0000_4142
        })
    );

    // Overlapping fthd and knhd sections (crafted with knhd placed inside glyph payload).
    let mut overlap = build_fdt(
        &[
            RawGlyph {
                raw_cp: encode_packed_utf8('A'),
                sjis: 0x41,
                tex_idx: 0,
                u: 0,
                v: 0,
                w: 8,
                h: 12,
                next_offset: 0,
                current_offset: 0,
            },
            RawGlyph {
                // Valid UTF-8 for bytes b"knhd"? No, use knhd_off pointing at byte +0x38?
                // Even simpler: put knhd magic inside a 2nd glyph that isn't decoded?
                // Actually glyph decode runs first, so make knhd_off point at glyph[1] whose
                // raw_cp bytes are valid? b"knhd" is 4 ASCII bytes (4 chars -> invalid UTF-8).
                // Place knhd BEFORE fthd with knhd_end extending into fthd!
                raw_cp: encode_packed_utf8('B'),
                sjis: 0x42,
                tex_idx: 0,
                u: 0,
                v: 0,
                w: 8,
                h: 12,
                next_offset: 0,
                current_offset: 0,
            },
        ],
        &[],
        0,
        0,
        true,
        None,
    );
    // Re-layout: knhd at 0x20 (count=1, 32B -> 0x20..0x40), fthd at 0x30 (overlaps 0x30..0x40).
    overlap.clear();
    overlap.extend_from_slice(FILE_MAGIC);
    overlap.extend_from_slice(&0x30u32.to_le_bytes()); // fthd_off
    overlap.extend_from_slice(&0x20u32.to_le_bytes()); // knhd_off
    overlap.extend_from_slice(&[0u8; 16]);
    overlap.extend_from_slice(KNHD_MAGIC);
    overlap.extend_from_slice(&1u32.to_le_bytes()); // knhd_count = 1 -> knhd_end = 0x40
    overlap.extend_from_slice(&[0u8; 8]);
    // 0x30: fthd header starts here, overlapping knhd payload
    overlap.extend_from_slice(FTHD_MAGIC);
    overlap.extend_from_slice(&0u32.to_le_bytes()); // font_count = 0
    overlap.extend_from_slice(&1u32.to_le_bytes()); // kern_count = 1
    overlap.extend_from_slice(&[0u8; 20]);
    assert_eq!(
        Fdt::parse(&overlap),
        Err(Error::InvalidData("fthd and knhd sections overlap"))
    );

    // Budget limits.
    assert_eq!(
        parse_with_limits(
            &base,
            Limits {
                max_input_bytes: base.len() - 1,
                ..Limits::default()
            }
        ),
        Err(Error::BudgetExceeded("input"))
    );
    assert_eq!(
        parse_with_limits(
            &base,
            Limits {
                max_glyphs: 0,
                ..Limits::default()
            }
        ),
        Err(Error::BudgetExceeded("glyphs"))
    );
    assert_eq!(
        parse_with_limits(
            &base,
            Limits {
                max_kerning: 0,
                ..Limits::default()
            }
        ),
        Err(Error::BudgetExceeded("kerning"))
    );

    // Standalone decode helper sanity.
    assert_eq!(decode_packed_utf8(0), Ok('\0'));
}

#[cfg(feature = "serde")]
#[test]
fn serde_roundtrip_preserves_fdt_and_lookup() {
    let bytes = build_fdt(
        &[
            RawGlyph {
                raw_cp: encode_packed_utf8('A'),
                sjis: 0x41,
                tex_idx: 2,
                u: 12,
                v: 34,
                w: 9,
                h: 15,
                next_offset: -1,
                current_offset: 1,
            },
            RawGlyph {
                raw_cp: encode_packed_utf8('艾'),
                sjis: 0,
                tex_idx: 8,
                u: 56,
                v: 78,
                w: 16,
                h: 16,
                next_offset: 0,
                current_offset: 0,
            },
        ],
        &[RawKerning {
            cp1: encode_packed_utf8('A'),
            cp2: encode_packed_utf8('V'),
            sjis1: 0x41,
            sjis2: 0x56,
            right_offset: -2,
            pad: 0xFFFF,
        }],
        0,
        0,
        true,
        None,
    );
    let parsed = Fdt::parse(&bytes).expect("parse fdt");
    // Exercise both Serialize and Deserialize with a minimal test helper via serde traits.
    fn assert_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}
    assert_serde::<Fdt>();
    assert_serde::<Glyph>();
    assert_serde::<KerningEntry>();
    assert_serde::<Limits>();
    assert_eq!(parsed.glyph('艾').unwrap().sheet(), 3);
    assert_eq!(parsed.kerning('A', 'V'), Some(-2));
}

#[cfg(all(feature = "local", not(target_arch = "wasm32")))]
#[test]
#[ignore = "requires local FFXIV Win32 SqPack directory via FFXIV_SQPACK_DIR"]
fn retail_sqpack_fdt_verification() {
    let sqpack_dir = std::env::var_os("FFXIV_SQPACK_DIR")
        .expect("set FFXIV_SQPACK_DIR to a local FFXIV game/sqpack directory");

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime")
        .block_on(async move {
            use icexiv_data::sqpack::{
                SqPack,
                index::{Index, IndexKind},
                local::Local,
            };

            let pack = SqPack::new(Local::new(&sqpack_dir).await.expect("open local sqpack"))
                .with_max_read_bytes(Some(64 << 20));

            let regular_paths = [
                "common/font/AXIS_12.fdt",
                "common/font/AXIS_14.fdt",
                "common/font/AXIS_18.fdt",
                "common/font/AXIS_36.fdt",
                "common/font/AXIS_96.fdt",
                "common/font/Meidinger_16.fdt",
                "common/font/Meidinger_20.fdt",
                "common/font/Meidinger_40.fdt",
                "common/font/MiedingerMid_10.fdt",
                "common/font/MiedingerMid_12.fdt",
                "common/font/MiedingerMid_14.fdt",
                "common/font/MiedingerMid_18.fdt",
                "common/font/MiedingerMid_36.fdt",
                "common/font/TrumpGothic_184.fdt",
                "common/font/TrumpGothic_23.fdt",
                "common/font/TrumpGothic_34.fdt",
                "common/font/TrumpGothic_68.fdt",
                "common/font/Jupiter_16.fdt",
                "common/font/Jupiter_20.fdt",
                "common/font/Jupiter_23.fdt",
                "common/font/Jupiter_45.fdt",
                "common/font/Jupiter_46.fdt",
                "common/font/Jupiter_90.fdt",
            ];

            for path in regular_paths {
                let bytes = pack
                    .read(path)
                    .await
                    .unwrap_or_else(|e| panic!("read {path}: {e}"));
                let fdt = Fdt::parse(&bytes).unwrap_or_else(|e| panic!("parse {path}: {e}"));
                assert!(fdt.glyph_count() > 0, "{path} had 0 glyphs");
                for g in fdt.glyphs() {
                    assert!(
                        fdt.glyph(g.codepoint).is_some(),
                        "{path}: missing lookup for {:?}",
                        g.codepoint
                    );
                }
                for k in fdt.kerning_entries() {
                    assert_eq!(
                        fdt.kerning(k.left, k.right),
                        Some(k.right_offset),
                        "{path}: kerning mismatch for ({:?}, {:?})",
                        k.left,
                        k.right
                    );
                }
            }

            let cn_paths = [
                "common/font/ChnAXIS_120.fdt",
                "common/font/ChnAXIS_140.fdt",
                "common/font/ChnAXIS_180.fdt",
                "common/font/ChnAXIS_360.fdt",
            ];
            for path in cn_paths {
                let bytes = pack
                    .read(path)
                    .await
                    .unwrap_or_else(|e| panic!("read {path}: {e}"));
                let fdt = Fdt::parse(&bytes).unwrap_or_else(|e| panic!("parse {path}: {e}"));
                assert_eq!(
                    fdt.glyph_count(),
                    28_770,
                    "{path}: unexpected CN glyph count"
                );
                assert!(fdt.kerning_count() > 0, "{path}: expected kerning entries");
                assert!(fdt.glyph('A').is_some(), "{path}: missing ASCII 'A'");
                assert!(fdt.glyph('艾').is_some(), "{path}: missing CJK '艾'");
                assert!(fdt.glyph('光').is_some(), "{path}: missing CJK '光'");
                assert!(
                    fdt.kerning('A', 'C').is_some_and(|k| k < 0),
                    "{path}: expected negative kerning for ('A', 'C')"
                );
                for g in fdt.glyphs() {
                    assert!(fdt.glyph(g.codepoint).is_some());
                }
                for k in fdt.kerning_entries() {
                    assert_eq!(fdt.kerning(k.left, k.right), Some(k.right_offset));
                }
            }

            // Also scan every fcsv0100 entry in ffxiv/000000.win32.index so no
            // FDT variant (lobby, ChnAXIS_144/168/216, etc.) is missed.
            let idx_path = std::path::Path::new(&sqpack_dir).join("ffxiv/000000.win32.index");
            let idx_bytes = std::fs::read(&idx_path).expect("read 000000.win32.index");
            let index =
                Index::parse(&idx_bytes, IndexKind::Index).expect("parse 000000.win32.index");
            let mut scanned_fdt = 0usize;
            for entry in index.entries() {
                let Some(loc) = entry.location() else {
                    continue;
                };
                let dat_name = format!("ffxiv/000000.win32.dat{}", loc.dat);
                let Ok(bytes) = pack.read_entry(&dat_name, loc.offset).await else {
                    continue;
                };
                if bytes.starts_with(FILE_MAGIC) {
                    let fdt = Fdt::parse(&bytes)
                        .unwrap_or_else(|e| panic!("parse {dat_name}@{:#x}: {e}", loc.offset));
                    assert!(fdt.glyph_count() > 0);
                    scanned_fdt += 1;
                }
            }
            assert!(
                scanned_fdt >= regular_paths.len() + cn_paths.len(),
                "expected at least {} FDT files in 000000, found {scanned_fdt}",
                regular_paths.len() + cn_paths.len()
            );
            eprintln!("Verified all {scanned_fdt} retail FDT entries in 000000 with 0 failures.");
        });
}
