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

/// Refuses children other than these: a notation outside the profile must not
/// lose a vertex or a part of an area without a word.
fn only(e: &Element, allowed: &[&str]) -> Result<()> {
    const ABOUT: [&str; 5] = [
        "metaDataProperty",
        "description",
        "descriptionReference",
        "identifier",
        "name",
    ];
    match e
        .children()
        .map(|c| c.name.local.as_str())
        .find(|c| !allowed.contains(c) && !ABOUT.contains(c))
    {
        Some(c) => Err(format!(
            "{c} in {} is outside the XPlanGML profile",
            e.name.local
        )),
        None => Ok(()),
    }
}

fn positions(e: &Element, dimension: usize) -> Result<Vec<Position>> {
    only(e, &["pos", "posList"])?;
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
        "Arc" | "ArcString" if n == 3 || (n > 3 && n % 2 == 1 && e.name.local == "ArcString") => {
            let arc = Segment::Arc(p);
            if comes_back(&arc) {
                return Err(COMES_BACK.to_owned());
            }
            Ok(arc)
        }
        "Circle" if n == 3 => {
            if Arc::through(p[0], p[1], p[2], true).is_none() {
                return Err("a circle through positions in a line".to_owned());
            }
            Ok(Segment::Circle([p[0], p[1], p[2]]))
        }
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
            only(e, &["segments"])?;
            for s in e.named("segments").flat_map(Element::children) {
                segments.push(segment(s, dim)?);
            }
        }
        "Ring" | "CompositeCurve" => {
            only(e, &["curveMember"])?;
            for m in e.named("curveMember") {
                segments.extend(curve(member(m)?, dim)?.segments);
            }
        }
        other => return Err(format!("{other} is not a curve of the XPlanGML profile")),
    }
    if segments.is_empty() {
        return Err(format!("{} without segments", e.name.local));
    }
    if segments
        .windows(2)
        .any(|w| matches!((w[0].ends(), w[1].ends()), (Some((_, a)), Some((b, _))) if a.distance(b) > CLOSED))
    {
        return Err(format!("{} whose parts do not connect", e.name.local));
    }
    Ok(Curve { segments })
}

fn member(e: &Element) -> Result<&Element> {
    e.children().next().ok_or_else(|| match e.href() {
        Some(_) => format!("{} by reference", e.name.local),
        None => format!("empty {}", e.name.local),
    })
}

const COMES_BACK: &str = "an arc that ends where it starts";

fn comes_back(s: &Segment) -> bool {
    matches!(s, Segment::Arc(p) if p.windows(3).step_by(2).any(|w| w[0].distance(w[2]) == 0.0))
}

fn ring(e: &Element, dim: usize) -> Result<Curve> {
    let mut c = curve(member(e)?, dim)?;
    if !c.is_closed(CLOSED) {
        return Err("a ring that is not closed".to_owned());
    }
    // Closed exactly: a gap within the tolerance is none.
    if let Some((first, _)) = c.ends()
        && let Some(Segment::Line(p) | Segment::Arc(p)) = c.segments.last_mut()
        && let Some(last) = p.last_mut()
    {
        *last = first;
    }
    // A circle written as one arc is lost when its ends become one.
    if c.segments.iter().any(comes_back) {
        return Err(COMES_BACK.to_owned());
    }
    Ok(c)
}

