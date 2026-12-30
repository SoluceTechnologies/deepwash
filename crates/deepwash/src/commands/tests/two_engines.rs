use std::thread;
use std::time::{Duration, Instant};

use clap::Parser;
use deepwash_core::model::CancelToken;
use deepwash_core::providers::docker::{DockerEnv, Endpoint, EndpointRequest, resolve};
use deepwash_fake_engine::{FakeEngine, Stock};

use super::fixtures::{Conversation, Streams, open_console};
use crate::cli::{Cli, Command};
use crate::commands::docker::clean_engines;
use crate::console::AnswerReader;
use crate::exit::Failure;

const DEADLINE: Duration = Duration::from_secs(20);
const PAUSE: Duration = Duration::from_millis(5);

pub struct TwoEngines {
    pub first: FakeEngine,
    pub second: FakeEngine,
}

impl TwoEngines {
    pub fn start() -> Self {
        let start = |identifier: &str| {
            let engine = Stock::usual().serve();
            engine.identify(identifier);
            engine
        };
        Self {
            first: start("one"),
            second: start("two"),
        }
    }

    pub fn list_endpoints(&self) -> Vec<Endpoint> {
        let named = [("default", &self.first), ("other", &self.second)];
        named
            .map(|(name, engine)| {
                let request = EndpointRequest {
                    host: Some(engine.host.clone()),
                    context: None,
                };
                let mut found = resolve(&request, &DockerEnv::from_env()).unwrap();
                let mut endpoint = found.remove(0);
                endpoint.name = name.into();
                endpoint
            })
            .into()
    }

    pub fn talk(&self, arguments: &[&str], answer: Option<&str>) -> Result<Conversation, Failure> {
        let read_answer = || Ok(answer.unwrap_or_default().to_string());
        self.talk_with(arguments, answer.is_some().then_some(&read_answer as _))
    }

    pub fn talk_with(
        &self,
        arguments: &[&str],
        read_answer: Option<AnswerReader>,
    ) -> Result<Conversation, Failure> {
        talk_to(self.list_endpoints(), arguments, read_answer)
    }

    pub fn talk_to_the_first(
        &self,
        arguments: &[&str],
        answer: Option<&str>,
    ) -> Result<Conversation, Failure> {
        let mut endpoints = self.list_endpoints();
        endpoints.truncate(1);
        let read_answer = || Ok(answer.unwrap_or_default().to_string());
        let read_answer = answer.is_some().then_some(&read_answer as _);
        talk_to(endpoints, arguments, read_answer)
    }

    pub fn count_changes(&self) -> [usize; 2] {
        [&self.first, &self.second].map(|engine| engine.list_changes().len())
    }

    pub fn wait_for_changes(&self, at_least: [usize; 2]) {
        let started = Instant::now();
        let is_reached = || {
            let made = self.count_changes();
            made[0] >= at_least[0] && made[1] >= at_least[1]
        };
        while !is_reached() {
            assert!(started.elapsed() < DEADLINE, "{:?}", self.count_changes());
            thread::sleep(PAUSE);
        }
    }
}

fn talk_to(
    endpoints: Vec<Endpoint>,
    arguments: &[&str],
    read_answer: Option<AnswerReader>,
) -> Result<Conversation, Failure> {
    let cli = Cli::parse_from(["deepwash", "docker"].iter().chain(arguments));
    let Some(Command::Docker(options)) = &cli.command else {
        panic!("these tests only run 'docker'");
    };
    let (mut results, mut messages) = (Vec::new(), Vec::new());
    let streams = Streams {
        results: &mut results,
        messages: &mut messages,
        are_results_on_screen: true,
    };
    let mut console = open_console(streams, cli.global.json, read_answer);
    let cancel = CancelToken::new();
    let exit = clean_engines(endpoints, options, &cli.global, &cancel, &mut console)?;
    Ok(Conversation {
        exit,
        results: String::from_utf8(results).unwrap(),
        messages: String::from_utf8(messages).unwrap(),
    })
}
