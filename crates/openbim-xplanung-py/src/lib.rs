//! Python binding of [`openbim_xplanung`], published to PyPI as
//! `openbim-xplanung` and imported as `openbim_xplanung`. Build and test it with
//! `scripts/check-python.sh openbim-xplanung-py`.

use openbim_xplanung::Limits;
use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use serde::Serialize;

fn invalid(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// The views reach Python as plain dicts and lists.
fn plain<'py>(py: Python<'py>, value: &impl Serialize) -> PyResult<Bound<'py, PyAny>> {
    let text = serde_json::to_string(value).map_err(invalid)?;
    py.import("json")?.call_method1("loads", (text,))
}

/// An XPlanGML document.
#[pyclass(frozen, module = "openbim_xplanung")]
struct Document(openbim_xplanung::Document);

impl Document {
    fn feature(&self, id: &str) -> PyResult<&openbim_xplanung::Feature> {
        self.0
            .feature(id)
            .ok_or_else(|| PyKeyError::new_err(id.to_owned()))
    }
}

#[pymethods]
impl Document {
    /// Read XPlanGML 5.0 to 6.1 from bytes. Raises ValueError for anything
    /// else, and for a file over max_bytes (256 MiB unless given).
    #[staticmethod]
    #[pyo3(signature = (data, *, max_bytes = None))]
    fn read(py: Python<'_>, data: &[u8], max_bytes: Option<usize>) -> PyResult<Self> {
        let mut limits = Limits::default();
        if let Some(max) = max_bytes {
            limits.bytes = max;
        }
        py.detach(|| openbim_xplanung::Document::read_with(data, limits))
            .map(Self)
            .map_err(invalid)
    }

    /// The document as XPlanGML, in the version it was read in.
    fn write(&self) -> PyResult<String> {
        self.0.write().map_err(invalid)
    }

    /// The version of XPlanGML, for example "6.1".
    #[getter]
    fn version(&self) -> &'static str {
        self.0.version.as_str()
    }

    /// The reference system the document names, for example "EPSG:25832".
    #[getter]
    fn srs(&self) -> Option<String> {
        self.0.srs()
    }

    /// The zoning plans.
    fn plans<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        plain(py, &self.0.plans())
    }

    /// The texts of the plans.
    fn texts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        plain(py, &self.0.texts())
    }

    /// What every feature stipulates, in document order.
    fn features<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let all: Vec<_> = self
            .0
            .features
            .iter()
            .map(|f| self.0.stipulations(f))
            .collect();
        plain(py, &all)
    }

    /// What the feature with this gml:id stipulates.
    fn stipulations<'py>(&self, py: Python<'py>, id: &str) -> PyResult<Bound<'py, PyAny>> {
        plain(py, &self.0.stipulations(self.feature(id)?))
    }

    /// The geometry of a feature in the form of a GeoJSON geometry, in the
    /// reference system of the plan; None if it has none. Arcs become lines
    /// that leave them by no more than `deviation`. Raises ValueError for a
    /// geometry that cannot be read and for a deviation that is no positive
    /// number.
    #[pyo3(signature = (id, deviation = 0.01))]
    fn geometry<'py>(
        &self,
        py: Python<'py>,
        id: &str,
        deviation: f64,
    ) -> PyResult<Bound<'py, PyAny>> {
        let g = self.0.geometry(self.feature(id)?).map_err(invalid)?;
        let g = g.map(|g| g.flat(deviation)).transpose().map_err(invalid)?;
        plain(py, &g)
    }

    /// What holds at a position: {"features": [...], "issues": [...]}.
    /// Raises ValueError for what is no position or tolerance.
    #[pyo3(signature = (x, y, tolerance = 0.002))]
    fn at<'py>(
        &self,
        py: Python<'py>,
        x: f64,
        y: f64,
        tolerance: f64,
    ) -> PyResult<Bound<'py, PyAny>> {
        if !(x.is_finite() && y.is_finite() && tolerance.is_finite() && tolerance >= 0.0) {
            return Err(invalid(format!(
                "no position: {x} {y} with the tolerance {tolerance}"
            )));
        }
        plain(py, &self.0.rules_at(x, y, tolerance))
    }

    /// References to what the document does not hold, as
    /// (from, property, to).
    fn dangling(&self) -> Vec<(String, String, String)> {
        self.0.dangling()
    }

    fn __len__(&self) -> usize {
        self.0.features.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "<XPlanGML {} document, {} features>",
            self.0.version,
            self.0.features.len()
        )
    }
}

/// The `openbim_xplanung` extension module.
#[pymodule]
#[pyo3(name = "openbim_xplanung")]
fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("STANDARD_NAME", ::openbim_xplanung::NAME)?;
    m.add("OPERATOR", ::openbim_xplanung::OPERATOR)?;
    m.add("HOMEPAGE", ::openbim_xplanung::HOMEPAGE)?;
    m.add_class::<Document>()?;
    Ok(())
}
