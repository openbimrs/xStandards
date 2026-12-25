//! What a zoning plan (Bebauungsplan) stipulates for a building.
//!
//! The views here read the properties that limit a building out of any
//! feature that carries them, and say how each is meant: `Z` is the greatest
//! number of full storeys, `Zzwingend` the prescribed one, and a height
//! without a point of reference is no limit at all but the range of heights
//! in which the feature applies. The meanings are those of the object
//! catalogues of XPlanGML 5.0 to 6.1 and of the conformity conditions,
//! chapters 4.2, 4.3 and 4.5
//! (<https://xleitstelle.de/xplanung/releases-xplanung>).
//!
//! What cannot be read is reported as an [`Issue`], and properties that no
//! view interprets are listed by name: a caller can tell "the plan says
//! nothing" from "the plan says something else".

use crate::document::text_of;
use crate::gml::Location;
use crate::xml::{Element, GML};
use crate::{Document, Feature, Version};

/// A value from a code list, with its meaning where this crate knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Code {
    /// The code as the file gives it.
    pub code: String,
    /// What it means in the version of the document, as a fixed English
    /// word. `None` for a code this crate does not know.
    pub meaning: Option<&'static str>,
}

/// What a limit is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
#[non_exhaustive]
pub enum Quantity {
    /// Grundflaechenzahl: covered area per plot area (`GRZ`).
    CoverageRatio,
    /// Covered area per plot area as set apart from the general rule of
    /// § 19 (4) BauNVO (`GRZ_Abw`).
    CoverageRatioDeviating,
    /// Grundflaeche in m² (`GR`).
    CoverageArea,
    /// Geschossflaechenzahl: floor area per plot area (`GFZ`).
    FloorAreaRatio,
    /// Geschossflaeche in m² (`GF`).
    FloorArea,
    /// Baumassenzahl: building volume per plot area, m³/m² (`BMZ`).
    VolumeRatio,
    /// Baumasse in m³ (`BM`).
    Volume,
    /// Full storeys above ground (`Z`).
    FullStoreys,
    /// Set-back full storeys allowed in addition (`Z_Staffel`).
    SetBackStoreys,
    /// Full storeys in the roof allowed in addition (`Z_Dach`).
    RoofStoreys,
    /// Storeys below ground (`ZU`).
    BasementStoreys,
    /// Dwellings in a residential building (`MaxZahlWohnungen`).
    Dwellings,
    /// Area of the building plot in m² (`Fmin`, `Fmax`).
    PlotArea,
    /// Width of the building plot in m (`Bmin`, `Bmax`).
    PlotWidth,
    /// Depth of the building plot in m (`Tmin`, `Tmax`).
    PlotDepth,
    /// Sales area in m² (`VF`).
    SalesArea,
    /// Building depth in m, measured from the line that carries it
    /// (`bautiefe`).
    BuildingDepth,
    /// Slope of the roof in degrees (`DN`).
    RoofPitch,
    /// Direction of the ridge in degrees (`FR`).
    RidgeDirection,
}

/// In which direction a value limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Bound {
    /// At least this much.
    Minimum,
    /// At most this much.
    Maximum,
    /// Exactly this much.
    Exact,
    /// At most this much where an exception is granted.
    MaximumByException,
}

/// The unit a value is in; ratios and counts have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Unit {
    /// Metres.
    #[cfg_attr(feature = "serde", serde(rename = "m"))]
    Metre,
    /// Square metres.
    #[cfg_attr(feature = "serde", serde(rename = "m2"))]
    SquareMetre,
    /// Cubic metres.
    #[cfg_attr(feature = "serde", serde(rename = "m3"))]
    CubicMetre,
    /// Degrees.
    #[cfg_attr(feature = "serde", serde(rename = "deg"))]
    Degree,
}

/// A number the plan sets.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Limit {
    /// What it is about.
    pub quantity: Quantity,
    /// Whether it is a minimum, a maximum or prescribed.
    pub bound: Bound,
    /// The value.
    pub value: f64,
    /// Its unit.
    pub unit: Option<Unit>,
    /// The property it was read from.
    pub property: String,
}

/// A height the plan sets for a point of the building.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Height {
    /// Whether it is a minimum, a maximum or prescribed.
    pub bound: Bound,
    /// The height in metres.
    pub metres: f64,
    /// The point of the building it holds for, such as the ridge.
    pub point: Option<Code>,
    /// The point in words: a point of its own where `point` is `None`,
    /// otherwise a clarification.
    pub point_text: Option<String>,
    /// What it is measured from.
    pub datum: Option<Code>,
    /// What it is measured from in words, where no code fits.
    pub datum_text: Option<String>,
}

