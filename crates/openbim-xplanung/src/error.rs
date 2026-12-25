//! Why a document could not be read or written.

use std::fmt;

/// A failure that leaves the caller without a document.
///
/// A single value that cannot be understood does not fail a document: the
/// typed views report it as an [`Issue`](crate::Issue).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The bytes are not well-formed XML, or use a DTD (never needed by
    /// XPlanGML, and a way to make a small file expand).
    Xml {
        /// What is wrong.
        detail: String,
        /// Byte offset at which it was noticed.
        position: u64,
    },
    /// Well-formed XML that is not an XPlanGML exchange document.
    NotXPlanGml {
        /// Namespace of the root element.
        namespace: String,
        /// Local name of the root element.
        name: String,
    },
    /// An XPlanGML version this crate does not read.
    UnsupportedVersion {
        /// The namespace that names the version.
        namespace: String,
    },
    /// Features of several XPlanGML versions in one document.
    MixedVersions {
        /// The namespace found first.
        first: String,
        /// The other one.
        other: String,
    },
    /// A service says that it left features out of its answer.
    Incomplete {
        /// How it says so.
        detail: String,
    },
    /// Two different features with one `gml:id`.
    RepeatedId {
        /// The identifier.
        id: String,
    },
    /// A bound of [`Limits`](crate::Limits) was exceeded.
    LimitExceeded {
        /// Which bound.
        limit: &'static str,
        /// Its value.
        allowed: usize,
    },
    /// A text or name that XML 1.0 cannot carry.
    Unwritable {
        /// What cannot be written, and where.
        detail: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml { detail, position } => write!(f, "invalid XML at byte {position}: {detail}"),
            Self::NotXPlanGml { namespace, name } => {
                write!(
                    f,
                    "not an XPlanGML document: root element {{{namespace}}}{name}"
                )
            }
            Self::UnsupportedVersion { namespace } => {
                write!(f, "unsupported XPlanGML version: {namespace}")
            }
            Self::MixedVersions { first, other } => {
                write!(f, "features of two XPlanGML versions: {first} and {other}")
            }
            Self::Incomplete { detail } => {
                write!(f, "the service did not return everything: {detail}")
            }
            Self::RepeatedId { id } => write!(f, "two features with the gml:id {id:?}"),
            Self::LimitExceeded { limit, allowed } => {
                write!(f, "document exceeds the {limit} limit ({allowed})")
            }
            Self::Unwritable { detail } => write!(f, "cannot be written as XML 1.0: {detail}"),
        }
    }
}

impl std::error::Error for Error {}
