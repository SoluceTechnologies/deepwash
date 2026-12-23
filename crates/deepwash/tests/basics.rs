#[test]
fn version_is_printed() {
    assert_cmd::cargo::cargo_bin_cmd!("deepwash")
        .arg("--version")
        .assert()
        .success()
        .stdout(predicates::str::contains("2.0.0-beta.1"));
}
