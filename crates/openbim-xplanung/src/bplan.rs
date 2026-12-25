//! What a zoning plan (Bebauungsplan) stipulates for a building.
//!
//! The views here read the properties that limit a building out of any
//! feature that carries them, and say how each is meant: `Z` is the greatest
//! number of full storeys, `Zzwingend` the prescribed one, and a height
//! without a point of reference is no limit at all but the range of heights
//! in which the feature applies. One property can mean different things in
//! different classes: `Zmax` of an area for garages counts storeys of the
//! garages. The meanings are those of the object
//! catalogues of XPlanGML 5.0 to 6.1 and of the conformity conditions,
//! chapters 4.2, 4.3 and 4.5
//! (<https://xleitstelle.de/xplanung/releases-xplanung>).
//!
//! What cannot be read is reported as an [`Issue`], and properties that no
//! view interprets are listed by name: a caller can tell "the plan says
//! nothing" from "the plan says something else".

use std::collections::{BTreeMap, BTreeSet};

use crate::document::text_of;
use crate::gml::{Location, same_srs};
use crate::xml::{Element, GML};
use crate::{Document, Feature, Version};

/// A value from a code list, with its meaning where this crate knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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
    /// (`bautiefe` of a building line or limit).
    BuildingDepth,
    /// Distance of buildings from the line of the street in m (`bautiefe` of
    /// that line).
    StreetSetback,
    /// Storeys of garages above ground (`Zmax` of an area for them).
    GarageStoreys,
    /// Storeys of garages below ground (`ZUmax` of an area for them).
    GarageBasementStoreys,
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
pub struct Height {
    /// Whether it is a minimum, a maximum or prescribed.
    pub bound: Bound,
    /// The height in metres.
    pub metres: f64,
    /// The point of the building it holds for, such as the ridge.
    pub point: Option<Code>,
    /// The point in words: a point of its own where `point` is `None`,
    /// otherwise a clarification. Only a height of a [`Roof`] can have
    /// neither: the file then names no point.
    pub point_text: Option<String>,
    /// What it is measured from.
    pub datum: Option<Code>,
    /// What it is measured from in words, where no code fits.
    pub datum_text: Option<String>,
}

/// The heights between which a feature applies.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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

/// A height the plan states for a place (`BP_HoehenMass`). Whether it is set
/// or describes what is there, such as the level of a street, the legal
/// character and the texts of the feature have to say.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct SpotHeight {
    /// The height in metres.
    pub metres: f64,
    /// What it is measured from.
    pub datum: Option<Code>,
    /// The same in words, where no code fits.
    pub datum_text: Option<String>,
}

/// What the plan says about the roof. Several mean alternatives.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Roof {
    /// The permitted shapes; empty where none is set.
    pub shapes: Vec<Code>,
    /// Shapes that are ruled out.
    pub excluded: Vec<Code>,
    /// Limits of the slope.
    pub pitch: Vec<Limit>,
    /// Heights of the building under this roof. They come before those of
    /// the feature.
    pub heights: Vec<Height>,
}

/// Something in the file that could not be read as the standard means it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Issue {
    /// The property.
    pub property: String,
    /// What is wrong with it.
    pub detail: String,
}

/// What one feature of a plan stipulates.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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
    /// The heights it states for a place.
    pub spot_heights: Vec<SpotHeight>,
    /// The roofs it permits.
    pub roofs: Vec<Roof>,
    /// The texts that belong to it, by `gml:id`.
    pub texts: Vec<String>,
    /// Its text.
    pub text: Option<String>,
    /// Its inscription on the drawing.
    pub inscription: Option<String>,
    /// Properties with a value that no field here interprets; those within a
    /// property with its path, such as `dachgestaltung/detaillierteDachform`.
    pub uninterpreted: Vec<String>,
    /// What could not be read.
    pub issues: Vec<Issue>,
}

/// A feature that holds a position, with what it stipulates.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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
#[non_exhaustive]
pub struct RulesAt {
    /// The features there, in document order.
    pub features: Vec<RuleAt>,
    /// Features that might be there, but whose geometry cannot be read.
    pub issues: Vec<Issue>,
}

