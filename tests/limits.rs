//! Every limit on both sides. The numbers here were written from the ordinance, not from the table.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{BOTH, RESULT, complete, found, judge, open, result};
use xwasser::Verdict::{ByLaboratory, Exceeded, NoLimit, NotChecked, Within};
use xwasser::{Check, Finding, Severity, check};

const TODAY: &str = "2026-06-15";
const COLD: &str = "1080";
const NETWORK: &str = "1000";
const TAP: &str = "1010";
const WORKS: &str = "1050";
const BOTTLES: &str = "1020";
const MG: &str = "1310";

/// Parameter, unit, the last value that is allowed, the first that is not.
#[rustfmt::skip]
const FIXED: &[(&str, &str, &str, &str)] = &[
    // Anlage 2 Teil I
    ("99000", MG, "0.00010", "0.00011"), // Acrylamid
    ("21007", MG, "0.0010", "0.0011"), // Benzol
    ("16001", MG, "1.0", "1.1"), // Bor
    ("12027", MG, "0.010", "0.011"), // Bromat
    ("12002", MG, "0.050", "0.051"), // Cyanid
    ("25005", MG, "0.0030", "0.0031"), // 1,2-Dichlorethan
    ("12025", MG, "1.5", "1.6"), // Fluorid
    ("12005", MG, "50", "50.1"), // Nitrat
    ("12007", "9020", "1", "1.01"), // Nitrat/50 + Nitrit/3
    ("30007", MG, "0.000030", "0.000031"), // Aldrin
    ("30009", MG, "0.000030", "0.000031"), // Dieldrin
    ("30006", MG, "0.000030", "0.000031"), // Heptachlor
    ("30016", MG, "0.000030", "0.000031"), // Heptachlorepoxid
    ("30003", MG, "0.00050", "0.00051"), // Pestizide gesamt
    ("15029", MG, "0.0010", "0.0011"), // Quecksilber
    ("15053", MG, "0.010", "0.011"), // Selen
    ("25017", MG, "0.010", "0.011"), // Tetra- und Trichlorethen
    ("15055", MG, "0.010", "0.011"), // Uran
    // Anlage 2 Teil II
    ("15018", MG, "0.0050", "0.0051"), // Antimon
    ("22016", MG, "0.000010", "0.000011"), // Benzo(a)pyren
    ("15028", MG, "0.0030", "0.0031"), // Cadmium
    ("53001", MG, "0.20", "0.21"), // Chlorit
    ("64000", MG, "0.00010", "0.00011"), // Epichlorhydrin
    ("15025", MG, "2.0", "2.1"), // Kupfer
    ("15038", MG, "0.020", "0.021"), // Nickel
    ("12006", MG, "0.50", "0.51"), // Nitrit
    ("22001", MG, "0.00010", "0.00011"), // PAK
    ("25000", MG, "0.00050", "0.00051"), // Vinylchlorid
    // Anlage 3 Teil I
    ("15011", MG, "0.200", "0.201"), // Aluminium
    ("99009", MG, "0.50", "0.51"), // Ammonium
    ("12029", MG, "250", "251"), // Chlorid
    ("15035", MG, "0.200", "0.201"), // Eisen
    ("11015", "1420", "2790", "2791"), // Leitfähigkeit
    ("11004", "1030", "0.5", "0.6"), // Färbung
    ("15031", MG, "0.050", "0.051"), // Mangan
    ("15001", MG, "200", "201"), // Natrium
    ("99060", "1330", "5.0", "5.1"), // Oxidierbarkeit
    ("12022", MG, "250", "251"), // Sulfat
    ("11008", "9020", "9.5", "9.6"), // pH-Wert, oben
    ("11008", "9020", "6.5", "6.4"), // pH-Wert, unten
    // Anlage 1 Teil I, Anlage 3
    ("80001", "1160", "0", "1"), // E. coli
    ("80002", "1160", "0", "1"), // Enterokokken
    ("80000", "1160", "0", "1"), // Coliforme
    ("80013", "1160", "0", "1"), // Clostridium perfringens
    ("80046", "1180", "100", "101"), // Koloniezahl bei 36 °C
    ("80048", "1160", "99", "100"), // Legionellen: 100 ist schon erreicht
];

#[test]
fn both_sides_of_each_limit() {
    for (parameter, unit, last, first) in FIXED {
        let good = judge(TODAY, COLD, TAP, result(1, parameter, "", last, unit));
        assert_eq!(good.verdict, Within, "{parameter} {last}: {good:?}");
        let bad = judge(TODAY, COLD, TAP, result(1, parameter, "", first, unit));
        assert_eq!(bad.verdict, Exceeded, "{parameter} {first}: {bad:?}");
        assert!(bad.limit.is_some() && bad.source.is_some() && bad.name.is_some(), "{bad:?}");
    }
}

/// The last value that is allowed and the first that is not.
type Sides = (&'static str, &'static str);

/// Parameter, the day before the change and its day, the sides before and after it.
#[rustfmt::skip]
const DATED: &[(&str, &str, &str, Option<Sides>, Sides)] = &[
    ("15015", "2028-01-11", "2028-01-12", Some(("0.010", "0.011")), ("0.0050", "0.0051")), // Blei
    ("15020", "2030-01-11", "2030-01-12", Some(("0.025", "0.026")), ("0.0050", "0.0051")), // Chrom
    ("15017", "2036-01-11", "2036-01-12", None, ("0.0040", "0.0041")), // Arsen
    ("70000", "2026-01-11", "2026-01-12", None, ("0.0010", "0.0011")), // Microcystin-LR
    ("33001", "2026-01-11", "2026-01-12", None, ("0.00010", "0.00011")), // PFAS-20
    ("33000", "2028-01-11", "2028-01-12", None, ("0.000020", "0.000021")), // PFAS-4
    ("64002", "2024-01-11", "2024-01-12", None, ("0.0025", "0.0026")), // Bisphenol A
    ("51000", "2026-01-11", "2026-01-12", None, ("0.060", "0.061")), // HAA-5
];

#[test]
fn each_date_of_change() {
    let on = |day: &str, parameter: &str, value: &str| {
        judge(day, COLD, TAP, result(1, parameter, "", value, MG)).verdict
    };
    for (parameter, before, after, old, (last, first)) in DATED {
        assert_eq!(on(after, parameter, last), Within, "{parameter}");
        assert_eq!(on(after, parameter, first), Exceeded, "{parameter}");
        match old {
            Some((last, first)) => {
                assert_eq!(on(before, parameter, last), Within, "{parameter}");
                assert_eq!(on(before, parameter, first), Exceeded, "{parameter}");
            }
            None if *parameter == "15017" => {}
            None => assert_eq!(on(before, parameter, "1000"), NoLimit, "{parameter}"),
        }
    }
    // Arsenic: the report cannot say when the plant started, so between the two limits it is open.
    assert_eq!(on("2028-01-11", "15017", "0.010"), Within);
    assert_eq!(on("2028-01-11", "15017", "0.011"), Exceeded);
    assert_eq!(on("2028-01-12", "15017", "0.0040"), Within);
    assert_eq!(on("2028-01-12", "15017", "0.0050"), NotChecked);
    assert_eq!(on("2036-01-11", "15017", "0.011"), Exceeded);
}

#[test]
fn the_day_is_that_in_germany() {
    let at = |time: &str, value: &str| {
        let mut report = complete(BOTH[1]);
        report.set("probe[1]/zeitpunktProbennahme", time).unwrap();
        report.set(RESULT, result(1, "15015", "", value, MG)).unwrap();
        check(&report).results[0].verdict
    };
    assert_eq!(at("2028-01-11T22:59:59Z", "0.008"), Within);
    assert_eq!(at("2028-01-11T23:00:00Z", "0.008"), Exceeded, "midnight in Germany");
    assert_eq!(at("2028-01-12T00:30:00", "0.008"), Exceeded);
}

