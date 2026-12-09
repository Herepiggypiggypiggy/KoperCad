use super::*;
use crate::catalog::Dimensions;

fn part(maker: &str, order: &str, dims: Option<[f64; 3]>) -> CatalogPart {
    CatalogPart {
        manufacturer: maker.into(),
        order_number: order.into(),
        description: format!("Contactor {order} coil 24 V DC"),
        dimensions: dims.map(|d| Dimensions {
            width_mm: d[0],
            height_mm: d[1],
            depth_mm: d[2],
        }),
        ..Default::default()
    }
}

/// The header and product lines of the real Schneider LC1D09 model,
/// reproduced by hand (the file itself stays out of the repository).
const SCHNEIDER_STEP: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('LC1D09-18-DC-3D_ASM','2000-01-01T00:00:00',('AUTHOR01'),(\n'Schneider-Electric'),'CREO PARAMETRIC BY PTC INC, 2019471',\n'CREO PARAMETRIC BY PTC INC, 2019471','');\nENDSEC;\nDATA;\n#26603=PRODUCT('LC1D09-18C-DC','LC1D09-18C-DC','NOT SPECIFIED',(#26602));\n#26605=PRODUCT_DEFINITION('design','',#26604,#26601);\n#54227=PRODUCT('LC1D09-18-DC-3D_ASM','LC1D09-18-DC-3D_ASM','NOT SPECIFIED',(\n#54226));\nENDSEC;\nEND-ISO-10303-21;\n";

fn schneider() -> CadIdentity {
    CadIdentity::read("MCADPP0003371_3D-simplified.stp", SCHNEIDER_STEP.as_bytes())
}

#[test]
fn an_order_number_after_other_words_in_the_file_name_is_found() {
    let p = part("Schneider Electric", "LC1D09BD", None);
    for named in [
        "abc_LC1D09BD.stp",
        "MCADPP0003371_3D_LC1D09BD.stp",
        "contactor-LC1D09BD v2.stp",
    ] {
        let id = CadIdentity::read(named, b"");
        let c = assess_part(&id, &p, None, &CadLinks::default());
        assert_eq!(c.verdict, Verdict::Verified, "{named}");
    }
    // Glued to other letters or digits it is another word, not the number.
    for other in ["XLC1D09BD.stp", "abcLC1D09BD.stp", "LC1D09BDX.stp"] {
        let id = CadIdentity::read(other, b"");
        let c = assess_part(&id, &p, None, &CadLinks::default());
        assert_ne!(c.verdict, Verdict::Verified, "{other}");
    }
}

#[test]
fn a_longer_word_that_starts_with_the_order_number_is_not_verified() {
    let p = part("Schneider Electric", "LC1D09", None);
    let verdict = |file: &str| {
        let id = CadIdentity::read(file, b"");
        assess_part(&id, &p, None, &CadLinks::default())
    };
    for glued in ["LC1D09BDX.stp", "LC1D09BD_rev2.stp"] {
        let c = verdict(glued);
        assert_eq!(c.verdict, Verdict::Likely, "{glued}");
        assert!(
            c.warnings.iter().any(|w| w.contains("goes on")),
            "{glued}: {:?}",
            c.warnings
        );
    }
    // Words after a separator are not part of the article number.
    for plain in ["LC1D09.stp", "LC1D09_rev2.stp", "LC1D09_step.stp"] {
        assert_eq!(verdict(plain).verdict, Verdict::Verified, "{plain}");
    }
}

fn catalog() -> Catalog {
    let mut c = Catalog::new();
    for (o, d) in [
        ("LC1D09BD", Some([45.0, 77.0, 86.0])),
        ("LC1D12BD", Some([45.0, 77.0, 86.0])),
        ("LC1D18BD", Some([45.0, 77.0, 86.0])),
        ("LC1D25BD", Some([45.0, 77.0, 86.0])),
        ("LC1F185BD", Some([120.0, 160.0, 140.0])),
    ] {
        c.upsert(part("Schneider Electric", o, d));
    }
    c.upsert(part("WAGO", "2002-1201", Some([5.2, 87.0, 36.0])));
    c
}

