#[cfg(all(feature = "local", not(target_arch = "wasm32")))]
#[test]
#[ignore = "requires local FFXIV Win32 SqPack installation"]
fn retail_sqpack_grass_gzd_and_ggd_regression() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime")
        .block_on(retail_sqpack_grass_gzd_and_ggd_regression_async());
}

#[cfg(all(feature = "local", not(target_arch = "wasm32")))]
async fn retail_sqpack_grass_gzd_and_ggd_regression_async() {
    use icexiv_data::{
        excel::{Excel, Language, Value},
        grass::{
            COLOR_MAP_PATH, GrassGridData, GrassQuality, GrassZoneData, grass_dir_from_zone_data,
            zone_data_path,
        },
        sqpack::{SqPack, local::Local},
        tex::Tex,
    };
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    let game_dir = std::env::var_os("XIV_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/azurice/LinuxGames/ffxiv/game"));
    let sqpack_dir = game_dir.join("sqpack");
    let pack = SqPack::new(Local::new(&sqpack_dir).await.expect("open local sqpack"))
        .with_max_read_bytes(Some(64 << 20));

    // Verify global grass color gradation texture decodes cleanly.
    let color_tex_bytes = pack
        .read(COLOR_MAP_PATH)
        .await
        .expect("read -grass_color.tex");
    let color_tex = Tex::parse(&color_tex_bytes).expect("parse -grass_color.tex");
    assert_eq!((color_tex.width(), color_tex.height()), (256, 256));

    // Collect all unique zone roots from TerritoryType.
    let sheet = pack
        .open_sheet("TerritoryType")
        .await
        .expect("open TerritoryType");
    let mut zone_roots = BTreeSet::new();
    let mut pages = sheet.pages(Language::None).expect("TerritoryType pages");
    while let Some(exd) = pages.next().await.expect("read TerritoryType page") {
        for row in exd.rows() {
            for col in 0..sheet.header().columns().len() {
                if let Ok(Value::String(s)) = row.field(col)
                    && let Ok(s) = std::str::from_utf8(s)
                    && let Some((zone_root, _)) = s.split_once("/level/")
                {
                    zone_roots.insert(format!("bg/{zone_root}"));
                }
            }
        }
    }

    let mut gzd_count = 0usize;
    let mut gzd_legacy_unsupported: BTreeMap<u32, usize> = BTreeMap::new();
    let mut gzd_versions: BTreeMap<u32, usize> = BTreeMap::new();
    let mut gzd_grid_sizes: BTreeSet<u8> = BTreeSet::new();
    let mut gzd_non_unit_v6 = 0usize;
    let mut total_bushes_declared = 0usize;
    let mut ggd_count = 0usize;
    let mut ggd_missing = 0usize;
    let mut ggd_versions: BTreeMap<u32, usize> = BTreeMap::new();
    let mut total_subchunks = 0usize;
    let mut total_grass_instances = 0usize;
    let mut total_bush_instances = 0usize;
    let mut max_atlas_index = 0u8;
    let mut non_default_nibbles = 0usize;

    for zone_root in &zone_roots {
        let gzd_path = zone_data_path(zone_root);
        let Ok(gzd_bytes) = pack.read(&gzd_path).await else {
            continue;
        };
        let gzd = match GrassZoneData::parse(&gzd_bytes) {
            Ok(g) => g,
            Err(icexiv_data::grass::Error::UnsupportedVersion(v)) => {
                *gzd_legacy_unsupported.entry(v).or_default() += 1;
                eprintln!(
                    "legacy unsupported GZD ({v:#010x}, {}B): {gzd_path}",
                    gzd_bytes.len()
                );
                continue;
            }
            Err(e) => panic!("GZD parse failed for {gzd_path}: {e}"),
        };
        gzd_count += 1;
        *gzd_versions.entry(gzd.version()).or_default() += 1;
        gzd_grid_sizes.insert(gzd.grid_size());
        if gzd.header_v6_floats() != [1.0, 1.0, 1.0] {
            gzd_non_unit_v6 += 1;
        }
        total_bushes_declared += gzd.bush_model_count();
        let grass_dir = grass_dir_from_zone_data(&gzd_path).expect("grass dir");

        // Validate that every High-tier grid cell parses cleanly (plus Medium & Low
        // for representative outdoor zones).
        let check_all_tiers = matches!(
            zone_root.as_str(),
            "bg/ffxiv/fst_f1/fld/f1f1"
                | "bg/ffxiv/fst_f1/twn/f1t2"
                | "bg/ffxiv/sea_s1/fld/s1f1"
                | "bg/ffxiv/wil_w1/fld/w1f1"
                | "bg/ex5/02_ykt_y6/fld/y6f1"
        );
        let tiers: &[GrassQuality] = if check_all_tiers {
            &GrassQuality::ALL
        } else {
            &[GrassQuality::High]
        };

        for &tier in tiers {
            for rec in gzd.grid_records(tier) {
                let ggd_path = rec
                    .path(grass_dir)
                    .unwrap_or_else(|| panic!("invalid grid key in {gzd_path}"));
                let Ok(ggd_bytes) = pack.read(&ggd_path).await else {
                    ggd_missing += 1;
                    continue;
                };
                let ggd = GrassGridData::parse(&ggd_bytes)
                    .unwrap_or_else(|e| panic!("GGD parse failed for {ggd_path}: {e}"));
                ggd_count += 1;
                *ggd_versions.entry(ggd.version()).or_default() += 1;
                if ggd.density_nibbles() != 0x0555 {
                    non_default_nibbles += 1;
                }
                total_subchunks += ggd.subchunk_count();
                for sub in ggd.subchunks() {
                    for layer in 0..3 {
                        for inst in sub.grass_instances(layer).unwrap() {
                            total_grass_instances += 1;
                            max_atlas_index = max_atlas_index.max(inst.atlas_index);
                            let wp = inst.world_position(ggd.center());
                            assert!(wp.iter().all(|v| v.is_finite()));
                        }
                    }
                    for bush in 0..32 {
                        for inst in sub.bush_instances(bush).unwrap() {
                            assert!(
                                bush < gzd.bush_model_count(),
                                "{ggd_path} references bush slot {bush} >= {}",
                                gzd.bush_model_count()
                            );
                            total_bush_instances += 1;
                            let wp = inst.world_position(ggd.center());
                            assert!(wp.iter().all(|v| v.is_finite()));
                        }
                    }
                }
            }
        }
    }

    eprintln!(
        "retail grass regression OK: gzd={gzd_count} legacy={gzd_legacy_unsupported:x?} versions={gzd_versions:x?} grid_sizes={gzd_grid_sizes:?} non_unit_v6={gzd_non_unit_v6} bushes_declared={total_bushes_declared} | ggd={ggd_count} missing={ggd_missing} ggd_versions={ggd_versions:x?} non_default_nibbles={non_default_nibbles} subchunks={total_subchunks} grass_inst={total_grass_instances} bush_inst={total_bush_instances} max_atlas={max_atlas_index}"
    );
    assert!(
        gzd_count >= 100,
        "expected >= 100 GZD files, got {gzd_count}"
    );
    assert!(
        ggd_count >= 10_000,
        "expected >= 10,000 GGD files, got {ggd_count}"
    );
    assert!(total_grass_instances > 1_000_000);
    assert!(total_bush_instances > 10_000);
}