#[test]
fn limits_that_depend_on_facts_outside_the_report() {
    let of =
        |parameter: &str, value: &str| judge(TODAY, COLD, TAP, result(1, parameter, "", value, MG)).verdict;
    // Chlorate 0.070, for a time 0.20, in danger 0.70; calcite 5 or 10.
    for (parameter, sure, open, over) in [("53000", "0.070", "0.071", "0.71"), ("11013", "5", "5.1", "")] {
        assert_eq!(of(parameter, sure), Within, "{parameter}");
        assert_eq!(of(parameter, open), NotChecked, "{parameter}");
        if !over.is_empty() {
            assert_eq!(of(parameter, over), Exceeded, "{parameter}");
        }
    }
    // THM up to 0.10 needs a permission, which like all of them is not in the report.
    assert_eq!((of("52007", "0.050"), of("52007", "0.051")), (Within, Exceeded));
    assert_eq!(of("11013", "50"), NotChecked, "a pH of 7.7 is enough");
    assert_eq!(of("11013", "-12"), Within, "water that sets calcite free");
}

#[test]
fn the_sampling_point_decides() {
    let at = |place: &str, parameter: &str, value: &str, unit: &str| {
        judge(TODAY, COLD, place, result(1, parameter, "", value, unit)).verdict
    };
    // Nitrite leaving the waterworks: 0.10.
    assert_eq!(at(WORKS, "12006", "0.10", MG), Within);
    assert_eq!(at(WORKS, "12006", "0.11", MG), Exceeded);
    // Turbidity is only decided at the waterworks.
    assert_eq!(at(WORKS, "11028", "1.0", "1220"), Within);
    assert_eq!(at(WORKS, "11028", "1.1", "1220"), Exceeded);
    assert_eq!(at(TAP, "11028", "1.0", "1220"), Within);
    assert_eq!(at(TAP, "11028", "1.1", "1220"), NotChecked);
    // Bottled water: 0 in 250 ml.
    for parameter in ["80003", "80004", "80005", "80006"] {
        assert_eq!(at(BOTTLES, parameter, "0", "1170"), Within, "{parameter}");
        assert_eq!(at(BOTTLES, parameter, "1", "1170"), Exceeded, "{parameter}");
    }
    assert_eq!(at(BOTTLES, "80001", "0", "1160"), NotChecked, "100 ml do not prove 250 ml");
    assert_eq!(at(BOTTLES, "80001", "1", "1160"), Exceeded, "one in 100 ml is one in 250 ml");
    assert_eq!(at(TAP, "80003", "0", "1170"), Within, "250 ml prove 100 ml");
    assert_eq!(at(TAP, "80003", "1", "1170"), NotChecked, "it can be in the other 150 ml");
    assert_eq!(at(TAP, "80006", "0", "1170"), NoLimit, "Pseudomonas: only bottled water");
    assert_eq!(at(BOTTLES, "80011", "100", "1180"), Within);
    assert_eq!(at(BOTTLES, "80011", "101", "1180"), Exceeded);
    assert_eq!(at(BOTTLES, "80012", "20", "1180"), Within);
    assert_eq!(at(BOTTLES, "80012", "21", "1180"), Exceeded);
    assert_eq!(at(BOTTLES, "80046", "21", "1180"), Exceeded);
    assert_eq!(at(TAP, "80011", "5", "1180"), ByLaboratory, "a requirement in words");
}

/// § 41 Abs. 3: before the taps, only up to a reference value the limit at the taps counts as kept.
#[test]
fn reference_values_before_the_taps() {
    let at = |place: &str, parameter: &str, value: &str| {
        judge(TODAY, COLD, place, result(1, parameter, "", value, MG)).verdict
    };
    for (parameter, last, first, over) in [
        ("53000", "0.020", "0.021", "0.71"),
        ("53001", "0.060", "0.061", "0.21"),
        ("51000", "0.010", "0.011", "0.061"),
        ("52007", "0.010", "0.011", "0.051"),
    ] {
        for place in [NETWORK, WORKS] {
            assert_eq!(at(place, parameter, last), Within, "{parameter} {place}");
            assert_eq!(at(place, parameter, first), NotChecked, "{parameter} {place}");
            assert_eq!(at(place, parameter, over), Exceeded, "{parameter} {place}");
        }
        // At the building the limit itself counts.
        for place in [TAP, "1060"] {
            assert_eq!(at(place, parameter, first), Within, "{parameter}");
        }
    }
}

#[test]
fn colony_count_at_22_degrees() {
    let at = |place: &str, value: &str, plant: Option<&str>| {
        let mut report = complete(BOTH[1]);
        report.set("probennahmestelle[1]/kategorieProbennahmestelle", place).unwrap();
        report.set(RESULT, result(1, "80045", "", value, "1180")).unwrap();
        if let Some(kind) = plant {
            let plant = common::rec(&[("@id", "T1"), ("artAnlage", kind), ("nameDerAnlage", "Testanlage")]);
            report.add("anlageNachTrinkwV", plant).unwrap();
        }
        check(&report).results[0].verdict
    };
    assert_eq!(at(TAP, "100", Some("1010")), Within);
    assert_eq!(at(TAP, "101", Some("1010")), Exceeded);
    assert_eq!(at(TAP, "101", Some("1030")), NotChecked, "own supply: 1000 can apply");
    assert_eq!(at(TAP, "101", None), NotChecked, "no plant is named");
    assert_eq!(at(TAP, "1001", None), Exceeded);
    assert_eq!(at(WORKS, "20", Some("1010")), Within);
    assert_eq!(at(WORKS, "21", Some("1010")), NotChecked, "20 is for disinfected water");
}

#[test]
fn somatic_coliphages_in_raw_water() {
    let of =
        |medium: &str, value: &str| judge(TODAY, medium, TAP, result(1, "80021", "", value, "1230")).verdict;
    assert_eq!(of("1060", "50"), Within);
    assert_eq!(of("1060", "51"), Exceeded);
    assert_eq!(of(COLD, "51"), NoLimit);
    assert_eq!(of("1040", "51"), NotChecked, "before the treatment or not?");
    assert_eq!(of("1040", "50"), Within, "fine in either case");
}

#[test]
fn values_below_and_above_a_bound() {
    let lead = |sign: &str, value: &str| judge(TODAY, COLD, TAP, result(1, "15015", sign, value, MG));
    for sign in ["1010", "1020", "1045"] {
        assert_eq!(lead(sign, "0.010").verdict, Within, "{sign}");
        assert_eq!(lead(sign, "0.011").verdict, NotChecked, "{sign}");
        assert_eq!(lead(sign, "").verdict, NotChecked, "{sign}");
        assert_eq!(lead(sign, "0").verdict, NotChecked, "{sign}: below 0 is nothing");
    }
    for sign in ["1040", "1046"] {
        assert_eq!(lead(sign, "0.010").verdict, Exceeded, "{sign}");
        assert_eq!(lead(sign, "0.009").verdict, NotChecked, "{sign}");
    }
    for sign in ["1030", "1050", "1060", "1070", "9999"] {
        assert_eq!(lead(sign, "0.001").verdict, NotChecked, "{sign}");
    }
    let below = lead("1010", "0.010");
    assert_eq!(below.measured.as_deref(), Some("< 0,010 mg/l"));
    let raw = [&below.value, &below.qualifier, &below.unit, &below.taken_at].map(Option::as_deref);
    assert_eq!(raw, [Some("0.010"), Some("1010"), Some("1310"), Some("2026-06-15T08:00:00+01:00")]);
    assert_eq!(lead("1010", "0.010").limit.as_deref(), Some("höchstens 0,010 mg/l"));
}

