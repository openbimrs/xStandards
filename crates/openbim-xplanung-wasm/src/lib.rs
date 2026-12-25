//! JavaScript binding of [`openbim_xplanung`], published to npm as
//! `@openbim/xplanung`. Build it with `scripts/build-npm-package.sh openbim-xplanung-wasm`.

use openbim_xplanung::Feature;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** A code of the standard; `meaning` is null where the code is unknown. */
export interface Code { code: string; meaning: string | null }
export interface Issue { property: string; detail: string }
export interface Limit { property: string; quantity: string; bound: string; value: number; unit: "m" | "m2" | "m3" | "deg" | null }
/** What a feature stipulates; further fields as in the Rust documentation. */
export interface Stipulations {
  id: string | null; class: string; section: string | null;
  legal_character: Code | null; binding: boolean | null; conditional: boolean;
  land_use: Code | null; building_area: Code | null; construction: Code | null; houses: Code | null;
  limits: Limit[]; heights: any[]; height_ranges: any[]; spot_heights: any[]; roofs: any[];
  texts: string[]; uninterpreted: string[]; issues: Issue[];
  [field: string]: any;
}
export interface RulesAt {
  features: (Stipulations & { location: "inside" | "boundary" })[];
  issues: Issue[];
}
export interface Plan {
  id: string | null; name: string | null; number: string | null; status: Code | null;
  in_force_since: string | null; changed_by: any[]; uninterpreted: string[]; issues: Issue[]; baunvo: { name: string | null; date: string | null } | null;
  [field: string]: any;
}
export interface Text { id: string | null; key: string | null; text: string | null; [field: string]: any }
/** The form of a GeoJSON geometry, in the reference system of the plan. */
export interface FlatGeometry { type: "MultiPoint" | "MultiLineString" | "MultiPolygon"; coordinates: any[] }
"#;

fn invalid(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// The views reach JavaScript as plain objects and arrays.
fn plain(value: &impl Serialize) -> Result<JsValue, JsError> {
    let text = serde_json::to_string(value).map_err(invalid)?;
    js_sys::JSON::parse(&text).map_err(|_| JsError::new("not JSON"))
}

/// An XPlanGML document.
#[wasm_bindgen]
pub struct Document(openbim_xplanung::Document);

impl Document {
    fn feature(&self, id: &str) -> Result<&Feature, JsError> {
        self.0
            .feature(id)
            .ok_or_else(|| JsError::new(&format!("no feature {id}")))
    }
}

#[wasm_bindgen]
impl Document {
    /// Reads XPlanGML 5.0 to 6.1 from bytes.
    ///
    /// # Errors
    ///
    /// Throws for anything else.
    pub fn read(data: &[u8]) -> Result<Document, JsError> {
        openbim_xplanung::Document::read(data)
            .map(Self)
            .map_err(invalid)
    }

    /// The document as XPlanGML, in the version it was read in.
    ///
    /// # Errors
    ///
    /// Throws where it holds what XML cannot carry.
    pub fn write(&self) -> Result<String, JsError> {
        self.0.write().map_err(invalid)
    }

    /// The version of XPlanGML, for example `6.1`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn version(&self) -> String {
        self.0.version.to_string()
    }

    /// The reference system the document names, for example `EPSG:25832`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn srs(&self) -> Option<String> {
        self.0.srs()
    }

    /// The zoning plans.
    ///
    /// # Errors
    ///
    /// Throws where the result cannot be handed over.
    #[wasm_bindgen(unchecked_return_type = "Plan[]")]
    pub fn plans(&self) -> Result<JsValue, JsError> {
        plain(&self.0.plans())
    }

    /// The texts of the plans.
    ///
    /// # Errors
    ///
    /// Throws where the result cannot be handed over.
    #[wasm_bindgen(unchecked_return_type = "Text[]")]
    pub fn texts(&self) -> Result<JsValue, JsError> {
        plain(&self.0.texts())
    }

    /// What every feature stipulates, in document order.
    ///
    /// # Errors
    ///
    /// Throws where the result cannot be handed over.
    #[wasm_bindgen(unchecked_return_type = "Stipulations[]")]
    pub fn features(&self) -> Result<JsValue, JsError> {
        let all: Vec<_> = self
            .0
            .features
            .iter()
            .map(|f| self.0.stipulations(f))
            .collect();
        plain(&all)
    }

    /// What the feature with this `gml:id` stipulates.
    ///
    /// # Errors
    ///
    /// Throws where there is no such feature.
    #[wasm_bindgen(unchecked_return_type = "Stipulations")]
    pub fn stipulations(&self, id: &str) -> Result<JsValue, JsError> {
        plain(&self.0.stipulations(self.feature(id)?))
    }

    /// The geometry of a feature, or null. Arcs become lines that leave them
    /// by no more than `deviation` (0.01 unless given).
    ///
    /// # Errors
    ///
    /// Throws where there is no such feature, its geometry cannot be read, or
    /// the deviation is no positive number.
    #[wasm_bindgen(unchecked_return_type = "FlatGeometry | null")]
    pub fn geometry(&self, id: &str, deviation: Option<f64>) -> Result<JsValue, JsError> {
        let g = self.0.geometry(self.feature(id)?).map_err(invalid)?;
        let g = g.map(|g| g.flat(deviation.unwrap_or(0.01)));
        plain(&g.transpose().map_err(invalid)?)
    }

    /// What holds at a position, with a tolerance of 0.002 unless given.
    ///
    /// # Errors
    ///
    /// Throws for what is no position or tolerance.
    #[wasm_bindgen(unchecked_return_type = "RulesAt")]
    pub fn at(&self, x: f64, y: f64, tolerance: Option<f64>) -> Result<JsValue, JsError> {
        let tolerance = tolerance.unwrap_or(0.002);
        // What JavaScript cannot turn into a number arrives as NaN.
        if !(x.is_finite() && y.is_finite() && tolerance.is_finite() && tolerance >= 0.0) {
            return Err(JsError::new(&format!(
                "no position: {x} {y} with the tolerance {tolerance}"
            )));
        }
        plain(&self.0.rules_at(x, y, tolerance))
    }
}

/// The package version.
#[wasm_bindgen]
#[must_use]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// The name of the standard this package implements.
#[wasm_bindgen(js_name = standardName)]
#[must_use]
pub fn standard_name() -> String {
    openbim_xplanung::NAME.to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_the_canonical_standard() {
        assert_eq!(super::standard_name(), openbim_xplanung::NAME);
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
