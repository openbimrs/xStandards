//! The geometry of the GML 3.2 profile that XPlanGML uses.
//!
//! Points, lines and areas, each single or multiple, with straight and
//! circular segments. Coordinates are kept in the order of the file; the
//! reference systems in use for German plans (UTM zones 32 and 33, the
//! Gauss-Krueger zones) are written there as easting, northing.

// The names of plane geometry: x, y, a, b, r, d.
#![allow(clippy::many_single_char_names)]

use crate::xml::{Element, GML};

/// A position: easting, northing, and height where the file gives one.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Position {
    /// First coordinate.
    pub x: f64,
    /// Second coordinate.
    pub y: f64,
    /// Third coordinate.
    pub z: Option<f64>,
}

impl Position {
    fn distance(self, o: Self) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }
}

/// A stretch of a curve.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Segment {
    /// Straight lines through two or more positions.
    Line(Vec<Position>),
    /// Circular arcs: start, a position on the arc, end, and for each
    /// further arc a position on it and its end.
    Arc(Vec<Position>),
    /// A full circle through three positions, starting at the first.
    Circle([Position; 3]),
}

/// A connected line, open or closed.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Curve {
    /// Its stretches, each starting where the one before ends.
    pub segments: Vec<Segment>,
}

/// An area with holes.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Polygon {
    /// The outer ring.
    pub exterior: Curve,
    /// The holes.
    pub interior: Vec<Curve>,
}

/// The kinds of geometry a feature can have.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Shape {
    /// One or more points.
    Points(Vec<Position>),
    /// One or more lines.
    Curves(Vec<Curve>),
    /// One or more areas, or the patches of one.
    Areas(Vec<Polygon>),
}

/// A geometry with its coordinate reference system.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Geometry {
    /// `srsName` as the file writes it, on the geometry or on the envelope
    /// of the document.
    pub srs: Option<String>,
    /// The geometry.
    pub shape: Shape,
}

/// Where a position lies relative to an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Location {
    /// In the area.
    Inside,
    /// On its edge, within the tolerance.
    Boundary,
    /// Outside, or in a hole.
    Outside,
}

type Result<T> = std::result::Result<T, String>;

fn numbers(text: &str) -> Result<Vec<f64>> {
    text.split_ascii_whitespace()
        .map(|t| {
            t.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("{t:?} is not a coordinate"))
        })
        .collect()
}

fn positions(e: &Element, dimension: usize) -> Result<Vec<Position>> {
    let mut out = Vec::new();
    for c in e.children() {
        let dim = dimension_of(c)?.unwrap_or(dimension);
        match c.name.local.as_str() {
            "pos" => {
                let v = numbers(&c.text())?;
                if v.len() != 2 && v.len() != 3 {
                    return Err(format!("a position of {} coordinates", v.len()));
                }
                out.push(Position {
                    x: v[0],
                    y: v[1],
                    z: v.get(2).copied(),
                });
            }
            "posList" => {
                let v = numbers(&c.text())?;
                if v.is_empty() || !v.len().is_multiple_of(dim) {
                    return Err(format!("{} coordinates in {dim} dimensions", v.len()));
                }
                out.extend(v.chunks_exact(dim).map(|p| Position {
                    x: p[0],
                    y: p[1],
                    z: p.get(2).copied(),
                }));
            }
            _ => {}
        }
    }
    Ok(out)
}

fn dimension_of(e: &Element) -> Result<Option<usize>> {
    match e.attribute("", "srsDimension").map(str::trim) {
        None => Ok(None),
        Some("2") => Ok(Some(2)),
        Some("3") => Ok(Some(3)),
        Some(d) => Err(format!("srsDimension {d:?}")),
    }
}

fn is_gml(e: &Element) -> bool {
    &*e.name.namespace == GML
}

fn segment(e: &Element, dim: usize) -> Result<Segment> {
    let p = positions(e, dim)?;
    let n = p.len();
    match e.name.local.as_str() {
        "LineStringSegment" | "LineString" | "LinearRing" if n >= 2 => Ok(Segment::Line(p)),
        "Arc" if n == 3 => Ok(Segment::Arc(p)),
        "ArcString" if n >= 3 && n % 2 == 1 => Ok(Segment::Arc(p)),
        "Circle" if n == 3 => Ok(Segment::Circle([p[0], p[1], p[2]])),
        "LineStringSegment" | "LineString" | "LinearRing" | "Arc" | "ArcString" | "Circle" => {
            Err(format!("{} with {n} positions", e.name.local))
        }
        other => Err(format!("{other} is not a curve of the XPlanGML profile")),
    }
}