/// Another plan that changes this one, or is changed by it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct LinkedPlan {
    /// Its name.
    pub name: Option<String>,
    /// Its number.
    pub number: Option<String>,
    /// How the one changes the other.
    pub change: Option<Code>,
    /// The section, by `gml:id`, where only that section of this plan is
    /// concerned.
    pub section: Option<String>,
    /// The date of the change.
    pub date: Option<String>,
    /// The reference to the other plan, as the file writes it: a file names
    /// the plan or refers to it.
    pub reference: Option<String>,
    /// The number of the section of the other plan, where only that is
    /// concerned.
    pub other_section: Option<String>,
    /// The reference to that section, as the file writes it.
    pub other_section_reference: Option<String>,
}

/// A municipality a plan is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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
#[non_exhaustive]
pub struct LegalBasis {
    /// Its name or a description.
    pub name: Option<String>,
    /// The date of the edition, as `YYYY-MM-DD`.
    pub date: Option<String>,
}

/// A document the plan refers to, such as the scan of the drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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
#[non_exhaustive]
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
    /// The day of the ordinance, where a plan is one, as in Hamburg.
    pub ordinance: Option<String>,
    /// The day it came into force.
    pub in_force_since: Option<String>,
    /// The day it ceased to be in force.
    pub ended: Option<String>,
    /// The edition of the BauNVO it applies. Stated by its sections in
    /// XPlanGML 5.0 and often until 5.4; an issue where they do not agree.
    pub baunvo: Option<LegalBasis>,
    /// Reference height in metres that relative heights may refer to.
    pub reference_height: Option<f64>,
    /// The height system of the plan in the words of the file, where stated.
    pub height_system: Option<String>,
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
    /// Properties with a value that no field here interprets.
    pub uninterpreted: Vec<String>,
    /// What could not be read.
    pub issues: Vec<Issue>,
}

/// A text of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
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

/// The table for a class: what a property means there.
fn limits_of(class: &str) -> impl Fn(&str) -> Option<(Quantity, Bound)> + '_ {
    move |property| {
        let garages = matches!(
            class,
            "BP_NebenanlagenFlaeche" | "BP_GemeinschaftsanlagenFlaeche"
        );
        match (class, property) {
            ("BP_StrassenbegrenzungsLinie", "bautiefe") => Some((Q::StreetSetback, Minimum)),
            (_, "Zmax") if garages => Some((Q::GarageStoreys, Maximum)),
            (_, "ZUmax") if garages => Some((Q::GarageBasementStoreys, Maximum)),
            _ => within(LIMITS)(property),
        }
    }
}

type Table = [(&'static str, Quantity, Bound)];

fn within(table: &Table) -> impl Fn(&str) -> Option<(Quantity, Bound)> + '_ {
    |property| {
        let (_, quantity, bound) = table.iter().find(|(n, ..)| *n == property)?;
        Some((*quantity, *bound))
    }
}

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
];

/// The same for a plan as a whole.
const HANDLED_OF_PLAN: &[&str] = &[
    "raeumlicherGeltungsbereich",
    "name",
    "nummer",
    "gemeinde",
    "planArt",
    "rechtsstand",
    "satzungsbeschlussDatum",
    "rechtsverordnungsDatum",
    "inkrafttretensDatum",
    "untergangsDatum",
    "versionBauNVO",
    "versionBauNVOText",
    "versionBauNVODatum",
    "bezugshoehe",
    "hoehenbezug",
    "aendert",
    "aendertPlan",
    "aendertPlanBereich",
    "wurdeGeaendertVon",
    "wurdeGeaendertVonPlan",
    "wurdeGeaendertVonPlanBereich",
    "bereich",
    "texte",
    "externeReferenz",
    "erstellungsMassstab",
];

const HANDLED_OF_HEIGHT: &[&str] = &[
    "bezugspunkt",
    "bezugspunktText",
    "abweichenderBezugspunkt",
    "hoehenbezug",
    "abweichenderHoehenbezug",
    "h",
    "hMin",
    "hMax",
    "hZwingend",
];

