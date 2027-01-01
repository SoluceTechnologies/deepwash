use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use sysinfo::System;

use crate::metrics::programs::list_programs;

const LONGEST_WAIT: Duration = Duration::from_secs(10);

struct StartedProgram(Child);

impl Drop for StartedProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn find_name(system: &mut System, program: &StartedProgram) -> String {
    let programs = list_programs(system).into_iter();
    let mut found = programs.filter(|listed| listed.identity.0 == program.0.id());
    found.next().unwrap().application
}

#[test]
fn a_program_that_starts_another_in_its_place_gets_the_new_name() {
    let child = Command::new("sh")
        .args(["-c", "read line; exec sleep 60"])
        .stdin(Stdio::piped())
        .spawn();
    let mut program = StartedProgram(child.unwrap());
    let mut system = System::new();
    sleep(Duration::from_millis(200));
    let first_name = find_name(&mut system, &program);
    let input = program.0.stdin.as_mut().unwrap();
    input.write_all(b"go\n").unwrap();
    let start = Instant::now();
    while find_name(&mut system, &program) == first_name {
        assert!(start.elapsed() < LONGEST_WAIT, "still named {first_name}");
        sleep(Duration::from_millis(50));
    }
}