fn curve(e: &Element, dim: usize) -> Result<Curve> {
    let dim = dimension_of(e)?.unwrap_or(dim);
    let mut segments = Vec::new();
    match e.name.local.as_str() {
        "LineString" | "LinearRing" => segments.push(segment(e, dim)?),
        "Curve" => {
            for s in e.named("segments").flat_map(Element::children) {
                segments.push(segment(s, dim)?);
            }
        }
        "Ring" | "CompositeCurve" => {
            for m in e.named("curveMember") {
                segments.extend(curve(member(m)?, dim)?.segments);
            }
        }
        other => return Err(format!("{other} is not a curve of the XPlanGML profile")),
    }
    if segments.is_empty() {
        return Err(format!("{} without segments", e.name.local));
    }
    Ok(Curve { segments })
}

fn member(e: &Element) -> Result<&Element> {
    e.children().next().ok_or_else(|| match e.href() {
        Some(_) => format!("{} by reference", e.name.local),
        None => format!("empty {}", e.name.local),
    })
}

fn ring(e: &Element, dim: usize) -> Result<Curve> {
    let c = curve(member(e)?, dim)?;
    if c.is_closed(CLOSED) {
        Ok(c)
    } else {
        Err("a ring that is not closed".to_owned())
    }
}

fn polygons(e: &Element, dim: usize) -> Result<Vec<Polygon>> {
    let dim = dimension_of(e)?.unwrap_or(dim);
    match e.name.local.as_str() {
        "Polygon" | "PolygonPatch" => Ok(vec![Polygon {
            exterior: ring(
                e.child("exterior")
                    .ok_or("a polygon without an outer ring")?,
                dim,
            )?,
            interior: e
                .named("interior")
                .map(|r| ring(r, dim))
                .collect::<Result<_>>()?,
        }]),
        "Surface" => gather(
            e.named("patches")
                .flat_map(Element::children)
                .map(|p| polygons(p, dim)),
        ),
        "MultiSurface" | "CompositeSurface" => {
            gather(e.named("surfaceMember").map(|m| polygons(member(m)?, dim)))
        }
        other => Err(format!("{other} is not an area of the XPlanGML profile")),
    }
}

fn gather<T>(parts: impl Iterator<Item = Result<Vec<T>>>) -> Result<Vec<T>> {
    let mut out = Vec::new();
    for p in parts {
        out.extend(p?);
    }
    if out.is_empty() {
        Err("an empty geometry".to_owned())
    } else {
        Ok(out)
    }
}

/// Greatest gap, in units of the reference system, at which two positions of
/// a ring still count as the same. The conformity conditions of XPlanGML
/// (2.2.1.1) name 2 mm.
const CLOSED: f64 = 0.002;

impl Geometry {
    /// Reads a GML geometry element.
    ///
    /// # Errors
    ///
    /// Says what is malformed, or outside the profile.
    pub fn from_element(e: &Element) -> Result<Self> {
        if !is_gml(e) {
            return Err(format!("{} is not a GML geometry", e.name.local));
        }
        let dim = dimension_of(e)?.unwrap_or(2);
        let shape = match e.name.local.as_str() {
            "Point" => Shape::Points(points(e, dim)?),
            "MultiPoint" => Shape::Points(gather(
                e.named("pointMember").map(|m| points(member(m)?, dim)),
            )?),
            "MultiCurve" => Shape::Curves(gather(
                e.named("curveMember")
                    .map(|m| curve(member(m)?, dim).map(|c| vec![c])),
            )?),
            "Polygon" | "Surface" | "MultiSurface" | "CompositeSurface" => {
                Shape::Areas(polygons(e, dim)?)
            }
            _ => Shape::Curves(vec![curve(e, dim)?]),
        };
        Ok(Self { srs: srs(e), shape })
    }

    /// The EPSG code of the reference system, from any of the notations the
    /// conformity conditions allow (2.1.3.1), except the names of the
    /// surveying authorities other than those listed here.
    #[must_use]
    pub fn epsg(&self) -> Option<u32> {
        epsg(self.srs.as_deref()?)
    }

