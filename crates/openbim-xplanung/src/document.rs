//! The exchange document: a collection of features in one XPlanGML version.

use std::fmt;

use crate::Error;
use crate::gml::{Geometry, srs};
use crate::xml::{self, Element, GML, Limits, Name, WFS, XLINK};

const PREFIX: &str = "http://www.xplanung.de/xplangml/";

/// A version of XPlanGML, as its namespace names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Version {
    /// XPlanGML 5.0.
    V5_0,
    /// XPlanGML 5.1.
    V5_1,
    /// XPlanGML 5.2.
    V5_2,
    /// XPlanGML 5.3.
    V5_3,
    /// XPlanGML 5.4.
    V5_4,
    /// XPlanGML 6.0.
    V6_0,
    /// XPlanGML 6.1.
    V6_1,
}

impl Version {
    /// Every version this crate reads and writes, oldest first.
    pub const ALL: [Self; 7] = [
        Self::V5_0,
        Self::V5_1,
        Self::V5_2,
        Self::V5_3,
        Self::V5_4,
        Self::V6_0,
        Self::V6_1,
    ];

    /// The number, for example `6.1`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V5_0 => "5.0",
            Self::V5_1 => "5.1",
            Self::V5_2 => "5.2",
            Self::V5_3 => "5.3",
            Self::V5_4 => "5.4",
            Self::V6_0 => "6.0",
            Self::V6_1 => "6.1",
        }
    }

    /// The namespace, for example `http://www.xplanung.de/xplangml/6/1`.
    #[must_use]
    pub fn namespace(self) -> String {
        format!("{PREFIX}{}", self.as_str().replace('.', "/"))
    }

    fn of(namespace: &str) -> Option<Self> {
        let number = namespace.strip_prefix(PREFIX)?;
        Self::ALL
            .into_iter()
            .find(|v| v.as_str().replace('.', "/") == number)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An XPlanGML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The version all its features are in.
    pub version: Version,
    /// Attributes of the collection, such as `gml:id`.
    pub attributes: Vec<(Name, String)>,
    /// What stands before the features, such as `gml:boundedBy`.
    pub header: Vec<Element>,
    /// The plans, their sections and contents, in document order.
    pub features: Vec<Feature>,
}

/// A plan, a section of a plan, a plan content, a text or a presentation
/// object, with every property the file gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    /// The element itself.
    pub element: Element,
}

impl Feature {
    /// Its `gml:id`.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.element.attribute(GML, "id")
    }

    /// Its class, for example `BP_BaugebietsTeilFlaeche`.
    #[must_use]
    pub fn class(&self) -> &str {
        &self.element.name.local
    }

    /// The text of a property; none where it is missing, empty or nil.
    #[must_use]
    pub fn text(&self, property: &str) -> Option<String> {
        text_of(&self.element, property)
    }

    /// The identifiers of the features a property refers to within the
    /// document. References to anywhere else are in [`Document::dangling`].
    pub fn references<'a>(&'a self, property: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.element
            .named(property)
            .filter_map(|e| e.href()?.strip_prefix('#'))
    }

    /// The element of its geometry, whichever property holds it.
    fn geometry_element(&self) -> Option<&Element> {
        self.element
            .children()
            .filter(|p| &*p.name.namespace != GML)
            .filter_map(|p| p.children().next())
            .find(|g| &*g.name.namespace == GML)
    }

    /// A property that should hold a geometry and does not.
    fn unread_geometry(&self) -> Option<String> {
        let p = self.element.children().find(|p| {
            matches!(
                p.name.local.as_str(),
                "position" | "geltungsbereich" | "raeumlicherGeltungsbereich"
            ) && !p.is_nil()
        })?;
        Some(match (p.href(), p.children().next()) {
            (Some(to), _) => format!("{} refers to {to:?}", p.name.local),
            (None, Some(g)) => format!(
                "{} holds {} of the namespace {:?}",
                p.name.local, g.name.local, g.name.namespace
            ),
            (None, None) => format!("{} is empty", p.name.local),
        })
    }
}