const HANDLED_OF_ROOF: &[&str] = &["dachform", "ausschlussDachform", "hoehenangabe"];

/// The properties with a value that `handled` does not name.
fn unread(e: &Element, path: &str, handled: impl Fn(&str) -> bool) -> Vec<String> {
    e.children()
        .filter(|p| &*p.name.namespace != GML && !p.is_nil())
        .map(|p| p.name.local.as_str())
        .filter(|n| !handled(n))
        .map(|n| format!("{path}{n}"))
        .collect()
}

impl Quantity {
    fn unit(self) -> Option<Unit> {
        match self {
            Self::CoverageArea | Self::FloorArea | Self::PlotArea | Self::SalesArea => {
                Some(Unit::SquareMetre)
            }
            Self::Volume => Some(Unit::CubicMetre),
            Self::PlotWidth | Self::PlotDepth | Self::BuildingDepth | Self::StreetSetback => {
                Some(Unit::Metre)
            }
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
                | Self::GarageStoreys
                | Self::GarageBasementStoreys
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

/// Which numbers make sense.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Measure,
    /// Whole numbers.
    Count,
    /// Heights may be negative, unlike every other measure.
    Level,
}

/// Reads a number and checks that its unit is the one it must be in: a value
/// in another unit is an issue, never a silently wrong limit.
fn number(e: &Element, unit: Option<Unit>, kind: Kind) -> Result<Option<f64>, String> {
    let t = e.text();
    if t.is_empty() || e.is_nil() {
        return Ok(None);
    }
    let v: f64 = t
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
        .ok_or_else(|| format!("{t:?} is not a number"))?;
    if v < 0.0 && kind != Kind::Level {
        return Err(format!("{t} is negative"));
    }
    if kind == Kind::Count && v.fract() != 0.0 {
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

    fn value(&mut self, e: &Element, unit: Option<Unit>, kind: Kind) -> Option<f64> {
        match number(e, unit, kind) {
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

    fn limits(
        &mut self,
        e: &Element,
        table: impl Fn(&str) -> Option<(Quantity, Bound)>,
    ) -> Vec<Limit> {
        let mut out = Vec::new();
        for p in e.children() {
            let Some((quantity, bound)) = table(&p.name.local) else {
                continue;
            };
            let kind = if quantity.is_count() {
                Kind::Count
            } else {
                Kind::Measure
            };
            if let Some(value) = self.value(p, quantity.unit(), kind) {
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

    /// The features a property refers to. What a text or a section elsewhere
    /// says cannot be known, and is an issue.
    fn local(&mut self, e: &Element, property: &str) -> Vec<String> {
        let mut out = Vec::new();
        for p in e.named(property).filter(|p| !p.is_nil()) {
            match p.href().map(|h| (h, h.strip_prefix('#'))) {
                Some((_, Some(id))) => out.push(id.to_owned()),
                Some((to, None)) => {
                    self.issue(
                        property,
                        format!("refers to {to:?}, outside of the document"),
                    );
                }
                None => self.issue(property, "refers to nothing".to_owned()),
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
    fn heights(&mut self, e: &Element, of: HeightsOf) -> Heights {
        let mut out = Heights::default();
        for h in e.named("hoehenangabe").flat_map(Element::children) {
            let point = self.code(h, "bezugspunkt", List::HeightPoint);
            let own_point = text_of(h, "abweichenderBezugspunkt");
            let datum = self.code(h, "hoehenbezug", List::HeightDatum);
            let datum_text = text_of(h, "abweichenderHoehenbezug");
            let mut at =
                |property: &str| self.value(h.child(property)?, Some(Unit::Metre), Kind::Level);
            let (h_, min, max, exact) = (at("h"), at("hMin"), at("hMax"), at("hZwingend"));
            out.uninterpreted.extend(unread(h, "hoehenangabe/", |n| {
                HANDLED_OF_HEIGHT.contains(&n)
            }));
            if point.is_none() && own_point.is_none() && of != HeightsOf::Roof {
                if let (HeightsOf::Place, Some(metres)) = (of, h_) {
                    out.spots.push(SpotHeight {
                        metres,
                        datum: datum.clone(),
                        datum_text: datum_text.clone(),
                    });
                } else if let Some(metres) = h_ {
                    self.issue(
                        "hoehenangabe",
                        format!("the height {metres} without the point it holds for"),
                    );
                }
                if min.or(max).or(exact).is_some() {
                    out.ranges.push(HeightRange {
                        from: min.or(exact),
                        to: max.or(exact),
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
                    out.limits.push(Height {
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
        out
    }

    /// A roof, and the names of its properties that are not read.
    fn roof(&mut self, e: &Element) -> (Roof, Vec<String>) {
        let heights = self.heights(e, HeightsOf::Roof);
        let mut names = heights.uninterpreted;
        names.extend(unread(e, "", |n| {
            HANDLED_OF_ROOF.contains(&n) || within(PITCH)(n).is_some()
        }));
        let roof = Roof {
            shapes: self.codes(e, "dachform", List::RoofShape),
            excluded: self.codes(e, "ausschlussDachform", List::RoofShape),
            pitch: self.limits(e, within(PITCH)),
            heights: heights.limits,
        };
        let names = names.into_iter().map(|n| format!("dachgestaltung/{n}"));
        (roof, names.collect())
    }
}

/// What carries a height: it decides what one without a point means.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeightsOf {
    /// The height itself is the content.
    Place,
    Roof,
    Feature,
}

#[derive(Default)]
struct Heights {
    limits: Vec<Height>,
    ranges: Vec<HeightRange>,
    spots: Vec<SpotHeight>,
    uninterpreted: Vec<String>,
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

fn external(e: &Element) -> ExternalReference {
    ExternalReference {
        name: text_of(e, "referenzName"),
        url: text_of(e, "referenzURL"),
        kind: text_of(e, "typ"),
    }
}

fn baunvo(f: &Feature) -> Option<LegalBasis> {
    let (name, date) = match f
        .element
        .child("versionBauNVO")
        .and_then(|p| p.children().next())
    {
        Some(b) => (text_of(b, "name"), text_of(b, "datum")),
        None => (f.text("versionBauNVOText"), f.text("versionBauNVODatum")),
    };
    (name.is_some() || date.is_some()).then_some(LegalBasis { name, date })
}

/// Whether two statements can mean one edition: by their dates where both
/// have one, otherwise by their names.
fn agree(a: &LegalBasis, b: &LegalBasis) -> bool {
    match (&a.date, &b.date, &a.name, &b.name) {
        (Some(a), Some(b), ..) | (_, _, Some(a), Some(b)) => a == b,
        _ => true,
    }
}

/// The edition for the whole of a plan, and why there is none or a doubt.
fn edition(
    plan: Option<LegalBasis>,
    sections: &[Option<LegalBasis>],
) -> (Option<LegalBasis>, Option<&'static str>) {
    let named: Vec<&LegalBasis> = plan.iter().chain(sections.iter().flatten()).collect();
    let differ = named
        .iter()
        .enumerate()
        .any(|(i, a)| named[..i].iter().any(|b| !agree(a, b)));
    let issue = differ.then_some("the plan and its sections name different editions");
    if plan.is_some() {
        return (plan, issue);
    }
    if issue.is_none() && !named.is_empty() && named.len() < sections.len() {
        return (None, Some("only some sections of the plan name an edition"));
    }
    let best = named.iter().find(|b| b.date.is_some()).or(named.first());
    (best.filter(|_| !differ).map(|b| (*b).clone()), issue)
}

const HANDLED_OF_LINK: &[&str] = &[
    "planName",
    "nummer",
    "aenderungsArt",
    "rechtscharakter",
    "aenderungsdatum",
    "aenderungsDatum",
    "bereichNummer",
    "verbundenerPlan",
    "verbundenerPlanBereich",
];

/// The sections of plans by their own identifier and by that of the plan.
#[derive(Default)]
struct Sections<'a> {
    by_id: BTreeMap<&'a str, &'a Feature>,
    by_plan: BTreeMap<&'a str, Vec<&'a Feature>>,
}

impl<'a> Sections<'a> {
    fn of(d: &'a Document) -> Self {
        let mut out = Self::default();
        for s in d.features.iter().filter(|f| f.class() == "BP_Bereich") {
            if let Some(id) = s.id() {
                out.by_id.insert(id, s);
            }
            for plan in s.references("gehoertZuPlan") {
                out.by_plan.entry(plan).or_default().push(s);
            }
        }
        out
    }

    /// Those of one plan, whichever side states that they belong together.
    fn of_plan(&self, plan: &'a Feature) -> Vec<&'a Feature> {
        let mut seen = BTreeSet::new();
        plan.references("bereich")
            .filter_map(|id| self.by_id.get(id).copied())
            .chain(
                plan.id()
                    .and_then(|id| self.by_plan.get(id))
                    .into_iter()
                    .flatten()
                    .copied(),
            )
            .filter(|s| seen.insert(std::ptr::from_ref(*s)))
            .collect()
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
        let sections = Sections::of(self);
        self.features
            .iter()
            .filter(|f| f.class() == "BP_Plan")
            .map(|f| self.plan(f, &sections.of_plan(f)))
            .collect()
    }

    fn plan(&self, f: &Feature, sections: &[&Feature]) -> Plan {
        let e = &f.element;
        let mut issues = Vec::new();
        let mut r = Reading {
            version: self.version,
            issues: &mut issues,
        };
        let mut uninterpreted = unread(e, "", |n| HANDLED_OF_PLAN.contains(&n));
        let mut linked = |names: &[&str]| -> Vec<LinkedPlan> {
            let mut out = Vec::new();
            for of in std::iter::once(&f).chain(sections) {
                let links = of.element.children();
                for p in links.filter(|p| names.contains(&p.name.local.as_str()) && !p.is_nil()) {
                    // The link itself, or a property that refers right away.
                    let l = p.children().next().unwrap_or(p);
                    let refers = |n: &str| l.child(n).and_then(Element::href).map(str::to_owned);
                    let path = format!("{}/", p.name.local);
                    uninterpreted.extend(unread(l, &path, |n| HANDLED_OF_LINK.contains(&n)));
                    out.push(LinkedPlan {
                        name: text_of(l, "planName"),
                        number: text_of(l, "nummer"),
                        change: text_of(l, "aenderungsArt")
                            .or_else(|| text_of(l, "rechtscharakter"))
                            .map(|c| List::Change.code(c, self.version)),
                        section: of.id().filter(|_| !std::ptr::eq(*of, f)).map(str::to_owned),
                        date: text_of(l, "aenderungsdatum")
                            .or_else(|| text_of(l, "aenderungsDatum")),
                        reference: refers("verbundenerPlan")
                            .or_else(|| p.href().map(str::to_owned)),
                        other_section: text_of(l, "bereichNummer"),
                        other_section_reference: refers("verbundenerPlanBereich"),
                    });
                }
            }
            out
        };
        let changes = linked(&["aendert", "aendertPlan", "aendertPlanBereich"]);
        let changed_by = linked(&[
            "wurdeGeaendertVon",
            "wurdeGeaendertVonPlan",
            "wurdeGeaendertVonPlanBereich",
        ]);
        let of_sections: Vec<_> = sections.iter().map(|s| baunvo(s)).collect();
        let (baunvo, doubt) = edition(baunvo(f), &of_sections);
        if let Some(doubt) = doubt {
            r.issue("versionBauNVO", doubt.to_owned());
        }
        uninterpreted.sort_unstable();
        uninterpreted.dedup();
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
            ordinance: f.text("rechtsverordnungsDatum"),
            in_force_since: f.text("inkrafttretensDatum"),
            ended: f.text("untergangsDatum"),
            baunvo,
            reference_height: e
                .child("bezugshoehe")
                .and_then(|h| r.value(h, Some(Unit::Metre), Kind::Level)),
            height_system: f.text("hoehenbezug"),
            changes,
            changed_by,
            sections: r.local(e, "bereich"),
            texts: r.local(e, "texte"),
            references: e
                .named("externeReferenz")
                .flat_map(Element::children)
                .map(external)
                .collect(),
            uninterpreted,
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
        let table = limits_of(f.class());
        let limits = r.limits(e, &table);
        let of = if f.class() == "BP_HoehenMass" {
            HeightsOf::Place
        } else {
            HeightsOf::Feature
        };
        let heights = r.heights(e, of);
        let mut uninterpreted = heights.uninterpreted;
        let mut roofs: Vec<Roof> = Vec::new();
        for d in e.named("dachgestaltung").flat_map(Element::children) {
            let (roof, names) = r.roof(d);
            roofs.push(roof);
            uninterpreted.extend(names);
        }
        // 5.x also lets the area itself carry one roof.
        let own = Roof {
            shapes: r.codes(e, "dachform", List::RoofShape),
            pitch: r.limits(e, within(PITCH)),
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
        let mut texts = r.local(e, "refTextInhalt");
        texts.extend(r.local(e, "abweichungText"));
        let section = r.local(e, "gehoertZuBereich").into_iter().next();
        uninterpreted.extend(unread(e, "", |n| {
            HANDLED.contains(&n) || table(n).is_some() || within(PITCH)(n).is_some()
        }));
        uninterpreted.sort_unstable();
        uninterpreted.dedup();
        Stipulations {
            id: f.id().map(str::to_owned),
            class: f.class().to_owned(),
            section,
            legal_character,
            binding,
            level: r.integer(e, "ebene"),
            conditional: e.child("startBedingung").is_some() || e.child("endeBedingung").is_some(),
            land_use: r.code(e, "allgArtDerBaulNutzung", List::LandUse),
            building_area: r.code(e, "besondereArtDerBaulNutzung", List::BuildingArea),
            construction: r.code(e, "bauweise", List::Construction),
            houses: r.code(e, "bebauungsArt", List::Houses),
            storeys,
            height_ranges: heights.ranges,
            limits,
            heights: heights.limits,
            spot_heights: heights.spots,
            roofs,
            texts,
            text: f.text("text"),
            inscription: f.text("aufschrift"),
            uninterpreted,
            issues,
        }
    }

    /// The features with an area that holds a position, in document order,
    /// with where the position lies in each. The plan and its sections are
    /// among them; coordinates are in the reference system of the document.
    ///
    /// Features whose geometry cannot be read, or is in another reference
    /// system than that of the document, are returned as issues: they might
    /// hold the position. Where the document states no system, that of the
    /// first area counts. A position or tolerance that is no number, or a
    /// negative tolerance, is an issue and finds nothing.
    #[must_use]
    pub fn at(&self, x: f64, y: f64, tolerance: f64) -> (Vec<(&Feature, Location)>, Vec<Issue>) {
        let (mut found, mut issues) = (Vec::new(), Vec::new());
        if !(x.is_finite() && y.is_finite() && tolerance.is_finite() && tolerance >= 0.0) {
            issues.push(Issue {
                property: "position".to_owned(),
                detail: format!("{x} {y} with the tolerance {tolerance} is no position"),
            });
            return (found, issues);
        }
        let mut system = self.srs();
        for f in &self.features {
            let mut issue = |detail| {
                issues.push(Issue {
                    property: format!("geometry of {} {}", f.class(), f.id().unwrap_or_default()),
                    detail,
                });
            };
            match self.geometry(f) {
                Ok(Some(g)) if matches!(g.shape, crate::Shape::Areas(_)) => {
                    if let Some(own) = &g.srs {
                        let system = system.get_or_insert_with(|| own.clone());
                        if !same_srs(own, system) {
                            issue(format!("in {own}, not in {system}"));
                            continue;
                        }
                    }
                    match g.locate(x, y, tolerance) {
                        Location::Outside => {}
                        l => found.push((f, l)),
                    }
                }
                Ok(_) => {}
                Err(d) => issue(d),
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