    /// Area in square units of the reference system; 0 for points and lines.
    #[must_use]
    pub fn area(&self) -> f64 {
        let ring = |c: &Curve| signed_area(&c.linearize(0.001)).abs();
        match &self.shape {
            Shape::Areas(a) => a
                .iter()
                .map(|p| ring(&p.exterior) - p.interior.iter().map(ring).sum::<f64>())
                .sum(),
            _ => 0.0,
        }
    }

    /// Where a position lies. For points and lines, whether it is on them.
    #[must_use]
    pub fn locate(&self, x: f64, y: f64, tolerance: f64) -> Location {
        let at = Position { x, y, z: None };
        let near = |c: &Curve| {
            c.linearize(tolerance.max(1e-4))
                .windows(2)
                .any(|w| segment_distance(at, w[0], w[1]) <= tolerance)
        };
        match &self.shape {
            Shape::Points(p) if p.iter().any(|p| p.distance(at) <= tolerance) => Location::Boundary,
            Shape::Curves(c) if c.iter().any(near) => Location::Boundary,
            Shape::Areas(areas) => {
                let mut found = Location::Outside;
                for a in areas {
                    if near(&a.exterior) || a.interior.iter().any(near) {
                        found = Location::Boundary;
                    } else if encloses(&a.exterior, at)
                        && !a.interior.iter().any(|r| encloses(r, at))
                    {
                        return Location::Inside;
                    }
                }
                found
            }
            _ => Location::Outside,
        }
    }
}

fn points(e: &Element, dim: usize) -> Result<Vec<Position>> {
    let p = positions(e, dim)?;
    if e.name.local == "Point" && p.len() == 1 {
        Ok(p)
    } else {
        Err(format!("{} with {} positions", e.name.local, p.len()))
    }
}

pub(crate) fn srs(e: &Element) -> Option<String> {
    e.attribute("", "srsName")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn epsg(name: &str) -> Option<u32> {
    if let Some(adv) = name.strip_prefix("urn:adv:crs:") {
        // Short names of the German surveying authorities (GeoInfoDok).
        return match adv.split('*').next()? {
            "ETRS89_UTM32" => Some(25832),
            "ETRS89_UTM33" => Some(25833),
            "DE_DHDN_3GK2" => Some(31466),
            "DE_DHDN_3GK3" => Some(31467),
            "DE_DHDN_3GK4" => Some(31468),
            "DE_DHDN_3GK5" => Some(31469),
            _ => None,
        };
    }
    if !name.to_ascii_uppercase().contains("EPSG") {
        return None;
    }
    name.rsplit([':', '/', '#']).next()?.parse().ok()
}

/// A geometry of straight lines only. With the feature `serde` it has the
/// form of a GeoJSON geometry, but its coordinates stay in the reference
/// system of the plan.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "type", content = "coordinates")
)]
pub enum Flat {
    /// Points.
    MultiPoint(Vec<[f64; 2]>),
    /// Lines.
    MultiLineString(Vec<Vec<[f64; 2]>>),
    /// Areas, each with its outer ring first and its holes after it.
    MultiPolygon(Vec<Vec<Vec<[f64; 2]>>>),
}

impl Geometry {
    /// The geometry with arcs replaced by lines that leave them by no more
    /// than `deviation`, and without heights.
    #[must_use]
    pub fn flat(&self, deviation: f64) -> Flat {
        let line = |c: &Curve| c.linearize(deviation).iter().map(|p| [p.x, p.y]).collect();
        match &self.shape {
            Shape::Points(p) => Flat::MultiPoint(p.iter().map(|p| [p.x, p.y]).collect()),
            Shape::Curves(c) => Flat::MultiLineString(c.iter().map(line).collect()),
            Shape::Areas(a) => Flat::MultiPolygon(
                a.iter()
                    .map(|p| {
                        std::iter::once(&p.exterior)
                            .chain(&p.interior)
                            .map(line)
                            .collect()
                    })
                    .collect(),
            ),
        }
    }
}

impl Curve {
    fn ends(&self) -> Option<(Position, Position)> {
        let first = match self.segments.first()? {
            Segment::Line(p) | Segment::Arc(p) => *p.first()?,
            Segment::Circle(p) => p[0],
        };
        let last = match self.segments.last()? {
            Segment::Line(p) | Segment::Arc(p) => *p.last()?,
            Segment::Circle(p) => p[0],
        };
        Some((first, last))
    }