#[test]
fn the_limit_of_quantification() {
    let mut report = complete(BOTH[1]);
    let mut verdict = |sign: &str, value: Option<&str>, quantification: &str| {
        report.set(RESULT, result(1, "15015", sign, value.unwrap_or(""), MG)).unwrap();
        report.set("probe[1]/analyseergebnisParameter[1]/bestimmungsgrenzeLoQ", quantification).unwrap();
        check(&report).results[0].verdict
    };
    assert_eq!(verdict("1010", None, "0.002"), Within);
    assert_eq!(verdict("1050", None, "0.002"), Within);
    assert_eq!(verdict("1050", None, "0.02"), NotChecked);
    // Two different limits of quantification: the larger one counts.
    assert_eq!(verdict("1010", Some("0.002"), "0.02"), NotChecked);
    assert_eq!(verdict("1010", Some("0.02"), "0.002"), NotChecked);
}

#[test]
fn counts_are_whole() {
    let coli =
        |sign: &str, value: &str| judge(TODAY, COLD, TAP, result(1, "80001", sign, value, "1160")).verdict;
    assert_eq!(coli("1010", "1"), Within, "fewer than one is none");
    assert_eq!(coli("1010", "2"), NotChecked);
    assert_eq!(coli("1040", "0"), Exceeded);
    let legionella = |parameter: &str, sign: &str, value: &str, unit: &str| {
        judge(TODAY, "1090", TAP, result(1, parameter, sign, value, unit)).verdict
    };
    assert_eq!(legionella("80048", "1010", "100", "1160"), Within);
    assert_eq!(legionella("80050", "", "1", "1180"), Exceeded, "1 in 1 ml is 100 in 100 ml");
    assert_eq!(legionella("80050", "", "0", "1180"), NotChecked, "1 ml proves nothing");
    assert_eq!(legionella("80049", "", "999", "1181"), Within);
    assert_eq!(legionella("80049", "", "1000", "1181"), Exceeded);
}

/// Parameters that sound like one with a limit.
#[test]
fn look_alikes_are_not_judged() {
    for (parameter, unit) in [
        ("99007", MG),
        ("99008", MG),
        ("99010", MG),
        ("15021", MG),
        ("11016", "1420"),
        ("22000", MG),
        ("25015", MG),
    ] {
        let judgement = judge(TODAY, COLD, TAP, result(1, parameter, "", "0.0000001", unit));
        assert_eq!(judgement.verdict, NotChecked, "{parameter}");
        assert!(judgement.reason.is_some());
    }
}

#[test]
fn a_missing_fact_never_means_within() {
    let without = [
        "untersuchterParameter",
        "untersuchungswertParameter",
        "einheitDesUntersuchungswerts",
        "untersuchterParameter/code",
        "einheitDesUntersuchungswerts/code",
    ];
    for version in BOTH {
        assert_eq!(check(&complete(version)).results[0].verdict, Within);
        for path in without.map(|name| format!("{RESULT}/{name}")).into_iter().chain([
            "probe[1]/zeitpunktProbennahme".into(),
            "probe[1]/medium".into(),
            "probe[1]/medium/code".into(),
        ]) {
            let mut report = complete(version);
            report.remove(&path).unwrap();
            let check = check(&report);
            assert_eq!(check.results.len(), 1, "{path}");
            assert_eq!(check.results[0].verdict, NotChecked, "{path}");
            assert!(check.results[0].reason.is_some(), "{path}");
        }
        for (path, value) in [
            ("untersuchungswertParameter", ""),
            ("untersuchungswertParameter", "NaN"),
            ("untersuchungswertParameter", "-INF"),
            ("untersuchungswertParameter", "0,002"),
            ("untersuchungswertParameter", "-0.002"),
            ("untersuchungswertParameter", "<0.002"),
            ("einheitDesUntersuchungswerts", "1160"),
            ("untersuchterParameter", "00000"),
        ] {
            let mut report = complete(version);
            report.set(&format!("{RESULT}/{path}"), value).unwrap();
            assert_eq!(check(&report).results[0].verdict, NotChecked, "{path} {value}");
        }
    }
}

#[test]
fn the_kind_of_water() {
    let of = |medium: &str| judge(TODAY, medium, TAP, result(1, "15015", "", "0.02", MG)).verdict;
    for drinking in ["1020", "1050", "1080", "1090"] {
        assert_eq!(of(drinking), Exceeded, "{drinking}");
    }
    let at =
        |medium: &str, place: &str| judge(TODAY, medium, place, result(1, "15015", "", "0.02", MG)).verdict;
    for other in ["1010", "1040", "1060", "1070"] {
        assert_eq!(at(other, WORKS), NoLimit, "{other}");
        assert_eq!(at(other, TAP), NotChecked, "{other}: from a private well it is drinking water");
        assert_eq!(at(other, "9999"), NotChecked, "{other}");
    }
    assert_eq!(of("1030"), NoLimit, "no drinking water, as it says");
    for open in ["2010", "9010", "7777"] {
        assert_eq!(of(open), NotChecked, "{open}");
    }
}

#[test]
fn the_kind_of_water_of_the_sampling_point() {
    let mut report = complete(BOTH[1]);
    report.remove("probe[1]/medium").unwrap();
    let point = "probennahmestelle[1]/mediumAnDerProbennahmestelle";
    report.add(point, open("1080", "1")).unwrap();
    assert_eq!(check(&report).results[0].verdict, Within);
    // Cold and warm water: the report does not say which one was taken.
    report.add(point, open("1090", "1")).unwrap();
    assert_eq!(check(&report).results[0].verdict, NotChecked);
    // What the sample says comes first.
    report.set("probe[1]/medium", open("1030", "1")).unwrap();
    assert_eq!(check(&report).results[0].verdict, NoLimit);
    // An element without its code says that something is there, but not what.
    report.set("probe[1]/medium", common::rec(&[("name", "Trinkwasser"), ("@listVersionID", "1")])).unwrap();
    report.remove(&format!("{point}[2]")).unwrap();
    assert_eq!(check(&report).results[0].verdict, NotChecked);
}

#[test]
fn an_exceeded_limit_is_a_duty() {
    for version in BOTH {
        let mut report = complete(version);
        report.set(&format!("{RESULT}/untersuchungswertParameter"), "0.012").unwrap();
        let check = check(&report);
        let first = &check.findings[0];
        assert_eq!(
            (first.code, first.severity, first.path.as_str()),
            ("limit-exceeded", Severity::Duty, RESULT)
        );
        assert_eq!(first.source, "TrinkwV Anlage 2 Teil II");
        assert!(
            first.text.starts_with("Blei: 0,012 mg/l, zulässig ist höchstens 0,010 mg/l."),
            "{}",
            first.text
        );
        assert!(first.text.contains("§ 47 Abs. 1 Nr. 5"), "{}", first.text);
        // The laboratory called the value, the sample and the report clean.
        assert_eq!(found(&check, "rating-contradicts").len(), 3);
        assert!(!check.is_clean());
    }
}

#[test]
fn nitrate_and_nitrite_together() {
    let of = |nitrate: &str, nitrite: &str| {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, "12005", "", nitrate, MG)).unwrap();
        report.add("probe[1]/analyseergebnisParameter", result(2, "12006", "", nitrite, MG)).unwrap();
        found(&check(&report), "limit-exceeded").len()
    };
    assert_eq!(of("40", "0.5"), 0, "0.8 + 0.167");
    assert_eq!(of("41.666", "0.5"), 0);
    assert_eq!(of("41.667", "0.5"), 1, "a little over 1, each alone within");
    assert_eq!(of("51", "0.01"), 1, "said once");

    let mut report = complete(BOTH[1]);
    report.set(RESULT, result(1, "12005", "", "40", MG)).unwrap();
    let alone = check(&report);
    assert!(alone.not_run.iter().any(|text| text.contains("Nitrat/50 + Nitrit/3")));
    assert!(alone.is_clean() && !alone.is_complete(), "clean, but not all was checked");
    assert!(check(&complete(BOTH[1])).is_complete());
}

