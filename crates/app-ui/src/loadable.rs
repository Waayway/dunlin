use std::future::Future;
use std::sync::{Arc, Mutex};

use app_core::{BackgroundRuntime, BoxFuture, CoreError, error_chain, user_message};

/// Where an async-loaded piece of UI state currently stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Loadable<T> {
    #[default]
    NotRequested,
    Loading,
    Ready(T),
    Failed {
        message: String,
    },
}

impl<T> Loadable<T> {
    /// The one place a failed load's `CoreError` becomes the `message` every page
    /// shows (D20): a plain line via `user_message`, never the technical `Display`
    /// text ("network error: …") that used to reach the screen. The real error and its
    /// whole cause chain still go to the log, so nothing is actually lost.
    pub fn from_result(result: Result<T, CoreError>) -> Self {
        match result {
            Ok(value) => Loadable::Ready(value),
            Err(err) => {
                tracing::warn!(
                    target: "app_ui::loadable",
                    error = %error_chain(&err),
                    "a page load failed"
                );
                Loadable::Failed {
                    message: user_message(&err),
                }
            }
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Loadable::Loading)
    }

    /// What was loaded, if anything has been yet — for a reader that treats "still
    /// loading", "failed" and "never asked" alike and only wants the rows it has.
    pub fn value(&self) -> Option<&T> {
        match self {
            Loadable::Ready(value) => Some(value),
            Loadable::NotRequested | Loadable::Loading | Loadable::Failed { .. } => None,
        }
    }
}

/// Runs `future` to completion on `runtime` — never on the caller's own executor,
/// since real mode's `BackgroundRuntime` is the only thing with the Tokio reactor
/// `tidal-api`'s network calls need — and returns its result.
/// `BackgroundRuntime::run` is fire-and-forget (`BoxFuture<'static, ()>`), so the
/// result travels back through a shared slot instead of a return value.
pub async fn run_through_background<T, Fut>(
    runtime: Arc<dyn BackgroundRuntime>,
    future: Fut,
) -> Result<T, CoreError>
where
    T: Send + 'static,
    Fut: Future<Output = Result<T, CoreError>> + Send + 'static,
{
    let slot: Arc<Mutex<Option<Result<T, CoreError>>>> = Arc::new(Mutex::new(None));
    let slot_write = slot.clone();
    let boxed: BoxFuture<'static, ()> = Box::pin(async move {
        let result = future.await;
        *slot_write.lock().unwrap() = Some(result);
    });
    runtime.run(boxed).await;
    slot.lock().unwrap().take().unwrap_or_else(|| {
        Err(CoreError::Other(
            "background runtime dropped the task before it completed".to_string(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_fakes::ImmediateRuntime;

    #[test]
    fn default_is_not_requested() {
        assert_eq!(Loadable::<i32>::default(), Loadable::NotRequested);
    }

    #[test]
    fn ok_result_becomes_ready() {
        assert_eq!(Loadable::from_result(Ok(5)), Loadable::Ready(5));
    }

    #[test]
    fn err_result_becomes_failed_with_a_plain_user_message_not_the_technical_one() {
        let loadable: Loadable<i32> =
            Loadable::from_result(Err(CoreError::NotFound("x".to_string())));
        assert_eq!(
            loadable,
            Loadable::Failed {
                message: "That couldn't be found.".to_string()
            }
        );
    }

    #[test]
    fn is_loading_is_true_only_for_loading() {
        assert!(Loadable::<i32>::Loading.is_loading());
        assert!(!Loadable::<i32>::NotRequested.is_loading());
        assert!(!Loadable::Ready(1).is_loading());
    }

    #[test]
    fn run_through_background_returns_the_future_result() {
        let runtime: Arc<dyn BackgroundRuntime> = Arc::new(ImmediateRuntime);
        let result = pollster::block_on(run_through_background(runtime, async {
            Ok::<_, CoreError>(42)
        }));
        assert_eq!(result.unwrap(), 42);
    }

    #[test]
    fn run_through_background_propagates_an_error() {
        let runtime: Arc<dyn BackgroundRuntime> = Arc::new(ImmediateRuntime);
        let result = pollster::block_on(run_through_background(runtime, async {
            Err::<i32, _>(CoreError::Network("down".to_string()))
        }));
        assert!(matches!(result, Err(CoreError::Network(_))));
    }
}