    /// Whether it ends where it starts, within `tolerance`.
    #[must_use]
    pub fn is_closed(&self, tolerance: f64) -> bool {
        self.ends().is_some_and(|(a, b)| a.distance(b) <= tolerance)
    }

    /// The curve as straight lines that stay within `deviation` of its arcs.
    #[must_use]
    pub fn linearize(&self, deviation: f64) -> Vec<Position> {
        let mut out: Vec<Position> = Vec::new();
        for s in &self.segments {
            match s {
                Segment::Line(p) => out.extend(p),
                Segment::Arc(p) => {
                    for w in p.windows(3).step_by(2) {
                        arc(w[0], w[1], w[2], false, deviation, &mut out);
                    }
                }
                Segment::Circle([a, b, c]) => arc(*a, *b, *c, true, deviation, &mut out),
            }
        }
        out.dedup();
        out
    }
}

/// Adds the arc from `a` over `b` to `c`, or the full circle back to `a`.
fn arc(a: Position, b: Position, c: Position, full: bool, deviation: f64, out: &mut Vec<Position>) {
    use std::f64::consts::TAU;
    // Relative to `a`: the coordinates are large, the arcs small.
    let (bx, by, cx, cy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
    let d = 2.0 * (bx * cy - by * cx);
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let (ux, uy) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
    let r = ux.hypot(uy);
    // Three positions in a line: no circle, the straight line through them.
    if !r.is_finite() || r > 1e7 {
        out.extend([a, b, c]);
        return;
    }
    let angle = |x: f64, y: f64| (y - uy).atan2(x - ux);
    let start = angle(0.0, 0.0);
    let turn = |to: f64| (to - start).rem_euclid(TAU);
    let sweep = match (full, d > 0.0) {
        (true, true) => TAU,
        (true, false) => -TAU,
        (false, true) => turn(angle(cx, cy)),
        (false, false) => turn(angle(cx, cy)) - TAU,
    };
    let step = 2.0 * (1.0 - (deviation / r).clamp(1e-9, 1.0)).acos();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((sweep.abs() / step).ceil()).clamp(2.0, 10_000.0) as u32;
    out.push(a);
    for i in 1..n {
        let t = start + sweep * f64::from(i) / f64::from(n);
        out.push(Position {
            x: a.x + ux + r * t.cos(),
            y: a.y + uy + r * t.sin(),
            z: None,
        });
    }
    out.push(if full { a } else { c });
}

fn signed_area(p: &[Position]) -> f64 {
    let Some(o) = p.first() else { return 0.0 };
    p.windows(2)
        .map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y))
        .sum::<f64>()
        / 2.0
}

fn segment_distance(p: Position, a: Position, b: Position) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx * dx + dy * dy;
    let t = if l == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l).clamp(0.0, 1.0)
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

