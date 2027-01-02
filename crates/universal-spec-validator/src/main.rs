//! Usage: universal-spec-validator [vectors-dir]
//! Validates every *.json under route/, guardian/, launch-plan/, pipeline/, execute-gate/.
//! Headless: no UI. Vectors are the contract the router, guardian,
//! launcher, and GUI dialogs are checked against.

use std::path::PathBuf;
use universal_spec_validator::{parse, validate};

/// CLI entry point: parse arguments, dispatch, set the exit code. Headless; output is consumed by the launcher and GUI.
fn main() {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("vectors"));
    let mut ok = 0usize;
    let mut failed = 0usize;
    for sub in [
        "route",
        "guardian",
        "launch-plan",
        "pipeline",
        "execute-gate",
    ] {
        let dir = root.join(sub);
        let mut entries: Vec<_> = match std::fs::read_dir(&dir) {
            Ok(rd) => rd
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect(),
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                failed += 1;
                continue;
            }
        };
        entries.sort();
        for path in entries {
            let result = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| parse(&t))
                .and_then(|d| validate(&d));
            match result {
                Ok(name) => {
                    println!("ok   {name} ({})", path.display());
                    ok += 1;
                }
                Err(e) => {
                    eprintln!("FAIL {}: {e}", path.display());
                    failed += 1;
                }
            }
        }
    }
    println!("{ok} ok, {failed} failed");
    if failed > 0 {
        std::process::exit(1);
    }
}
