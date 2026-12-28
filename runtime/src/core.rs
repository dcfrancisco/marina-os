//! Runtime orchestration core.

use crate::{service::MarinaRuntime, RuntimeConfig, RuntimeError};
use oid_shared::EventBus;

/// The single production composition-root namespace.
#[derive(Debug, Default)]
pub struct Runtime;

impl Runtime {
    /// Start Talvik through the authoritative production composition root.
    ///
    /// # Errors
    ///
    /// Returns an error when configuration validation fails or the lifecycle
    /// cannot enter the ready state.
    pub fn start(config: RuntimeConfig) -> Result<MarinaRuntime, RuntimeError> {
        Self::start_with_bus(config, EventBus::new())
    }

    /// Start the daemon with opt-in supervised native execution.
    ///
    /// # Errors
    /// Returns an error when the platform, configuration or worker deadline is unsupported.
    pub fn start_supervised(config: RuntimeConfig) -> Result<MarinaRuntime, RuntimeError> {
        #[cfg(unix)]
        {
            config
                .validate()
                .map_err(RuntimeError::InvalidConfiguration)?;
            let executable = std::env::current_exe().map_err(|error| {
                RuntimeError::InvalidConfiguration(format!(
                    "cannot identify the Talvik worker executable: {error}"
                ))
            })?;
            let seconds = std::env::var_os("TALVIK_WORKER_TIMEOUT_SECONDS")
                .map_or(Some(600), |value| {
                    value
                        .to_str()?
                        .parse::<u64>()
                        .ok()
                        .filter(|seconds| (1..=3600).contains(seconds))
                })
                .ok_or_else(|| {
                    RuntimeError::InvalidConfiguration(
                        "TALVIK_WORKER_TIMEOUT_SECONDS must be in 1..=3600".to_owned(),
                    )
                })?;
            let backend = crate::native_worker::SupervisedBackend::new(
                executable,
                std::time::Duration::from_secs(seconds),
            );
            crate::backends::Backend::initialize(&backend)?;
            Ok(MarinaRuntime::start_with_backend(
                config,
                EventBus::new(),
                Box::new(backend),
            ))
        }
        #[cfg(not(unix))]
        {
            let _ = config;
            Err(RuntimeError::NotImplemented(
                "supervised native worker on this platform",
            ))
        }
    }

    /// Enter the private worker protocol without starting public listeners.
    ///
    /// # Errors
    /// Returns an error on invalid framing or an invalid worker command.
    #[cfg(unix)]
    pub fn run_native_worker() -> std::io::Result<()> {
        crate::native_worker::serve()
    }

    /// Start Talvik with a caller-owned event bus for an in-process client.
    ///
    /// # Errors
    ///
    /// Returns an error when configuration validation fails.
    pub fn start_with_bus(
        config: RuntimeConfig,
        bus: EventBus,
    ) -> Result<MarinaRuntime, RuntimeError> {
        crate::service::start(config, bus)
    }
}

#[cfg(test)]
mod tests {
    use super::Runtime;
    use crate::RuntimeService;
    use oid_shared::{LifecycleState, RuntimeConfig};

    #[test]
    fn composition_root_starts_the_production_service() {
        let runtime = Runtime::start(RuntimeConfig::default()).expect("foundation starts");
        assert_eq!(
            RuntimeService::status(&runtime).state,
            LifecycleState::Ready
        );
        assert!(runtime.event_bus().subscribe().try_iter().next().is_none());
    }
}
