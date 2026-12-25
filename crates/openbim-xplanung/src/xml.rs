//! A namespace-aware XML tree, read under bounds and written deterministically.
//!
//! XPlanGML defines several hundred feature types, and extends them in every
//! version. The tree keeps every one of them, known here or not, so that
//! reading and writing a plan loses nothing; [`crate::bplan`] interprets the
//! part that limits a building.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::Error;

/// Namespace of GML 3.2.
pub const GML: &str = "http://www.opengis.net/gml/3.2";
/// Namespace of `XLink`, which carries every reference between features.
pub const XLINK: &str = "http://www.w3.org/1999/xlink";
/// Namespace of WFS 2.0, whose feature collections a service returns.
pub const WFS: &str = "http://www.opengis.net/wfs/2.0";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Bounds for reading a document from an untrusted source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// Size of the document in bytes.
    pub bytes: usize,
    /// Nesting depth of elements.
    pub depth: usize,
    /// Number of elements.
    pub elements: usize,
    /// Number of attributes of one element, of namespace prefixes in scope,
    /// and of namespaces.
    pub attributes: usize,
}

impl Default for Limits {
    /// 256 MiB, 64 levels, 5 million elements, 256 attributes each.
    fn default() -> Self {
        Self {
            bytes: 256 << 20,
            depth: 64,
            elements: 5_000_000,
            attributes: 256,
        }
    }
}

impl Limits {
    /// These limits with another bound on the size in bytes.
    #[must_use]
    pub fn with_bytes(self, bytes: usize) -> Self {
        Self { bytes, ..self }
    }

    /// These limits with another bound on the nesting depth. Depths above
    /// 1000 are cut to 1000: the tree is walked recursively.
    #[must_use]
    pub fn with_depth(self, depth: usize) -> Self {
        Self {
            depth: depth.min(1000),
            ..self
        }
    }

    /// These limits with another bound on the number of elements.
    #[must_use]
    pub fn with_elements(self, elements: usize) -> Self {
        Self { elements, ..self }
    }

    /// These limits with another bound on attributes and prefixes. Reading
    /// takes time with the square of it.
    #[must_use]
    pub fn with_attributes(self, attributes: usize) -> Self {
        Self { attributes, ..self }
    }
}

/// An element or attribute name: namespace and local name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    /// The namespace; empty for none.
    pub namespace: Arc<str>,
    /// The name without its prefix.
    pub local: String,
}

impl Name {
    /// A name in a namespace.
    #[must_use]
    pub fn new(namespace: impl Into<Arc<str>>, local: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            local: local.into(),
        }
    }

    /// Whether this is `local` in `namespace`.
    #[must_use]
    pub fn is(&self, namespace: &str, local: &str) -> bool {
        self.local == local && &*self.namespace == namespace
    }
}

/// What an element contains, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A child element.
    Element(Element),
    /// Text. Whitespace between child elements is not kept.
    Text(String),
}

/// An XML element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Its name.
    pub name: Name,
    /// Its attributes, in document order, without namespace declarations.
    pub attributes: Vec<(Name, String)>,
    /// Its content.
    pub content: Vec<Content>,
}

impl Element {
    /// An element without attributes and content.
    #[must_use]
    pub fn new(name: Name) -> Self {
        Self {
            name,
            attributes: Vec::new(),
            content: Vec::new(),
        }
    }

    /// The child elements.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.content.iter().filter_map(|c| match c {
            Content::Element(e) => Some(e),
            Content::Text(_) => None,
        })
    }

    /// The child elements with this local name, in any namespace.
    pub fn named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a Self> + 'a {
        self.children().filter(move |e| e.name.local == local)
    }

    /// The first child element with this local name.
    #[must_use]
    pub fn child(&self, local: &str) -> Option<&Self> {
        self.children().find(|e| e.name.local == local)
    }

    /// The text directly in this element, trimmed.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for c in &self.content {
            if let Content::Text(t) = c {
                out.push_str(t);
            }
        }
        out.trim().to_owned()
    }

    /// The value of an attribute by namespace (empty for none) and name.
    #[must_use]
    pub fn attribute(&self, namespace: &str, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n.is(namespace, local))
            .map(|(_, v)| v.as_str())
    }

    /// The `xlink:href` of a reference.
    #[must_use]
    pub fn href(&self) -> Option<&str> {
        self.attribute(XLINK, "href")
    }

    /// Whether the element says it has no value (`xsi:nil`).
    #[must_use]
    pub fn is_nil(&self) -> bool {
        matches!(self.attribute(XSI, "nil"), Some("true" | "1"))
    }
}

