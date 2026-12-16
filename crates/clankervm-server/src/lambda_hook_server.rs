use crate::handlers::{not_found, ready, restart, resume, run, suspend, terminate, validate};
use crate::state::HookServerState;
use crate::{HookServerError, RunHookPayload};
use axum::routing::post;
use axum::{Router, serve};
use std::future::{Future, pending};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::select;

pub const BASE_PATH: &str = "/aws/lambda-microvms/runtime/v1";
/// Path of the request that replaces the run command. Lambda never calls it: send it through
/// the MicroVM's ingress.
pub const RESTART_PATH: &str = "/clankervm/v1/restart";
pub const DEFAULT_TERMINATE_GRACE_PERIOD: Duration = Duration::from_secs(20);

/// HTTP server for AWS Lambda MicroVM lifecycle hooks.
///
/// See: <https://docs.aws.amazon.com/lambda/latest/dg/microvms-launching.html#microvms-launching-lifecycle-hooks>
pub struct LambdaHookServer {
    terminate_grace_period: Duration,
    terminate_command: Option<RunHookPayload>,
    ready_command: Option<RunHookPayload>,
    validate_command: Option<RunHookPayload>,
}

impl LambdaHookServer {
    pub fn new() -> Self {
        Self::with_terminate_grace_period(DEFAULT_TERMINATE_GRACE_PERIOD)
    }

    pub fn with_terminate_grace_period(terminate_grace_period: Duration) -> Self {
        Self {
            terminate_grace_period,
            terminate_command: None,
            ready_command: None,
            validate_command: None,
        }
    }

    /// Runs initialization once before readiness can succeed, without consuming the run command.
    pub fn with_ready_command(mut self, command: RunHookPayload) -> Self {
        self.ready_command = Some(command);
        self
    }

    /// Runs validation once on the first validate hook, after snapshot restoration.
    pub fn with_validate_command(mut self, command: RunHookPayload) -> Self {
        self.validate_command = Some(command);
        self
    }

    pub fn with_terminate_command(mut self, command: RunHookPayload) -> Self {
        self.terminate_command = Some(command);
        self
    }

    pub async fn serve(self, listener: TcpListener) -> Result<(), HookServerError> {
        self.serve_with_shutdown(listener, pending()).await
    }

    pub async fn serve_with_shutdown(
        self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), HookServerError> {
        let state = HookServerState::new(self.terminate_grace_period, self.terminate_command);
        if let Some(command) = self.ready_command {
            state.initialize(command)?;
        }
        let mut router = Router::new();
        if let Some(command) = self.validate_command {
            state.configure_validation(command);
            router = router.route(&format!("{BASE_PATH}/validate"), post(validate));
        }
        let router = router
            .route(&format!("{BASE_PATH}/ready"), post(ready))
            .route(&format!("{BASE_PATH}/run"), post(run))
            .route(&format!("{BASE_PATH}/suspend"), post(suspend))
            .route(&format!("{BASE_PATH}/resume"), post(resume))
            .route(&format!("{BASE_PATH}/terminate"), post(terminate))
            .route(RESTART_PATH, post(restart))
            .fallback(not_found)
            .method_not_allowed_fallback(not_found)
            .with_state(Arc::clone(&state));

        let shutdown_state = Arc::clone(&state);
        serve(listener, router)
            .with_graceful_shutdown(async move {
                select! {
                    () = shutdown_state.wait_for_completion() => {}
                    () = shutdown => {
                        shutdown_state.begin_shutdown();
                        shutdown_state.wait_for_completion().await;
                    }
                }
            })
            .await
            .map_err(HookServerError::Server)?;

        state.take_result()
    }
}

impl Default for LambdaHookServer {
    fn default() -> Self {
        Self::new()
    }
}
