//! Reads XPlanGML files and prints what is in them:
//! `cargo run --release --example survey -- plan.gml …`

use std::collections::BTreeMap;

use openbim_xplanung::Document;

fn main() {
    let mut failed = false;
    for path in std::env::args().skip(1) {
        let document = match std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| Document::read(&b).map_err(|e| e.to_string()))
        {
            Ok(d) => d,
            Err(e) => {
                println!("{path}: {e}");
                failed = true;
                continue;
            }
        };
        println!(
            "{path}: XPlanGML {}, {}",
            document.version,
            document.srs().unwrap_or_default()
        );
        for p in document.plans() {
            println!(
                "  plan {:?} {:?} {:?}",
                p.number,
                p.name,
                p.status.and_then(|s| s.meaning)
            );
        }
        let (mut classes, mut limits, mut issues, mut others) = (
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeMap::new(),
        );
        for f in &document.features {
            *classes.entry(f.class()).or_insert(0) += 1;
            let s = document.stipulations(f);
            for l in s.limits.iter().chain(s.roofs.iter().flat_map(|r| &r.pitch)) {
                *limits.entry(l.property.clone()).or_insert(0) += 1;
            }
            for h in &s.heights {
                let point = h
                    .point
                    .as_ref()
                    .map_or("in words", |c| c.meaning.unwrap_or("unknown code"));
                *limits.entry(format!("height of {point}")).or_insert(0) += 1;
            }
            let geometry = document.geometry(f).err().map(|e| format!("geometry: {e}"));
            for i in s
                .issues
                .iter()
                .map(|i| format!("{}: {}", i.property, i.detail))
                .chain(geometry)
            {
                *issues.entry(i).or_insert(0) += 1;
            }
            if f.class().starts_with("BP_") && s.binding == Some(true) {
                for u in s.uninterpreted {
                    *others.entry(u).or_insert(0) += 1;
                }
            }
        }
        println!(
            "  classes {classes:?}\n  limits {limits:?}\n  issues {issues:?}\n  not interpreted {others:?}"
        );
        println!(
            "  references to features not in the file: {}",
            document.dangling().len()
        );
        // Reading what was written must give the same document.
        let again = document.write().and_then(|t| Document::read(t.as_bytes()));
        if again.as_ref() != Ok(&document) {
            println!("  ROUND TRIP DIFFERS");
            failed = true;
        }
    }
    std::process::exit(i32::from(failed));
}
