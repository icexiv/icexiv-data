#[cfg(all(feature = "local", not(target_arch = "wasm32")))]
#[test]
#[ignore = "requires local FFXIV Win32 SqPack installation"]
fn retail_sqpack_gmp_est_pcb_regression() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime")
        .block_on(retail_sqpack_gmp_est_pcb_regression_async());
}

#[cfg(all(feature = "local", not(target_arch = "wasm32")))]
async fn retail_sqpack_gmp_est_pcb_regression_async() {
    use icexiv_data::{
        est::{Est, EstKind},
        excel::{Excel, Language, Value},
        gmp::{self, Gmp},
        pcb::{Directory, PcbMesh, PrimitiveWidth, block_path_from_list, list_path},
        phyb::Phyb,
        sqpack::{SqPack, local::Local},
    };
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    let game_dir = std::env::var_os("XIV_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/azurice/LinuxGames/ffxiv/game"));
    let sqpack_dir = game_dir.join("sqpack");
    let pack = SqPack::new(Local::new(&sqpack_dir).await.expect("open local sqpack"))
        .with_max_read_bytes(Some(64 << 20));

    // 1. Validate gimmickparameter.gmp
    let gmp_bytes = pack
        .read(gmp::PATH)
        .await
        .expect("read gimmickparameter.gmp");
    let gmp = Gmp::parse(&gmp_bytes).expect("parse gimmickparameter.gmp");
    let total_slots = gmp.entries().count();
    let enabled_slots = gmp.entries().filter(|(_, g)| g.enabled()).count();
    let smooth_slots = gmp
        .entries()
        .filter(|(_, g)| g.enabled() && g.smooth())
        .count();
    assert!(total_slots >= 2000 && enabled_slots >= 200 && smooth_slots >= 100);
    // Spot-check known retail sets.
    let s2 = gmp.entry(2).expect("set 2");
    assert!(s2.enabled() && s2.smooth());
    assert_eq!(s2.degrees(), [90, 75, 75]);
    assert_eq!(s2.scalar(false), 1.0);
    assert_eq!(s2.scalar(true), 1.0);
    let s110 = gmp.entry(110).expect("set 110");
    assert!(s110.enabled() && s110.smooth());
    assert_eq!(s110.degrees(), [0, 0, 0]);
    assert_eq!(s110.scalar(false), 1.0);
    assert_eq!(s110.scalar(true), 0.3);
    assert_eq!(gmp.entry(30).expect("set 30").degrees(), [380, 0, 0]);
    assert_eq!(gmp.lookup(0), gmp.entry(1));

    // 2. Validate all 4 EST extra skeleton tables, verify referenced SKLBs, and collect sibling PHYB paths.
    let mut est_counts = BTreeMap::new();
    let mut sklb_checked = 0usize;
    let mut phyb_candidates = BTreeSet::new();
    for race in [
        101u16, 201, 301, 401, 501, 601, 701, 801, 901, 1001, 1101, 1201, 1301, 1401, 1501, 1601,
        1701, 1801,
    ] {
        phyb_candidates.insert(format!(
            "chara/human/c{race:04}/skeleton/base/b0001/phy_c{race:04}b0001.phyb"
        ));
    }
    for kind in EstKind::ALL {
        let path = kind.table_path();
        let bytes = pack
            .read(path)
            .await
            .unwrap_or_else(|e| panic!("read {path}: {e}"));
        let est = Est::parse(&bytes).unwrap_or_else(|e| panic!("parse {path}: {e}"));
        assert!(!est.is_empty(), "{path} unexpectedly empty");
        for entry in est.entries() {
            assert_eq!(
                est.lookup_raw(entry.race, entry.set),
                Some(entry.skeleton_id)
            );
            if entry.skeleton_id != 0 {
                let slot = kind.slot_name();
                let prefix = kind.prefix_char();
                phyb_candidates.insert(format!(
                    "chara/human/c{:04}/skeleton/{slot}/{prefix}{:04}/phy_c{:04}{prefix}{:04}.phyb",
                    entry.race, entry.skeleton_id, entry.race, entry.skeleton_id
                ));
            }
        }
        // Check that non-zero entries resolve to real .sklb resources in SqPack.
        let mut found_for_kind = 0usize;
        for entry in est.entries().filter(|e| e.skeleton_id != 0).take(50) {
            let sklb_path = kind.skeleton_path(entry.race, entry.skeleton_id);
            if let Ok(sklb) = pack.read(&sklb_path).await {
                assert!(sklb.len() >= 16);
                found_for_kind += 1;
                sklb_checked += 1;
            }
        }
        assert!(found_for_kind > 0, "no real .sklb resolved from {path}");
        est_counts.insert(kind.slot_name(), est.len());
    }
    assert!(sklb_checked >= 20);

    // 2b. Validate all existing character PHYB physics files across base + EST skeletons.
    let mut phyb_parsed = 0usize;
    let mut phyb_colliders = 0usize;
    let mut phyb_simulators = 0usize;
    let mut phyb_chains = 0usize;
    for path in &phyb_candidates {
        let Ok(bytes) = pack.read(path).await else {
            continue;
        };
        let phyb =
            Phyb::parse(&bytes).unwrap_or_else(|e| panic!("PHYB parse failed for {path}: {e}"));
        phyb_parsed += 1;
        phyb_colliders += phyb.colliders.len();
        phyb_simulators += phyb.simulators.len();
        phyb_chains += phyb
            .simulators
            .iter()
            .map(|s| s.chains.len())
            .sum::<usize>();
    }
    assert!(
        phyb_parsed >= 500,
        "expected >= 500 retail PHYB files, got {phyb_parsed}"
    );

    // 3. Validate all TerritoryType collision/list.pcb directories and all trXXXX.pcb blocks.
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

    let mut list_count = 0usize;
    let mut block_count = 0usize;
    let mut missing_blocks = 0usize;
    let mut pcb_versions: BTreeMap<u32, usize> = BTreeMap::new();
    let mut pcb_widths: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut total_nodes = 0usize;
    let mut total_triangles = 0usize;
    let mut stale_v1_headers = 0usize;

    for zone_root in &zone_roots {
        let lp = list_path(zone_root);
        let Ok(list_bytes) = pack.read(&lp).await else {
            continue;
        };
        let dir = Directory::parse(&list_bytes)
            .unwrap_or_else(|e| panic!("list.pcb parse failed for {lp}: {e}"));
        list_count += 1;
        for entry in dir.entries() {
            let bp = block_path_from_list(&lp, entry.id).expect("tr path");
            let Ok(pcb_bytes) = pack.read(&bp).await else {
                missing_blocks += 1;
                continue;
            };
            let mesh = PcbMesh::parse(&pcb_bytes)
                .unwrap_or_else(|e| panic!("PCB parse failed for {bp}: {e}"));
            block_count += 1;
            *pcb_versions.entry(mesh.version).or_default() += 1;
            let width_tag = match mesh.primitive_width {
                PrimitiveWidth::Compact6 => "6B",
                PrimitiveWidth::Wide12 => "12B",
            };
            *pcb_widths.entry(width_tag).or_default() += 1;
            total_nodes += mesh.nodes.len();
            let tris = mesh.triangle_count();
            total_triangles += tris;
            if mesh.version == 1 && tris != mesh.header_primitive_count as usize {
                stale_v1_headers += 1;
            }
            // Verify root bounds exist when nodes non-empty.
            assert!(mesh.bounds().is_some());
        }
    }

    eprintln!(
        "retail GMP/EST/PHYB/PCB regression OK: gmp(slots={total_slots}, enabled={enabled_slots}, smooth={smooth_slots}) | est={est_counts:?} (sklb_checked={sklb_checked}) | phyb(files={phyb_parsed}, colliders={phyb_colliders}, simulators={phyb_simulators}, chains={phyb_chains}) | pcb(lists={list_count}, blocks={block_count}, missing={missing_blocks}, versions={pcb_versions:?}, widths={pcb_widths:?}, nodes={total_nodes}, triangles={total_triangles}, stale_v1={stale_v1_headers})"
    );
    assert!(
        list_count >= 400,
        "expected >= 400 list.pcb files, got {list_count}"
    );
    assert!(
        block_count >= 50_000,
        "expected >= 50,000 trXXXX.pcb files, got {block_count}"
    );
    assert!(total_triangles > 10_000_000);
}