/// The heights between which a feature applies.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HeightRange {
    /// From this height in metres.
    pub from: Option<f64>,
    /// Up to this height in metres.
    pub to: Option<f64>,
    /// What the heights are measured from.
    pub datum: Option<Code>,
    /// The same in words, where no code fits.
    pub datum_text: Option<String>,
}

/// What the plan says about the roof. Several mean alternatives.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Roof {
    /// The permitted shapes; empty where none is set.
    pub shapes: Vec<Code>,
    /// Shapes that are ruled out.
    pub excluded: Vec<Code>,
    /// Limits of the slope.
    pub pitch: Vec<Limit>,
    /// Heights set for the roof.
    pub heights: Vec<Height>,
}

/// Something in the file that could not be read as the standard means it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Issue {
    /// The property.
    pub property: String,
    /// What is wrong with it.
    pub detail: String,
}

/// What one feature of a plan stipulates.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Stipulations {
    /// `gml:id` of the feature.
    pub id: Option<String>,
    /// Its class.
    pub class: String,
    /// The section of the plan it belongs to.
    pub section: Option<String>,
    /// Its legal character, and with it whether it binds.
    pub legal_character: Option<Code>,
    /// `Some(true)` for a stipulation of a zoning plan, `Some(false)` for a
    /// note, a label or a take-over from another plan, `None` where the
    /// file does not say.
    pub binding: Option<bool>,
    /// The vertical level; 0 is the ground.
    pub level: Option<i64>,
    /// Whether it holds only from, or only until, some event or date.
    pub conditional: bool,
    /// Kind of building area in general (`allgArtDerBaulNutzung`).
    pub land_use: Option<Code>,
    /// Kind of building area in particular (`besondereArtDerBaulNutzung`).
    pub building_area: Option<Code>,
    /// Open, closed or deviating construction (`bauweise`).
    pub construction: Option<Code>,
    /// Permitted kinds of houses (`bebauungsArt`).
    pub houses: Option<Code>,
    /// The first and the last storey it applies to; 0 is the ground floor.
    pub storeys: Option<(Option<i64>, Option<i64>)>,
    /// The heights it applies between.
    pub height_ranges: Vec<HeightRange>,
    /// The numbers it sets.
    pub limits: Vec<Limit>,
    /// The heights it sets.
    pub heights: Vec<Height>,
    /// The roofs it permits.
    pub roofs: Vec<Roof>,
    /// The texts that belong to it, by `gml:id`.
    pub texts: Vec<String>,
    /// Its inscription or text.
    pub text: Option<String>,
    /// Properties with a value that no field here interprets.
    pub uninterpreted: Vec<String>,
    /// What could not be read.
    pub issues: Vec<Issue>,
}

/// A feature that holds a position, with what it stipulates.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RuleAt {
    /// Whether the position is inside or on the boundary.
    pub location: Location,
    /// What the feature stipulates.
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub stipulations: Stipulations,
}

/// What holds at a position.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RulesAt {
    /// The features there, in document order.
    pub features: Vec<RuleAt>,
    /// Features that might be there, but whose geometry cannot be read.
    pub issues: Vec<Issue>,
}

/// Another plan that changes this one, or is changed by it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LinkedPlan {
    /// Its name.
    pub name: Option<String>,
    /// Its number.
    pub number: Option<String>,
    /// How the one changes the other.
    pub change: Option<Code>,
}

/// A municipality a plan is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Municipality {
    /// Amtlicher Gemeindeschluessel.
    pub ags: Option<String>,
    /// Its name.
    pub name: Option<String>,
    /// The district.
    pub district: Option<String>,
}

/// The edition of a law a plan is based on.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LegalBasis {
    /// Its name or a description.
    pub name: Option<String>,
    /// The date of the edition, as `YYYY-MM-DD`.
    pub date: Option<String>,
}

/// A document the plan refers to, such as the scan of the drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ExternalReference {
    /// Its name.
    pub name: Option<String>,
    /// Where it is.
    pub url: Option<String>,
    /// The code of its kind.
    pub kind: Option<String>,
}

/// A zoning plan as a whole.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Plan {
    /// `gml:id` of the plan.
    pub id: Option<String>,
    /// Its name.
    pub name: Option<String>,
    /// Its number.
    pub number: Option<String>,
    /// The municipalities it is for.
    pub municipalities: Vec<Municipality>,
    /// Kinds of plan.
    pub kinds: Vec<Code>,
    /// Where it stands in the procedure.
    pub status: Option<Code>,
    /// The day the bylaw was adopted.
    pub adopted: Option<String>,
    /// The day it came into force.
    pub in_force_since: Option<String>,
    /// The day it ceased to be in force.
    pub ended: Option<String>,
    /// The edition of the BauNVO it applies.
    pub baunvo: Option<LegalBasis>,
    /// Reference height in metres that relative heights may refer to.
    pub reference_height: Option<f64>,
    /// Plans it changes.
    pub changes: Vec<LinkedPlan>,
    /// Plans that change it: read them before relying on this one.
    pub changed_by: Vec<LinkedPlan>,
    /// Its sections, by `gml:id`.
    pub sections: Vec<String>,
    /// The texts that hold for all of it, by `gml:id`.
    pub texts: Vec<String>,
    /// Documents it refers to.
    pub references: Vec<ExternalReference>,
    /// What could not be read.
    pub issues: Vec<Issue>,
}

