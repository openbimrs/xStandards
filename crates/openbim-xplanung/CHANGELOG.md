# Changelog

All notable changes to `openbim-xplanung` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate
adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-25

### Added

- `Document::read` and `Document::write` for XPlanGML 5.0 to 6.1, bounded for
  untrusted input; WFS 2.0 feature collections can be read as well (#4, #5).
- `Document::geometry`: points, lines and areas with circular arcs.
- Typed views of zoning plans: `plans`, `texts`, `stipulations`, `rules_at`.
- Feature `serde`: `Serialize` for the views.

## [0.1.0] - 2026-10-16

### Added

- Initial scaffold.

[Unreleased]: https://github.com/openbimrs/xStandards/commits/main
