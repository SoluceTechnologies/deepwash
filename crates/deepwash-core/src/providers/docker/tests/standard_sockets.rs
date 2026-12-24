use std::path::Path;

use crate::providers::docker::standard_sockets::{
    Folders, LINUX, MACOS, StandardSocket, WINDOWS, list_standard_sockets,
};

fn make_folders() -> Folders {
    Folders {
        home: Some("made-up-home".into()),
        runtime: Some("made-up-runtime".into()),
        temporary: Some("made-up-temporary".into()),
    }
}

fn find_host<'a>(sockets: &'a [StandardSocket], name: &str) -> &'a str {
    let socket = sockets.iter().find(|socket| socket.name == name);
    socket.unwrap().host.as_str()
}

fn make_host(folder: &str, names: &[&str]) -> String {
    let mut path = Path::new(folder).to_path_buf();
    path.extend(names);
    format!("unix://{}", path.to_str().unwrap())
}

#[test]
fn usual_places_of_linux_are_known() {
    let sockets = list_standard_sockets(LINUX, &make_folders());
    assert_eq!(find_host(&sockets, "docker"), "unix:///var/run/docker.sock");
    assert_eq!(
        find_host(&sockets, "docker-rootless"),
        make_host("made-up-runtime", &["docker.sock"])
    );
    assert_eq!(
        find_host(&sockets, "podman"),
        make_host("made-up-runtime", &["podman", "podman.sock"])
    );
}

#[test]
fn usual_places_of_macos_are_known() {
    let sockets = list_standard_sockets(MACOS, &make_folders());
    assert_eq!(
        find_host(&sockets, "docker-desktop"),
        make_host("made-up-home", &[".docker", "run", "docker.sock"])
    );
    assert_eq!(
        find_host(&sockets, "podman"),
        make_host(
            "made-up-temporary",
            &["podman", "podman-machine-default-api.sock"]
        )
    );
}

#[test]
fn usual_places_of_windows_are_pipes_of_this_computer() {
    let sockets = list_standard_sockets(WINDOWS, &make_folders());
    assert_eq!(
        find_host(&sockets, "docker"),
        "npipe:////./pipe/docker_engine"
    );
    let is_pipe = |socket: &StandardSocket| socket.host.starts_with("npipe:////./pipe/");
    assert!(sockets.iter().all(is_pipe));
}

#[test]
fn a_place_below_an_unknown_folder_is_left_out() {
    let nowhere = Folders {
        home: None,
        runtime: None,
        temporary: None,
    };
    let sockets = list_standard_sockets(LINUX, &nowhere);
    let names: Vec<&str> = sockets.iter().map(|socket| socket.name).collect();
    assert_eq!(names, ["docker", "podman-system"]);
}