#[test]
fn a_parameter_that_was_not_determined() {
    for (parameter, unit) in [("80001", "1160"), ("15015", MG)] {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, parameter, "", "0", unit)).unwrap();
        assert_eq!(check(&report).results[0].verdict, Within);
        for rating in ["1060", "9999"] {
            report.set(&format!("{RESULT}/bewertungUntersuchungswert"), rating).unwrap();
            let check = check(&report);
            assert_eq!(check.results[0].verdict, NotChecked, "{parameter} {rating}");
            assert!(!check.is_complete());
        }
    }
}

#[test]
fn a_sign_without_its_code() {
    let mut report = complete(BOTH[1]);
    report.set(RESULT, result(1, "15015", "1040", "0.009", MG)).unwrap();
    assert_eq!(check(&report).results[0].verdict, NotChecked);
    report.remove(&format!("{RESULT}/ergaenzungZumUntersuchungswertParameter/code")).unwrap();
    assert_eq!(check(&report).results[0].verdict, NotChecked, "it is there, but says nothing");
}

#[test]
fn water_straight_after_treatment() {
    let at = |place: &str, parameter: &str, value: &str, unit: &str| {
        judge(TODAY, "1050", place, result(1, parameter, "", value, unit)).verdict
    };
    for place in [TAP, NETWORK] {
        assert_eq!(at(place, "12006", "0.10", MG), Within);
        assert_eq!(at(place, "12006", "0.3", MG), NotChecked, "0.10 at the waterworks, 0.50 elsewhere");
        assert_eq!(at(place, "12006", "0.51", MG), Exceeded);
        assert_eq!(at(place, "80045", "20", "1180"), Within);
        assert_eq!(at(place, "80045", "50", "1180"), NotChecked);
    }
    assert_eq!(at(WORKS, "12006", "0.3", MG), Exceeded);
}

#[test]
fn a_sampling_point_nobody_knows() {
    type Change = Box<dyn Fn(&mut xwasser::Report)>;
    let mut kinds: Vec<Change> = Vec::new();
    let place = "probennahmestelle[1]/kategorieProbennahmestelle";
    for code in ["9999", "W", ""] {
        kinds.push(Box::new(move |report| report.set(place, code).unwrap()));
    }
    kinds.push(Box::new(|report| report.remove(place).unwrap()));
    kinds.push(Box::new(|report| report.remove("probe[1]/probennahmestelle").unwrap()));
    // Two with the same id.
    kinds.push(Box::new(|report| {
        let id = report.get("probe[1]/probennahmestelle").unwrap().to_owned();
        report.add("probennahmestelle", common::rec(&[("@id", &id)])).unwrap();
    }));
    for (at, change) in kinds.iter().enumerate() {
        let of = |parameter: &str, value: &str, unit: &str| {
            let mut report = complete(BOTH[1]);
            report.set(RESULT, result(1, parameter, "", value, unit)).unwrap();
            change(&mut report);
            check(&report).results[0].verdict
        };
        assert_eq!(of("12006", "0.3", MG), NotChecked, "{at}");
        assert_eq!(of("12006", "0.10", MG), Within, "{at}");
        assert_eq!(of("12006", "0.51", MG), Exceeded, "{at}");
        assert_eq!(of("80006", "5", "1170"), NotChecked, "{at}: only bottled water has a limit");
        assert_eq!(of("80006", "0", "1170"), Within, "{at}");
    }
}

#[test]
fn the_ordinance_does_not_look_back() {
    let on = |day: &str, value: &str| judge(day, COLD, TAP, result(1, "15020", "", value, MG)).verdict;
    assert_eq!(on("2023-06-24", "0.03"), Exceeded);
    for day in ["2023-06-23", "2019-05-01", "0202-05-01"] {
        assert_eq!(on(day, "0.03"), NotChecked, "{day}");
        assert_eq!(on(day, "0.001"), NotChecked, "{day}");
    }
}

/// What is there twice is not decided by taking the first.
#[test]
fn facts_that_are_there_twice() {
    let xml = common::complete_xml(BOTH[1]);
    let twice = |from: &str, to: &str| {
        let start = xml.find(from).unwrap_or_else(|| panic!("{from}"));
        let end = start + xml[start..].find(to).unwrap() + to.len();
        let xml = format!("{}{}{}", &xml[..end], &xml[start..end], &xml[end..]);
        let check = check(&xwasser::read(xml.as_bytes()).unwrap());
        (check.results[0].verdict, check.is_complete())
    };
    for name in [
        "untersuchungswertParameter",
        "einheitDesUntersuchungswerts",
        "untersuchterParameter",
        "bewertungUntersuchungswert",
        "zeitpunktProbennahme",
        "medium",
    ] {
        let found = twice(&format!("<xwas:{name}"), &format!("</xwas:{name}>"));
        assert_eq!(found, (NotChecked, false), "{name}");
    }
    assert_eq!(twice("<code>15015", "</code>"), (NotChecked, false));
}

#[test]
fn nitrate_and_nitrite_more_than_once() {
    let of = |values: &[(&str, &str, &str)]| {
        let mut report = complete(BOTH[1]);
        report.remove(RESULT).unwrap();
        for (number, (parameter, sign, value)) in values.iter().enumerate() {
            report
                .add("probe[1]/analyseergebnisParameter", result(number + 1, parameter, sign, value, MG))
                .unwrap();
        }
        let check = check(&report);
        (found(&check, "limit-exceeded").len(), check.is_complete())
    };
    let (nitrate, nitrite) = ("12005", "12006");
    assert_eq!(of(&[(nitrate, "", "10"), (nitrate, "", "45"), (nitrite, "", "0.4")]), (1, true));
    assert_eq!(of(&[(nitrate, "", "45"), (nitrate, "", "10"), (nitrite, "", "0.4")]), (1, true));
    assert_eq!(of(&[(nitrate, "", "10"), (nitrate, "", "20"), (nitrite, "", "0.4")]), (0, true));
    assert_eq!(of(&[(nitrate, "", "10"), (nitrate, "1060", ""), (nitrite, "", "0.4")]), (0, false));
}

/// The sum is a limit like any other: it needs a remark, and the ratings contradict it.
#[test]
fn exceeded_only_together() {
    let mut report = complete(BOTH[1]);
    report.set(RESULT, result(1, "12005", "", "45", MG)).unwrap();
    report.add("probe[1]/analyseergebnisParameter", result(2, "12006", "", "0.4", MG)).unwrap();
    let check_of = |report: &xwasser::Report| {
        let check = check(report);
        assert!(check.results.iter().all(|r| r.verdict == Within));
        (found(&check, "missing-remark").len(), found(&check, "rating-contradicts").len())
    };
    assert_eq!(check_of(&report), (1, 2), "the sample and the report are called clean");
    report.set("probe[1]/analyseergebnisParameter[2]/parameterauffaelligkeit", "Ursache bekannt").unwrap();
    assert_eq!(check_of(&report), (0, 2), "at one of the two it is enough");
}

#[test]
fn a_value_too_long_for_a_message() {
    let mut report = complete(BOTH[1]);
    let long = format!("0.02{}", "0".repeat(60));
    report.set(RESULT, result(1, "15015", "", &long, MG)).unwrap();
    let check = check(&report);
    let text = &found(&check, "limit-exceeded")[0].text;
    assert!(text.starts_with("Blei: Der Wert ist zu lang für diese Meldung, zulässig ist"), "{text}");
}

