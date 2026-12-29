//! The annexes 1 to 3 as a table, and which parameters of the platform they mean.

use crate::date::Day;
use crate::decimal::Decimal;

/// The first day of the changes the ordinance names.
const fn january_12(year: i32) -> Day {
    Day::new(year, 1, 12)
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Bound {
    AtMost(&'static str),
    Between(&'static str, &'static str),
    /// A number of organisms in a volume in ml.
    Count(&'static str, u32),
    /// Like `Count`, but the value itself is already too much.
    Reached(&'static str, u32),
    /// The ordinance asks for something in words.
    Words(&'static str),
    /// Beyond the limit does not decide it, for the reason given.
    Open,
}

/// Where the sample was taken (`kategorieProbennahmestelle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Any,
    /// For closed containers (1020).
    Bottled,
    NotBottled,
    /// Leaving the waterworks (1050).
    Works,
    NotWorks,
    /// Before the taps: in the network (1000) and at the waterworks (1050). At the building (1060) the
    /// limit itself counts (§ 48 Abs. 5).
    BeforeTap,
}

/// All codes of the sampling point.
pub(super) const PLACES: [&str; 7] = ["1000", "1010", "1020", "1030", "1040", WORKS, "1060"];
pub(super) const WORKS: &str = "1050";

impl Place {
    pub(super) fn holds(self, place: &str) -> bool {
        match self {
            Place::Any => true,
            Place::Bottled => place == "1020",
            Place::NotBottled => place != "1020",
            Place::Works => place == WORKS,
            Place::NotWorks => place != WORKS,
            Place::BeforeTap => place == "1000" || place == WORKS,
        }
    }
}

/// One limit that can apply.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limit {
    pub(super) bound: Bound,
    pub(super) place: Place,
    pub(super) from: Option<Day>,
    pub(super) until: Option<Day>,
    /// When it applies, if the report cannot say so.
    pub(super) condition: &'static str,
}

const fn limit(bound: Bound) -> Limit {
    Limit { bound, place: Place::Any, from: None, until: None, condition: "" }
}

impl Limit {
    const fn at(self, place: Place) -> Self {
        Limit { place, ..self }
    }
    const fn from(self, day: Day) -> Self {
        Limit { from: Some(day), ..self }
    }
    const fn until(self, day: Day) -> Self {
        Limit { until: Some(day), ..self }
    }
    const fn when(self, condition: &'static str) -> Self {
        Limit { condition, ..self }
    }
}

pub(super) const fn at_most(value: &'static str) -> Limit {
    limit(Bound::AtMost(value))
}

/// § 41 Abs. 3: up to this value before the taps, the limit at the taps counts as kept. Between this
/// value and the limit nothing is decided.
const fn reference(value: &'static str) -> Limit {
    at_most(value).at(Place::BeforeTap).when("Referenzwert vor den Entnahmestellen, § 41 Abs. 3 TrinkwV")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    One1,
    One2,
    Two1,
    Two2,
    Three1,
    Three2,
    Three3,
    /// Colour as seen: annex 3 only has the measured one.
    Perceived,
}

impl Part {
    pub(super) fn source(self) -> &'static str {
        match self {
            Part::One1 => "TrinkwV Anlage 1 Teil I",
            Part::One2 => "TrinkwV Anlage 1 Teil II",
            Part::Two1 => "TrinkwV Anlage 2 Teil I",
            Part::Two2 => "TrinkwV Anlage 2 Teil II",
            Part::Three1 => "TrinkwV Anlage 3 Teil I",
            Part::Three2 => "TrinkwV Anlage 3 Teil II",
            Part::Three3 => "TrinkwV Anlage 3 Teil III",
            Part::Perceived => "TrinkwV § 47 Abs. 1 Nr. 2",
        }
    }

    pub(super) fn duty(self) -> &'static str {
        match self {
            Part::One1 | Part::One2 => {
                "Der Betreiber muss das unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 1 Nr. 3 TrinkwV)."
            }
            Part::Two1 | Part::Two2 => {
                "Der Betreiber muss das unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 1 Nr. 5 TrinkwV)."
            }
            Part::Three1 => {
                "Der Betreiber muss das unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 1 Nr. 7 TrinkwV)."
            }
            Part::Three2 => {
                "Die Untersuchungsstelle muss das unverzüglich dem Gesundheitsamt anzeigen (§ 53 Abs. 1 TrinkwV), \
                 der Betreiber auch, wenn ihm kein Nachweis über diese Anzeige vorliegt (§ 51 Abs. 1 Nr. 1 TrinkwV)."
            }
            Part::Three3 => {
                "Der Betreiber muss die Ursachen im Einzugsgebiet ermitteln und die Wirksamkeit der Aufbereitung \
                 bewerten (§ 36 Abs. 2 TrinkwV)."
            }
            Part::Perceived => {
                "Der Betreiber muss das unverzüglich dem Gesundheitsamt anzeigen (§ 47 Abs. 1 Nr. 2 TrinkwV)."
            }
        }
    }
}

/// Codes of the list `shapth-parameter-einheit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    MgPerL,
    MgO2PerL,
    PerMetre,
    MicroSiemens,
    Ntu,
    /// A plain number: the code for "none", or no unit at all.
    None,
    /// As `None`, but mg/l is also seen, because the parameter list says so.
    Ratio,
    /// The unit says the volume.
    Count,
}

