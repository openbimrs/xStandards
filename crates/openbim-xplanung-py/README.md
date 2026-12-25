# openbim-xplanung

Exchange standard for spatial and land-use plans (XPlanGML), in Python: bindings for the
[`openbim-xplanung`](https://crates.io/crates/openbim-xplanung) Rust crate.

**Status:** reads and writes XPlanGML 5.0 to 6.1, and gives typed views of
zoning plans (Bebauungspläne). It does not validate, and it has no typed
views of land-use, landscape or regional plans; their features are read and
written with every property all the same.

```python
from openbim_xplanung import Document

with open("plan.gml", "rb") as f:
    document = Document.read(f.read())
print(document.version, document.srs, document.plans())

# What holds at a position, in the reference system of the plan.
for rule in document.at(345678.0, 5703456.0)["features"]:
    print(rule["class"], rule["binding"], rule["limits"], rule["uninterpreted"])
```

The views are plain dicts and lists. `geometry(id)` has the form of a GeoJSON
geometry, with coordinates in the reference system of the plan.

What to know when relying on the values:

- `binding` says whether a value is a stipulation or only a note.
- `issues` lists what could not be read and `uninterpreted` the properties
  no field covers. Neither is dropped silently: check both.
- Values are not merged. A building area and the area inside its building
  lines can both set one; both are returned.
- `changed_by` names later plans that change this one. They are other files.
- The texts of a plan are returned as words. They can limit or lift a value.

The fields are described in the [Rust documentation](https://docs.rs/openbim-xplanung).

## License

MIT