fn encloses(ring: &Curve, p: Position) -> bool {
    let line = ring.linearize(0.001);
    let mut inside = false;
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::{Limits, parse};

    fn geometry(s: &str) -> Result<Geometry> {
        let at = s.find([' ', '>']).unwrap();
        let s = format!("{} xmlns='{GML}'{}", &s[..at], &s[at..]);
        Geometry::from_element(&parse(s.as_bytes(), Limits::default()).unwrap())
    }

    const SQUARE: &str = "<LinearRing><posList>0 0 10 0 10 10 0 10 0 0</posList></LinearRing>";
    const HOLE: &str = "<LinearRing><posList>4 4 4 6 6 6 6 4 4 4</posList></LinearRing>";

    #[test]
    fn a_polygon_with_a_hole() {
        let g = geometry(&format!(
            "<Polygon srsName='EPSG:25832'><exterior>{SQUARE}</exterior><interior>{HOLE}</interior></Polygon>"
        ))
        .unwrap();
        assert_eq!((g.epsg(), g.area()), (Some(25832), 96.0));
        assert_eq!(g.locate(1.0, 1.0, 0.002), Location::Inside);
        assert_eq!(g.locate(5.0, 5.0, 0.002), Location::Outside);
        assert_eq!(g.locate(10.001, 5.0, 0.002), Location::Boundary);
        assert_eq!(g.locate(10.1, 5.0, 0.002), Location::Outside);
        assert_eq!(g.locate(4.0, 5.0, 0.002), Location::Boundary);
    }

    #[test]
    fn a_ring_of_a_line_and_an_arc_is_half_a_disc() {
        let g = geometry(
            "<Surface><patches><PolygonPatch><exterior><Ring>\
             <curveMember><LineString><posList>500000 5600000 500020 5600000</posList></LineString></curveMember>\
             <curveMember><Curve><segments><Arc><posList>500020 5600000 500010 5600010 500000 5600000</posList></Arc></segments></Curve></curveMember>\
             </Ring></exterior></PolygonPatch></patches></Surface>",
        )
        .unwrap();
        assert!(
            (g.area() - 50.0 * std::f64::consts::PI).abs() < 0.05,
            "{}",
            g.area()
        );
        assert_eq!(g.locate(500_010.0, 5_600_009.9, 0.002), Location::Inside);
        assert_eq!(g.locate(500_001.0, 5_600_009.0, 0.002), Location::Outside);
    }

    #[test]
    fn arcs_turn_the_way_their_middle_position_says() {
        let p = |x: f64, y: f64| Position { x, y, z: None };
        for (mid, want) in [(p(0.0, 1.0), 1.0), (p(0.0, -1.0), -1.0)] {
            let c = Curve {
                segments: vec![Segment::Arc(vec![p(1.0, 0.0), mid, p(-1.0, 0.0)])],
            };
            let line = c.linearize(0.001);
            assert!(
                line.iter()
                    .all(|q| (q.x.hypot(q.y) - 1.0).abs() < 1e-9 && q.y * want > -1e-9)
            );
        }
        let circle = Curve {
            segments: vec![Segment::Circle([p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0)])],
        };
        assert!(circle.is_closed(0.0));
        assert!((signed_area(&circle.linearize(1e-5)) - std::f64::consts::PI).abs() < 1e-3);
        let flat = Curve {
            segments: vec![Segment::Arc(vec![p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0)])],
        };
        assert_eq!(flat.linearize(0.01).len(), 3);
    }

    #[test]
    fn the_other_kinds() {
        let g = geometry("<Point><pos>1 2 3</pos></Point>").unwrap();
        assert_eq!(
            g.shape,
            Shape::Points(vec![Position {
                x: 1.0,
                y: 2.0,
                z: Some(3.0)
            }])
        );
        let g = geometry("<MultiCurve><curveMember><LineString><posList srsDimension='3'>0 0 5 1 1 5</posList></LineString></curveMember></MultiCurve>").unwrap();
        assert!(matches!(&g.shape, Shape::Curves(c) if c.len() == 1));
        assert_eq!(g.locate(0.5, 0.5, 0.01), Location::Boundary);
        let g = geometry(&format!("<MultiSurface><surfaceMember><Polygon><exterior>{SQUARE}</exterior></Polygon></surfaceMember></MultiSurface>")).unwrap();
        assert_eq!(g.area(), 100.0);
    }

    #[test]
    fn what_cannot_be_right_is_an_error() {
        for bad in [
            "<Point><pos>1</pos></Point>",
            "<Point><pos>1 x</pos></Point>",
            "<Point><pos>1 NaN</pos></Point>",
            "<LineString><posList>1 2 3</posList></LineString>",
            "<LineString><posList>1 2</posList></LineString>",
            "<Polygon></Polygon>",
            "<Polygon><exterior><LinearRing><posList>0 0 1 0 1 1</posList></LinearRing></exterior></Polygon>",
            "<MultiSurface></MultiSurface>",
            "<Solid></Solid>",
        ] {
            assert!(geometry(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reference_systems_in_every_notation() {
        for (name, want) in [
            ("EPSG:25832", Some(25832)),
            ("urn:ogc:def:crs:EPSG::25833", Some(25833)),
            ("https://www.opengis.net/def/crs/EPSG/0/31467", Some(31467)),
            ("http://www.opengis.net/gml/srs/epsg.xml#25832", Some(25832)),
            ("urn:adv:crs:ETRS89_UTM32", Some(25832)),
            ("urn:adv:crs:DE_DHDN_3GK3", Some(31467)),
            ("urn:adv:crs:SOMETHING", None),
            ("25832", None),
        ] {
            assert_eq!(epsg(name), want, "{name}");
        }
    }
}