pub(crate) fn text_of(e: &Element, property: &str) -> Option<String> {
    let p = e.child(property).filter(|p| !p.is_nil())?;
    Some(p.text()).filter(|t| !t.is_empty())
}

/// Takes an element as a feature, and its version for that of the document.
fn feature(element: Element, namespace: &mut Option<String>) -> Result<Feature, Error> {
    let ns = &element.name.namespace;
    if ns.starts_with(PREFIX) {
        let first = namespace.get_or_insert_with(|| ns.to_string());
        if **first != **ns {
            return Err(Error::MixedVersions {
                first: first.clone(),
                other: ns.to_string(),
            });
        }
    }
    Ok(Feature { element })
}

/// Refuses an answer that a service cut off: rules would be missing from it.
fn complete(collection: &Element) -> Result<(), Error> {
    if collection.child("truncatedResponse").is_some() {
        return Err(Error::Incomplete {
            detail: "a truncated response".to_owned(),
        });
    }
    let count = |name| {
        collection
            .attribute("", name)
            .and_then(|n| n.trim().parse::<u64>().ok())
    };
    match (count("numberMatched"), count("numberReturned")) {
        (Some(all), Some(some)) if some < all => Err(Error::Incomplete {
            detail: format!("{some} of {all} features"),
        }),
        _ => Ok(()),
    }
}

/// Drops features that are there twice, as services return what others refer
/// to; refuses two that differ.
fn once(features: &mut Vec<Feature>) -> Result<(), Error> {
    let mut first = std::collections::BTreeMap::new();
    let mut again = std::collections::BTreeSet::new();
    for (i, f) in features.iter().enumerate() {
        let Some(id) = f.id() else { continue };
        match first.get(id) {
            None => {
                first.insert(id, i);
            }
            Some(&j) if features[j] == *f => {
                again.insert(i);
            }
            Some(_) => return Err(Error::RepeatedId { id: id.to_owned() }),
        }
    }
    let mut i = 0..;
    features.retain(|_| !i.next().is_some_and(|i| again.contains(&i)));
    Ok(())
}

/// Sorts the content of a collection into features and what stands before
/// them.
fn collect(
    content: Vec<xml::Content>,
    own: bool,
    namespace: &mut Option<String>,
    header: &mut Vec<Element>,
    features: &mut Vec<Feature>,
) -> Result<(), Error> {
    for c in content {
        let xml::Content::Element(mut e) = c else {
            return Err(Error::Xml {
                detail: "text between the features".to_owned(),
                position: 0,
            });
        };
        let known = matches!(&*e.name.namespace, GML | WFS);
        match e.name.local.as_str() {
            "featureMember" | "featureMembers" | "member" if known => {
                for f in e.content {
                    let xml::Content::Element(f) = f else {
                        continue;
                    };
                    // A service may nest a collection per queried class.
                    if f.name.is(WFS, "FeatureCollection") {
                        complete(&f)?;
                        collect(f.content, own, namespace, &mut Vec::new(), features)?;
                        continue;
                    }
                    features.push(feature(f, namespace)?);
                }
            }
            // Features a service adds because others refer to them.
            "additionalObjects" if known => {
                for c in e.content {
                    if let xml::Content::Element(c) = c {
                        collect(c.content, own, namespace, &mut Vec::new(), features)?;
                    }
                }
            }
            "boundedBy" if known => {
                e.name.namespace = std::sync::Arc::from(GML);
                header.push(e);
            }
            // Invalid, but found in real files: a feature without a member
            // around it. In the header it would go unseen.
            _ if e.name.namespace.starts_with(PREFIX) => features.push(feature(e, namespace)?),
            _ if own => header.push(e),
            _ => {}
        }
    }
    Ok(())
}