fn polygons(e: &Element, dim: usize) -> Result<Vec<Polygon>> {
    let dim = dimension_of(e)?.unwrap_or(dim);
    match e.name.local.as_str() {
        "Polygon" | "PolygonPatch" => {
            only(e, &["exterior", "interior"])?;
            Ok(vec![Polygon {
                exterior: ring(
                    e.child("exterior")
                        .ok_or("a polygon without an outer ring")?,
                    dim,
                )?,
                interior: e
                    .named("interior")
                    .map(|r| ring(r, dim))
                    .collect::<Result<_>>()?,
            }])
        }
        "Surface" => {
            only(e, &["patches"])?;
            gather(
                e.named("patches")
                    .flat_map(Element::children)
                    .map(|p| polygons(p, dim)),
            )
        }
        "MultiSurface" | "CompositeSurface" => {
            only(e, &["surfaceMember"])?;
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
        Self::within(e, None)
    }

    /// The same, in a document that states a reference system for all.
    pub(crate) fn within(e: &Element, document: Option<String>) -> Result<Self> {
        if !is_gml(e) {
            return Err(format!("{} is not a GML geometry", e.name.local));
        }
        let mut names = Vec::new();
        srs_within(e, &mut names);
        if let Some(other) = names.iter().find(|n| !same_srs(n, &names[0])) {
            return Err(format!(
                "parts in different reference systems, {} and {other}",
                names[0]
            ));
        }
        let srs = names.into_iter().next().or(document);
        // Without a statement the reference system says how many there are.
        let dim = match dimension_of(e)? {
            Some(dim) => dim,
            None if srs.as_deref().is_some_and(is_compound) => 3,
            None => 2,
        };
        let shape = match e.name.local.as_str() {
            "Point" => Shape::Points(points(e, dim)?),
            "MultiPoint" => {
                only(e, &["pointMember"])?;
                Shape::Points(gather(
                    e.named("pointMember").map(|m| points(member(m)?, dim)),
                )?)
            }
            "MultiCurve" => {
                only(e, &["curveMember"])?;
                Shape::Curves(gather(
                    e.named("curveMember")
                        .map(|m| curve(member(m)?, dim).map(|c| vec![c])),
                )?)
            }
            "Polygon" | "Surface" | "MultiSurface" | "CompositeSurface" => {
                Shape::Areas(polygons(e, dim)?)
            }
            _ => Shape::Curves(vec![curve(e, dim)?]),
        };
        Ok(Self { srs, shape })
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
        let ring = |c: &Curve| signed_area(c).abs();
        match &self.shape {
            Shape::Areas(a) => a
                .iter()
                .map(|p| ring(&p.exterior) - p.interior.iter().map(ring).sum::<f64>())
                .sum(),
            _ => 0.0,
        }
    }

    /// Where a position lies. For points and lines, whether it is on them.
    /// Arcs are taken as they are, not as lines. Coordinates and a tolerance
    /// that are no numbers lie outside everything: check them before.
    #[must_use]
    pub fn locate(&self, x: f64, y: f64, tolerance: f64) -> Location {
        let at = Position { x, y, z: None };
        let near = |c: &Curve| {
            c.pieces().any(|p| match p {
                Piece::Line(a, b) => segment_distance(at, a, b) <= tolerance,
                Piece::Arc(a) => a.distance(at) <= tolerance,
            })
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
    // A compound of a plane and a height system: the plane one comes first.
    let plane = if let Some((_, parts)) = name.split_once("crs-compound?") {
        parts.split('&').find_map(|p| p.strip_prefix("1="))?
    } else if let Some((_, parts)) = name.split_once("crs,") {
        parts.split(',').next()?
    } else {
        name.split('+').next()?
    };
    plane.rsplit([':', '/', '#']).next()?.parse().ok()
}

/// Whether a name joins a plane system and one of heights.
fn is_compound(name: &str) -> bool {
    ["crs-compound?", "crs,", "+", "*"]
        .iter()
        .any(|mark| name.contains(mark))
}

/// Whether two names mean one reference system, as far as this crate knows
/// the notations.
pub(crate) fn same_srs(a: &str, b: &str) -> bool {
    a == b || epsg(a).is_some_and(|c| Some(c) == epsg(b))
}

fn srs_within(e: &Element, into: &mut Vec<String>) {
    into.extend(srs(e));
    e.children().for_each(|c| srs_within(c, into));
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
    ///
    /// # Errors
    ///
    /// Refuses a deviation that is not a positive number, and one that would
    /// need more than a million positions.
    pub fn flat(&self, deviation: f64) -> Result<Flat> {
        let mut left = MOST_POSITIONS;
        let mut line = |c: &Curve| -> Result<Vec<[f64; 2]>> {
            let line = c.linearize_within(deviation, &mut left)?;
            Ok(line.iter().map(|p| [p.x, p.y]).collect())
        };
        Ok(match &self.shape {
            Shape::Points(p) => Flat::MultiPoint(p.iter().map(|p| [p.x, p.y]).collect()),
            Shape::Curves(c) => Flat::MultiLineString(c.iter().map(line).collect::<Result<_>>()?),
            Shape::Areas(a) => {
                let mut areas = Vec::new();
                for p in a {
                    areas.push(
                        std::iter::once(&p.exterior)
                            .chain(&p.interior)
                            .map(&mut line)
                            .collect::<Result<_>>()?,
                    );
                }
                Flat::MultiPolygon(areas)
            }
        })
    }
}

/// Most positions made out of arcs in one go: an arc takes some thirty bytes
/// in a file, and could take any amount of memory as lines.
const MOST_POSITIONS: usize = 1_000_000;

impl Segment {
    fn ends(&self) -> Option<(Position, Position)> {
        match self {
            Self::Line(p) | Self::Arc(p) => Some((*p.first()?, *p.last()?)),
            Self::Circle(p) => Some((p[0], p[0])),
        }
    }
}

/// A straight or circular part of a curve between two positions.
enum Piece {
    Line(Position, Position),
    Arc(Arc),
}

impl Curve {
    fn ends(&self) -> Option<(Position, Position)> {
        Some((
            self.segments.first()?.ends()?.0,
            self.segments.last()?.ends()?.1,
        ))
    }

    /// Its parts in order, with a line across every gap between segments.
    fn pieces(&self) -> impl Iterator<Item = Piece> + '_ {
        let mut end = None;
        self.segments.iter().flat_map(move |s| {
            let ends = s.ends();
            let gap = match (end, ends) {
                (Some(a), Some((b, _))) if a != b => Some(Piece::Line(a, b)),
                _ => None,
            };
            end = ends.map(|(_, e)| e).or(end);
            let parts: Box<dyn Iterator<Item = Piece>> = match s {
                Segment::Line(p) => Box::new(p.windows(2).map(|w| Piece::Line(w[0], w[1]))),
                Segment::Arc(p) => Box::new(
                    p.windows(3)
                        .step_by(2)
                        .flat_map(|w| arc(w[0], w[1], w[2], false)),
                ),
                Segment::Circle([a, b, c]) => Box::new(arc(*a, *b, *c, true).into_iter()),
            };
            gap.into_iter().chain(parts)
        })
    }

    /// Whether it ends where it starts, within `tolerance`.
    #[must_use]
    pub fn is_closed(&self, tolerance: f64) -> bool {
        self.ends().is_some_and(|(a, b)| a.distance(b) <= tolerance)
    }

    /// The curve as straight lines that stay within `deviation` of its arcs.
    ///
    /// # Errors
    ///
    /// Refuses a deviation that is not a positive number, and one that would
    /// need more than a million positions.
    pub fn linearize(&self, deviation: f64) -> Result<Vec<Position>> {
        self.linearize_within(deviation, &mut { MOST_POSITIONS })
    }

    fn linearize_within(&self, deviation: f64, left: &mut usize) -> Result<Vec<Position>> {
        if !(deviation.is_finite() && deviation > 0.0) {
            return Err(format!("{deviation} is not a deviation"));
        }
        let mut out: Vec<Position> = Vec::new();
        for s in &self.segments {
            match s {
                Segment::Line(p) => out.extend(p),
                Segment::Arc(p) => {
                    for w in p.windows(3).step_by(2) {
                        flatten(w[0], w[1], w[2], false, deviation, left, &mut out)?;
                    }
                }
                Segment::Circle([a, b, c]) => {
                    flatten(*a, *b, *c, true, deviation, left, &mut out)?;
                }
            }
        }
        out.dedup();
        Ok(out)
    }
}

/// A circular arc from `a` to `c`.
struct Arc {
    a: Position,
    c: Position,
    /// Its centre relative to `a`: the coordinates are large, the arcs small.
    ux: f64,
    uy: f64,
    r: f64,
    /// Angle at the centre where it starts, and how far it turns: positive
    /// against the clock.
    start: f64,
    sweep: f64,
}

/// Greatest radius taken for a circle; above it, a line.
const STRAIGHT: f64 = 1e7;

impl Arc {
    /// The arc from `a` over `b` to `c`, or the full circle back to `a`; none
    /// for positions in a line.
    fn through(a: Position, b: Position, c: Position, full: bool) -> Option<Self> {
        use std::f64::consts::TAU;
        let (bx, by, cx, cy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
        let d = 2.0 * (bx * cy - by * cx);
        let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
        let (ux, uy) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
        let r = ux.hypot(uy);
        if !r.is_finite() || r > STRAIGHT || r == 0.0 {
            return None;
        }
        let start = (-uy).atan2(-ux);
        let turn = ((cy - uy).atan2(cx - ux) - start).rem_euclid(TAU);
        let sweep = match (full, d > 0.0) {
            (true, true) => TAU,
            (true, false) => -TAU,
            (false, true) => turn,
            (false, false) => turn - TAU,
        };
        Some(Self {
            a,
            c: if full { a } else { c },
            ux,
            uy,
            r,
            start,
            sweep,
        })
    }

    /// The position relative to the centre.
    fn off_centre(&self, p: Position) -> (f64, f64) {
        (p.x - self.a.x - self.ux, p.y - self.a.y - self.uy)
    }

    fn distance(&self, p: Position) -> f64 {
        use std::f64::consts::TAU;
        let (x, y) = self.off_centre(p);
        let turn = (y.atan2(x) - self.start).rem_euclid(TAU);
        let along = if self.sweep > 0.0 {
            turn <= self.sweep
        } else {
            turn - TAU >= self.sweep || turn == 0.0
        };
        if along {
            (x.hypot(y) - self.r).abs()
        } else {
            p.distance(self.a).min(p.distance(self.c))
        }
    }

    /// Whether a position lies between the arc and the line from its start to
    /// its end.
    fn cuts_off(&self, p: Position) -> bool {
        let (x, y) = self.off_centre(p);
        // An arc against the clock is on the right of that line.
        x.hypot(y) < self.r
            && (self.a == self.c || is_left(self.a, self.c, p) != (self.sweep > 0.0))
    }

    /// The area between the arc and that line, positive against the clock.
    fn segment_area(&self) -> f64 {
        self.r * self.r / 2.0 * (self.sweep - self.sweep.sin())
    }
}

/// The parts of an arc: itself, or the line through positions in a line.
fn arc(a: Position, b: Position, c: Position, full: bool) -> Vec<Piece> {
    match Arc::through(a, b, c, full) {
        Some(arc) => vec![Piece::Arc(arc)],
        None => vec![Piece::Line(a, b), Piece::Line(b, c)],
    }
}

/// Adds the arc from `a` over `b` to `c`, or the full circle, as lines.
fn flatten(
    a: Position,
    b: Position,
    c: Position,
    full: bool,
    deviation: f64,
    left: &mut usize,
    out: &mut Vec<Position>,
) -> Result<()> {
    let Some(arc) = Arc::through(a, b, c, full) else {
        out.extend([a, b, c]);
        return Ok(());
    };
    // The chord of an angle t leaves the arc by r (1 - cos(t / 2)).
    let step = 4.0 * (deviation / arc.r / 2.0).min(0.5).sqrt().asin();
    let n = (arc.sweep.abs() / step).ceil().max(2.0);
    #[allow(clippy::cast_precision_loss)]
    let most = *left as f64;
    if n > most {
        return Err(format!(
            "arcs of more than {MOST_POSITIONS} positions at a deviation of {deviation}"
        ));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = n as u32;
    *left -= n as usize;
    out.push(a);
    for i in 1..n {
        let t = arc.start + arc.sweep * f64::from(i) / f64::from(n);
        out.push(Position {
            x: a.x + arc.ux + arc.r * t.cos(),
            y: a.y + arc.uy + arc.r * t.sin(),
            z: None,
        });
    }
    out.push(arc.c);
    Ok(())
}

fn signed_area(c: &Curve) -> f64 {
    let Some((o, _)) = c.ends() else { return 0.0 };
    let line =
        |a: Position, b: Position| ((a.x - o.x) * (b.y - o.y) - (b.x - o.x) * (a.y - o.y)) / 2.0;
    c.pieces()
        .map(|p| match p {
            Piece::Line(a, b) => line(a, b),
            Piece::Arc(arc) => line(arc.a, arc.c) + arc.segment_area(),
        })
        .sum()
}

/// Whether the ray from `p` to the right crosses the line. A position on the
/// line counts as right of it, and one as high as an end as above that end,
/// so that lines which meet are never counted twice.
fn crosses(a: Position, b: Position, p: Position) -> bool {
    (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
}

/// Whether `p` is left of the line from `a` to `b`, by the rule of [`crosses`]
/// for positions on it.
fn is_left(a: Position, b: Position, p: Position) -> bool {
    if (a.y > p.y) != (b.y > p.y) {
        crosses(a, b, p) == (b.y > a.y)
    } else if a.y.total_cmp(&b.y).is_eq() {
        (p.y >= a.y) == (b.x > a.x)
    } else {
        (b.x - a.x) * (p.y - a.y) > (b.y - a.y) * (p.x - a.x)
    }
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
    let closing = ring.ends().map(|(a, b)| Piece::Line(b, a));
    ring.pieces().chain(closing).fold(false, |inside, piece| {
        inside
            != match piece {
                Piece::Line(a, b) => crosses(a, b, p),
                Piece::Arc(arc) => crosses(arc.a, arc.c, p) != arc.cuts_off(p),
            }
    })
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

    /// A polygon whose outer ring is one curve of this segment.
    fn area(segment: &str) -> String {
        format!(
            "<Polygon><exterior><Ring><curveMember><Curve><segments>{segment}</segments></Curve></curveMember></Ring></exterior></Polygon>"
        )
    }

    /// A polygon whose outer ring has a member per part.
    fn ring(parts: &str) -> String {
        let members = parts.replace(
            '|',
            "</posList></LineString></curveMember><curveMember><LineString><posList>",
        );
        format!(
            "<Polygon><exterior><Ring><curveMember><LineString><posList>{members}</posList></LineString></curveMember></Ring></exterior></Polygon>"
        )
    }

    #[test]
    fn a_ring_closed_within_two_millimetres_is_closed() {
        let g = geometry("<Polygon><exterior><LinearRing><posList>0 5.000 0 0 10 0 10 10 0 10 0 5.0015</posList></LinearRing></exterior></Polygon>").unwrap();
        assert_eq!(g.locate(-100.0, 5.001, 0.002), Location::Outside);
        assert_eq!(g.locate(5.0, 5.001, 0.002), Location::Inside);
        let Flat::MultiPolygon(a) = g.flat(0.01).unwrap() else {
            panic!()
        };
        assert_eq!(a[0][0].first(), a[0][0].last());
        assert!(geometry(&ring("0 0 10 0|10 0 10 10 0 10|0 10 0 0")).is_ok());
    }

    #[test]
    fn a_position_near_an_arc_is_measured_to_the_arc() {
        let g = geometry(&area(
            "<Circle><posList>100 0 0 100 -100 0</posList></Circle>",
        ))
        .unwrap();
        let half = geometry(
            "<Curve><segments><Arc><posList>100 0 0 100 -100 0</posList></Arc></segments></Curve>",
        )
        .unwrap();
        for i in 0..360 {
            let t = f64::from(i).to_radians();
            let at = |g: &Geometry, r: f64, tol: f64| g.locate(r * t.cos(), r * t.sin(), tol);
            assert_eq!(at(&g, 100.001, 0.002), Location::Boundary, "{i}");
            assert_eq!(at(&g, 100.5, 1.0), Location::Boundary, "{i}");
            assert_eq!(at(&g, 98.2, 1.0), Location::Inside, "{i}");
            assert_eq!(at(&g, 101.1, 1.0), Location::Outside, "{i}");
            let on = if i <= 180 {
                Location::Boundary
            } else {
                Location::Outside
            };
            if i != 359 && i != 181 {
                assert_eq!(at(&half, 100.001, 0.002), on, "{i}");
            }
        }
        assert!((g.area() - 1e4 * std::f64::consts::PI).abs() < 1e-6);
    }

    /// Whole numbers put many positions on a chord or level with a corner.
    #[test]
    fn arcs_and_their_lines_enclose_the_same_positions() {
        for segments in [
            // More and less than half a circle, both ways round.
            "<Arc><posList>0 0 9 3 0 6</posList></Arc><LineStringSegment><posList>0 6 -6 6 -6 0 0 0</posList></LineStringSegment>",
            "<Arc><posList>0 0 1 3 0 6</posList></Arc><LineStringSegment><posList>0 6 -6 6 -6 0 0 0</posList></LineStringSegment>",
            "<Arc><posList>0 0 -1 3 0 6</posList></Arc><LineStringSegment><posList>0 6 -6 6 -6 0 0 0</posList></LineStringSegment>",
            "<Arc><posList>0 6 9 3 0 0</posList></Arc><LineStringSegment><posList>0 0 -6 0 -6 6 0 6</posList></LineStringSegment>",
            "<Arc><posList>-6 0 -3 -9 0 0</posList></Arc><LineStringSegment><posList>0 0 0 6 -6 6 -6 0</posList></LineStringSegment>",
            "<Arc><posList>-6 0 -3 1 0 0</posList></Arc><LineStringSegment><posList>0 0 0 6 -6 6 -6 0</posList></LineStringSegment>",
            "<Arc><posList>0 0 7 1 6 6</posList></Arc><LineStringSegment><posList>6 6 -6 6 0 0</posList></LineStringSegment>",
            "<ArcString><posList>5 0 0 5 -5 0 0 -5 5 0</posList></ArcString>",
            "<Circle><posList>5 0 0 5 -5 0</posList></Circle>",
        ] {
            let g = geometry(&area(segments)).unwrap();
            let Flat::MultiPolygon(a) = g.flat(1e-5).unwrap() else {
                panic!()
            };
            let p = |p: &[f64; 2]| Position {
                x: p[0],
                y: p[1],
                z: None,
            };
            let lines = Curve {
                segments: vec![Segment::Line(a[0][0].iter().map(p).collect())],
            };
            let lines = Geometry {
                srs: None,
                shape: Shape::Areas(vec![Polygon {
                    exterior: lines,
                    interior: Vec::new(),
                }]),
            };
            assert!((g.area() - lines.area()).abs() < 1e-3, "{segments}");
            for x in -28..=28 {
                for y in -28..=28 {
                    let (x, y) = (f64::from(x) / 2.0, f64::from(y) / 2.0);
                    assert_eq!(
                        g.locate(x, y, 1e-3),
                        lines.locate(x, y, 1e-3),
                        "{segments} {x} {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn many_wide_arcs_take_no_memory_and_flat_refuses_them() {
        let arcs = " 5e6 5e6 1e7 0 5e6 -5e6 0 0".repeat(5000);
        let g = geometry(&area(&format!(
            "<ArcString><posList>0 0{arcs}</posList></ArcString>"
        )))
        .unwrap();
        let _ = g.locate(1.0, 1.0, 0.002);
        assert!(g.flat(0.01).is_err());
        for d in [f64::NAN, 0.0, -1.0, f64::INFINITY] {
            assert!(g.flat(d).is_err());
        }
    }

    #[test]
    fn a_reference_system_with_heights_has_three_coordinates() {
        for name in ["EPSG:25832+7837", "urn:adv:crs:ETRS89_UTM32*DE_DHHN2016_NH"] {
            let line = |dimension: &str, list: &str| {
                geometry(&format!(
                    "<LineString srsName='{name}'{dimension}><posList>{list}</posList></LineString>"
                ))
            };
            let g = line("", "0 0 45 100 0 45").unwrap();
            assert_eq!(g.locate(50.0, 0.0, 0.002), Location::Boundary);
            assert_eq!(g.epsg(), Some(25832));
            assert!(line("", "0 0 100 0").is_err());
            assert!(line(" srsDimension='2'", "0 0 100 0").is_ok());
        }
    }

    #[test]
    fn the_reference_system_may_stand_on_a_part() {
        let g = geometry(&format!("<MultiSurface><surfaceMember><Polygon srsName='EPSG:25833'><exterior>{SQUARE}</exterior></Polygon></surfaceMember></MultiSurface>")).unwrap();
        assert_eq!(g.epsg(), Some(25833));
    }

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
            (g.area() - 50.0 * std::f64::consts::PI).abs() < 1e-6,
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
            let line = c.linearize(0.001).unwrap();
            assert!(
                line.iter()
                    .all(|q| (q.x.hypot(q.y) - 1.0).abs() < 1e-9 && q.y * want > -1e-9)
            );
        }
        let circle = Curve {
            segments: vec![Segment::Circle([p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0)])],
        };
        assert!(circle.is_closed(0.0));
        assert!((signed_area(&circle) - std::f64::consts::PI).abs() < 1e-9);
        let flat = Curve {
            segments: vec![Segment::Arc(vec![p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0)])],
        };
        assert_eq!(flat.linearize(0.01).unwrap().len(), 3);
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
            // Parts in the wrong order, one missing, one the wrong way round.
            &ring("0 0 10 0|10 10 0 10|10 0 10 10|0 10 0 0"),
            &ring("0 0 10 0|0 10 0 0"),
            &ring("0 0 10 0|0 10 10 10 10 0|0 10 0 0"),
            // A vertex and an area in other notations of GML.
            "<Polygon><exterior><LinearRing><pos>0 0</pos><pos>10 0</pos><pointProperty><Point><pos>10 10</pos></Point></pointProperty><pos>0 10</pos><pos>0 0</pos></LinearRing></exterior></Polygon>",
            &format!(
                "<MultiSurface><surfaceMember><Polygon><exterior>{SQUARE}</exterior></Polygon></surfaceMember><surfaceMembers/></MultiSurface>"
            ),
            // No circle, and an arc that is a point or a circle.
            &area("<Circle><posList>10 0 -10 0 10 0</posList></Circle>"),
            &area("<Circle><posList>10 0 0 0 -10 0</posList></Circle>"),
            &area("<Arc><posList>10 0 0 10 10 0</posList></Arc>"),
            &area("<Arc><posList>500010 5600000 499990 5600000 500010 5600000.001</posList></Arc>"),
            &area(
                "<ArcString><posList>500010 5600000 499990 5600000 500010 5599999.999</posList></ArcString>",
            ),
            &format!(
                "<MultiSurface srsName='EPSG:25832'><surfaceMember><Polygon srsName='EPSG:25833'><exterior>{SQUARE}</exterior></Polygon></surfaceMember></MultiSurface>"
            ),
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
            (
                "urn:ogc:def:crs,crs:EPSG::25832,crs:EPSG::7837",
                Some(25832),
            ),
            (
                "http://www.opengis.net/def/crs-compound?1=http://www.opengis.net/def/crs/EPSG/0/25833&2=http://www.opengis.net/def/crs/EPSG/0/7837",
                Some(25833),
            ),
            ("EPSG:25832+7837", Some(25832)),
            ("urn:adv:crs:SOMETHING", None),
            ("25832", None),
        ] {
            assert_eq!(epsg(name), want, "{name}");
        }
    }
}
