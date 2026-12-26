//! Backend-neutral defaults for CPU inference workers.

/// Portable upper limit for text prompt batches in the current native path.
pub const PORTABLE_TEXT_PROMPT_BATCH_LIMIT: u32 = 512;

/// CPU worker policy and the evidence used to derive it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThreadPlan {
    /// Worker count for a newly allocated context.
    pub threads: u32,
    /// Logical parallelism available to this process, when reported.
    pub process_parallelism: Option<u32>,
    /// Explicit positive worker setting, when valid.
    pub requested_threads: Option<u32>,
    /// Enforced operator ceiling, when set.
    pub ceiling: Option<u32>,
    /// Why this count was selected.
    pub reason: &'static str,
}

/// Validated settings for contexts created by one loaded model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExecutionSettings {
    /// CPU workers and the provenance of the count.
    pub workers: ThreadPlan,
    /// Maximum physical prompt batch, before clamping to context capacity.
    pub prompt_batch_limit: u32,
    /// Source of the physical batch limit.
    pub batch_reason: &'static str,
}

impl ExecutionSettings {
    /// Compute the physical batch without changing the requested context.
    #[must_use]
    pub fn prompt_batch(self, allocated_context: u32) -> u32 {
        allocated_context.min(
            self.prompt_batch_limit
                .clamp(1, PORTABLE_TEXT_PROMPT_BATCH_LIMIT),
        )
    }
}

/// Capture existing portable worker settings and bounded batch controls.
#[must_use]
pub fn current_execution_settings() -> ExecutionSettings {
    let ceiling = std::env::var_os("TALVIK_MAX_PROMPT_BATCH_TOKENS");
    plan_execution_settings(
        current_thread_plan(),
        ceiling
            .as_deref()
            .map(|value| value.to_str().unwrap_or_default()),
    )
}

fn plan_execution_settings(workers: ThreadPlan, ceiling: Option<&str>) -> ExecutionSettings {
    let (prompt_batch_limit, batch_reason) = match ceiling {
        None => (PORTABLE_TEXT_PROMPT_BATCH_LIMIT, "native_portable_limit"),
        Some(value) => match value.trim().parse::<u32>() {
            Ok(value) if value > 0 => (
                value.min(PORTABLE_TEXT_PROMPT_BATCH_LIMIT),
                "operator_ceiling",
            ),
            _ => (1, "invalid_ceiling_safe_default"),
        },
    };
    ExecutionSettings {
        workers,
        prompt_batch_limit,
        batch_reason,
    }
}

/// Derive a count without modifying process or machine configuration.
#[must_use]
pub fn plan_threads(
    parallelism: Option<u32>,
    requested: Option<&str>,
    ceiling: Option<&str>,
) -> ThreadPlan {
    let valid = |value: &str| {
        value
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|count| (1..=i32::MAX.unsigned_abs()).contains(count))
    };
    let parallelism = parallelism.filter(|count| *count > 0);
    let requested_threads = requested.and_then(valid);
    let count = requested_threads
        .or(parallelism)
        .unwrap_or(1)
        .min(i32::MAX.unsigned_abs());
    let limit = ceiling.map(|value| valid(value).unwrap_or(1));
    let reason = if ceiling.is_some_and(|value| valid(value).is_none()) {
        "invalid_ceiling_safe_default"
    } else if limit.is_some_and(|limit| limit < count) {
        "operator_ceiling"
    } else if requested_threads.is_some() {
        "explicit_override"
    } else if parallelism.is_some() {
        "process_parallelism"
    } else {
        "safe_default"
    };
    ThreadPlan {
        threads: limit.map_or(count, |limit| count.min(limit)),
        process_parallelism: parallelism,
        requested_threads,
        ceiling: limit,
        reason,
    }
}

/// Read the process's parallelism hint and Talvik worker settings.
#[must_use]
pub fn current_thread_plan() -> ThreadPlan {
    let threads = std::env::var_os("TALVIK_THREADS");
    let ceiling = std::env::var_os("TALVIK_MAX_INFERENCE_THREADS");
    plan_threads(
        std::thread::available_parallelism()
            .ok()
            .and_then(|count| u32::try_from(count.get()).ok()),
        threads.as_deref().and_then(std::ffi::OsStr::to_str),
        ceiling
            .as_deref()
            .map(|value| value.to_str().unwrap_or_default()),
    )
}

#[cfg(test)]
mod tests {
    use super::plan_threads;

    #[test]
    fn thread_policy_preserves_valid_overrides_under_an_enforced_ceiling() {
        assert_eq!(plan_threads(Some(6), None, None).threads, 6);
        assert_eq!(plan_threads(Some(6), Some("8"), None).threads, 8);
        let limited = plan_threads(Some(6), Some("8"), Some("2"));
        assert_eq!((limited.threads, limited.reason), (2, "operator_ceiling"));
        assert_eq!(plan_threads(Some(1), None, Some("8")).threads, 1);
    }

    #[test]
    fn thread_policy_handles_unknown_topology_and_invalid_settings() {
        let fallback = plan_threads(None, Some("0"), None);
        assert_eq!((fallback.threads, fallback.reason), (1, "safe_default"));
        let invalid_ceiling = plan_threads(Some(8), Some("4"), Some("invalid"));
        assert_eq!(
            (invalid_ceiling.threads, invalid_ceiling.reason),
            (1, "invalid_ceiling_safe_default")
        );
    }

    #[test]
    fn execution_configuration_bounds_physical_batch_without_changing_context() {
        let workers = plan_threads(Some(6), Some("4"), Some("2"));
        let automatic = super::plan_execution_settings(workers, None);
        assert_eq!(automatic.prompt_batch(256), 256);
        assert_eq!(automatic.prompt_batch(4096), 512);
        let explicit = super::plan_execution_settings(workers, Some("64"));
        assert_eq!(explicit.prompt_batch(4096), 64);
        assert_eq!(explicit.workers.threads, 2);
        assert_eq!(
            super::plan_execution_settings(workers, Some("0")).prompt_batch(4096),
            1
        );
    }
}