impl Unit {
    pub(super) fn accepts(self, code: Option<&str>) -> bool {
        match self {
            Unit::MgPerL => code == Some("1310"),
            Unit::MgO2PerL => code == Some("1330"),
            Unit::PerMetre => code == Some("1030"),
            Unit::MicroSiemens => code == Some("1420"),
            Unit::Ntu => code == Some("1220"),
            Unit::None => matches!(code, None | Some("9020")),
            Unit::Ratio => matches!(code, None | Some("9020" | "1310")),
            Unit::Count => volume(code).is_some(),
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Unit::MgPerL => "mg/l",
            Unit::MgO2PerL => "mg/l O2",
            Unit::PerMetre => "1/m",
            Unit::MicroSiemens => "µS/cm",
            Unit::Ntu => "NTU",
            Unit::None | Unit::Ratio | Unit::Count => "",
        }
    }
}

/// The volume in ml that the unit of a count names. KBE and MPN count the same (§ 43 TrinkwV).
pub(super) fn volume(unit: Option<&str>) -> Option<u32> {
    match unit? {
        "1180" | "1198" => Some(1),
        "1159" | "1199" => Some(10),
        "1160" | "1200" | "1230" | "1460" => Some(100),
        "1170" => Some(250),
        "1181" | "1430" => Some(1000),
        _ => None,
    }
}

pub(super) fn unit_text(code: &str) -> Option<&'static str> {
    Some(match code {
        "1030" => "1/m",
        "1040" => "Bq/l",
        "1159" => "KBE/10 ml",
        "1160" => "KBE/100 ml",
        "1170" => "KBE/250 ml",
        "1180" => "KBE/ml",
        "1181" => "KBE/l",
        "1182" => "KBE",
        "1198" => "MPN/ml",
        "1199" => "MPN/10 ml",
        "1200" => "MPN/100 ml",
        "1220" => "NTU",
        "1230" => "PFU/100 ml",
        "1290" => "mSv/a",
        "1310" => "mg/l",
        "1330" => "mg/l O2",
        "1420" => "µS/cm",
        "1430" => "in 1 l",
        "1460" => "in 100 ml",
        _ => return None,
    })
}

pub(super) struct Row {
    /// Codes of the list `shapth-parameter`, version 5, chosen by hand: only what the annex means.
    pub(super) parameters: &'static [&'static str],
    pub(super) name: &'static str,
    pub(super) unit: Unit,
    pub(super) part: Part,
    pub(super) limits: &'static [Limit],
}