/// A text of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Text {
    /// `gml:id` of the text.
    pub id: Option<String>,
    /// Its key, such as `1.2`.
    pub key: Option<String>,
    /// The words.
    pub text: Option<String>,
    /// The document that holds the words instead.
    pub reference: Option<ExternalReference>,
    /// The legal basis it names.
    pub legal_basis: Option<String>,
    /// Its legal character.
    pub legal_character: Option<Code>,
}

use Bound::{Exact, Maximum, MaximumByException, Minimum};
use Quantity as Q;

const LIMITS: &[(&str, Quantity, Bound)] = &[
    ("GRZ", Q::CoverageRatio, Maximum),
    ("GRZmin", Q::CoverageRatio, Minimum),
    ("GRZmax", Q::CoverageRatio, Maximum),
    ("GRZ_Ausn", Q::CoverageRatio, MaximumByException),
    ("GRZ_Abw", Q::CoverageRatioDeviating, Maximum),
    ("GR", Q::CoverageArea, Maximum),
    ("GRmin", Q::CoverageArea, Minimum),
    ("GRmax", Q::CoverageArea, Maximum),
    ("GR_Ausn", Q::CoverageArea, MaximumByException),
    ("GFZ", Q::FloorAreaRatio, Maximum),
    ("GFZmin", Q::FloorAreaRatio, Minimum),
    ("GFZmax", Q::FloorAreaRatio, Maximum),
    ("GFZ_Ausn", Q::FloorAreaRatio, MaximumByException),
    ("GF", Q::FloorArea, Maximum),
    ("GFmin", Q::FloorArea, Minimum),
    ("GFmax", Q::FloorArea, Maximum),
    ("GF_Ausn", Q::FloorArea, MaximumByException),
    ("BMZ", Q::VolumeRatio, Maximum),
    ("BMZ_Ausn", Q::VolumeRatio, MaximumByException),
    ("BM", Q::Volume, Maximum),
    ("BM_Ausn", Q::Volume, MaximumByException),
    ("Z", Q::FullStoreys, Maximum),
    ("Zmin", Q::FullStoreys, Minimum),
    ("Zmax", Q::FullStoreys, Maximum),
    ("Zzwingend", Q::FullStoreys, Exact),
    ("Z_Ausn", Q::FullStoreys, MaximumByException),
    ("Z_Staffel", Q::SetBackStoreys, Maximum),
    ("Z_Dach", Q::RoofStoreys, Maximum),
    ("ZU", Q::BasementStoreys, Maximum),
    ("ZUmin", Q::BasementStoreys, Minimum),
    ("ZUmax", Q::BasementStoreys, Maximum),
    ("ZUzwingend", Q::BasementStoreys, Exact),
    ("ZU_Ausn", Q::BasementStoreys, MaximumByException),
    ("MaxZahlWohnungen", Q::Dwellings, Maximum),
    ("Fmin", Q::PlotArea, Minimum),
    ("Fmax", Q::PlotArea, Maximum),
    ("Bmin", Q::PlotWidth, Minimum),
    ("Bmax", Q::PlotWidth, Maximum),
    ("Tmin", Q::PlotDepth, Minimum),
    ("Tmax", Q::PlotDepth, Maximum),
    ("VF", Q::SalesArea, Maximum),
    ("bautiefe", Q::BuildingDepth, Maximum),
    ("FR", Q::RidgeDirection, Exact),
];

const PITCH: &[(&str, Quantity, Bound)] = &[
    ("DN", Q::RoofPitch, Maximum),
    ("DNmin", Q::RoofPitch, Minimum),
    ("DNmax", Q::RoofPitch, Maximum),
    ("DNzwingend", Q::RoofPitch, Exact),
    // 5.x spells the property of the feature itself this way.
    ("DNZwingend", Q::RoofPitch, Exact),
];