#[test]
fn an_impossible_value_is_no_exceeded_limit() {
    let judged = |parameter, sign, value, unit| {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, parameter, sign, value, unit)).unwrap();
        let check = check(&report);
        let said: Vec<_> = check.findings.iter().map(|f| (f.code, f.severity)).collect();
        (check.results[0].verdict, said)
    };
    for (sign, value) in [("", "14"), ("", "9.6"), ("", "6.4"), ("", "0"), ("1046", "9.5")] {
        let (verdict, said) = judged("11008", sign, value, "9020");
        assert_eq!(verdict, Exceeded, "{sign} {value}");
        assert!(said.contains(&("limit-exceeded", Severity::Duty)), "{value}");
        assert!(!said.iter().any(|(code, _)| *code == "impossible-value"), "{value}");
    }
    for (parameter, sign, value, unit) in [
        ("11008", "", "74", "9020"),
        ("11008", "", "14.1", "9020"),
        ("11008", "1046", "14", "9020"),
        ("11008", "", "-1", "9020"),
        ("15015", "", "-0.002", "1310"),
        ("80001", "", "-1", "1160"),
    ] {
        let (verdict, said) = judged(parameter, sign, value, unit);
        assert_eq!(verdict, NotChecked, "{value}");
        assert_eq!(said, [("impossible-value", Severity::MayReject)], "{value}");
    }
    // Whatever else is known about it: raw water at the waterworks, no unit.
    for (parameter, value, unit) in [("11008", "74", "1310"), ("15015", "-0.002", "")] {
        let said = judge(TODAY, "1060", WORKS, result(1, parameter, "", value, unit));
        assert_eq!(said.verdict, NotChecked, "{value}");
        assert!(
            said.reason.is_some_and(|reason| reason.contains("liegt zwischen") || reason.contains("negativ"))
        );
    }
    // Water that sets calcite free.
    assert_eq!(judged("11013", "", "-3", "1310"), (Within, vec![]));
}

#[test]
fn an_impossible_value_says_where_and_what() {
    let mut report = complete(BOTH[1]);
    report.set(RESULT, result(1, "11008", "", "74", "9020")).unwrap();
    let checked = check(&report);
    let [finding] = &checked.findings[..] else { panic!("{:?}", checked.findings) };
    assert_eq!(finding.path, format!("{RESULT}/untersuchungswertParameter"));
    assert_eq!(
        finding.text,
        "pH-Wert: 74 kann nicht stimmen. Ein pH-Wert liegt zwischen 0 und 14. Bitte Dezimalpunkt und Vorzeichen prüfen."
    );
    assert!(!checked.is_clean() && !checked.is_complete());
    report.set("gefahrInVerzug", true).unwrap();
    assert_eq!(check(&report).findings[0].severity, Severity::Note);
}

/// A report with these results (parameter, value, unit, rating) in water of this kind from this place.
fn rated(water: &str, place: &str, results: &[(&str, &str, &str, &str)]) -> Check {
    let mut report = complete(BOTH[1]);
    report.set("probe[1]/medium", open(water, "3")).unwrap();
    report.set("probennahmestelle[1]/kategorieProbennahmestelle", place).unwrap();
    report.remove(RESULT).unwrap();
    for (number, (parameter, value, unit, rating)) in results.iter().enumerate() {
        let path = report
            .add("probe[1]/analyseergebnisParameter", result(number + 1, parameter, "", value, unit))
            .unwrap();
        report.set(&format!("{path}/bewertungUntersuchungswert"), *rating).unwrap();
        report.set(&format!("{path}/parameterauffaelligkeit"), "Wird untersucht").unwrap();
    }
    check(&report)
}

/// Without the ratings of sample and report, which stay "in order" here.
fn said(check: &Check) -> Vec<(&str, Severity)> {
    let whole = |f: &&Finding| f.code == "rating-contradicts" && !f.path.contains("analyse");
    check.findings.iter().filter(|f| !whole(f)).map(|f| (f.code, f.severity)).collect()
}

#[test]
fn the_rating_of_the_laboratory_counts() {
    const RAW: &str = "1060";
    const DUTY: Option<(&str, Severity)> = Some(("laboratory-rating", Severity::Duty));
    const NOTE: Option<(&str, Severity)> = Some(("laboratory-rating", Severity::Note));
    const AGAINST: Option<(&str, Severity)> = Some(("rating-contradicts", Severity::Note));
    const LIMIT: Option<(&str, Severity)> = Some(("limit-exceeded", Severity::Duty));
    // Water, place, parameter, value and unit; the verdict; what is said for 1010, 1020 to 1040, and 1050.
    for (water, place, result, verdict, fine, over, odd) in [
        (COLD, TAP, ("15015", "0.002", MG), Within, None, AGAINST, None),
        (COLD, TAP, ("15015", "0.012", MG), Exceeded, LIMIT, LIMIT, LIMIT),
        (COLD, TAP, ("99999", "0.0005", MG), NotChecked, None, DUTY, NOTE),
        (COLD, TAP, ("15015", "0.012", "1220"), NotChecked, None, DUTY, NOTE),
        (COLD, TAP, ("10012", "", ""), ByLaboratory, None, DUTY, DUTY),
        (COLD, TAP, ("80011", "5000", "1180"), ByLaboratory, None, DUTY, DUTY),
        // The health office can have set a value; and what is in raw water can get into the drinking water.
        (COLD, TAP, ("15027", "9", MG), NoLimit, None, DUTY, NOTE),
        (RAW, WORKS, ("15035", "3", MG), NoLimit, None, DUTY, NOTE),
        ("1030", TAP, ("15035", "3", MG), NoLimit, None, AGAINST, NOTE),
    ] {
        let (parameter, value, unit) = result;
        for (rating, expected) in
            [("1010", fine), ("1020", over), ("1030", over), ("1040", over), ("1050", odd)]
        {
            let check = rated(water, place, &[(parameter, value, unit, rating)]);
            assert_eq!(check.results[0].verdict, verdict, "{parameter} {rating}");
            let mut said = said(&check);
            if verdict == Exceeded && rating == "1010" {
                said.retain(|(code, _)| *code != "rating-contradicts");
            }
            assert_eq!(said, Vec::from_iter(expected), "{parameter} {rating}");
            assert_eq!(check.is_clean(), expected.is_none_or(|(_, severity)| severity == Severity::Note));
        }
    }
    // A value that cannot be is no exceeded limit, whoever says so.
    let check = rated(COLD, TAP, &[("11008", "74", "9020", "1020")]);
    assert_eq!(said(&check), [("impossible-value", Severity::MayReject)]);
}

#[test]
fn a_routine_report_can_be_fine() {
    let results = [
        ("80001", "0", "1160", "1010"),
        ("80000", "0", "1160", "1010"),
        ("80011", "3", "1180", "1010"),
        ("80012", "0", "1180", "1010"),
        ("11028", "0.1", "1220", "1010"),
        ("11008", "7.4", "9020", "1010"),
        ("11015", "560", "1420", "1010"),
        ("10012", "", "", "1010"),
        ("10020", "", "", "1010"),
        ("10002", "", "", "1010"),
        ("99055", "0.8", MG, "1010"),
    ];
    let fine = rated(COLD, TAP, &results);
    assert!(fine.is_complete() && fine.findings.is_empty(), "{:?}", fine.results);
    // Without a rating nobody has judged it.
    for rating in ["1060", "1070", "1080"] {
        let open = rated(COLD, TAP, &[("99055", "0.8", MG, rating)]);
        assert_eq!(open.results[0].verdict, NotChecked, "{rating}");
        assert!(!open.is_complete());
    }
}