#[test]
fn the_step_gives_its_header_and_product_names_and_maker() {
    let id = schneider();
    let names: Vec<&str> = id.names.iter().map(|n| n.text.as_str()).collect();
    assert!(names.contains(&"LC1D09-18-DC-3D_ASM"), "{names:?}");
    assert!(names.contains(&"LC1D09-18C-DC"), "{names:?}");
    assert!(
        !names.iter().any(|n| n.contains("NOT SPECIFIED")),
        "{names:?}"
    );
    assert_eq!(id.maker.as_deref(), Some("Schneider-Electric"));
    assert_eq!(id.doc_id.as_deref(), Some("MCADPP0003371"));
}

#[test]
fn product_definition_is_not_mistaken_for_a_product() {
    let id = schneider();
    assert!(!id.names.iter().any(|n| n.text == "design"));
}

#[test]
fn a_family_range_covers_the_articles_inside_it_and_no_others() {
    let c = catalog();
    let ranked = rank(&schneider(), &c, &CadLinks::default(), 10);
    let labels: Vec<&str> = ranked.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Schneider Electric LC1D09BD",
            "Schneider Electric LC1D12BD",
            "Schneider Electric LC1D18BD"
        ]
    );
    assert!(ranked.iter().all(|c| c.verdict == Verdict::Likely));
    assert!(ranked[0].evidence[0].contains("LC1D09 to LC1D18"));
    // The description says DC, which the range's tail says too.
    assert!(ranked[0].evidence[0].contains("also says DC"));
}

#[test]
fn the_order_number_in_the_file_name_is_enough_and_a_longer_article_wins() {
    let mut c = catalog();
    c.upsert(part("Schneider Electric", "LC1D09", None));
    let id = CadIdentity::from_file_name("LC1D09BD.stp");
    let ranked = rank(&id, &c, &CadLinks::default(), 5);
    assert_eq!(ranked.len(), 1, "{ranked:?}");
    assert_eq!(ranked[0].label, "Schneider Electric LC1D09BD");
    assert_eq!(ranked[0].verdict, Verdict::Verified);
    // LC1D09 is a prefix of the named article, so it is not matched.
    let short = assess_part(
        &id,
        c.find("Schneider Electric", "LC1D09").unwrap(),
        Some(&c),
        &CadLinks::default(),
    );
    assert_eq!(short.verdict, Verdict::Unmatched);
    assert!(short.warnings[0].contains("LC1D09BD"));
}

#[test]
fn the_wago_zip_name_is_matched_by_the_digits_of_the_order_number() {
    let c = catalog();
    let id = CadIdentity::from_file_name("WAGO_20021201HI.zip");
    let ranked = rank(&id, &c, &CadLinks::default(), 5);
    assert_eq!(ranked[0].label, "WAGO 2002-1201");
    assert_eq!(ranked[0].verdict, Verdict::Verified);
    // Not inside a longer digit run.
    let id = CadIdentity::from_file_name("x120021201.zip");
    assert!(rank(&id, &c, &CadLinks::default(), 5).is_empty());
}

#[test]
fn a_download_set_follows_the_file_that_was_matched() {
    let c = catalog();
    let mut links = CadLinks::default();
    links.add(
        "MCADPP0003371",
        &PartKey::new("Schneider Electric", "LC1D09BD"),
    );
    let dxf = CadIdentity::from_file_name("MCADPP0003371_2D-front.dxf");
    let ranked = rank(&dxf, &c, &links, 5);
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].label, "Schneider Electric LC1D09BD");
    assert_eq!(ranked[0].verdict, Verdict::Likely);
    assert!(ranked[0].evidence[0].contains("MCADPP0003371"));
}

#[test]
fn a_file_the_makers_catalog_lists_for_a_part_is_likely_that_part_with_the_reason() {
    let c = catalog();
    let key = PartKey::new("Schneider Electric", "LC1D09BD");
    let mut links = CadLinks::default();
    links.add_listed("Drawing-0042.stp", &key);
    // The name is matched without case, and nothing in the name is the order number.
    let id = CadIdentity::from_file_name("DRAWING-0042.STP");
    let ranked = rank(&id, &c, &links, 5);
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].key, key);
    assert_eq!(ranked[0].verdict, Verdict::Likely);
    assert!(ranked[0].evidence[0].contains("catalog lists the file"));
    // Another file name is not tied to it.
    let other = CadIdentity::from_file_name("Drawing-0043.stp");
    assert!(rank(&other, &c, &links, 5).is_empty());
}