/// Read into a field of their own, or administrative: not "uninterpreted".
const HANDLED: &[&str] = &[
    "position",
    "flaechenschluss",
    "gehoertZuBereich",
    "wirdDargestelltDurch",
    "uuid",
    "rechtscharakter",
    "ebene",
    "startBedingung",
    "endeBedingung",
    "allgArtDerBaulNutzung",
    "besondereArtDerBaulNutzung",
    "bauweise",
    "bebauungsArt",
    "geschossMin",
    "geschossMax",
    "hoehenangabe",
    "dachgestaltung",
    "dachform",
    "refTextInhalt",
    "abweichungText",
    "text",
    "aufschrift",
    "massstabFaktor",
    "skalierung",
    "baugrenze",
    "baulinie",
];

impl Quantity {
    fn unit(self) -> Option<Unit> {
        match self {
            Self::CoverageArea | Self::FloorArea | Self::PlotArea | Self::SalesArea => {
                Some(Unit::SquareMetre)
            }
            Self::Volume => Some(Unit::CubicMetre),
            Self::PlotWidth | Self::PlotDepth | Self::BuildingDepth => Some(Unit::Metre),
            Self::RoofPitch | Self::RidgeDirection => Some(Unit::Degree),
            _ => None,
        }
    }

    fn is_count(self) -> bool {
        matches!(
            self,
            Self::FullStoreys
                | Self::SetBackStoreys
                | Self::RoofStoreys
                | Self::BasementStoreys
                | Self::Dwellings
        )
    }
}

impl Unit {
    /// Whether `uom` is a notation of this unit in the conformity
    /// conditions (2.1.2.1).
    fn is(self, uom: &str) -> bool {
        let short = uom.strip_prefix("urn:adv:uom:").unwrap_or(uom);
        short
            == match self {
                Self::Metre => "m",
                Self::SquareMetre => "m2",
                Self::CubicMetre => "m3",
                Self::Degree => "grad",
            }
    }
}

/// Reads a number and checks that its unit is the one it must be in: a value
/// in another unit is an issue, never a silently wrong limit.
fn number(e: &Element, unit: Option<Unit>, count: bool) -> Result<Option<f64>, String> {
    let t = e.text();
    if t.is_empty() || e.is_nil() {
        return Ok(None);
    }
    let v: f64 = t
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
        .ok_or_else(|| format!("{t:?} is not a number"))?;
    if v < 0.0 {
        return Err(format!("{t} is negative"));
    }
    if count && v.fract() != 0.0 {
        return Err(format!("{t} is not a whole number"));
    }
    match (unit, e.attribute("", "uom")) {
        (None, _) => Ok(Some(v)),
        (Some(u), Some(uom)) if u.is(uom.trim()) => Ok(Some(v)),
        (Some(_), Some(uom)) => Err(format!("{t} in the unit {uom:?}")),
        (Some(_), None) => Err(format!("{t} without a unit")),
    }
}

struct Reading<'a> {
    version: Version,
    issues: &'a mut Vec<Issue>,
}

