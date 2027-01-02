use super::table::{GIVEN, TABLE};

const SHELLS_AND_WRITERS: [&str; 9] = [
    "sh",
    "bash",
    "zsh",
    "env",
    "tee",
    "dd",
    "osascript",
    "perl",
    "python3",
];

#[test]
fn every_fixed_command_names_one_program_and_its_source() {
    for fixed in TABLE {
        assert!(!fixed.program.contains(['/', ' ']), "{fixed:?}");
        assert!(!SHELLS_AND_WRITERS.contains(&fixed.program), "{fixed:?}");
        assert!(fixed.source.starts_with("https://"), "{fixed:?}");
        assert!(!fixed.arguments.is_empty(), "{fixed:?}");
    }
}

#[test]
fn what_the_administrator_runs_on_the_policy_names_only_two_files() {
    for fixed in TABLE.iter().filter(|fixed| fixed.needs_administrator) {
        let paths = fixed.arguments.iter().filter(|word| word.starts_with('/'));
        for path in paths {
            let known = ["/etc/pam.d/sudo_local", "/etc/pam.d/sudo_local.deepwash"];
            assert!(known.contains(path), "{fixed:?}");
        }
        let given = fixed.arguments.iter().filter(|word| **word == GIVEN);
        assert!(given.count() <= 1, "{fixed:?}");
    }
}