const fn row(
    parameters: &'static [&'static str],
    name: &'static str,
    unit: Unit,
    part: Part,
    limits: &'static [Limit],
) -> Row {
    Row { parameters, name, unit, part, limits }
}

/// For these the evaluated volume counts, so "none" alone proves nothing.
pub(crate) const LEGIONELLA: &[&str] = &["80047", "80048", "80049", "80050"];

const UNCHANGED: &str = "ohne anormale Veränderung";
const ACCEPTABLE: &str = "für den Verbraucher annehmbar und ohne anormale Veränderung";

/// The annexes 1 to 3. Read it next to the ordinance: one row for each of its rows.
#[rustfmt::skip]
pub(super) static ROWS: &[Row] = &[
    // Anlage 1
    row(&["80001", "80003", "80007", "80035", "80036", "80037", "80038", "80039", "80034", "80040"], "Escherichia coli", Unit::Count, Part::One1, &[
        limit(Bound::Count("0", 100)).at(Place::NotBottled),
        limit(Bound::Count("0", 250)).at(Place::Bottled),
    ]),
    row(&["80002", "80005", "80009", "80043", "80044", "80042"], "Intestinale Enterokokken", Unit::Count, Part::One1, &[
        limit(Bound::Count("0", 100)).at(Place::NotBottled),
        limit(Bound::Count("0", 250)).at(Place::Bottled),
    ]),
    row(&["80006", "80010", "80055", "80053", "80054"], "Pseudomonas aeruginosa", Unit::Count, Part::One2, &[
        limit(Bound::Count("0", 250)).at(Place::Bottled),
    ]),
    // Anlage 2 Teil I
    row(&["99000"], "Acrylamid", Unit::MgPerL, Part::Two1, &[at_most("0.00010")]),
    row(&["21007"], "Benzol", Unit::MgPerL, Part::Two1, &[at_most("0.0010")]),
    row(&["16001"], "Bor", Unit::MgPerL, Part::Two1, &[at_most("1.0")]),
    row(&["12027"], "Bromat", Unit::MgPerL, Part::Two1, &[at_most("0.010")]),
    row(&["15020"], "Chrom", Unit::MgPerL, Part::Two1, &[
        at_most("0.025").until(january_12(2030)),
        at_most("0.0050").from(january_12(2030)),
    ]),
    row(&["12002"], "Cyanid", Unit::MgPerL, Part::Two1, &[at_most("0.050")]),
    row(&["25005"], "1,2-Dichlorethan", Unit::MgPerL, Part::Two1, &[at_most("0.0030")]),
    row(&["12025"], "Fluorid", Unit::MgPerL, Part::Two1, &[at_most("1.5")]),
    row(&["70000"], "Microcystin-LR", Unit::MgPerL, Part::Two1, &[at_most("0.0010").from(january_12(2026))]),
    row(&["12005", "12030"], "Nitrat", Unit::MgPerL, Part::Two1, &[at_most("50")]),
    row(&["12007"], "Summe Nitrat/50 + Nitrit/3", Unit::Ratio, Part::Two1, &[at_most("1")]),
    row(&["30007"], "Aldrin", Unit::MgPerL, Part::Two1, &[at_most("0.000030")]),
    row(&["30009"], "Dieldrin", Unit::MgPerL, Part::Two1, &[at_most("0.000030")]),
    row(&["30006"], "Heptachlor", Unit::MgPerL, Part::Two1, &[at_most("0.000030")]),
    row(&["30016"], "Heptachlorepoxid", Unit::MgPerL, Part::Two1, &[at_most("0.000030")]),
    row(&["30003"], "Pestizide-gesamt", Unit::MgPerL, Part::Two1, &[at_most("0.00050")]),
    row(&["33001"], "Summe PFAS-20", Unit::MgPerL, Part::Two1, &[at_most("0.00010").from(january_12(2026))]),
    row(&["33000"], "Summe PFAS-4", Unit::MgPerL, Part::Two1, &[at_most("0.000020").from(january_12(2028))]),
    row(&["15029"], "Quecksilber", Unit::MgPerL, Part::Two1, &[at_most("0.0010")]),
    row(&["15053"], "Selen", Unit::MgPerL, Part::Two1, &[at_most("0.010")]),
    row(&["25017"], "Summe Tetrachlorethen und Trichlorethen", Unit::MgPerL, Part::Two1, &[at_most("0.010")]),
    row(&["15055"], "Uran", Unit::MgPerL, Part::Two1, &[at_most("0.010")]),
    // Anlage 2 Teil II
    row(&["15018"], "Antimon", Unit::MgPerL, Part::Two2, &[at_most("0.0050")]),
    row(&["15017"], "Arsen", Unit::MgPerL, Part::Two2, &[
        at_most("0.010").until(january_12(2028)),
        at_most("0.010").from(january_12(2028)).until(january_12(2036)).when("Anlage vor dem 12.01.2028 in Betrieb"),
        at_most("0.0040").from(january_12(2028)).until(january_12(2036)).when("Anlage ab dem 12.01.2028 in Betrieb"),
        at_most("0.0040").from(january_12(2036)),
    ]),
    row(&["22016"], "Benzo(a)pyren", Unit::MgPerL, Part::Two2, &[at_most("0.000010")]),
    row(&["64002"], "Bisphenol A", Unit::MgPerL, Part::Two2, &[at_most("0.0025").from(january_12(2024))]),
    row(&["15015"], "Blei", Unit::MgPerL, Part::Two2, &[
        at_most("0.010").until(january_12(2028)),
        at_most("0.0050").from(january_12(2028)),
    ]),
    row(&["15028"], "Cadmium", Unit::MgPerL, Part::Two2, &[at_most("0.0030")]),
    row(&["53000"], "Chlorat", Unit::MgPerL, Part::Two2, &[
        at_most("0.070").when("im Regelfall"),
        at_most("0.20").when("bei zeitweiser Dosierung"),
        at_most("0.70").when("kurzzeitig zur Gefahrenabwehr"),
        reference("0.020"),
    ]),
    row(&["53001"], "Chlorit", Unit::MgPerL, Part::Two2, &[at_most("0.20"), reference("0.060")]),
    row(&["64000"], "Epichlorhydrin", Unit::MgPerL, Part::Two2, &[at_most("0.00010")]),
    row(&["51000"], "Halogenessigsäuren (HAA-5)", Unit::MgPerL, Part::Two2, &[
        at_most("0.060").from(january_12(2026)),
        reference("0.010").from(january_12(2026)),
    ]),
    row(&["15025"], "Kupfer", Unit::MgPerL, Part::Two2, &[at_most("2.0")]),
    row(&["15038"], "Nickel", Unit::MgPerL, Part::Two2, &[at_most("0.020")]),
    row(&["12006"], "Nitrit", Unit::MgPerL, Part::Two2, &[
        at_most("0.50").at(Place::NotWorks),
        at_most("0.10").at(Place::Works),
    ]),
    row(&["22001"], "Summe PAK", Unit::MgPerL, Part::Two2, &[at_most("0.00010")]),
    row(&["52007"], "Summe Trihalogenmethane (THM)", Unit::MgPerL, Part::Two2, &[
        at_most("0.050"),
        reference("0.010"),
    ]),
    row(&["25000"], "Vinylchlorid", Unit::MgPerL, Part::Two2, &[at_most("0.00050")]),
    // Anlage 3 Teil I
    row(&["15011"], "Aluminium", Unit::MgPerL, Part::Three1, &[at_most("0.200")]),
    row(&["99009"], "Ammonium", Unit::MgPerL, Part::Three1, &[at_most("0.50")]),
    row(&["11013"], "Calcitlösekapazität", Unit::MgPerL, Part::Three1, &[
        at_most("5").when("im Regelfall"),
        at_most("10").when("hinter der Mischung von Wasser aus mehreren Wasserwerken"),
        limit(Bound::Open).when("erfüllt, wenn der pH-Wert am Wasserwerksausgang mindestens 7,7 ist"),
    ]),
    row(&["12029"], "Chlorid", Unit::MgPerL, Part::Three1, &[at_most("250")]),
    row(&["80013", "80024", "80025"], "Clostridium perfringens", Unit::Count, Part::Three1, &[limit(Bound::Count("0", 100))]),
    row(&["80000", "80004", "80008", "80028", "80029", "80030", "80031", "80032", "80026", "80027"], "Coliforme Bakterien", Unit::Count, Part::Three1, &[
        limit(Bound::Count("0", 100)).at(Place::NotBottled),
        limit(Bound::Count("0", 250)).at(Place::Bottled),
    ]),
    row(&["15035"], "Eisen", Unit::MgPerL, Part::Three1, &[at_most("0.200")]),
    row(&["11015", "11032"], "Elektrische Leitfähigkeit bei 25 °C", Unit::MicroSiemens, Part::Three1, &[at_most("2790")]),
    row(&["11004"], "Färbung (Absorption bei 436 nm)", Unit::PerMetre, Part::Three1, &[at_most("0.5")]),
    row(&["10001", "10002", "10003", "10004"], "Färbung", Unit::None, Part::Perceived, &[limit(Bound::Words("ohne wahrnehmbare nachteilige Veränderung"))]),
    row(&["10011", "10012", "10013", "10014", "10015", "10016", "10017", "10025", "10026"], "Geruch", Unit::None, Part::Three1, &[limit(Bound::Words(ACCEPTABLE))]),
    row(&["10019", "10020", "10021", "10022", "10023", "10024"], "Geschmack", Unit::None, Part::Three1, &[limit(Bound::Words(ACCEPTABLE))]),
    row(&["80011"], "Koloniezahl bei 22 °C (DIN EN ISO 6222)", Unit::Count, Part::Three1, &[
        limit(Bound::Words(UNCHANGED)).at(Place::NotBottled),
        limit(Bound::Count("100", 1)).at(Place::Bottled),
    ]),
    row(&["80012"], "Koloniezahl bei 36 °C (DIN EN ISO 6222)", Unit::Count, Part::Three1, &[
        limit(Bound::Words(UNCHANGED)).at(Place::NotBottled),
        limit(Bound::Count("20", 1)).at(Place::Bottled),
    ]),
    row(&["80045"], "Koloniezahl bei 22 °C (§ 43 Abs. 3 TrinkwV)", Unit::Count, Part::Three1, &[
        limit(Bound::Count("100", 1)).when("an der Entnahmestelle des Verbrauchers"),
        limit(Bound::Count("20", 1)).at(Place::Works).when("nach der Aufbereitung im desinfizierten Wasser"),
        limit(Bound::Count("1000", 1)).at(Place::NotBottled).when("Eigenwasserversorgung oder Speicher einer mobilen Anlage"),
    ]),
    row(&["80046"], "Koloniezahl bei 36 °C (§ 43 Abs. 3 TrinkwV)", Unit::Count, Part::Three1, &[
        limit(Bound::Count("100", 1)).at(Place::NotBottled),
        limit(Bound::Count("20", 1)).at(Place::Bottled),
    ]),
    row(&["15031"], "Mangan", Unit::MgPerL, Part::Three1, &[at_most("0.050")]),
    row(&["15001"], "Natrium", Unit::MgPerL, Part::Three1, &[at_most("200")]),
    row(&["99055"], "Organisch gebundener Kohlenstoff (TOC)", Unit::MgPerL, Part::Three1, &[limit(Bound::Words(UNCHANGED))]),
    row(&["99060"], "Oxidierbarkeit", Unit::MgO2PerL, Part::Three1, &[at_most("5.0")]),
    row(&["12022"], "Sulfat", Unit::MgPerL, Part::Three1, &[at_most("250")]),
    row(&["11028", "11043"], "Trübung", Unit::Ntu, Part::Three1, &[
        at_most("1.0"),
        limit(Bound::Open).at(Place::NotWorks).when("eingehalten, wenn der Wert am Wasserwerksausgang eingehalten ist"),
    ]),
    row(&["11008", "11009", "11034"], "pH-Wert", Unit::None, Part::Three1, &[limit(Bound::Between("6.5", "9.5"))]),
    // Anlage 3 Teil II und III
    row(LEGIONELLA, "Legionella spec.", Unit::Count, Part::Three2, &[limit(Bound::Reached("100", 100))]),
    row(&["80021"], "Somatische Coliphagen", Unit::Count, Part::Three3, &[limit(Bound::Count("50", 100))]),
];

