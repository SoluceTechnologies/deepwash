use std::env;
use std::fs;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

const A_MOMENT: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words[..] {
        ["/close"] => {}
        ["/first", key] => start_a_copy(key),
        ["/second", key] => remove(key),
        _ => return ExitCode::from(2),
    }
    ExitCode::SUCCESS
}

fn start_a_copy(key: &str) {
    let own = env::current_exe().unwrap();
    let copy = own.with_file_name("copy.exe");
    fs::copy(&own, &copy).unwrap();
    Command::new(copy).args(["/second", key]).spawn().unwrap();
}

fn remove(key: &str) {
    thread::sleep(A_MOMENT);
    let removal = Command::new("reg").args(["delete", key, "/f"]).status();
    assert!(removal.unwrap().success());
    thread::sleep(A_MOMENT);
}