impl Reading<'_> {
    fn issue(&mut self, property: &str, detail: String) {
        self.issues.push(Issue {
            property: property.to_owned(),
            detail,
        });
    }

    fn value(&mut self, e: &Element, unit: Option<Unit>, count: bool) -> Option<f64> {
        match number(e, unit, count) {
            Ok(v) => v,
            Err(d) => {
                self.issue(&e.name.local, d);
                None
            }
        }
    }

    fn integer(&mut self, e: &Element, property: &str) -> Option<i64> {
        let t = text_of(e, property)?;
        let value = t.parse().ok();
        if value.is_none() {
            self.issue(property, format!("{t:?} is not a whole number"));
        }
        value
    }

    fn limits(&mut self, e: &Element, table: &[(&str, Quantity, Bound)]) -> Vec<Limit> {
        let mut out = Vec::new();
        for p in e.children() {
            let Some((_, quantity, bound)) = table.iter().find(|(n, ..)| *n == p.name.local) else {
                continue;
            };
            if let Some(value) = self.value(p, quantity.unit(), quantity.is_count()) {
                let (quantity, bound) = (*quantity, *bound);
                out.push(Limit {
                    quantity,
                    bound,
                    value,
                    unit: quantity.unit(),
                    property: p.name.local.clone(),
                });
            }
        }
        out
    }

    fn code(&self, e: &Element, property: &str, list: List) -> Option<Code> {
        text_of(e, property).map(|code| list.code(code, self.version))
    }

    fn codes(&self, e: &Element, property: &str, list: List) -> Vec<Code> {
        e.named(property)
            .map(Element::text)
            .filter(|t| !t.is_empty())
            .map(|code| list.code(code, self.version))
            .collect()
    }

    /// Heights with a point of the building limit it; without one they bound
    /// where the feature applies.
    fn heights(&mut self, e: &Element) -> (Vec<Height>, Vec<HeightRange>) {
        let (mut heights, mut ranges) = (Vec::new(), Vec::new());
        for h in e.named("hoehenangabe").flat_map(Element::children) {
            let point = self.code(h, "bezugspunkt", List::HeightPoint);
            let own_point = text_of(h, "abweichenderBezugspunkt");
            let datum = self.code(h, "hoehenbezug", List::HeightDatum);
            let datum_text = text_of(h, "abweichenderHoehenbezug");
            let mut at = |property: &str| h.child(property).and_then(|e| self.value_of_height(e));
            let (h_, min, max, exact) = (at("h"), at("hMin"), at("hMax"), at("hZwingend"));
            if point.is_none() && own_point.is_none() {
                if h_.or(min).or(max).or(exact).is_some() {
                    ranges.push(HeightRange {
                        from: min.or(exact),
                        to: max.or(h_).or(exact),
                        datum,
                        datum_text,
                    });
                }
                continue;
            }
            let point_text = own_point.or_else(|| text_of(h, "bezugspunktText"));
            for (metres, bound) in [
                (h_, Maximum),
                (min, Minimum),
                (max, Maximum),
                (exact, Exact),
            ] {
                if let Some(metres) = metres {
                    heights.push(Height {
                        bound,
                        metres,
                        point: point.clone(),
                        point_text: point_text.clone(),
                        datum: datum.clone(),
                        datum_text: datum_text.clone(),
                    });
                }
            }
        }
        (heights, ranges)
    }

    /// A height may be negative, unlike every other measure.
    fn value_of_height(&mut self, e: &Element) -> Option<f64> {
        let t = e.text();
        if let Some(abs) = t.strip_prefix('-') {
            let mut positive = e.clone();
            positive.content = vec![crate::xml::Content::Text(abs.to_owned())];
            return self.value(&positive, Some(Unit::Metre), false).map(|v| -v);
        }
        self.value(e, Some(Unit::Metre), false)
    }

    fn roof(&mut self, e: &Element) -> Roof {
        Roof {
            shapes: self.codes(e, "dachform", List::RoofShape),
            excluded: self.codes(e, "ausschlussDachform", List::RoofShape),
            pitch: self.limits(e, PITCH),
            heights: self.heights(e).0,
        }
    }
}

#[derive(Clone, Copy)]
enum List {
    LandUse,
    BuildingArea,
    Construction,
    Houses,
    RoofShape,
    HeightDatum,
    HeightPoint,
    LegalCharacter,
    Status,
    PlanKind,
    Change,
}

impl List {
    fn code(self, code: String, version: Version) -> Code {
        Code {
            meaning: self.meaning(&code, version),
            code,
        }
    }

