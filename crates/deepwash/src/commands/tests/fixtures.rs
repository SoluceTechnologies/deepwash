use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use clap::Parser;
use deepwash_core::model::CancelToken;
use tempfile::TempDir;

use crate::cli::{Cli, Command as DeepwashCommand};
use crate::commands::purge::purge;
use crate::console::{AnswerReader, Console};
use crate::exit::Exit;
use crate::out::text::Painter;

const MADE_UP_HOME: &str = "DEEPWASH_TEST_HOME";
const NO_ENGINE: &str = "tcp://a-test-forgot-its-engine.invalid:1";
const THIRTY_DAYS: Duration = Duration::from_secs(30 * 24 * 60 * 60);

pub struct Conversation {
    pub exit: Exit,
    pub results: String,
    pub messages: String,
}

pub fn find_made_up_home(test_name: &str) -> Option<PathBuf> {
    if let Some(home) = env::var_os(MADE_UP_HOME) {
        return Some(home.into());
    }
    let program = env::current_exe().unwrap();
    let folder = TempDir::new_in(program.parent().unwrap()).unwrap();
    let home = folder.path().join("home");
    let own = home.join("own");
    fs::create_dir_all(&own).unwrap();
    let output = Command::new(&program)
        .args(["--exact", "--nocapture", test_name])
        .env(MADE_UP_HOME, &home)
        .env("DEEPWASH_SANDBOX", folder.path())
        .envs(["HOME", "USERPROFILE"].map(|name| (name, &home)))
        .envs(["APPDATA", "LOCALAPPDATA"].map(|name| (name, &own)))
        .envs(["XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"].map(|name| (name, &own)))
        .env("DOCKER_HOST", NO_ENGINE)
        .env("DOCKER_CONFIG", own.join("docker"))
        .envs(["DOCKER_CONTEXT", "DOCKER_TLS", "DOCKER_TLS_VERIFY"].map(|name| (name, "")))
        .env_remove("SUDO_UID")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    None
}

pub fn create_old_file(file: &Path) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "content").unwrap();
    let opened = File::options().write(true).open(file).unwrap();
    opened
        .set_modified(SystemTime::now() - THIRTY_DAYS)
        .unwrap();
}

pub fn create_project(home: &Path) -> PathBuf {
    let project = home.join("Projects").join("app");
    create_old_file(&project.join("Cargo.toml"));
    let target = project.join("target");
    create_old_file(&target.join("app"));
    target
}

pub struct Streams<'a> {
    pub results: &'a mut (dyn Write + Send),
    pub messages: &'a mut (dyn Write + Send),
    pub are_results_on_screen: bool,
}

pub fn talk(arguments: &[&str], cancel: &CancelToken, read_answer: AnswerReader) -> Conversation {
    let (mut results, mut messages) = (Vec::new(), Vec::new());
    let streams = Streams {
        results: &mut results,
        messages: &mut messages,
        are_results_on_screen: true,
    };
    let exit = talk_through(streams, arguments, cancel, read_answer);
    Conversation {
        exit,
        results: String::from_utf8(results).unwrap(),
        messages: String::from_utf8(messages).unwrap(),
    }
}

pub fn talk_through(
    streams: Streams,
    arguments: &[&str],
    cancel: &CancelToken,
    read_answer: AnswerReader,
) -> Exit {
    let cli = Cli::parse_from(["deepwash", "purge"].iter().chain(arguments));
    let Some(DeepwashCommand::Purge(purge_arguments)) = &cli.command else {
        panic!("these tests only run 'purge'");
    };
    let mut console = Console {
        results: streams.results,
        messages: streams.messages,
        painter: Painter::plain(),
        writes_json: cli.global.json,
        writes_details: false,
        are_results_on_screen: streams.are_results_on_screen,
        forget_typed_input: || Ok(()),
        read_answer: Some(read_answer),
    };
    purge(purge_arguments, &cli.global, cancel, &mut console).unwrap()
}

pub fn answer(arguments: &[&str], text: &str) -> Conversation {
    let read_answer = || -> io::Result<String> { Ok(text.to_string()) };
    talk(arguments, &CancelToken::new(), &read_answer)
}
