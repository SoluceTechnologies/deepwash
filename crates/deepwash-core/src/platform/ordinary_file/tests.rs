use std::fs;
use std::io::{self, Read};
use std::path::Path;

use tempfile::TempDir;

use super::open_ordinary_file;

fn read(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    open_ordinary_file(path)?.read_to_string(&mut text)?;
    Ok(text)
}

#[test]
fn a_file_is_read_and_a_folder_or_nothing_is_not() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    fs::write(&file, "content").unwrap();
    assert_eq!(read(&file).unwrap(), "content");
    let kind_of = |path: &Path| read(path).unwrap_err().kind();
    assert_eq!(kind_of(sandbox.path()), io::ErrorKind::InvalidInput);
    assert_eq!(
        kind_of(&sandbox.path().join("missing")),
        io::ErrorKind::NotFound
    );
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_and_what_is_no_file_is_refused() {
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    let sandbox = TempDir::new().unwrap();
    let (file, link) = (sandbox.path().join("file"), sandbox.path().join("link"));
    fs::write(&file, "content").unwrap();
    symlink(&file, &link).unwrap();
    assert_eq!(read(&link).unwrap(), "content");

    let socket = sandbox.path().join("socket");
    let _listener = UnixListener::bind(&socket).unwrap();
    for special in [&socket, Path::new("/dev/null")] {
        let kind = read(special).unwrap_err().kind();
        assert_eq!(kind, io::ErrorKind::InvalidInput, "{special:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_pipe_that_takes_the_place_of_the_file_is_not_waited_for() {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::{OpenOptions, never_wait_for_a_writer};
    use crate::test_pipe::replace_by_a_pipe;

    let sandbox = TempDir::new().unwrap();
    let pipe = sandbox.path().join("pipe");
    replace_by_a_pipe(&pipe);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let refused = open_ordinary_file(&pipe).is_err();
        let mut options = OpenOptions::new();
        never_wait_for_a_writer(options.read(true));
        sender.send((refused, options.open(&pipe).is_ok()))
    });
    let outcome = receiver.recv_timeout(Duration::from_secs(20));
    assert_eq!(outcome.expect("the opening waits"), (true, true));
}