    /// The meanings, in words of our own. Codes that changed their meaning
    /// between versions are told apart by version.
    // One row per code: two codes with one meaning stay two rows.
    #[allow(clippy::match_same_arms, clippy::too_many_lines)]
    fn meaning(self, code: &str, version: Version) -> Option<&'static str> {
        let old = version < Version::V6_0;
        Some(match (self, code) {
            (Self::LandUse, "1000") => "residential",
            (Self::LandUse, "2000") => "mixed",
            (Self::LandUse, "3000") => "commercial",
            (Self::LandUse, "4000") => "special",
            (Self::LandUse, "9999") => "other",

            (Self::BuildingArea, "1000") => "small_holdings",
            (Self::BuildingArea, "1100") => "purely_residential",
            (Self::BuildingArea, "1200") => "general_residential",
            (Self::BuildingArea, "1300") => "special_residential",
            (Self::BuildingArea, "1400") => "village",
            (Self::BuildingArea, "1450") => "village_residential",
            (Self::BuildingArea, "1500") => "mixed",
            (Self::BuildingArea, "1550") => "urban",
            (Self::BuildingArea, "1600") => "core",
            (Self::BuildingArea, "1700") => "commercial",
            (Self::BuildingArea, "1800") => "industrial",
            (Self::BuildingArea, "2000") => "special_recreation",
            (Self::BuildingArea, "2100") => "special_other",
            (Self::BuildingArea, "3000") => "weekend_houses",
            (Self::BuildingArea, "4000") => "special_before_1977",
            (Self::BuildingArea, "9999") => "other",

            (Self::Construction, "1000") => "open",
            (Self::Construction, "2000") => "closed",
            (Self::Construction, "3000") => "deviating",

            (Self::Houses, "1000") => "detached",
            (Self::Houses, "2000") => "semi_detached",
            (Self::Houses, "3000") => "groups",
            (Self::Houses, "4000") => "detached_or_semi_detached",
            (Self::Houses, "5000") => "detached_or_groups",
            (Self::Houses, "6000") => "semi_detached_or_groups",
            (Self::Houses, "7000") => "terraced",
            (Self::Houses, "8000") if old => "detached_semi_detached_or_groups",

            (Self::RoofShape, "1000") => "flat",
            (Self::RoofShape, "2100") => "mono_pitch",
            (Self::RoofShape, "2200") => "staggered_mono_pitch",
            (Self::RoofShape, "3000") => "not_flat",
            (Self::RoofShape, "3100") => "gable",
            (Self::RoofShape, "3200") => "hipped",
            (Self::RoofShape, "3300") => "half_hipped",
            (Self::RoofShape, "3400") => "mansard",
            (Self::RoofShape, "3500") => "pyramid",
            (Self::RoofShape, "3600") => "cone",
            (Self::RoofShape, "3700") => "dome",
            (Self::RoofShape, "3800") => "saw_tooth",
            (Self::RoofShape, "3900") => "arched",
            (Self::RoofShape, "4000") => "tower",
            (Self::RoofShape, "4100") => "barrel",
            (Self::RoofShape, "5000") => "combined",
            (Self::RoofShape, "9999") => "other",

            (Self::HeightDatum, "1000") if version == Version::V5_0 => "absolute",
            (Self::HeightDatum, "1000") if old => "nhn",
            (Self::HeightDatum, "1000") => "nhn_dhhn92",
            (Self::HeightDatum, "1100") => "nn",
            (Self::HeightDatum, "1200") if old => "dhhn",
            (Self::HeightDatum, "1200") => "nhn_dhhn2016",
            (Self::HeightDatum, "2000") => "ground",
            (Self::HeightDatum, "2500") => "pavement",
            (Self::HeightDatum, "3000") => "plan_reference_height",
            (Self::HeightDatum, "3500") if old => "road_surface",
            (Self::HeightDatum, "3500") => "road_centre",
            (Self::HeightDatum, "4000") if !old => "ground_floor",

            (Self::HeightPoint, "1000") => "eaves",
            (Self::HeightPoint, "2000") => "ridge",
            (Self::HeightPoint, "3000") => "top",
            (Self::HeightPoint, "3500") => "clear_height",
            (Self::HeightPoint, "4000") => "plinth",
            (Self::HeightPoint, "4500") => "ground_floor",
            (Self::HeightPoint, "5000") => "structure",
            (Self::HeightPoint, "5500") => "underside",
            (Self::HeightPoint, "6000") => "building",
            (Self::HeightPoint, "6500") => "wall",
            (Self::HeightPoint, "6600") => "ground",

            (Self::LegalCharacter, "1000") => "stipulation",
            (Self::LegalCharacter, "2000") => "taken_over",
            (Self::LegalCharacter, "3000") if old => "note",
            (Self::LegalCharacter, "4000") if old => "remark",
            (Self::LegalCharacter, "5000") if old => "label",
            (Self::LegalCharacter, "3000") => "land_use_plan",
            (Self::LegalCharacter, "5000") => "landscape_plan_stipulation",
            (Self::LegalCharacter, "6000") if !old => "note",
            (Self::LegalCharacter, "7000") if !old => "label",
            (Self::LegalCharacter, "8000") if !old => "remark",
            (Self::LegalCharacter, "9998") => "unknown",
            (Self::LegalCharacter, "9999") if !old => "other",

            (Self::Status, "1000") => "started",
            (Self::Status, "1500") if version >= Version::V6_1 => "start_revoked",
            (
                Self::Status,
                "2000" | "2050" | "2100" | "2200" | "2250" | "2260" | "2300" | "2400",
            ) => "draft",
            (Self::Status, "3000") => "adopted",
            (Self::Status, "4000") => "in_force",
            (Self::Status, "4500" | "45000" | "45001") => "partly_ended",
            (Self::Status, "5000" | "50000" | "50001") => "ended",

            (Self::PlanKind, "1000") => "zoning_plan",
            (Self::PlanKind, "10000") => "simple_zoning_plan",
            (Self::PlanKind, "10001") => "qualified_zoning_plan",
            (Self::PlanKind, "10002") => "zoning_plan_housing_supply",
            (Self::PlanKind, "3000") => "project_zoning_plan",
            (Self::PlanKind, "3100") => "project_bylaw",
            (Self::PlanKind, "4000") => "inner_area_bylaw",
            (Self::PlanKind, "40000") => "clarification_bylaw",
            (Self::PlanKind, "40001") => "development_bylaw",
            (Self::PlanKind, "40002") => "supplement_bylaw",
            (Self::PlanKind, "5000") => "outer_area_bylaw",
            (Self::PlanKind, "7000") => "local_building_rules",
            (Self::PlanKind, "9999") => "other",

            (Self::Change, "1000") => "changed",
            (Self::Change, "1100") if old => "supplemented",
            (Self::Change, "10000") if !old => "partly_replaced",
            (Self::Change, "10001") if !old => "supplemented",
            (Self::Change, "10002") if !old => "partly_deleted",
            // Until 5.4 the new plan takes the place of the old one; since
            // 6.0 this code leaves nothing in its place.
            (Self::Change, "2000") if old => "replaced",
            (Self::Change, "20000") if old => "repealed",
            (Self::Change, "20001") if old => "superseded",
            (Self::Change, "2000") => "repealed",
            (Self::Change, "3000") if !old => "replaced",
            _ => return None,
        })
    }
}