impl Document {
    /// Reads a document under the default [`Limits`].
    ///
    /// Accepts the exchange document `XPlanAuszug` and the feature
    /// collection of a WFS 2.0; the latter becomes an `XPlanAuszug`.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        Self::read_with(bytes, Limits::default())
    }

    /// Reads a document under other limits.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub fn read_with(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        let root = xml::parse(bytes, limits)?;
        let own = root.name.local == "XPlanAuszug" && root.name.namespace.starts_with(PREFIX);
        if !own && !root.name.is(WFS, "FeatureCollection") {
            return Err(Error::NotXPlanGml {
                namespace: root.name.namespace.to_string(),
                name: root.name.local,
            });
        }
        if !own {
            complete(&root)?;
        }
        let mut namespace = own.then(|| root.name.namespace.to_string());
        let (mut header, mut features) = (Vec::new(), Vec::new());
        collect(
            root.content,
            own,
            &mut namespace,
            &mut header,
            &mut features,
        )?;
        once(&mut features)?;
        // A service with nothing to return names no version.
        let namespace = namespace.ok_or(Error::NotXPlanGml {
            namespace: WFS.to_owned(),
            name: "FeatureCollection".to_owned(),
        })?;
        let version = Version::of(&namespace).ok_or(Error::UnsupportedVersion { namespace })?;
        let attributes = if own {
            root.attributes
        } else {
            // An extract needs an identifier, which an answer lacks.
            let taken = |id: &str| features.iter().any(|f| f.id() == Some(id));
            let mut id = "extract".to_owned();
            while taken(&id) {
                id.push('_');
            }
            vec![(Name::new(GML, "id"), id)]
        };
        Ok(Self {
            version,
            attributes,
            header,
            features,
        })
    }

    /// Writes the document as an `XPlanAuszug`. The same document gives the
    /// same text.
    ///
    /// # Errors
    ///
    /// [`Error::Unwritable`] for a name or character XML 1.0 cannot carry.
    pub fn write(&self) -> Result<String, Error> {
        let mut root = Element::new(Name::new(self.version.namespace(), "XPlanAuszug"));
        root.attributes.clone_from(&self.attributes);
        root.content
            .extend(self.header.iter().cloned().map(xml::Content::Element));
        for f in &self.features {
            let mut member = Element::new(Name::new(GML, "featureMember"));
            member
                .content
                .push(xml::Content::Element(f.element.clone()));
            root.content.push(xml::Content::Element(member));
        }
        xml::write(&root)
    }

    /// The feature with this `gml:id`.
    #[must_use]
    pub fn feature(&self, id: &str) -> Option<&Feature> {
        self.features.iter().find(|f| f.id() == Some(id))
    }

    /// The coordinate reference system the document states for all its
    /// geometry, on the envelope around it.
    #[must_use]
    pub fn srs(&self) -> Option<String> {
        let bounded = self.header.iter().find(|e| e.name.is(GML, "boundedBy"))?;
        srs(bounded.child("Envelope")?)
    }

    /// The geometry of a feature; `None` where it has none.
    ///
    /// # Errors
    ///
    /// Says what is malformed, outside the GML profile of XPlanGML, or not
    /// in the feature itself.
    pub fn geometry(&self, feature: &Feature) -> Result<Option<Geometry>, String> {
        let Some(e) = feature.geometry_element() else {
            return feature.unread_geometry().map_or(Ok(None), Err);
        };
        let mut g = Geometry::from_element(e)?;
        if g.srs.is_none() {
            g.srs = self.srs();
        }
        Ok(Some(g))
    }

    /// References to what the document does not contain, as (`gml:id` of the
    /// referring feature, property, reference). The reference is a `gml:id`,
    /// or the whole address where it points out of the document.
    #[must_use]
    pub fn dangling(&self) -> Vec<(String, String, String)> {
        let ids: std::collections::BTreeSet<&str> =
            self.features.iter().filter_map(Feature::id).collect();
        let mut out = Vec::new();
        for f in &self.features {
            for p in f.element.children() {
                if let Some(h) = p.attribute(XLINK, "href")
                    && let r = h.strip_prefix('#').unwrap_or(h)
                    && !(h.starts_with('#') && ids.contains(r))
                {
                    out.push((
                        f.id().unwrap_or_default().to_owned(),
                        p.name.local.clone(),
                        r.to_owned(),
                    ));
                }
            }
        }
        out
    }
}
