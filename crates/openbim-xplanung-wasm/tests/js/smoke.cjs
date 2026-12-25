// Runs against the built package: XSTD_NPM_PKG=<out dir> node --test ...
const assert = require("node:assert/strict");
const path = require("node:path");
const test = require("node:test");

const dir = process.env.XSTD_NPM_PKG;
if (!dir) throw new Error("set XSTD_NPM_PKG to the built package directory");
const pkg = require(path.resolve(dir));
const manifest = require(path.resolve(dir, "package.json"));

test("version matches the package manifest", () => {
  assert.equal(pkg.version(), manifest.version);
});

test("names the standard", () => {
  assert.equal(pkg.standardName(), "XPlanung");
});

// Written for these tests; not a real plan.
const plan = Buffer.from(`<XPlanAuszug xmlns="http://www.xplanung.de/xplangml/6/1" xmlns:gml="http://www.opengis.net/gml/3.2">
<gml:boundedBy><gml:Envelope srsName="EPSG:25832"/></gml:boundedBy>
<gml:featureMember><BP_Plan gml:id="p"><name>Am Hang</name><rechtsstand>4000</rechtsstand></BP_Plan></gml:featureMember>
<gml:featureMember><BP_BaugebietsTeilFlaeche gml:id="a"><rechtscharakter>1000</rechtscharakter>
<position><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>0 0 40 0 40 30 0 30 0 0</gml:posList>
</gml:LinearRing></gml:exterior></gml:Polygon></position><GRZ>0.4</GRZ></BP_BaugebietsTeilFlaeche></gml:featureMember>
</XPlanAuszug>`);

test("says what holds at a position", () => {
  const d = pkg.Document.read(plan);
  assert.equal(d.version, "6.1");
  assert.equal(d.srs, "EPSG:25832");
  assert.equal(d.plans()[0].status.meaning, "in_force");
  const here = d.at(10, 10);
  assert.deepEqual(here.issues, []);
  assert.equal(here.features[0].location, "inside");
  assert.deepEqual(here.features[0].limits, [
    { property: "GRZ", quantity: "coverage_ratio", bound: "maximum", value: 0.4, unit: null },
  ]);
  assert.equal(d.geometry("a").type, "MultiPolygon");
  assert.equal(d.geometry("p"), null);
  assert.equal(pkg.Document.read(Buffer.from(d.write())).write(), d.write());
});

test("refuses other documents and unknown features", () => {
  assert.throws(() => pkg.Document.read(Buffer.from("<html/>")), /XPlan/);
  assert.throws(() => pkg.Document.read(plan).stipulations("nowhere"), /nowhere/);
});

test("refuses what is no position or deviation", () => {
  const d = pkg.Document.read(plan);
  for (const bad of [[[10, 10]], [10], [undefined, 10], ["10,5", "10"], [10, 10, NaN], [10, 10, -1]]) {
    assert.throws(() => d.at(...bad), /no position/);
  }
  assert.throws(() => d.geometry("a", NaN), /deviation/);
});
