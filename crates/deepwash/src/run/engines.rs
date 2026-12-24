use std::env::consts::OS;

use deepwash_core::exec::EngineError;
use deepwash_core::model::{CancelToken, Plan};
use deepwash_core::providers::docker::plan::{DockerOpts, build};
use deepwash_core::providers::docker::{Endpoint, Engine, keep_distinct_engines};

use super::advice::{explain_disk_file, explain_problem};
use super::order::put_kinds_in_order;
use super::waiting::tell_when_slow;
use super::{EngineSummary, Findings};
use crate::console::Console;
use crate::exit::{Exit, Failure};

const TOO_OLD: &str =
    "this engine is older than Docker 23, the oldest version that Deepwash supports";

pub struct EngineSearch {
    pub endpoints: Vec<Endpoint>,
    pub options: DockerOpts,
}

pub struct EngineScan<'run, 'console> {
    pub search: &'run EngineSearch,
    pub may_remove: bool,
    pub cancel: &'run CancelToken,
    pub console: &'run mut Console<'console>,
    pub findings: &'run mut Findings,
}

impl EngineScan<'_, '_> {
    pub fn run(mut self) -> Result<Vec<Engine>, Failure> {
        let mut connected = Vec::new();
        for endpoint in &self.search.endpoints {
            connected.extend(self.connect(endpoint)?);
        }
        let mut usable = Vec::new();
        for engine in keep_distinct_engines(connected) {
            if self.add_objects(&engine)? {
                usable.push(engine);
            }
        }
        if usable.is_empty() {
            return Err(self.explain_that_none_is_usable());
        }
        let problems = self.list_problems();
        let left_out = problems.map(|problem| format!("one engine is left out: {problem}"));
        let left_out: Vec<String> = left_out.collect();
        self.findings.warnings.extend(left_out);
        Ok(usable)
    }

    fn connect(&mut self, endpoint: &Endpoint) -> Result<Option<Engine>, Failure> {
        let summary = EngineSummary::from(endpoint);
        let asked = format!("asks the {}", summary.describe());
        self.console.detail(&asked);
        let waiting = format!("Waiting for the {} to answer.", summary.describe());
        let answer = tell_when_slow(self.console, &waiting, || {
            Engine::connect(endpoint, self.cancel)
        });
        match answer {
            Ok(engine) if self.may_remove && engine.is_older_than_supported() => {
                let problem = format!("{TOO_OLD}, so nothing is removed from it. Update it");
                self.leave_out(summary, problem);
                Ok(None)
            }
            Ok(engine) => Ok(Some(engine)),
            Err(error) => {
                self.explain(summary, &error)?;
                Ok(None)
            }
        }
    }

    fn add_objects(&mut self, engine: &Engine) -> Result<bool, Failure> {
        let mut summary = EngineSummary::from(engine.endpoint());
        let name = summary.describe();
        let waiting = format!(
            "Waiting for the {name} to list what it holds. Measuring its volumes can take minutes."
        );
        let answer = tell_when_slow(self.console, &waiting, || engine.snapshot(self.cancel));
        let snapshot = match answer {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.explain(summary, &error)?;
                return Ok(false);
            }
        };
        summary.time = snapshot.engine_time;
        let mut found = build(&snapshot, &self.search.options);
        put_kinds_in_order(&mut found.items);
        if engine.is_older_than_supported() {
            found.notes.push(format!(
                "{TOO_OLD}, so --apply would remove nothing from it"
            ));
        }
        if !found.items.is_empty() {
            found.notes.extend(explain_disk_file(&summary, OS));
        }
        self.add_plan(found, &name);
        self.findings.engines.push(summary);
        Ok(true)
    }

    fn add_plan(&mut self, found: Plan, engine: &str) {
        let notes = found.notes.iter();
        let notes = notes.map(|note| format!("{engine}: {note}"));
        self.findings.plan.notes.extend(notes);
        self.findings.plan.items.extend(found.items);
    }

    fn explain(&mut self, engine: EngineSummary, error: &EngineError) -> Result<(), Failure> {
        if *error == EngineError::Cancelled {
            return Err(Failure::new(Exit::Cancelled, "cancelled"));
        }
        let problem = explain_problem(error, &engine, OS);
        self.leave_out(engine, problem);
        Ok(())
    }

    fn leave_out(&mut self, engine: EngineSummary, problem: String) {
        self.findings.engines.push(EngineSummary {
            problem: Some(problem),
            ..engine
        });
    }

    fn list_problems(&self) -> impl Iterator<Item = &str> {
        let engines = self.findings.engines.iter();
        engines.filter_map(|engine| engine.problem.as_deref())
    }

    fn explain_that_none_is_usable(&self) -> Failure {
        let problems: Vec<&str> = self.list_problems().collect();
        Failure::new(Exit::Unavailable, problems.join("\n"))
    }
}
