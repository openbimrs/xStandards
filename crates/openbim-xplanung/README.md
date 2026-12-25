# openbim-xplanung

Exchange standard for spatial and land-use plans (XPlanGML), for Rust. XPlanung is operated by XLeitstelle Planen und Bauen.

**Status:** reads and writes XPlanGML 5.0 to 6.1, and gives typed views of
zoning plans (Bebauungspläne). It does not validate, and it has no typed
views of land-use, landscape or regional plans; their features are read and
written with every property all the same.

```rust
use openbim_xplanung::Document;

let document = Document::read(&std::fs::read("plan.gml")?)?;
for plan in document.plans() {
    println!("{:?} {:?}", plan.name, plan.status);
}
// What holds at a position, in the reference system of the plan.
for rule in document.rules_at(345_678.0, 5_703_456.0, 0.002).features {
    for limit in &rule.stipulations.limits {
        println!("{:?} {:?} {}", limit.bound, limit.quantity, limit.value);
    }
}
```

What to know when relying on the values:

- `binding` says whether a value is a stipulation or only a note. Codes that
  changed their number between versions are told apart by version.
- `issues` lists what could not be read and `uninterpreted` the properties
  no field covers. Neither is dropped silently: check both.
- Values are not merged. A building area and the area inside its building
  lines can both set one; both are returned.
- `changed_by` names later plans that change this one. They are other files.
- The texts of a plan are returned as words. They can limit or lift a value.

`cargo run --release --example survey -- plan.gml` prints what is in a file.

```toml
[dependencies]
openbim-xplanung = "0.1"
```

Also available as [`@openbim/xplanung`](https://www.npmjs.com/package/@openbim/xplanung)
on npm and [`openbim-xplanung`](https://pypi.org/project/openbim-xplanung/) on PyPI.

## License

MIT