struct Scope {
    /// Prefix bindings of the open elements, innermost last.
    bindings: Vec<(String, Arc<str>)>,
    /// One shared string per namespace.
    known: BTreeMap<String, Arc<str>>,
}

impl Scope {
    fn intern(&mut self, ns: &str) -> Arc<str> {
        if let Some(a) = self.known.get(ns) {
            return Arc::clone(a);
        }
        let a: Arc<str> = Arc::from(ns);
        self.known.insert(ns.to_owned(), Arc::clone(&a));
        a
    }

    fn resolve(&mut self, prefix: &str) -> Option<Arc<str>> {
        if prefix == "xml" {
            return Some(self.intern(XML));
        }
        match self.bindings.iter().rev().find(|(p, _)| p == prefix) {
            Some((_, ns)) => Some(Arc::clone(ns)),
            None if prefix.is_empty() => Some(self.intern("")),
            None => None,
        }
    }

    fn name(&mut self, raw: &str, attribute: bool) -> Result<Name, String> {
        let (prefix, local) = raw.split_once(':').unwrap_or(("", raw));
        if local.is_empty() || local.contains(':') {
            return Err(format!("malformed name {raw:?}"));
        }
        // An unprefixed attribute has no namespace, whatever the default is.
        let namespace = if attribute && prefix.is_empty() {
            self.intern("")
        } else {
            self.resolve(prefix)
                .ok_or_else(|| format!("undeclared prefix in {raw:?}"))?
        };
        Ok(Name {
            namespace,
            local: local.to_owned(),
        })
    }
}

fn open(
    scope: &mut Scope,
    e: &BytesStart<'_>,
    version: XmlVersion,
) -> Result<(Element, usize), String> {
    let mark = scope.bindings.len();
    let mut raw = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| e.to_string())?;
        let key: &str = a.key.as_ref();
        let value = a
            .normalized_value(version)
            .map_err(|e| e.to_string())?
            .into_owned();
        let prefix = if key == "xmlns" {
            Some("")
        } else {
            key.strip_prefix("xmlns:")
        };
        if let Some(prefix) = prefix {
            if value.is_empty() && !prefix.is_empty() {
                return Err(format!("prefix {prefix:?} bound to no namespace"));
            }
            // Names are compared with each other all the time.
            if value.len() > 1024 {
                return Err("a namespace of more than 1024 bytes".to_owned());
            }
            let ns = scope.intern(&value);
            scope.bindings.push((prefix.to_owned(), ns));
        } else {
            raw.push((key.to_owned(), value));
        }
    }
    let mut element = Element::new(scope.name(e.name().as_ref(), false)?);
    for (key, mut value) in raw {
        let name = scope.name(&key, true)?;
        if element.attributes.iter().any(|(n, _)| *n == name) {
            return Err(format!("repeated attribute {key:?}"));
        }
        // The one value that depends on prefixes: written with ours.
        if name.is(XSI, "type") {
            let (prefix, local) = value.split_once(':').unwrap_or(("", &value));
            if let Some(own) = scope.resolve(prefix).as_deref().and_then(preferred_prefix) {
                value = format!("{own}:{local}");
            }
        }
        element.attributes.push((name, value));
    }
    Ok((element, mark))
}

/// Closes an element: whitespace between children is layout, not content.
fn close(mut e: Element) -> Element {
    if e.children().next().is_some() {
        e.content
            .retain(|c| !matches!(c, Content::Text(t) if t.trim().is_empty()));
    }
    e
}

fn push_text(stack: &mut [(Element, usize)], text: &str) -> Result<(), String> {
    if let Some(c) = text.chars().find(|c| !is_xml_char(*c)) {
        return Err(format!("character U+{:04X} is not allowed", u32::from(c)));
    }
    match stack.last_mut() {
        Some((e, _)) => match e.content.last_mut() {
            Some(Content::Text(t)) => t.push_str(text),
            _ => e.content.push(Content::Text(text.to_owned())),
        },
        None if text
            .trim_matches(['\u{feff}', ' ', '\t', '\r', '\n'])
            .is_empty() => {}
        None => return Err("text outside the root element".to_owned()),
    }
    Ok(())
}