#[test]
fn the_limit_of_a_sum() {
    let with = |results: &[(&str, &str)]| {
        let results: Vec<_> = results.iter().map(|(code, value)| (*code, *value, MG, "1010")).collect();
        rated(COLD, TAP, &results).results.into_iter().map(|r| (r.verdict, r.reason)).collect::<Vec<_>>()
    };
    for (sum, part) in [("52007", "52000"), ("51000", "51004"), ("22001", "22017"), ("25017", "25015")] {
        let alone = with(&[(part, "0.000001")]);
        assert_eq!(alone[0].0, NotChecked, "{part}");
        assert!(alone[0].1.as_ref().is_some_and(|reason| reason.contains("fehlt in der Probe")));
        assert_eq!(with(&[(part, "0.000001"), (sum, "0.000001")])[0].0, NoLimit, "{part}");
        assert_eq!(with(&[(part, "0.000001"), (sum, "9")])[1].0, Exceeded, "{sum}");
    }
    // PFAS-4 has a limit from 2028.
    assert_eq!(with(&[("33003", "0.000001"), ("33001", "0.000001")])[0].0, NoLimit);
    // One of the 63 PFAS that is in neither sum.
    assert_eq!(with(&[("33008", "0.000001"), ("33001", "0.000001")])[0].0, NotChecked);
}

#[test]
fn over_a_reference_value() {
    // Parameter, not over the reference value, over it.
    for (parameter, below, over) in [
        ("53000", "0.020", "0.03"),
        ("53001", "0.060", "0.07"),
        ("51000", "0.010", "0.02"),
        ("52007", "0.010", "0.02"),
    ] {
        for (place, value, expected) in [
            (WORKS, below, 0),
            (WORKS, over, 1),
            (NETWORK, over, 1),
            (TAP, over, 0),
            // At the building the further test has been made.
            ("1060", over, 0),
        ] {
            let check = rated(COLD, place, &[(parameter, value, MG, "1010")]);
            let found = found(&check, "reference-exceeded");
            assert_eq!(found.len(), expected, "{parameter} {place} {value}");
            assert!(found.iter().all(|f| f.severity == Severity::Duty && f.text.contains("§ 48 Abs. 5")));
        }
        // Said once, also if the laboratory says it too.
        let check = rated(COLD, WORKS, &[(parameter, over, MG, "1040")]);
        assert_eq!(said(&check), [("reference-exceeded", Severity::Duty)]);
    }
    let both = rated(COLD, WORKS, &[("52007", "0.2", MG, "1020")]);
    assert_eq!(said(&both), [("reference-exceeded", Severity::Duty), ("limit-exceeded", Severity::Duty)]);
}

#[test]
fn too_much_only_together_is_no_wrong_rating() {
    let check = rated(COLD, TAP, &[("12005", "45", MG, "1020"), ("12006", "0.45", MG, "1020")]);
    assert_eq!(said(&check), [("limit-exceeded", Severity::Duty)]);
}

#[test]
fn the_overall_rating_counts() {
    let mut report = complete(BOTH[1]);
    report.set("gesamtbewertung", "1020").unwrap();
    report.set("auffaelligkeiten", "Leitung ohne Kennzeichnung").unwrap();
    assert_eq!(said(&check(&report)), [("laboratory-rating", Severity::Note)]);
    report.set(&format!("{RESULT}/untersuchungswertParameter"), "0.012").unwrap();
    assert!(found(&check(&report), "laboratory-rating").is_empty());
}

/// A report with these results (parameter, sign, value) in mg/l from the tap.
fn measured(results: &[(&str, &str, &str)]) -> Check {
    let mut report = complete(BOTH[1]);
    report.remove(RESULT).unwrap();
    for (number, (parameter, sign, value)) in results.iter().enumerate() {
        let value = result(number + 1, parameter, sign, value, MG);
        report.add("probe[1]/analyseergebnisParameter", value).unwrap();
    }
    check(&report)
}

const PFAS: [&str; 20] = [
    "33013", "33012", "33004", "33005", "33002", "33006", "33007", "33015", "33009", "33027", "33011",
    "33021", "33010", "33020", "33003", "33041", "33014", "33053", "33054", "33055",
];

/// What the annexes say about their sums: only what was measured is added up.
#[test]
fn a_sum_that_is_not_in_the_report() {
    let pfas = |first: (&'static str, &'static str), rest: (&'static str, &'static str), count: usize| {
        let mut all: Vec<_> = PFAS[..count].iter().map(|code| (*code, rest.0, rest.1)).collect();
        all[0] = (PFAS[0], first.0, first.1);
        measured(&all)
    };
    let below = ("1010", "0.000001");
    let fine = pfas(("", "0.00010"), below, 20);
    assert!(fine.is_complete() && fine.is_clean(), "{fine:?}");
    assert!(fine.results.iter().all(|r| r.verdict == NoLimit));
    let reason = fine.results[3].reason.as_deref().unwrap();
    assert!(reason.contains("Summe PFAS-20, aus den Einzelwerten berechnet: 0,0001 mg/l"), "{reason}");

    let over = pfas(("", "0.00009"), ("", "0.000001"), 20);
    let [finding] = found(&over, "limit-exceeded")[..] else { panic!("{:?}", over.findings) };
    assert_eq!((finding.path.as_str(), finding.source), (RESULT, "TrinkwV Anlage 2 Teil I"));
    assert!(
        finding.text.starts_with("Summe PFAS-20, aus den Einzelwerten berechnet: 0,000109 mg/l"),
        "{finding}"
    );
    assert_eq!(found(&over, "missing-remark").len(), 1);

    // One is missing: too much is too much, but nothing else is known.
    let part = pfas(("", "0.0002"), below, 19);
    assert!(found(&part, "limit-exceeded")[0].text.contains("mindestens 0,0002 mg/l"));
    let open = pfas(("", "0.00001"), below, 19);
    assert!(open.is_clean() && !open.is_complete());
    assert!(open.results.iter().all(|r| r.verdict == NotChecked));
    // So bad a method that nothing can be said.
    let coarse = pfas(("1010", "0.001"), below, 20);
    assert!(coarse.is_clean() && !coarse.is_complete());
    // Nobody knows below what.
    assert!(!pfas(("1050", ""), below, 20).is_complete());
}

#[test]
fn a_sum_that_is_less_than_its_parts() {
    let thm = |sum: &'static str| {
        let parts =
            [("52000", "", "0.030"), ("52005", "", "0.025"), ("52006", "", "0.001"), ("52001", "", "0.001")];
        let mut all = parts.to_vec();
        all.push(("52007", "", sum));
        let check = measured(&all);
        ["sum-contradicts", "limit-exceeded"].map(|code| found(&check, code).len())
    };
    assert_eq!(thm("0.057"), [0, 1]);
    assert_eq!(thm("0.055"), [0, 1], "rounded, and said once");
    assert_eq!(thm("0.030"), [1, 1], "the parts prove that it is too much");
    let small = measured(&[("52000", "", "0.030"), ("52005", "", "0.010"), ("52007", "", "0.002")]);
    assert_eq!(found(&small, "sum-contradicts")[0].path, "probe[1]/analyseergebnisParameter[3]");
    assert!(found(&small, "limit-exceeded").is_empty());
    assert_eq!(small.results[2].verdict, NotChecked, "the sum in the report is wrong");
    // Close to the limit no rounding is large enough to hide too much.
    assert_eq!(thm("0.0495"), [1, 1]);
    let together = |sum| measured(&[("12005", "", "47.5"), ("12006", "", "0.42"), ("12007", "", sum)]);
    assert_eq!(found(&together("0.995"), "limit-exceeded").len(), 1);
    let half = measured(&[("12005", "", "49"), ("12007", "", "0.5")]);
    assert!(!half.is_complete() && found(&half, "sum-contradicts").len() == 1);
    let twice = measured(&[("52000", "", "0.054"), ("52007", "", "0.01"), ("52007", "", "0.02")]);
    assert_eq!(found(&twice, "sum-contradicts").len(), 2);
    assert!(twice.results.iter().all(|r| r.verdict != Within));
    // Two sums: the worse one counts, in any order.
    for sums in [["0.06", "0.04"], ["0.04", "0.06"]] {
        let all =
            [("52000", "0.001", MG, "1020"), ("52007", sums[0], MG, "1010"), ("52007", sums[1], MG, "1010")];
        let check = rated(COLD, TAP, &all);
        assert!(!check.findings.iter().any(|f| f.text.contains("hält ihn ein")), "{:?}", check.findings);
    }
}

