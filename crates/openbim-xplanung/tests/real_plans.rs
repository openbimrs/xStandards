//! Runs over published plans in `references/xplanung/plans/`, which are not part
//! of the repository; without them there is nothing to do. What was written
//! is left in the target directory for `scripts/validate-xplanung.py`, which
//! checks it against the official schemas.

use std::path::Path;

use openbim_xplanung::Document;

#[test]
fn published_plans_are_read_completely_and_written_back() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/xplanung/plans");
    let Ok(files) = std::fs::read_dir(&root) else {
        return;
    };
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("xplanung");
    std::fs::create_dir_all(&out).unwrap();
    for file in files.map(|f| f.unwrap().path()) {
        if file.extension().is_none_or(|e| e != "gml") {
            continue;
        }
        let d = Document::read(&std::fs::read(&file).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        for f in &d.features {
            let name = || format!("{}: {:?}", file.display(), f.id());
            d.geometry(f).unwrap_or_else(|e| panic!("{}: {e}", name()));
            assert_eq!(d.stipulations(f).issues, [], "{}", name());
        }
        let text = d.write().unwrap();
        assert_eq!(
            Document::read(text.as_bytes()).unwrap(),
            d,
            "{}",
            file.display()
        );
        std::fs::write(out.join(file.file_name().unwrap()), text).unwrap();
    }
}
