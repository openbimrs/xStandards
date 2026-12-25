# @openbim/xplanung

Exchange standard for spatial and land-use plans (XPlanGML), in JavaScript: the WebAssembly build of the
[`openbim-xplanung`](https://crates.io/crates/openbim-xplanung) Rust crate.

**Status:** reads and writes XPlanGML 5.0 to 6.1, and gives typed views of
zoning plans (Bebauungspläne). It does not validate, and it has no typed
views of land-use, landscape or regional plans; their features are read and
written with every property all the same.

```js
const { readFileSync } = require("node:fs");
const { Document } = require("@openbim/xplanung");

const document = Document.read(readFileSync("plan.gml"));
console.log(document.version, document.srs, document.plans());

// What holds at a position, in the reference system of the plan.
for (const rule of document.at(345678.0, 5703456.0).features) {
  console.log(rule.class, rule.binding, rule.limits, rule.uninterpreted);
}
```

Node uses the CommonJS build; bundlers get `@openbim/xplanung/bundler` and
browsers without a bundler `@openbim/xplanung/web` (call its default `init()`
first).

## License

MIT
