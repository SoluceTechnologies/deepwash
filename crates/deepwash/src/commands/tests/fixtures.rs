use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use clap::Parser;
use deepwash_core::model::CancelToken;
use deepwash_core::rules::RuleBook;
use tempfile::TempDir;

use crate::cli::{Cli, Command as DeepwashCommand};
use crate::commands::clean::clean;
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
    find_home_with(test_name, Sandbox::AroundTheHome)
}

pub fn find_made_up_home_for_engines(test_name: &str) -> Option<PathBuf> {
    find_home_with(test_name, Sandbox::None)
}

#[derive(PartialEq, Eq)]
enum Sandbox {
    AroundTheHome,
    None,
}

fn find_home_with(test_name: &str, sandbox: Sandbox) -> Option<PathBuf> {
    if let Some(home) = env::var_os(MADE_UP_HOME) {
        return Some(home.into());
    }
    let program = env::current_exe().unwrap();
    let folder = TempDir::new_in(program.parent().unwrap()).unwrap();
    let home = folder.path().join("home");
    let own = home.join(".own");
    fs::create_dir_all(&own).unwrap();
    if cfg!(target_os = "macos") {
        let access = "Library/Application Support/com.apple.TCC/TCC.db";
        create_old_file(&home.join(access));
    }
    let variables = [
        ("APPDATA", "config"),
        ("LOCALAPPDATA", "local"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
    ];
    let mut command = Command::new(&program);
    for place in RuleBook::load()
        .unwrap()
        .iterate()
        .flat_map(|rule| &rule.places)
    {
        if let Some(moved_by) = &place.moved_by {
            command.env_remove(&moved_by.variable);
        }
    }
    command.env_remove("DEEPWASH_SANDBOX");
    if sandbox == Sandbox::AroundTheHome {
        command.env("DEEPWASH_SANDBOX", folder.path());
    }
    let output = command
        .args(["--exact", "--nocapture", test_name])
        .env(MADE_UP_HOME, &home)
        .envs(["HOME", "USERPROFILE"].map(|name| (name, &home)))
        .envs(variables.map(|(name, folder)| (name, own.join(folder))))
        .env("DEEPWASH_NO_USUAL_ENGINES", "1")
        .env("DEEPWASH_NO_OWNER_PROGRAMS", "1")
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

pub fn create_cache(home: &Path) -> PathBuf {
    let place: &[&str] = if cfg!(windows) {
        &[".own", "local", "pnpm-cache"]
    } else if cfg!(target_os = "macos") {
        &["Library", "Caches", "pnpm"]
    } else {
        &[".cache", "pnpm"]
    };
    let cache = home.join(place.iter().collect::<PathBuf>());
    create_old_file(&cache.join("entry"));
    cache
}

pub struct Streams<'a> {
    pub results: &'a mut (dyn Write + Send),
    pub messages: &'a mut (dyn Write + Send),
    pub are_results_on_screen: bool,
}

pub fn talk_to_clean(
    arguments: &[&str],
    cancel: &CancelToken,
    read_answer: AnswerReader,
) -> Conversation {
    converse("clean", arguments, cancel, read_answer)
}

pub fn talk(arguments: &[&str], cancel: &CancelToken, read_answer: AnswerReader) -> Conversation {
    converse("purge", arguments, cancel, read_answer)
}

fn converse(
    command: &str,
    arguments: &[&str],
    cancel: &CancelToken,
    read_answer: AnswerReader,
) -> Conversation {
    let (mut results, mut messages) = (Vec::new(), Vec::new());
    let streams = Streams {
        results: &mut results,
        messages: &mut messages,
        are_results_on_screen: true,
    };
    let exit = run(streams, command, arguments, cancel, read_answer);
    Conversation {
        exit,
        results: String::from_utf8(results).unwrap(),
        messages: String::from_utf8(messages).unwrap(),
    }
}

pub fn talk_through<'a>(
    streams: Streams<'a>,
    arguments: &[&str],
    cancel: &CancelToken,
    read_answer: AnswerReader<'a>,
) -> Exit {
    run(streams, "purge", arguments, cancel, read_answer)
}

fn run<'a>(
    streams: Streams<'a>,
    command: &str,
    arguments: &[&str],
    cancel: &CancelToken,
    read_answer: AnswerReader<'a>,
) -> Exit {
    let cli = Cli::parse_from(["deepwash", command].iter().chain(arguments));
    let mut console = open_console(streams, cli.global.json, Some(read_answer));
    let exit = match &cli.command {
        Some(DeepwashCommand::Clean(given)) => clean(given, &cli.global, cancel, &mut console),
        Some(DeepwashCommand::Purge(given)) => purge(given, &cli.global, cancel, &mut console),
        _ => panic!("these tests only run 'clean' and 'purge'"),
    };
    exit.unwrap()
}

pub fn open_console<'a>(
    streams: Streams<'a>,
    writes_json: bool,
    read_answer: Option<AnswerReader<'a>>,
) -> Console<'a> {
    Console {
        results: streams.results,
        messages: streams.messages,
        painter: Painter::plain(),
        message_painter: Painter::plain(),
        writes_json,
        writes_details: false,
        are_results_on_screen: streams.are_results_on_screen,
        forget_typed_input: || Ok(()),
        read_answer,
    }
}

pub fn answer(arguments: &[&str], text: &str) -> Conversation {
    let read_answer = || -> io::Result<String> { Ok(text.to_string()) };
    talk(arguments, &CancelToken::new(), &read_answer)
}
