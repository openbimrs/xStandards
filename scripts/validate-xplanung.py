#!/usr/bin/env python3
"""Check written XPlanGML against the official schemas.

    cargo test -p openbim-xplanung --test real_plans
    uv run --with xmlschema scripts/validate-xplanung.py

Needs the schemas and plans in the ignored references/xplanung/. For every
plan it lists the schema errors of what the crate wrote that the original does
not have; an original may be invalid itself. Not part of the gate: the
schemas may not be redistributed.
"""

import os
import re
import sys
from collections import Counter
from pathlib import Path

import xmlschema

ROOT = Path(__file__).resolve().parent.parent
REFERENCES = ROOT / "references/xplanung"
target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
written = target / "tmp/xplanung"

schemas = {}


def schema(version: str):
    if version not in schemas:
        # The file that declares the root element, XPlanAuszug.
        found = sorted(REFERENCES.glob(f"{version}*/**/XPlanung-Operationen.xsd"))
        if not found:
            sys.exit(f"no schema for XPlanGML {version} in {REFERENCES}")
        schemas[version] = xmlschema.XMLSchema11(found[0])
    return schemas[version]


def errors(path: Path, version: str) -> Counter:
    return Counter(
        (re.sub(r"\[\d+\]|\w+:", "", e.path or ""), e.reason) for e in schema(version).iter_errors(str(path))
    )


failed = False
for original in sorted((REFERENCES / "plans").glob("*.gml")):
    version = ".".join(re.search(r"xplangml/(\d)/(\d)", original.read_text("utf-8")).groups())
    before, after = errors(original, version), errors(written / original.name, version)
    new = after - before
    failed |= bool(new)
    print(f"{original.name} ({version}): {before.total()} errors before, {after.total()} after")
    for (path, reason), n in new.most_common(5):
        print(f"  new, {n}x {path}: {reason}")
sys.exit(failed)