/// The volume in ml that the name of a count already says. The unit must agree.
#[rustfmt::skip]
pub(super) static VOLUMES: &[(&[&str], u32)] = &[
    (&["80011", "80012", "80025", "80030", "80032", "80037", "80039", "80044", "80045", "80046", "80050"], 1),
    (&["80024", "80028", "80031", "80035", "80038", "80043", "80047"], 10),
    (&["80000", "80001", "80002", "80007", "80008", "80009", "80010", "80013", "80021", "80048", "80055", "80027", "80040", "80054"], 100),
    (&["80003", "80004", "80005", "80006"], 250),
    (&["80029", "80036", "80049", "80026", "80034", "80042", "80053"], 1000),
];

/// Looked at, and the annexes 1 to 3 have no limit for it.
#[rustfmt::skip]
pub(super) static WITHOUT: &[(&str, &str)] = &[
    ("11000", "Wassertemperatur vor Ort"), ("11001", "Wassertemperatur im Labor"),
    ("11022", "Säurekapazität bis pH 4,3"), ("11023", "Basekapazität bis pH 4,3"),
    ("11025", "Säurekapazität bis pH 8,2"), ("11026", "Basekapazität bis pH 8,2"),
    ("11035", "Temperatur zur Basekapazität"), ("11036", "Temperatur zur Basekapazität"),
    ("11037", "Temperatur zur Säurekapazität"), ("11038", "Temperatur zur Säurekapazität"),
    ("11039", "Temperatur zum pH-Wert"), ("11040", "Temperatur zur Färbung"),
    ("11041", "Temperatur zur Leitfähigkeit"), ("11042", "Höchste Temperatur an der Entnahmestelle"),
    ("12008", "Phosphat"), ("12009", "Phosphor"), ("12010", "Ortho-Phosphat"), ("12011", "Ortho-Phosphat als P"),
    ("14000", "Gesamthärte"), ("14001", "Summe Erdalkalien"), ("14002", "Summe Erdalkalien, berechnet"),
    ("14003", "Carbonathärte"), ("14004", "Härtebereich"), ("14005", "Gesamthärte"),
    ("15000", "Lithium"), ("15002", "Kalium"), ("15007", "Magnesium"), ("15008", "Calcium"),
    ("15009", "Strontium"), ("15010", "Barium"), ("15027", "Zink"),
    ("11005", "Spektraler Absorptionskoeffizient bei 254 nm"), ("11012", "Sättigungsindex"),
    ("11030", "Calcitabscheidekapazität"), ("11044", "Volumen bis zur höchsten Temperatur"),
    ("11045", "Zeit bis zur höchsten Temperatur"),
    ("17000", "Kohlendioxid"), ("17001", "Kohlendioxid, berechnet"),
    ("17002", "Hydrogencarbonat"), ("17003", "Carbonat"),
    ("17006", "Sauerstoff vor Ort"), ("17009", "Sauerstoff im Labor"), ("17008", "Sauerstoffsättigung"),
    ("17013", "Chlor, gesamt"), ("17014", "Chlor, frei"), ("17015", "Chlor, gebunden"),
    ("17016", "Chlor, gesamt"), ("17017", "Chlor, frei"), ("17018", "Chlor, gebunden"),
    ("80061", "Volumen zur Berechnung von Legionella spec."), ("80062", "Volumen zur Berechnung von Pseudomonas aeruginosa"),
    ("99002", "Siliciumdioxid"), ("99056", "Gelöster organisch gebundener Kohlenstoff (DOC)"),
];

