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

#[cfg(test)]
pub(super) const TABLE: [&FixedCommand; 3] = [&PREPARE_POLICY, &PUT_POLICY, &DROP_PREPARED_POLICY];