/// So much PFOS that both sums of 2028 are exceeded.
fn judge_all_pfas() -> Check {
    let mut report = complete(BOTH[1]);
    report.set("probe[1]/zeitpunktProbennahme", "2028-06-15T08:00:00+02:00").unwrap();
    report.set(RESULT, result(1, "33003", "", "0.0002", MG)).unwrap();
    check(&report)
}

#[test]
fn too_much_is_said_once() {
    let parts = |value, rating| ["52000", "52005", "52006", "52001"].map(|code| (code, value, MG, rating));
    let at_the_works = rated(COLD, WORKS, &parts("0.004", "1040"));
    assert_eq!(found(&at_the_works, "reference-exceeded").len(), 1);
    assert!(found(&at_the_works, "laboratory-rating").is_empty());
    let mut one_rated = parts("0.02", "1010");
    one_rated[0] = ("52000", "0.03", MG, "1020");
    let over = rated(COLD, TAP, &one_rated);
    assert_eq!(found(&over, "limit-exceeded").len(), 1);
    let two_sums = judge_all_pfas();
    assert_eq!(found(&two_sums, "limit-exceeded").len(), 2);
    assert_eq!(found(&two_sums, "missing-remark").len(), 1);
    // The largest is rated as too much, and it is the one that stands for the sum.
    let mut report = complete(BOTH[1]);
    report.remove(RESULT).unwrap();
    for (number, (parameter, value, unit, rating)) in one_rated.iter().enumerate() {
        report
            .add("probe[1]/analyseergebnisParameter", result(number + 1, parameter, "", value, unit))
            .unwrap();
        let path = format!("probe[1]/analyseergebnisParameter[{}]/bewertungUntersuchungswert", number + 1);
        report.set(&path, *rating).unwrap();
    }
    assert_eq!(found(&check(&report), "missing-remark").len(), 1);
}

#[test]
fn parts_of_a_sum() {
    let negative = measured(&[("33003", "", "-0.5"), ("33001", "", "0.00001")]);
    assert_eq!(found(&negative, "impossible-value").len(), 1);
    // Two of the four PAH in one number.
    let pah = |rest: &[(&'static str, &'static str, &'static str)]| {
        let mut all = vec![("22018", "1010", "0.000002"), ("22017", "1010", "0.000002")];
        all.extend(rest);
        let check = measured(&all);
        (found(&check, "limit-exceeded").len(), check.is_complete())
    };
    assert_eq!(pah(&[("22031", "", "0.5")]), (1, true));
    assert_eq!(pah(&[("22031", "1010", "0.000002")]), (0, true));
    assert_eq!(pah(&[("22031", "1010", "0.000002"), ("22014", "", "0.5")]).0, 1, "one alone is more");
    assert_eq!(
        pah(&[("22014", "", "0.00006"), ("22015", "", "0.00006"), ("22031", "", "0.00012")]),
        (1, true)
    );
    assert_eq!(pah(&[("22014", "", "0.00001")]), (0, false), "the other one is missing");
    assert!(measured(&[("22031", "1010", "0.000002"), ("22001", "", "0.00001")]).is_complete());
    let other = measured(&[("22031", "", "0.5"), ("52000", "", "0.06")]);
    let paths: Vec<_> = found(&other, "limit-exceeded").iter().map(|f| f.path.clone()).collect();
    assert_eq!(paths, [RESULT, "probe[1]/analyseergebnisParameter[2]"], "each in its own sum");
}

/// At the waterworks: what is over the reference value is said, whatever sum is in the report.
#[test]
fn parts_over_a_reference_value() {
    let codes = |first: &str, rating: &str, sum: (&str, &str)| {
        let mut all: Vec<_> = ["52005", "52006", "52001"].map(|code| (code, "0", MG, "1010")).to_vec();
        all.insert(0, ("52000", first, MG, rating));
        all.push(("52007", sum.0, sum.1, "1010"));
        let check = rated(COLD, WORKS, &all);
        let count = |code| found(&check, code).len();
        (
            [count("reference-exceeded"), count("sum-contradicts"), count("laboratory-rating")],
            check.is_complete(),
        )
    };
    assert_eq!(codes("0.03", "1040", ("0.005", MG)), ([1, 1, 0], false));
    assert_eq!(codes("0.0109", "1010", ("0.010", MG)), ([1, 1, 0], false));
    assert_eq!(codes("0.02", "1040", ("0.02", MG)), ([1, 0, 0], false));
    // Nobody knows what 20 is, so it silences nobody.
    let unclear = [("52000", "0.005", MG, "1040"), ("52007", "20", "", "1010")];
    assert_eq!(found(&rated(COLD, WORKS, &unclear), "laboratory-rating").len(), 1);
}

#[test]
fn a_reported_sum_settles_it() {
    let mut report = complete(BOTH[1]);
    report.set(RESULT, result(1, "12005", "", "40", MG)).unwrap();
    report.add("probe[1]/analyseergebnisParameter", result(2, "12007", "", "0.8", "9020")).unwrap();
    assert!(check(&report).is_complete(), "{:?}", check(&report).not_run);
    // Measured online, nitrate is nitrate.
    let online = measured(&[("12030", "", "45"), ("12006", "", "0.45")]);
    assert_eq!(found(&online, "limit-exceeded").len(), 1);
}

#[test]
fn found_or_not_found() {
    let class = |parameter: &str, found: &str, unit: &str, value: &str| {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, parameter, "", value, unit)).unwrap();
        report
            .set(&format!("{RESULT}/parameterauspraegung"), open(&format!("{parameter}{found}"), "5"))
            .unwrap();
        let judgement = check(&report).results.remove(0);
        (judgement.verdict, judgement.measured.unwrap_or_default())
    };
    for (parameter, one, unit) in [
        ("80040", Exceeded, "1460"),
        ("80027", Exceeded, "1460"),
        ("80034", NotChecked, "1430"),
        ("80042", NotChecked, ""),
    ] {
        // One in a litre can be outside of the 100 ml that count.
        assert_eq!(class(parameter, "-1", unit, ""), (one, "nachgewiesen".into()), "{parameter}");
        assert_eq!(class(parameter, "-2", unit, ""), (Within, "nicht nachgewiesen".into()), "{parameter}");
    }
    assert_eq!(class("80040", "-3", "", "").0, NotChecked);
    assert_eq!(class("80040", "-2", "", "4").0, NotChecked, "the number says something else");
    assert_eq!(class("80040", "-2", "1181", "").0, NotChecked, "another volume");
    let none = judge(TODAY, COLD, TAP, result(1, "80040", "", "0", "1460"));
    assert_eq!(none.verdict, NotChecked, "a class without its code");
}