/// Not what the annex means, though the name is close. Decided by hand.
#[rustfmt::skip]
pub(super) static LOOK_ALIKES: &[(&[&str], &str)] = &[
    (&["99007"], "Der Grenzwert gilt für Nitrat, nicht für Nitrat-Stickstoff."),
    (&["99008"], "Der Grenzwert gilt für Nitrit, nicht für Nitrit-Stickstoff."),
    (&["99010", "99013"], "Der Grenzwert gilt für Ammonium, nicht für Ammonium-Stickstoff."),
    (&["12003", "12004"], "Der Grenzwert gilt für Cyanid gesamt."),
    (&["15021", "15022", "12001"], "Der Grenzwert gilt für Chrom gesamt."),
    (&["15030"], "Der Grenzwert gilt für Quecksilber gesamt."),
    (&["15036"], "Der Grenzwert gilt für Eisen gesamt."),
    (&["15059", "15060", "15061", "15064", "15065", "15067", "15070", "15071", "15073"], "Der Grenzwert gilt für den Gesamtgehalt, nicht für den gelösten Anteil."),
    (&["15062", "15063", "15066", "15068", "15072"], "Der Grenzwert gilt für den Messwert, nicht für den nach Stagnation normierten Wert."),
    (&["11016", "11017", "11018", "11033"], "Der Grenzwert gilt bei 25 °C. Dieser Wert müsste erst umgerechnet werden."),
    (&["11010", "11019", "11020", "11021"], "Der Grenzwert gilt für den gemessenen pH-Wert."),
    (&["22000", "22012", "22032"], "Der Grenzwert gilt für die Summe der vier PAK nach TrinkwV."),
    (&["30039", "30044", "30040"], "Der Grenzwert gilt für Heptachlorepoxid insgesamt und für Heptachlor, jeweils einzeln."),
    (&["11002", "11003", "11006"], "Der Grenzwert der Färbung gilt für den Absorptionskoeffizienten bei 436 nm."),
    (&["11031"], "Der Grenzwert gilt für die Calcitlösekapazität als Zahl."),
    (&["99059", "99113"], "Der Grenzwert gilt für die Oxidierbarkeit in mg/l O2."),
    (&["11007", "10005", "10006", "10007", "10008", "10009", "10010"], "Der Grenzwert der Trübung gilt für den Messwert in NTU."),
    (&["80018", "80019", "80020"], "Der Maßnahmenwert gilt für Legionella spec. insgesamt, nicht für eine Serogruppe."),
    (&["80051", "80052"], "Aus dem Befund geht kein Volumen hervor."),
];