/// Reads one document.
pub(crate) fn parse(bytes: &[u8], limits: Limits) -> Result<Element, Error> {
    if bytes.len() > limits.bytes {
        return Err(Error::LimitExceeded {
            limit: "size in bytes",
            allowed: limits.bytes,
        });
    }
    // XPlanGML is exchanged as UTF-8; anything else is refused, not guessed.
    let text = std::str::from_utf8(bytes).map_err(|e| Error::Xml {
        detail: "not UTF-8".to_owned(),
        position: e.valid_up_to() as u64,
    })?;
    let mut reader = Reader::from_str(text);
    let mut scope = Scope {
        bindings: Vec::new(),
        known: BTreeMap::new(),
    };
    let mut stack: Vec<(Element, usize)> = Vec::new();
    let mut root = None;
    let mut version = XmlVersion::Implicit1_0;
    let mut count = 0_usize;
    let depth = limits.depth.min(1000);
    loop {
        let event = reader.read_event();
        let position = reader.buffer_position();
        let fail = |detail: String| Error::Xml { detail, position };
        let event = event.map_err(|e| fail(e.to_string()))?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                count += 1;
                if count > limits.elements {
                    return Err(Error::LimitExceeded {
                        limit: "number of elements",
                        allowed: limits.elements,
                    });
                }
                if stack.len() >= depth {
                    return Err(Error::LimitExceeded {
                        limit: "nesting depth",
                        allowed: depth,
                    });
                }
                if stack.is_empty() && root.is_some() {
                    return Err(fail("a second root element".to_owned()));
                }
                let too_many = || Error::LimitExceeded {
                    limit: "number of attributes",
                    allowed: limits.attributes,
                };
                // Counted first: looking for repeated ones compares them all.
                if e.attributes().with_checks(false).count() > limits.attributes {
                    return Err(too_many());
                }
                stack.push(open(&mut scope, e, version).map_err(fail)?);
                if scope.bindings.len().max(scope.known.len()) > limits.attributes {
                    return Err(too_many());
                }
                if matches!(event, Event::Empty(_)) {
                    finish(&mut stack, &mut scope, &mut root);
                }
            }
            Event::End(_) => finish(&mut stack, &mut scope, &mut root),
            Event::Decl(d) => version = d.xml_version().map_err(|e| fail(e.to_string()))?,
            Event::Text(t) => push_text(&mut stack, &t.xml_content(version)).map_err(fail)?,
            Event::CData(t) => push_text(&mut stack, &t.xml_content(version)).map_err(fail)?,
            Event::GeneralRef(r) => match r.resolve_char_ref().map_err(|e| fail(e.to_string()))? {
                Some(c) => push_text(&mut stack, c.encode_utf8(&mut [0; 4])).map_err(fail)?,
                None => match resolve_predefined_entity(&r) {
                    Some(s) => push_text(&mut stack, s).map_err(fail)?,
                    None => return Err(fail(format!("unknown entity {:?}", &*r))),
                },
            },
            Event::DocType(_) => return Err(fail("a document type declaration".to_owned())),
            Event::Eof if stack.is_empty() => break,
            Event::Eof => return Err(fail("the document ends inside an element".to_owned())),
            Event::Comment(_) | Event::PI(_) => {}
        }
    }
    root.ok_or(Error::Xml {
        detail: "no root element".to_owned(),
        position: 0,
    })
}

fn finish(stack: &mut Vec<(Element, usize)>, scope: &mut Scope, root: &mut Option<Element>) {
    if let Some((e, mark)) = stack.pop() {
        scope.bindings.truncate(mark);
        let e = close(e);
        match stack.last_mut() {
            Some((parent, _)) => parent.content.push(Content::Element(e)),
            None => *root = Some(e),
        }
    }
}

/// The characters XML 1.0 allows in a document.
fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

fn preferred_prefix(ns: &str) -> Option<&'static str> {
    match ns {
        GML => Some("gml"),
        XLINK => Some("xlink"),
        WFS => Some("wfs"),
        XSI => Some("xsi"),
        XML => Some("xml"),
        "http://www.w3.org/2001/XMLSchema" => Some("xs"),
        _ if ns.starts_with("http://www.xplanung.de/xplangml/") => Some("xplan"),
        _ => None,
    }
}