fn local_ids(f: &Feature, property: &str) -> Vec<String> {
    f.references(property).map(str::to_owned).collect()
}

fn external(e: &Element) -> ExternalReference {
    ExternalReference {
        name: text_of(e, "referenzName"),
        url: text_of(e, "referenzURL"),
        kind: text_of(e, "typ"),
    }
}

/// The legal character of a feature. Before 6.0 every family of plans had a
/// list of its own, in which the same number means different things: 1000 is
/// a stipulation in a zoning plan, a representation in a land-use plan and an
/// aim in a regional plan.
fn legal_character(e: &Element, version: Version) -> Option<Code> {
    let mut code = List::LegalCharacter.code(text_of(e, "rechtscharakter")?, version);
    if version < Version::V6_0 {
        let family = e.name.local.split('_').next().unwrap_or_default();
        code.meaning = match (family, code.code.as_str()) {
            ("FP", "1000") | ("SO", "1500") => Some("land_use_plan"),
            ("SO", "1800") => Some("landscape_plan"),
            ("SO", "9999") => Some("other"),
            ("BP" | "FP" | "SO" | "XP", _) => code.meaning,
            _ => None,
        };
    }
    Some(code)
}

impl Document {
    /// The zoning plans in the document.
    #[must_use]
    pub fn plans(&self) -> Vec<Plan> {
        self.features
            .iter()
            .filter(|f| f.class() == "BP_Plan")
            .map(|f| self.plan(f))
            .collect()
    }

    fn plan(&self, f: &Feature) -> Plan {
        let e = &f.element;
        let mut issues = Vec::new();
        let mut r = Reading {
            version: self.version,
            issues: &mut issues,
        };
        let linked = |names: &[&str]| -> Vec<LinkedPlan> {
            e.children()
                .filter(|p| names.contains(&p.name.local.as_str()))
                .filter_map(|p| p.children().next())
                .map(|l| LinkedPlan {
                    name: text_of(l, "planName"),
                    number: text_of(l, "nummer"),
                    change: text_of(l, "aenderungsArt")
                        .or_else(|| text_of(l, "rechtscharakter"))
                        .map(|c| List::Change.code(c, self.version)),
                })
                .collect()
        };
        let baunvo = match e.child("versionBauNVO").and_then(|p| p.children().next()) {
            Some(b) => Some((text_of(b, "name"), text_of(b, "datum"))),
            None => Some((f.text("versionBauNVOText"), f.text("versionBauNVODatum"))),
        }
        .filter(|(n, d)| n.is_some() || d.is_some())
        .map(|(name, date)| LegalBasis { name, date });
        Plan {
            id: f.id().map(str::to_owned),
            // `name` exists in GML as well, for names of the element.
            name: e
                .named("name")
                .find(|n| &*n.name.namespace != GML)
                .map(Element::text)
                .filter(|t| !t.is_empty()),
            number: f.text("nummer"),
            municipalities: e
                .named("gemeinde")
                .flat_map(Element::children)
                .map(|g| Municipality {
                    ags: text_of(g, "ags"),
                    name: text_of(g, "gemeindeName"),
                    district: text_of(g, "ortsteilName"),
                })
                .collect(),
            kinds: r.codes(e, "planArt", List::PlanKind),
            status: r.code(e, "rechtsstand", List::Status),
            adopted: f.text("satzungsbeschlussDatum"),
            in_force_since: f.text("inkrafttretensDatum"),
            ended: f.text("untergangsDatum"),
            baunvo,
            reference_height: e.child("bezugshoehe").and_then(|h| r.value_of_height(h)),
            changes: linked(&["aendert", "aendertPlan", "aendertPlanBereich"]),
            changed_by: linked(&[
                "wurdeGeaendertVon",
                "wurdeGeaendertVonPlan",
                "wurdeGeaendertVonPlanBereich",
            ]),
            sections: local_ids(f, "bereich"),
            texts: local_ids(f, "texte"),
            references: e
                .named("externeReferenz")
                .flat_map(Element::children)
                .map(external)
                .collect(),
            issues,
        }
    }

