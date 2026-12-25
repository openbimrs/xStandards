//! # openbim-xplanung
//!
//! Reads and writes XPlanGML, the German exchange standard for spatial and
//! land-use plans, and says what a zoning plan stipulates for a building.
//! XPlanung is operated by XLeitstelle Planen und Bauen
//! (<https://xleitstelle.de/xplanung>).
//!
//! - [`Document::read`] and [`Document::write`]: XPlanGML 5.0 to 6.1,
//!   every feature with every property, under bounds for untrusted input.
//!   WFS 2.0 feature collections of these versions can be read as well.
//! - [`Document::geometry`]: points, lines and areas with circular arcs.
//! - [`Document::plans`], [`Document::texts`], [`Document::stipulations`]
//!   and [`Document::rules_at`]: typed views of a zoning plan (Bebauungsplan).
//!
//! # What to know when relying on the values
//!
//! - [`Stipulations::binding`] says whether a value is a stipulation or only a
//!   note. Codes that changed their number between versions are told apart.
//! - `issues` lists what could not be read and `uninterpreted` the properties
//!   no field covers. Neither is dropped silently: check both.
//! - Values are not merged. A building area and the area inside its building
//!   lines can both set one; both are returned.
//! - [`Plan::changed_by`] names later plans that change this one. They are
//!   other files.
//! - The texts of a plan are returned as words. They can limit or lift a value.
//!
//! It does not validate: whether a document satisfies the schema and the
//! conformity conditions is for the validator of the XLeitstelle to say.
//!
//! ```
//! use openbim_xplanung::{Bound, Document, Quantity};
//!
//! let plan = r##"
//! <XPlanAuszug xmlns="http://www.xplanung.de/xplangml/6/1" xmlns:gml="http://www.opengis.net/gml/3.2">
//!   <gml:featureMember>
//!     <BP_BaugebietsTeilFlaeche gml:id="wa1">
//!       <rechtscharakter>1000</rechtscharakter>
//!       <position><gml:Polygon srsName="EPSG:25832"><gml:exterior><gml:LinearRing>
//!         <gml:posList>0 0 40 0 40 30 0 30 0 0</gml:posList>
//!       </gml:LinearRing></gml:exterior></gml:Polygon></position>
//!       <GRZ>0.4</GRZ>
//!       <Z>2</Z>
//!       <besondereArtDerBaulNutzung>1200</besondereArtDerBaulNutzung>
//!     </BP_BaugebietsTeilFlaeche>
//!   </gml:featureMember>
//! </XPlanAuszug>"##;
//! let document = Document::read(plan.as_bytes())?;
//! let here = document.rules_at(10.0, 10.0, 0.002);
//! assert!(here.issues.is_empty());
//! let rules = &here.features[0].stipulations;
//! assert_eq!(rules.building_area.as_ref().unwrap().meaning, Some("general_residential"));
//! let ratio = &rules.limits[0];
//! assert_eq!((ratio.quantity, ratio.bound, ratio.value), (Quantity::CoverageRatio, Bound::Maximum, 0.4));
//! # Ok::<(), openbim_xplanung::Error>(())
//! ```

pub mod bplan;
mod document;
mod error;
pub mod gml;
pub mod xml;

pub use bplan::{
    Bound, Code, ExternalReference, Height, HeightRange, Issue, LegalBasis, Limit, LinkedPlan,
    Municipality, Plan, Quantity, Roof, RuleAt, RulesAt, SpotHeight, Stipulations, Text, Unit,
};
pub use document::{Document, Feature, Version};
pub use error::Error;
pub use gml::{Curve, Flat, Geometry, Location, Polygon, Position, Segment, Shape};
pub use xml::Limits;

/// The standard's name as its operator writes it.
pub const NAME: &str = "XPlanung";

/// The body that operates and maintains the standard.
pub const OPERATOR: &str = "XLeitstelle Planen und Bauen";

/// The operator's public page for the standard, if it has one.
pub const HOMEPAGE: Option<&str> = Some("https://xleitstelle.de/xplanung");

/// The version of this crate (not of the standard).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