#[test]
fn a_listed_file_never_beats_the_order_number_in_the_file_name() {
    let c = catalog();
    let mut links = CadLinks::default();
    links.add_listed("LC1D09BD.stp", &PartKey::new("WAGO", "2002-1201"));
    let id = CadIdentity::from_file_name("LC1D09BD.stp");
    let ranked = rank(&id, &c, &links, 5);
    assert_eq!(ranked[0].label, "Schneider Electric LC1D09BD");
    assert_eq!(ranked[0].verdict, Verdict::Verified);
}

#[test]
fn files_of_a_listed_download_set_are_likely_the_part_but_with_less_weight() {
    let c = catalog();
    let key = PartKey::new("Schneider Electric", "LC1D09BD");
    let mut links = CadLinks::default();
    links.add_listed("MCADPP0003371_3D-simplified.stp", &key);
    let dxf = CadIdentity::from_file_name("MCADPP0003371_2D-front.dxf");
    let ranked = rank(&dxf, &c, &links, 5);
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].verdict, Verdict::Likely);
    assert_eq!(ranked[0].score, LISTED_SET);
    assert!(ranked[0].evidence[0].contains("MCADPP0003371"));
    let step = CadIdentity::from_file_name("MCADPP0003371_3D-simplified.stp");
    assert_eq!(rank(&step, &c, &links, 5)[0].score, LISTED_FILE);
}

#[test]
fn listed_files_are_saved_and_come_back_and_an_older_links_file_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let key = PartKey::new("Schneider Electric", "LC1D09BD");
    let listed = [crate::bmecat::ListedCadFile {
        key: key.clone(),
        file_name: "Drawing-0042.stp".into(),
        source: "https://example.invalid/Drawing-0042.stp".into(),
    }];
    CadLinks::remember_listed(dir.path(), &listed).unwrap();
    // Remembering twice, or from another catalog, keeps one row and what was there.
    CadLinks::remember_listed(dir.path(), &listed).unwrap();
    let mut hand = CadLinks::load(dir.path());
    hand.add("MCADPP0003371", &key);
    hand.save(dir.path()).unwrap();
    let back = CadLinks::load(dir.path());
    assert_eq!(
        back.listed_file("drawing-0042.STP"),
        std::slice::from_ref(&key)
    );
    assert_eq!(back.keys_for("MCADPP0003371"), std::slice::from_ref(&key));
    assert_eq!(back.listed_len(), 1);
    // A file written before listed files existed has no such field.
    let old = tempfile::tempdir().unwrap();
    std::fs::write(
        CadLinks::path_in(old.path()),
        r#"{"format":1,"links":[{"doc_id":"MCADPP0003371","manufacturer":"Schneider Electric","order_number":"LC1D09BD"}]}"#,
    )
    .unwrap();
    let loaded = CadLinks::load(old.path());
    assert_eq!(loaded.keys_for("MCADPP0003371").len(), 1);
    assert!(loaded.listed_file("x.stp").is_empty());
}

#[test]
fn a_batch_gives_the_nameless_drawing_the_candidates_of_its_step_file() {
    let c = catalog();
    let dxf = CadIdentity::from_file_name("MCADPP0003371_2D-front.dxf");
    let out = match_batch(vec![schneider(), dxf], &c, &CadLinks::default(), 5);
    assert_eq!(out[0].candidates.len(), 3);
    assert_eq!(out[1].candidates.len(), 3);
    assert!(out[1].candidates[0].evidence[0].contains("same download set"));
    assert!(out[1].candidates[0].evidence[0].contains("MCADPP0003371_3D-simplified.stp"));
}