/// The value is always a class, "found" or "not found" in the volume of the name, and never a number.
pub(super) const CLASSES: &[&str] = &["80026", "80027", "80034", "80040", "80042", "80053", "80054"];

/// Words of the annexes. A parameter with one of them in its name, but in no table here, is left open:
/// a newer list may have a new code for something with a limit.
#[rustfmt::skip]
pub(super) const WORDS: &[&str] = &[
    "coli", "enterokokken", "pseudomonas", "clostridium", "coliforme", "legionella", "legionellen", "coliphagen", "koloniezahl",
    "acrylamid", "benzol", "bor", "bromat", "chrom", "cyanid", "1,2-dichlorethan", "fluorid", "microcystin-lr", "nitrat",
    "aldrin", "dieldrin", "heptachlor", "heptachlorepoxid", "pestizide-gesamt", "pestizide", "pfas-20", "pfas-4", "pfas",
    "quecksilber", "selen", "tetrachlorethen", "trichlorethen", "uran", "antimon", "arsen", "benzo(a)pyren", "bisphenol",
    "blei", "cadmium", "chlorat", "chlorit", "epichlorhydrin", "halogenessigsäuren", "haa-5", "kupfer", "nickel", "nitrit",
    "pak", "trihalogenmethane", "thm", "vinylchlorid", "aluminium", "ammonium", "calcitlösekapazität", "chlorid", "eisen",
    "leitfähigkeit", "färbung", "geruch", "geschmack", "mangan", "natrium", "toc", "oxidierbarkeit", "sulfat", "trübung",
    "ph-wert",
];

