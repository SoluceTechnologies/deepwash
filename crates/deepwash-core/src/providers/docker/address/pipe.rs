const PIPES_OF_THIS_COMPUTER: &str = "//./pipe/";
const PARENT_FOLDER: &str = "..";

pub fn read(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let mut parts = path.strip_prefix("//")?.splitn(3, '/');
    let (server, folder, name) = (parts.next()?, parts.next()?, parts.next()?);
    let is_pipe = !server.is_empty() && folder.eq_ignore_ascii_case("pipe") && !name.is_empty();
    let leaves_the_pipes = name.split('/').any(|part| part == PARENT_FOLDER);
    (is_pipe && !leaves_the_pipes).then(|| format!("//{server}/pipe/{name}"))
}

pub fn name_of_pipe(path: &str) -> Option<&str> {
    path.strip_prefix(PIPES_OF_THIS_COMPUTER)
}