    /// The texts of the plans.
    #[must_use]
    pub fn texts(&self) -> Vec<Text> {
        self.features
            .iter()
            .filter(|f| f.class().ends_with("_TextAbschnitt"))
            .map(|f| Text {
                id: f.id().map(str::to_owned),
                key: f.text("schluessel"),
                text: f.text("text"),
                reference: f
                    .element
                    .child("refText")
                    .and_then(|r| r.children().next())
                    .map(external),
                legal_basis: f.text("gesetzlicheGrundlage"),
                legal_character: legal_character(&f.element, self.version),
            })
            .collect()
    }

    /// What a feature stipulates. Works for every class; a feature that
    /// limits nothing gives empty fields.
    #[must_use]
    pub fn stipulations(&self, f: &Feature) -> Stipulations {
        let e = &f.element;
        let mut issues = Vec::new();
        let mut r = Reading {
            version: self.version,
            issues: &mut issues,
        };
        let limits = r.limits(e, LIMITS);
        let (heights, height_ranges) = r.heights(e);
        let mut roofs: Vec<Roof> = Vec::new();
        for d in e.named("dachgestaltung").flat_map(Element::children) {
            roofs.push(r.roof(d));
        }
        // 5.x also lets the area itself carry one roof.
        let own = Roof {
            shapes: r.codes(e, "dachform", List::RoofShape),
            pitch: r.limits(e, PITCH),
            ..Roof::default()
        };
        if own != Roof::default() {
            roofs.push(own);
        }
        let storeys = match (r.integer(e, "geschossMin"), r.integer(e, "geschossMax")) {
            (None, None) => None,
            range => Some(range),
        };
        let legal_character = legal_character(e, self.version);
        let binding = legal_character.as_ref().and_then(|c| match c.meaning {
            Some("stipulation") => Some(true),
            Some("unknown" | "other") | None => None,
            Some(_) => Some(false),
        });
        let mut texts = local_ids(f, "refTextInhalt");
        texts.extend(f.references("abweichungText").map(str::to_owned));
        let mut uninterpreted: Vec<String> = e
            .children()
            .filter(|p| &*p.name.namespace != GML && !p.is_nil())
            .map(|p| p.name.local.as_str())
            .filter(|n| !HANDLED.contains(n) && !LIMITS.iter().chain(PITCH).any(|(l, ..)| l == n))
            .map(str::to_owned)
            .collect();
        uninterpreted.sort_unstable();
        uninterpreted.dedup();
        Stipulations {
            id: f.id().map(str::to_owned),
            class: f.class().to_owned(),
            section: f.references("gehoertZuBereich").next().map(str::to_owned),
            legal_character,
            binding,
            level: r.integer(e, "ebene"),
            conditional: e.child("startBedingung").is_some() || e.child("endeBedingung").is_some(),
            land_use: r.code(e, "allgArtDerBaulNutzung", List::LandUse),
            building_area: r.code(e, "besondereArtDerBaulNutzung", List::BuildingArea),
            construction: r.code(e, "bauweise", List::Construction),
            houses: r.code(e, "bebauungsArt", List::Houses),
            storeys,
            height_ranges,
            limits,
            heights,
            roofs,
            texts,
            text: f.text("text").or_else(|| f.text("aufschrift")),
            uninterpreted,
            issues,
        }
    }

    /// The features with an area that holds a position, in document order,
    /// with where the position lies in each. The plan and its sections are
    /// among them; coordinates are in the reference system of the document.
    ///
    /// Features whose geometry cannot be read are returned as issues: they
    /// might hold the position.
    #[must_use]
    pub fn at(&self, x: f64, y: f64, tolerance: f64) -> (Vec<(&Feature, Location)>, Vec<Issue>) {
        let (mut found, mut issues) = (Vec::new(), Vec::new());
        for f in &self.features {
            match self.geometry(f) {
                Ok(Some(g)) if matches!(g.shape, crate::Shape::Areas(_)) => {
                    match g.locate(x, y, tolerance) {
                        Location::Outside => {}
                        l => found.push((f, l)),
                    }
                }
                Ok(_) => {}
                Err(d) => issues.push(Issue {
                    property: format!("geometry of {} {}", f.class(), f.id().unwrap_or_default()),
                    detail: d,
                }),
            }
        }
        (found, issues)
    }

    /// [`Document::at`] together with what each feature stipulates.
    ///
    /// Nothing is merged: where a building area and the area inside its
    /// building lines both set a value, both are returned.
    #[must_use]
    pub fn rules_at(&self, x: f64, y: f64, tolerance: f64) -> RulesAt {
        let (found, issues) = self.at(x, y, tolerance);
        let features = found
            .into_iter()
            .map(|(f, location)| RuleAt {
                location,
                stipulations: self.stipulations(f),
            })
            .collect();
        RulesAt { features, issues }
    }
}