/// Writes one document. The same tree gives the same bytes.
pub(crate) fn write(root: &Element) -> Result<String, Error> {
    let mut prefixes: BTreeMap<Arc<str>, String> = BTreeMap::new();
    collect(root, &mut prefixes);
    let mut other = 0;
    let mut taken = std::collections::BTreeSet::new();
    for (ns, prefix) in &mut prefixes {
        match preferred_prefix(ns) {
            Some(p) if taken.insert(p) => p.clone_into(prefix),
            _ => {
                other += 1;
                *prefix = format!("ns{other}");
            }
        }
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    write_element(root, &prefixes, 0, &mut out)?;
    out.push('\n');
    Ok(out)
}

fn collect(e: &Element, into: &mut BTreeMap<Arc<str>, String>) {
    for ns in
        std::iter::once(&e.name.namespace).chain(e.attributes.iter().map(|(n, _)| &n.namespace))
    {
        if !ns.is_empty() && !into.contains_key(ns) {
            into.insert(Arc::clone(ns), String::new());
        }
    }
    // A type name in a value needs its prefix declared as well.
    if let Some(t) = e.attribute(XSI, "type") {
        for ns in [GML, "http://www.w3.org/2001/XMLSchema"] {
            if t.split_once(':')
                .is_some_and(|(p, _)| preferred_prefix(ns) == Some(p))
                && !into.contains_key(ns)
            {
                into.insert(Arc::from(ns), String::new());
            }
        }
    }
    e.children().for_each(|c| collect(c, into));
}

fn is_ncname(s: &str) -> bool {
    let start = |c: char| c == '_' || c.is_alphabetic();
    s.starts_with(start)
        && s.chars()
            .all(|c| start(c) || c.is_numeric() || matches!(c, '-' | '.' | '\u{B7}'))
}

fn write_name(
    n: &Name,
    prefixes: &BTreeMap<Arc<str>, String>,
    out: &mut String,
) -> Result<(), Error> {
    if !is_ncname(&n.local) {
        return Err(Error::Unwritable {
            detail: format!("the name {:?}", n.local),
        });
    }
    if let Some(p) = prefixes.get(&n.namespace) {
        out.push_str(p);
        out.push(':');
    }
    out.push_str(&n.local);
    Ok(())
}

fn escape(s: &str, attribute: bool, out: &mut String) -> Result<(), Error> {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            // Kept as a reference, or a reader would normalise it away.
            '\r' => out.push_str("&#xD;"),
            '\n' | '\t' if attribute => {
                let _ = write!(out, "&#x{:X};", u32::from(c));
            }
            c if is_xml_char(c) => out.push(c),
            c => {
                return Err(Error::Unwritable {
                    detail: format!("character U+{:04X}", u32::from(c)),
                });
            }
        }
    }
    Ok(())
}

