//! Exercise actual Rust std initialization, TLS-backed condition checks,
//! environment, vectors/formatting, a file roundtrip and cleanup.
use std::{
    env, fs,
    io::{self, Write},
    time::Instant,
};

fn main() -> io::Result<()> {
    let before = Instant::now();
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(args, ["42", "αβ"]);
    let hint = env::var("VELC_TEST").expect("test environment");
    assert_eq!(hint, "ok");
    assert!(env::var_os("THIS_KEY_IS_NOT_PRESENT").is_none());
    let mut numbers = (1..=512_u64).rev().collect::<Vec<_>>();
    numbers.sort_unstable();
    let sum: u64 = numbers.iter().sum();
    assert_eq!(sum, 131328);
    let body = format!("{}:{}:{}:{}\n", hint, args[0], args[1], sum);
    let name = "velc-std.tmp";
    fs::write(name, body.as_bytes())?;
    let path = fs::canonicalize(name)?;
    assert!(path.is_absolute() && path.ends_with(name));
    let read = fs::read_to_string(&path)?;
    assert_eq!(read, body);
    assert_eq!(fs::metadata(&path)?.len(), body.len() as u64);
    fs::remove_file(path)?;
    assert_eq!(fs::read(name).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert!(Instant::now() >= before);
    io::stdout().write_all(read.as_bytes())
}
