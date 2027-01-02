use std::env;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use tempfile::TempDir;

use super::engine::Engine;

pub struct Deepwash {
    home: TempDir,
    host: String,
}

pub struct Run {
    pub code: i32,
    pub document: Value,
}

fn isolate(mut command: Command) -> Command {
    command.env_clear();
    if let Some(search_path) = env::var_os("PATH") {
        command.env("PATH", search_path);
    }
    command
}

impl Deepwash {
    pub fn new(engine: &Engine) -> Self {
        Self {
            home: TempDir::new().unwrap(),
            host: engine.write_host(),
        }
    }

    pub fn list(&self, options: &[&str]) -> Run {
        let run = self.run(options);
        assert_eq!(run.code, 0);
        run
    }

    pub fn remove(&self, options: &[&str]) -> Run {
        self.run(&[options, &["--apply", "--yes"]].concat())
    }

    pub fn remove_everything(&self) -> Run {
        self.remove(&["--all", "--confirm", &self.host])
    }

    fn run(&self, options: &[&str]) -> Run {
        println!("$ deepwash docker --json {}", options.join(" "));
        let own = |name: &str| self.home.path().join(name);
        let output = isolate(cargo_bin_cmd!("deepwash"))
            .args(["docker", "--json", "--debug", "--host", &self.host])
            .args(options)
            .envs(
                ["XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"]
                    .map(|name| (name, own(name))),
            )
            .env("HOME", self.home.path())
            .env("DOCKER_CONFIG", own("docker"))
            .env(
                "DOCKER_HOST",
                "tcp://only-the-named-engine-counts.invalid:1",
            )
            .output()
            .unwrap();
        println!("{}", String::from_utf8_lossy(&output.stderr));
        println!("{}", String::from_utf8_lossy(&output.stdout));
        let document = serde_json::from_slice(&output.stdout).unwrap();
        Run {
            code: output.status.code().unwrap(),
            document,
        }
    }
}

impl Run {
    pub fn find(&self, kind: &str, name: &str) -> &Value {
        let lists = [&self.document["items"], &self.document["skipped"]];
        let mut items = lists.into_iter().flat_map(|list| list.as_array().unwrap());
        let found = items.find(|item| {
            let id = item["id"].as_str().unwrap();
            item["kind"] == kind && (item["name"] == name || id.contains(name))
        });
        found.unwrap_or_else(|| panic!("no {kind} {name} in the list"))
    }

    pub fn identify(&self, kind: &str, name: &str) -> &str {
        self.find(kind, name)["id"].as_str().unwrap()
    }

    pub fn is_ticked(&self, kind: &str, name: &str) -> bool {
        self.find(kind, name)["ticked"] == true
    }

    pub fn count_ticked(&self) -> u64 {
        self.document["totals"]["ticked"].as_u64().unwrap()
    }

    pub fn assert_success(&self) {
        assert_eq!(self.code, 0, "{}", self.document["errors"]);
        assert_eq!(self.document["errors"].as_array().unwrap().len(), 0);
    }
}
