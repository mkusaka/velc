//! Reads Rust files, with the contents of `verus! { ... }`, and prints as JSON
//! what each of them asks the reader to trust. No judgement is made here:
//! `ledger.py` resolves names and cfg, adds the annotations and writes the table.
//!
//! Every `unsafe` keyword and every other marker is also counted in the token
//! stream of the file. One that the syntax tree did not account for is an error,
//! so that a construct unknown to this program cannot disappear from the ledger.
mod json;
mod macros;
mod scan;
mod tokens;
mod values;

fn main() {
    let mut failed = false;
    let mut out = String::new();
    for path in std::env::args().skip(1) {
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| scan::file(&text))
        {
            Ok(found) => {
                out += &found.json(&path);
                out.push('\n');
            }
            Err(error) => {
                eprintln!("{path}:{error}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
    print!("{out}");
}
