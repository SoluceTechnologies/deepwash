pub(super) const GIVEN: &str = "{given}";

#[derive(Debug, PartialEq, Eq)]
pub(in crate::exec) struct FixedCommand {
    pub program: &'static str,
    pub arguments: &'static [&'static str],
    pub needs_administrator: bool,
    pub source: &'static str,
}

pub(in crate::exec) const PREPARE_POLICY: FixedCommand = FixedCommand {
    program: "install",
    arguments: &[
        "-S",
        "-o",
        "root",
        "-g",
        "wheel",
        "-m",
        "0444",
        GIVEN,
        "/etc/pam.d/sudo_local.deepwash",
    ],
    needs_administrator: true,
    source: "https://github.com/apple-oss-distributions/file_cmds/blob/main/install/xinstall.c",
};

pub(in crate::exec) const PUT_POLICY: FixedCommand = FixedCommand {
    program: "mv",
    arguments: &[
        "-f",
        "/etc/pam.d/sudo_local.deepwash",
        "/etc/pam.d/sudo_local",
    ],
    needs_administrator: true,
    source: "https://github.com/apple-oss-distributions/file_cmds/blob/main/mv/mv.c",
};

pub(in crate::exec) const DROP_PREPARED_POLICY: FixedCommand = FixedCommand {
    program: "rm",
    arguments: &["-f", "/etc/pam.d/sudo_local.deepwash"],
    needs_administrator: true,
    source: "https://github.com/apple-oss-distributions/file_cmds/blob/main/rm/rm.c",
};

pub(in crate::exec) const REMOVE_DEBIAN_PACKAGE: FixedCommand = FixedCommand {
    program: "dpkg",
    arguments: &["--remove", "deepwash"],
    needs_administrator: true,
    source: "https://manpages.debian.org/unstable/dpkg/dpkg.1.en.html",
};

pub(in crate::exec) const REMOVE_CARGO_PACKAGE: FixedCommand = FixedCommand {
    program: "cargo",
    arguments: &["uninstall", "--root", GIVEN, "deepwash"],
    needs_administrator: false,
    source: "https://doc.rust-lang.org/cargo/commands/cargo-uninstall.html",
};

#[cfg(test)]
pub(super) const TABLE: [&FixedCommand; 5] = [
    &PREPARE_POLICY,
    &PUT_POLICY,
    &DROP_PREPARED_POLICY,
    &REMOVE_DEBIAN_PACKAGE,
    &REMOVE_CARGO_PACKAGE,
];
