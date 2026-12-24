use super::engine::Engine;

pub struct Unable {
    engine: String,
    steps: Vec<String>,
}

impl Unable {
    pub fn new(engine: &Engine) -> Self {
        Self {
            engine: engine.describe(),
            steps: Vec::new(),
        }
    }

    pub fn note<Thing>(&mut self, step: &str, made: Result<Thing, String>) -> Option<Thing> {
        made.map_err(|answer| {
            let step = format!("{} could not {step}: {answer}", self.engine);
            println!("NOT CHECKED: {step}");
            self.steps.push(step);
        })
        .ok()
    }

    pub fn fail_when_a_step_is_missing(self) {
        assert!(self.steps.is_empty(), "\n{}", self.steps.join("\n"));
    }
}
