//! Coverage test: every automated R-row in docs/CRITERIA.md owns tests/R-n/main.rs,
//! every tests/R-n directory belongs to an automated row, and every Instrument cell
//! is one of the four forms.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

struct Row {
    id: String,
    instrument: String,
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every table row whose first cell is an R-, U- or X- id, with its last cell.
fn criteria_rows() -> Vec<Row> {
    let text = fs::read_to_string(repo().join("docs/CRITERIA.md")).expect("read docs/CRITERIA.md");
    text.lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            let id = cells.first()?;
            let is_id = ["R-", "U-", "X-"].iter().any(|p| {
                id.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            });
            is_id.then(|| Row { id: id.to_string(), instrument: cells.last().unwrap().to_string() })
        })
        .collect()
}

fn is_instrument_form(cell: &str) -> bool {
    matches!(cell, "automated" | "not yet covered" | "retired")
        || cell.strip_prefix("manual — ").is_some_and(|what| !what.trim().is_empty())
}

fn r_dirs() -> BTreeSet<String> {
    fs::read_dir(repo().join("tests"))
        .expect("read tests/")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("R-"))
        .collect()
}

#[test]
fn every_instrument_cell_is_one_of_the_four_forms() {
    let rows = criteria_rows();
    assert!(rows.len() > 100, "parsed only {} rows from CRITERIA", rows.len());
    let bad: Vec<String> = rows
        .iter()
        .filter(|r| !is_instrument_form(&r.instrument))
        .map(|r| format!("{}: {}", r.id, r.instrument))
        .collect();
    assert!(bad.is_empty(), "malformed Instrument cells: {bad:?}");
}

#[test]
fn every_automated_row_has_a_test_directory() {
    let missing: Vec<String> = criteria_rows()
        .into_iter()
        .filter(|r| r.id.starts_with("R-") && r.instrument == "automated")
        .filter(|r| !repo().join("tests").join(&r.id).join("main.rs").is_file())
        .map(|r| r.id)
        .collect();
    assert!(missing.is_empty(), "automated rows without tests/R-n/main.rs: {missing:?}");
}

#[test]
fn every_test_directory_belongs_to_an_automated_row() {
    let automated: BTreeSet<String> = criteria_rows()
        .into_iter()
        .filter(|r| r.id.starts_with("R-") && r.instrument == "automated")
        .map(|r| r.id)
        .collect();
    let stray: Vec<String> = r_dirs().into_iter().filter(|d| !automated.contains(d)).collect();
    assert!(stray.is_empty(), "tests/R-n directories with no automated row: {stray:?}");
}