#[test]
fn a_size_that_fits_is_evidence_and_a_size_that_does_not_asks_for_a_check() {
    let c = catalog();
    let p = c.find("Schneider Electric", "LC1D09BD").unwrap();
    let fits = schneider().with_size(SizeMeasure {
        size_mm: [44.8, 76.6, 94.6],
        exact: true,
    });
    // 94.6 against 86 is 10 %: simplified models carry terminals.
    let a = assess_part(&fits, p, Some(&c), &CadLinks::default());
    assert_eq!(a.verdict, Verdict::Likely);
    assert!(a.evidence.iter().any(|e| e.contains("size fits")), "{a:?}");
    let big = schneider().with_size(SizeMeasure {
        size_mm: [120.0, 160.0, 140.0],
        exact: true,
    });
    let a = assess_part(&big, p, Some(&c), &CadLinks::default());
    assert_eq!(a.verdict, Verdict::Check);
    assert!(a.warnings[0].contains("probably another part"));
}

#[test]
fn a_size_from_all_points_can_speak_against_a_part_but_never_for_it() {
    let c = catalog();
    let p = c.find("Schneider Electric", "LC1D09BD").unwrap();
    // 543 x 823 x 490 is what the all-points box gave for the real file:
    // far too large, so nothing can be concluded from it.
    let inflated = schneider().with_size(SizeMeasure {
        size_mm: [543.6, 823.4, 489.9],
        exact: false,
    });
    let a = assess_part(&inflated, p, Some(&c), &CadLinks::default());
    assert_eq!(a.verdict, Verdict::Likely);
    assert!(a.warnings.is_empty(), "{a:?}");
    assert!(a.notes[0].contains("not compared"), "{a:?}");
    // A box smaller than the part cannot hold a solid of that part.
    let small = schneider().with_size(SizeMeasure {
        size_mm: [10.0, 12.0, 15.0],
        exact: false,
    });
    assert_eq!(
        assess_part(&small, p, Some(&c), &CadLinks::default()).verdict,
        Verdict::Check
    );
}

#[test]
fn a_file_dropped_on_the_wrong_part_is_asked_about_and_the_right_part_is_suggested() {
    let c = catalog();
    let wrong = c.find("Schneider Electric", "LC1F185BD").unwrap();
    match decide_drop(&schneider(), wrong, &c, &CadLinks::default()) {
        DropDecision::Ask { reasons, better } => {
            assert!(reasons[0].contains("LC1D09-18-DC"), "{reasons:?}");
            assert_eq!(better.unwrap().label, "Schneider Electric LC1D09BD");
        }
        other => panic!("{other:?}"),
    }
    let right = c.find("Schneider Electric", "LC1D12BD").unwrap();
    assert!(matches!(
        decide_drop(&schneider(), right, &c, &CadLinks::default()),
        DropDecision::Import { .. }
    ));
}