/// Sums with a limit, by code, and what is in them. A substance alone has no limit, but nitrate and
/// nitrite, which have their own too.
#[rustfmt::skip]
pub(super) static SUMS: &[(&str, &[(&str, &str)])] = &[
    (NITRATE_AND_NITRITE, &[("12005", "Nitrat"), ("12006", "Nitrit")]),
    ("33001", &[
        ("33013", "PFBA"), ("33012", "PFPeA"), ("33004", "PFHxA"), ("33005", "PFHpA"), ("33002", "PFOA"),
        ("33006", "PFNA"), ("33007", "PFDA"), ("33015", "PFUnDA"), ("33009", "PFDoDA"), ("33027", "PFTrDA"),
        ("33011", "PFBS"), ("33021", "PFPeS"), ("33010", "PFHxS"), ("33020", "PFHpS"), ("33003", "PFOS"),
        ("33041", "PFNS"), ("33014", "PFDS"), ("33053", "PFUnDS"), ("33054", "PFDoDS"), ("33055", "PFTrDS"),
    ]),
    ("33000", &[("33002", "PFOA"), ("33006", "PFNA"), ("33010", "PFHxS"), ("33003", "PFOS")]),
    ("25017", &[("25015", "Trichlorethen"), ("25016", "Tetrachlorethen")]),
    ("51000", &[
        ("51001", "Monochloressigsäure"), ("51006", "Dichloressigsäure"), ("51002", "Trichloressigsäure"),
        ("51003", "Monobromessigsäure"), ("51004", "Dibromessigsäure"),
    ]),
    (PAH, &[
        ("22014", "Benzo(b)fluoranthen"), ("22015", "Benzo(k)fluoranthen"), ("22018", "Benzo(ghi)perylen"),
        ("22017", "Indeno(1,2,3-cd)pyren"), (B_AND_K, "Summe Benzo(b)- und Benzo(k)fluoranthen"),
    ]),
    ("52007", &[
        ("52000", "Trichlormethan (Chloroform)"), ("52005", "Bromdichlormethan"), ("52006", "Dibromchlormethan"),
        ("52001", "Tribrommethan (Bromoform)"),
    ]),
];

/// Nitrate/50 + nitrite/3 must not be more than 1; without fractions: 3 · nitrate + 50 · nitrite ≤ 150.
pub(super) const NITRATE_AND_NITRITE: &str = "12007";

pub(super) const PAH: &str = "22001";

/// Two of the four PAH in one number: it can stand for both.
pub(super) const B_AND_K: &str = "22031";

pub(super) const ALL_PESTICIDES: &str = "30003";

/// A pesticide with the limit for each; the list says which parameters are some.
pub(super) static PESTICIDE: Row = row(&[], "Pestizid", Unit::MgPerL, Part::Two1, &[at_most("0.00010")]);

pub(super) fn row_of(code: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.parameters.contains(&code))
}

/// The first number of a row, which is the regular one.
pub(super) fn limit_of(row: &Row) -> Option<Decimal> {
    row.limits.iter().find_map(|l| match l.bound {
        Bound::AtMost(limit) => Decimal::parse(limit),
        _ => None,
    })
}
