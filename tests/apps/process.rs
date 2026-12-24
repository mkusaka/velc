use std::io::{self, Read, Write};
use std::process::{self, Command, Stdio};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--local-child") {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input).unwrap();
        let fixture = std::env::var("VELC_FIXTURE").unwrap();
        println!("{fixture}:{}", input.trim_end());
        eprintln!("fixture-err");
        process::exit(37);
    }
    let child = std::env::current_exe().unwrap();
    let mut child = Command::new(child)
        .arg("--local-child")
        .env_clear()
        .env("VELC_FIXTURE", "child-value")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn local fixture child");
    child.stdin.take().unwrap().write_all(b"fixture-input\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(37));
    assert_eq!(&out.stdout, b"child-value:fixture-input\n");
    assert_eq!(&out.stderr, b"fixture-err\n");
    println!("local child stdin/stdout/stderr/status matched");
}