#[test]
fn a_file_that_names_nothing_is_imported_but_said_to_be_unchecked() {
    let c = catalog();
    let p = c.find("WAGO", "2002-1201").unwrap();
    let id = CadIdentity::read("model.stp", b"ISO-10303-21;\nHEADER;\nFILE_NAME('Part1','',(''),(''),'','','');\nENDSEC;\nDATA;\n#1=PRODUCT('','NOT SPECIFIED','',(#2));\nENDSEC;\n");
    match decide_drop(&id, p, &c, &CadLinks::default()) {
        DropDecision::ImportUnchecked { why } => assert!(why.contains("not checked"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_zip_is_read_for_its_member_names_and_the_step_inside() {
    use std::io::Write;
    let mut buf = Vec::new();
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("data/LC1D12BD.stp", o).unwrap();
        z.write_all(SCHNEIDER_STEP.as_bytes()).unwrap();
        z.start_file("readme.txt", o).unwrap();
        z.write_all(b"hello").unwrap();
        z.finish().unwrap();
    }
    let id = CadIdentity::read("download.zip", &buf);
    assert!(
        id.names
            .iter()
            .any(|n| n.text == "LC1D12BD" && n.from == NameFrom::ZipMember)
    );
    assert!(id.names.iter().any(|n| n.text == "LC1D09-18-DC-3D_ASM"));
    let ranked = rank(&id, &catalog(), &CadLinks::default(), 5);
    assert_eq!(ranked[0].label, "Schneider Electric LC1D12BD");
    assert_eq!(ranked[0].verdict, Verdict::Verified);
}

#[test]
fn a_dxf_comment_gives_the_download_set_id() {
    let dxf = "999\nDXF file: C:\\Users\\x\\Dev\\MCADPP0003371_3D-CAD\\drw0001_4.dxf\n999\nPro/ENGINEER 2019471 by Parametric Technology Corporation\n  0\nSECTION\n";
    let id = CadIdentity::read("drawing.dxf", dxf.as_bytes());
    assert_eq!(id.doc_id.as_deref(), Some("MCADPP0003371"));
}

#[test]
fn links_are_saved_beside_the_library_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut l = CadLinks::default();
    l.add(
        "mcadpp0003371",
        &PartKey::new("Schneider Electric", "LC1D09BD"),
    );
    l.save(dir.path()).unwrap();
    let back = CadLinks::load(dir.path());
    assert_eq!(back, l);
    assert_eq!(back.keys_for("MCADPP0003371").len(), 1);
    // A damaged file is no links, not an error.
    std::fs::write(CadLinks::path_in(dir.path()), "{ nope").unwrap();
    assert!(CadLinks::load(dir.path()).is_empty());
}

#[test]
fn family_parsing_rejects_things_that_are_not_ranges() {
    for t in [
        "RJ45-8",
        "M12-12",
        "LC1D09-DC",
        "3RT2016-1BB41",
        "A-B",
        "X1-5",
    ] {
        assert_eq!(family_of(t), None, "{t}");
    }
    let f = family_of("LC1D09-18C-DC").unwrap();
    assert_eq!((f.lo, f.hi, f.width), (9, 18, 2));
    assert_eq!(f.rest, ["C", "DC"]);
    assert!(f.covers("lc1d12bd") && !f.covers("lc1d25bd") && !f.covers("lc1d9bd"));
}

/// A maker catalog of tens of thousands of parts, and a family file that
/// ties the file to hundreds of them: matching must not read the whole
/// catalog again for each candidate.
#[test]
fn a_family_file_against_a_large_catalog_is_matched_in_reasonable_time() {
    let mut c = Catalog::new();
    let mut n = 0;
    for nn in 9..100 {
        for k in 0..220 {
            c.upsert(part(
                "Schneider Electric",
                &format!("LC1D{nn:02}BD{k}"),
                Some([45.0, 77.0, 86.0]),
            ));
            n += 1;
        }
    }
    assert!(n >= 20_000);
    // The file names the family and, for one of its members, the number.
    let id = schneider();
    // Best of three: the guard is against an algorithm that got slower, not against a loaded
    // CI machine that stalls one run (a noisy neighbour made a single run take 4 s on Windows).
    let mut took = std::time::Duration::MAX;
    let mut out = Vec::new();
    for _ in 0..3 {
        let t = std::time::Instant::now();
        out = rank(&id, &c, &CadLinks::default(), 10_000);
        took = took.min(t.elapsed());
        if took.as_secs_f64() < 3.0 {
            break;
        }
    }
    eprintln!("{} parts, {} candidates in {took:?}", c.len(), out.len());
    assert!(out.len() >= 2000, "{}", out.len());
    assert!(took.as_secs_f64() < 3.0, "{took:?}");

    // The exact order number is still told apart from a shorter one.
    let exact = CadIdentity::from_file_name("LC1D09BD5.stp");
    let t = std::time::Instant::now();
    let top = rank(&exact, &c, &CadLinks::default(), 3);
    assert!(t.elapsed().as_secs_f64() < 3.0, "{:?}", t.elapsed());
    assert_eq!(top[0].label, "Schneider Electric LC1D09BD5");
}

/// Many files dropped together against a large catalog: the catalog is
/// read once for the batch, not once per file.
#[test]
fn many_files_against_a_large_catalog_are_matched_in_reasonable_time() {
    // 50 product lines of 91 sizes with 5 variants each: a family file
    // (`LC1D09-18`) ties to the 50 parts of its own line only.
    let mut c = Catalog::new();
    let lines: Vec<String> = std::iter::once("LC1D".to_owned())
        .chain((0..49).map(|s| format!("LK{s:02}D")))
        .collect();
    for line in &lines {
        for nn in 9..100 {
            for k in 0..5 {
                c.upsert(part(
                    "Schneider Electric",
                    &format!("{line}{nn:02}BD{k}"),
                    Some([45.0, 77.0, 86.0]),
                ));
            }
        }
    }
    let mut ids = Vec::new();
    for i in 0..300 {
        ids.push(match i % 3 {
            0 => CadIdentity::from_file_name(&format!("LC1D{:02}BD{}.stp", 9 + i % 90, i % 5)),
            1 => schneider(),
            _ => CadIdentity::from_file_name(&format!("MCADPP{i:07}_3D-simplified.stp")),
        });
    }
    let t = std::time::Instant::now();
    let out = match_batch(ids, &c, &CadLinks::default(), 20);
    let took = t.elapsed();
    eprintln!("300 files against {} parts in {took:?}", c.len());
    assert!(c.len() > 20_000);
    assert_eq!(out.len(), 300);
    assert!(took.as_secs_f64() < 6.0, "{took:?}");
    assert_eq!(out[0].candidates[0].verdict, Verdict::Verified);
    assert_eq!(out[1].candidates.len(), 20, "the family's first twenty");
    assert!(
        out[2].candidates.is_empty(),
        "a bare document id names nothing"
    );
}

/// The lookup by codes finds every part the full judgement would tie to
/// the file: same answer as testing every part.
#[test]
fn the_indexed_match_equals_testing_every_part() {
    let mut c = catalog();
    let mut typed = part("Schneider Electric", "LC1D32BD", None);
    typed.type_number = "TYPE-D32".into();
    c.upsert(typed);
    c.upsert(part("Schneider Electric", "LC1D09", None));
    c.upsert(part("Schneider Electric", "LC1D09BD7", None));
    let mut links = CadLinks::default();
    links.add("MCADQQ0000001", &c.find("WAGO", "2002-1201").unwrap().key());
    links.add_listed("Listed-77.stp", &c.find("WAGO", "2002-1201").unwrap().key());
    links.add_listed(
        "MCADLL0000009_3D.stp",
        &c.find("WAGO", "2002-1201").unwrap().key(),
    );
    let ids = [
        schneider(),
        CadIdentity::from_file_name("LC1D18BD_3D.stp"),
        CadIdentity::from_file_name("LC1D09BD7.stp"),
        CadIdentity::from_file_name("TYPE-D32.stp"),
        CadIdentity::from_file_name("2002-1201.stp"),
        CadIdentity::from_file_name("MCADQQ0000001_2D-front.dxf"),
        CadIdentity::from_file_name("LISTED-77.stp"),
        CadIdentity::from_file_name("MCADLL0000009_2D.dxf"),
        CadIdentity::from_file_name("holiday.stp"),
    ];
    for id in &ids {
        let mut brute: Vec<Candidate> = c
            .parts()
            .iter()
            .map(|p| assess_part(id, p, Some(&c), &links))
            .filter(|x| x.score > 0)
            .collect();
        brute.sort_by(|a, b| {
            b.verdict
                .cmp(&a.verdict)
                .then(b.score.cmp(&a.score))
                .then(a.label.cmp(&b.label))
        });
        assert_eq!(rank(id, &c, &links, 100), brute, "{}", id.file_name);
    }
}

#[test]
fn a_links_file_with_garbage_or_empty_rows_links_nothing_wrong() {
    let dir = std::env::temp_dir().join(format!("kopercad-links-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = CadLinks::path_in(&dir);
    std::fs::write(&path, "{ not json").unwrap();
    assert!(CadLinks::load(&dir).is_empty());
    std::fs::write(
        &path,
        r#"{"format":1,"links":[
          {"doc_id":"","manufacturer":"X","order_number":"A-1"},
          {"doc_id":"MCAD1","manufacturer":" ","order_number":"A-1"},
          {"doc_id":"MCAD1","manufacturer":"X","order_number":""},
          {"doc_id":"MCAD2","manufacturer":"X","order_number":"A-2"}]}"#,
    )
    .unwrap();
    let links = CadLinks::load(&dir);
    assert!(links.keys_for("MCAD1").is_empty());
    assert_eq!(links.keys_for("mcad2").len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
