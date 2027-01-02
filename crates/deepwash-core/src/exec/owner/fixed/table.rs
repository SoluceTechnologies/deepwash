pub(super) const GIVEN: &str = "{given}";

#[derive(Debug, PartialEq, Eq)]
pub(in crate::exec) struct FixedCommand {
    pub program: &'static str,
    pub arguments: &'static [&'static str],
    pub needs_administrator: bool,
    pub source: &'static str,
}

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
pub(super) const TABLE: [&FixedCommand; 2] = [&REMOVE_DEBIAN_PACKAGE, &REMOVE_CARGO_PACKAGE];
