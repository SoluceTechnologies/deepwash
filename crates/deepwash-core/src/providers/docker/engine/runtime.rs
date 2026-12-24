use std::future::Future;
use std::io;
use std::pin::pin;
use std::time::{Duration, Instant};

use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use crate::exec::EngineError;
use crate::model::CancelToken;

const LONGEST_WAIT_BEFORE_CANCELLING: Duration = Duration::from_millis(20);
const LONGEST_END: Duration = Duration::from_secs(1);

pub struct OwnRuntime(Option<Runtime>);

impl OwnRuntime {
    pub fn start() -> io::Result<Self> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        Ok(Self(Some(runtime)))
    }

    pub fn wait_for<Answer>(
        &self,
        limit: Duration,
        cancel: &CancelToken,
        question: impl Future<Output = Result<Answer, EngineError>>,
    ) -> Result<Answer, EngineError> {
        let Some(runtime) = &self.0 else {
            return Err(EngineError::Cancelled);
        };
        runtime.block_on(async {
            let started = Instant::now();
            let mut question = pin!(question);
            loop {
                if cancel.is_cancelled() {
                    return Err(EngineError::Cancelled);
                }
                let remaining = limit.saturating_sub(started.elapsed());
                if remaining.is_zero() {
                    return Err(EngineError::TooSlow { limit });
                }
                let pause = remaining.min(LONGEST_WAIT_BEFORE_CANCELLING);
                if let Ok(answer) = timeout(pause, question.as_mut()).await {
                    return answer;
                }
            }
        })
    }
}

impl Drop for OwnRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_timeout(LONGEST_END);
        }
    }
}