/// Facts of one result that say different things are never fine.
#[test]
fn a_result_that_contradicts_itself() {
    let class = |found: &str, sign: &str, value: &str| {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, "80040", sign, value, "1460")).unwrap();
        report.set(&format!("{RESULT}/parameterauspraegung"), open(&format!("80040{found}"), "5")).unwrap();
        check(&report).results[0].verdict
    };
    assert_eq!(class("-1", "1050", ""), NotChecked);
    assert_eq!(class("-1", "1010", "1"), NotChecked);
    assert_eq!(class("-2", "1010", "1"), Within);
    assert_eq!(class("-2", "1050", ""), Within);
    assert_eq!(class("-1", "1040", "100"), Exceeded);
    assert_eq!(class("-2", "1040", "100"), NotChecked);
    let one = |parameter, sign, value, unit| judge(TODAY, COLD, TAP, result(1, parameter, sign, value, unit));
    assert_eq!(one("80007", "1050", "5", "1160").verdict, NotChecked);
    assert_eq!(one("80007", "1050", "0", "1160").verdict, Within);
    // Less than nothing is impossible, whatever sign it has.
    for (parameter, unit) in [("80007", "1160"), ("80010", "1160"), ("15015", MG)] {
        for sign in ["", "1010", "1020", "1045", "1050"] {
            let mut report = complete(BOTH[1]);
            report.set(RESULT, result(1, parameter, sign, "-1", unit)).unwrap();
            report.set(&format!("{RESULT}/bestimmungsgrenzeLoQ"), "0.001").unwrap();
            assert_eq!(found(&check(&report), "impossible-value").len(), 1, "{parameter} {sign}");
        }
    }
    let above = rated(COLD, TAP, &[("15015", "0.02", MG, "1080")]);
    assert_eq!(above.results[0].verdict, NotChecked);
}

#[test]
fn germs_without_a_limit_at_the_tap() {
    let pseudomonas = |value| judge(TODAY, COLD, TAP, result(1, "80010", "", value, "1160"));
    assert_eq!(pseudomonas("0").verdict, NoLimit);
    assert_eq!(pseudomonas("500").verdict, NotChecked);
    assert!(pseudomonas("500").reason.unwrap().contains("§ 6 Abs. 1"));
}

#[test]
fn nothing_was_there_to_be_rated() {
    let of = |parameter, sign, value, unit| judge(TODAY, COLD, TAP, result(1, parameter, sign, value, unit));
    for (parameter, sign, value, unit) in [
        ("99055", "1060", "", MG),
        ("80011", "1070", "", "1180"),
        ("80011", "", "", "1180"),
        ("10012", "1060", "", ""),
        ("80011", "1050", "500", "1180"),
        ("80011", "", "NaN", "1180"),
    ] {
        assert_eq!(of(parameter, sign, value, unit).verdict, NotChecked, "{parameter} {sign}");
    }
}

#[test]
fn nothing_grew() {
    let none =
        |parameter: &str, unit: &str| judge(TODAY, COLD, TAP, result(1, parameter, "1050", "", unit)).verdict;
    assert_eq!(none("80001", "1160"), Within);
    assert_eq!(none("80030", "1180"), NotChecked, "1 ml says nothing about 100 ml");
    assert_eq!(none("80048", "1160"), NotChecked, "Legionella: it depends on the method");
    assert_eq!(none("15015", MG), NotChecked, "below what?");
}

#[test]
fn a_number_below_what_can_be_measured() {
    let of = |value: &str, quantification: &str| {
        let mut report = complete(BOTH[1]);
        report.set(RESULT, result(1, "15015", "", value, MG)).unwrap();
        report.set(&format!("{RESULT}/bestimmungsgrenzeLoQ"), quantification).unwrap();
        check(&report)
    };
    assert_eq!(of("0", "0.002").results[0].verdict, Within);
    assert_eq!(of("0", "0.02").results[0].verdict, NotChecked);
    assert_eq!(of("0.02", "0.002").results[0].verdict, Exceeded);
    // The same for every unit but a count and pH.
    let turbidity = |value: &str| {
        let mut report = complete(BOTH[1]);
        report.set("probennahmestelle[1]/kategorieProbennahmestelle", WORKS).unwrap();
        report.set(RESULT, result(1, "11028", "", value, "1220")).unwrap();
        report.set(&format!("{RESULT}/bestimmungsgrenzeLoQ"), "5").unwrap();
        check(&report).results[0].verdict
    };
    assert_eq!(turbidity("0"), NotChecked);
    let mut without_unit = complete(BOTH[1]);
    without_unit.set(RESULT, result(1, "15015", "", "2", "")).unwrap();
    without_unit.set(&format!("{RESULT}/bestimmungsgrenzeLoQ"), "1").unwrap();
    assert!(found(&check(&without_unit), "quantification-limit").is_empty(), "nobody said mg/l");
    // Annex 7: at most 30 percent of the limit, or a word about it.
    assert!(found(&of("0.004", "0.003"), "quantification-limit").is_empty());
    assert_eq!(found(&of("0.005", "0.0031"), "quantification-limit").len(), 1);
}

#[test]
fn what_the_ordinance_says_in_words() {
    let of = |place: &str, parameter: &str| {
        let judgement = judge(TODAY, COLD, place, result(1, parameter, "", "0", "1160"));
        (judgement.source.unwrap_or_default(), judgement.limit.unwrap_or_default())
    };
    assert_eq!(of(TAP, "10012").1, "für den Verbraucher annehmbar und ohne anormale Veränderung");
    assert_eq!(of(TAP, "10002").0, "TrinkwV § 47 Abs. 1 Nr. 2", "annex 3 has only the measured colour");
    assert_eq!(of(TAP, "80001").0, "TrinkwV Anlage 1 Teil I");
    assert_eq!(of(BOTTLES, "80001").0, "TrinkwV Anlage 1 Teil II");
}

/// The duty is that of the parameter, also where nothing could be compared.
#[test]
fn legionella_without_a_unit() {
    let check = rated(COLD, TAP, &[("80048", "500", "", "1030")]);
    assert_eq!(check.results[0].verdict, NotChecked);
    assert!(found(&check, "laboratory-rating")[0].text.contains("§ 53 Abs. 1"));
}

/// A fact that is missing can leave a value open, but never turn too much into fine or fine into too much.
#[test]
fn one_fact_more_never_turns_a_verdict() {
    let facts = [
        "probe[1]/zeitpunktProbennahme",
        "probe[1]/medium",
        "probennahmestelle[1]/kategorieProbennahmestelle",
        "probe[1]/analyseergebnisParameter[1]/einheitDesUntersuchungswerts",
        "probe[1]/analyseergebnisParameter[1]/bestimmungsgrenzeLoQ",
        "probe[1]/analyseergebnisParameter[1]/bewertungUntersuchungswert",
    ];
    let mut judged = 0;
    for (parameter, unit, values) in [
        ("15015", MG, ["0", "0.004", "0.02"]),
        ("12006", MG, ["0.05", "0.3", "0.6"]),
        ("52007", MG, ["0.005", "0.02", "0.06"]),
        ("80001", "1160", ["0", "1", "5"]),
        ("80045", "1180", ["10", "50", "2000"]),
        ("11028", "1220", ["0.1", "1.1", "3"]),
    ] {
        for value in values {
            for sign in ["", "1010", "1040", "1050"] {
                for place in [NETWORK, TAP, BOTTLES, WORKS, "1060"] {
                    for water in [COLD, "1050", "1060"] {
                        let mut report = complete(BOTH[1]);
                        report.set(RESULT, result(1, parameter, sign, value, unit)).unwrap();
                        report.set(&format!("{RESULT}/bestimmungsgrenzeLoQ"), "0.01").unwrap();
                        report.set("probe[1]/medium", open(water, "3")).unwrap();
                        report.set(facts[2], place).unwrap();
                        let all = check(&report).results[0].verdict;
                        for fact in facts {
                            let mut less = report.clone();
                            less.remove(fact).unwrap();
                            let verdict = check(&less).results[0].verdict;
                            let turned = [(Within, Exceeded), (Exceeded, Within)].contains(&(all, verdict));
                            assert!(!turned, "{parameter} {sign} {value} {place} {water} without {fact}");
                            judged += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(judged, 6 * 3 * 4 * 5 * 3 * 6);
}
