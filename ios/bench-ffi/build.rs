//! Brings `benches/issuance_revocation.rs` and `benches/showing.rs` into this library.
//!
//! Each file is copied with three edits so it compiles as a module the app can call:
//! the `//!` header lines are dropped (inner doc comments are not allowed in `include!`),
//! `mod common;` becomes `use crate::common;`, and `fn main() {` becomes `pub fn main() {`.
//! Everything else, including all timed code, is copied as is.

use std::env;
use std::fs;
use std::path::PathBuf;

const BENCHES: [&str; 2] = ["issuance_revocation", "showing"];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let benches = manifest_dir.join("../../benches");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    println!("cargo:rerun-if-changed={}", benches.join("common/mod.rs").display());
    for name in BENCHES {
        let src = benches.join(format!("{name}.rs"));
        println!("cargo:rerun-if-changed={}", src.display());

        let text = fs::read_to_string(&src).unwrap();
        let (mut body, mut mains, mut commons) = (String::new(), 0, 0);
        for line in text.lines() {
            if line.starts_with("//!") {
                continue;
            }
            let line = match line {
                "mod common;" => {
                    commons += 1;
                    "use crate::common;"
                }
                "fn main() {" => {
                    mains += 1;
                    "pub fn main() {"
                }
                other => other,
            };
            body.push_str(line);
            body.push('\n');
        }
        assert_eq!(
            (mains, commons),
            (1, 1),
            "{name}.rs: expected exactly one `fn main() {{` and one `mod common;`"
        );
        fs::write(out_dir.join(format!("{name}.rs")), body).unwrap();
    }
}