fn write_element(
    e: &Element,
    prefixes: &BTreeMap<Arc<str>, String>,
    depth: usize,
    out: &mut String,
) -> Result<(), Error> {
    out.push('<');
    write_name(&e.name, prefixes, out)?;
    if depth == 0 {
        for (ns, p) in prefixes.iter().filter(|(ns, _)| &***ns != XML) {
            let _ = write!(out, " xmlns:{p}=\"");
            escape(ns, true, out)?;
            out.push('"');
        }
    }
    for (n, v) in &e.attributes {
        out.push(' ');
        write_name(n, prefixes, out)?;
        out.push_str("=\"");
        escape(v, true, out)?;
        out.push('"');
    }
    if e.content.is_empty() {
        out.push_str("/>");
        return Ok(());
    }
    out.push('>');
    // Indent only where there is no text that the layout would change.
    let layout = e.content.iter().all(|c| matches!(c, Content::Element(_)));
    for c in &e.content {
        if layout {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", depth + 1));
        }
        match c {
            Content::Element(c) => write_element(c, prefixes, depth + 1, out)?,
            Content::Text(t) => escape(t, false, out)?,
        }
    }
    if layout {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    }
    out.push_str("</");
    write_name(&e.name, prefixes, out)?;
    out.push('>');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Result<Element, Error> {
        parse(s.as_bytes(), Limits::default())
    }

    #[test]
    fn prefixes_do_not_matter_and_scopes_end() {
        let a = read("<a xmlns='u'><b xmlns='v' x='1'/><b/></a>").unwrap();
        let b = read("<p:a xmlns:p='u'><q:b xmlns:q='v' x='1'/><p:b/></p:a>").unwrap();
        assert_eq!(a, b);
        assert!(read("<a><p:b xmlns:p='u'/><p:b/></a>").is_err());
    }

    #[test]
    fn a_written_tree_reads_back_equal() {
        let tree = read(
            "<x:a xmlns:x='http://www.xplanung.de/xplangml/6/1' xmlns:o='urn:o' o:k='a&quot;&#xA;&#x9;b' z='&lt;'>\
             <x:t> two  words &amp; &#xD; \u{e4} </x:t><o:e/><x:m>a<x:b/>c</x:m></x:a>",
        )
        .unwrap();
        let text = write(&tree).unwrap();
        assert_eq!(read(&text).unwrap(), tree);
        assert_eq!(write(&read(&text).unwrap()).unwrap(), text);
    }

    #[test]
    fn a_type_name_keeps_its_meaning_under_another_prefix() {
        let t = "<a xmlns:s='http://www.w3.org/2001/XMLSchema-instance' xmlns:g='http://www.opengis.net/gml/3.2' s:type='g:PointType'/>";
        let tree = read(t).unwrap();
        let text = write(&tree).unwrap();
        assert!(
            text.contains("xsi:type=\"gml:PointType\"") && text.contains("xmlns:gml="),
            "{text}"
        );
        assert_eq!(read(&text).unwrap(), tree);
    }

    #[test]
    fn refuses_what_is_not_one_well_formed_document() {
        for bad in [
            "",
            "text",
            "<a>",
            "<a></b>",
            "<a/><b/>",
            "<a/>x",
            "<p:a/>",
            "<a x='1' x='2'/>",
            "<a>&nbsp;</a>",
            "<!DOCTYPE a [<!ENTITY e 'x'>]><a>&e;</a>",
            "<a>\u{1}</a>",
            "<a>&#1;</a>",
            "<a:b:c xmlns:a='u'/>",
        ] {
            assert!(
                matches!(read(bad), Err(Error::Xml { .. })),
                "{bad:?}: {:?}",
                read(bad)
            );
        }
        assert!(matches!(
            parse(b"<a>\xff</a>", Limits::default()),
            Err(Error::Xml { .. })
        ));
    }

    #[test]
    fn bounds_hold() {
        let deep = "<a>".repeat(100) + &"</a>".repeat(100);
        assert!(matches!(
            read(&deep),
            Err(Error::LimitExceeded {
                limit: "nesting depth",
                ..
            })
        ));
        let l = Limits::default();
        assert!(matches!(
            parse(b"<a/>", l.with_bytes(3)),
            Err(Error::LimitExceeded { .. })
        ));
        assert!(matches!(
            parse(b"<a><b/><b/></a>", l.with_elements(2)),
            Err(Error::LimitExceeded { .. })
        ));
        for name in ["a", "xmlns:a"] {
            use std::fmt::Write as _;
            let mut many = "<a".to_owned();
            for i in 0..100_000 {
                write!(many, " {name}{i}='u'").unwrap();
            }
            assert!(matches!(
                read(&(many + "/>")),
                Err(Error::LimitExceeded {
                    limit: "number of attributes",
                    ..
                })
            ));
        }
        // Written, all of them would stand on the root element.
        let many: String =
            (0..300).fold(String::new(), |s, i| s + &format!("<b xmlns='urn:{i}'/>"));
        assert!(matches!(
            read(&format!("<a>{many}</a>")),
            Err(Error::LimitExceeded { .. })
        ));
        assert!(read(&format!("<a xmlns='{}'/>", "u".repeat(2000))).is_err());
        assert_eq!(l.with_depth(usize::MAX).depth, 1000);
    }

    #[test]
    fn text_that_xml_cannot_carry_is_refused_not_written() {
        let mut e = Element::new(Name::new("", "a"));
        e.content.push(Content::Text("\u{b}".to_owned()));
        assert!(matches!(write(&e), Err(Error::Unwritable { .. })));
        assert!(matches!(
            write(&Element::new(Name::new("", "a b"))),
            Err(Error::Unwritable { .. })
        ));
    }
}
