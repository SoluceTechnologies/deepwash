use super::{ImageNames, read_repository};

const FIRST: &str = "first@sha256:d";
const SECOND: &str = "mirror:5000/second@sha256:d";
const OTHER_PLATFORM: &str = "first@sha256:p";
const SECOND_OF_OTHER_PLATFORM: &str = "mirror:5000/second@sha256:p";

struct Shape {
    engine: &'static str,
    repo_tags: &'static [&'static str],
    repo_digests: &'static [&'static str],
    tags: &'static [&'static str],
    digest_names: &'static [&'static str],
    counts_as_a_name: bool,
}

fn own(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn check(shapes: &[Shape]) {
    for shape in shapes {
        let names = ImageNames::read(own(shape.repo_tags), own(shape.repo_digests));
        let context = format!("{} {:?}", shape.engine, shape.repo_tags);
        assert_eq!(names.tags, own(shape.tags), "{context}");
        assert_eq!(names.digest_names, own(shape.digest_names), "{context}");
        let has_one = names.has_a_digest_among_its_tags;
        assert_eq!(has_one, shape.counts_as_a_name, "{context}");
        for digest in shape.repo_digests.iter().chain(shape.digest_names) {
            assert!(names.digests.contains(&digest.to_string()), "{context}");
        }
    }
}

#[test]
fn an_image_known_by_its_digest_in_two_repositories_has_two_names_on_each_engine() {
    let two_names = |engine, repo_tags, repo_digests, counts_as_a_name| Shape {
        engine,
        repo_tags,
        repo_digests,
        tags: &[],
        digest_names: &[FIRST, SECOND],
        counts_as_a_name,
    };
    check(&[
        two_names("classic store", &[], &[FIRST, SECOND], false),
        two_names("containerd store", &[FIRST, SECOND], &[SECOND], true),
        two_names(
            "containerd inspection",
            &[FIRST, SECOND],
            &[FIRST, SECOND],
            true,
        ),
        two_names(
            "Podman",
            &[FIRST, SECOND],
            &[FIRST, OTHER_PLATFORM, SECOND, SECOND_OF_OTHER_PLATFORM],
            true,
        ),
    ]);
}

#[test]
fn a_digest_beside_a_tag_is_a_name_only_when_nothing_else_covers_it() {
    let tagged = |engine, repo_tags, repo_digests, digest_names, counts_as_a_name| Shape {
        engine,
        repo_tags,
        repo_digests,
        tags: &["first:1"],
        digest_names,
        counts_as_a_name,
    };
    check(&[
        tagged("classic store", &["first:1"], &[FIRST], &[], false),
        tagged(
            "classic store",
            &["first:1"],
            &[FIRST, SECOND],
            &[SECOND],
            false,
        ),
        tagged("containerd store", &["first:1"], &[FIRST], &[], false),
        tagged(
            "containerd store",
            &["first:1", SECOND],
            &[FIRST],
            &[SECOND],
            true,
        ),
        tagged(
            "containerd store",
            &["first:1", FIRST],
            &[FIRST],
            &[FIRST],
            true,
        ),
        tagged("Podman", &["first:1"], &[FIRST, OTHER_PLATFORM], &[], false),
        tagged(
            "Podman",
            &["first:1", SECOND],
            &[FIRST, OTHER_PLATFORM, SECOND, SECOND_OF_OTHER_PLATFORM],
            &[SECOND],
            true,
        ),
    ]);
}

#[test]
fn the_old_version_that_a_new_pull_leaves_keeps_a_name_only_in_the_classic_store() {
    let nameless = |engine, repo_tags, repo_digests| Shape {
        engine,
        repo_tags,
        repo_digests,
        tags: &[],
        digest_names: &[],
        counts_as_a_name: false,
    };
    check(&[
        nameless("containerd store", &[], &[]),
        nameless("Podman", &[], &[]),
    ]);
    check(&[Shape {
        digest_names: &[FIRST],
        ..nameless("classic store", &[], &[FIRST])
    }]);
    let old = ImageNames::read(own(&["<none>:<none>"]), own(&["<none>@<none>"]));
    assert_eq!(old, ImageNames::read(Vec::new(), Vec::new()));
}

#[test]
fn a_repository_is_read_from_a_tag_and_from_a_digest() {
    for (name, repository) in [
        ("app:1", "app"),
        ("host:5000/team/app:1", "host:5000/team/app"),
        ("app@sha256:d", "app"),
        ("host:5000/app@sha256:d", "host:5000/app"),
        ("host:5000/app:1@sha256:d", "host:5000/app"),
    ] {
        assert_eq!(read_repository(name), repository);
    }
}

#[test]
fn a_digest_without_a_repository_is_no_name() {
    for (repo_tags, tags) in [
        (&[][..], &[][..]),
        (&["app:1", "app:2"], &["app:1", "app:2"]),
    ] {
        check(&[Shape {
            engine: "containerd store without usable content",
            repo_tags,
            repo_digests: &[],
            tags,
            digest_names: &[],
            counts_as_a_name: false,
        }]);
        let names = ImageNames::read(own(repo_tags), own(&["sha256:d"]));
        assert_eq!(names, ImageNames::read(own(repo_tags), Vec::new()));
    }
}
