//! Talvik's production runtime service and composition root.

use crate::{
    backends::{
        Backend, BackendHealth, BackendManager, BackendSummary, EmbeddingsRequest,
        EmbeddingsResult, LoadedModel,
    },
    hardware::{HardwareService, HardwareSnapshot},
    models::{ModelAcquirer, ModelDiscovery, ModelMetadata, ModelRegistry, ModelStatus},
    GenerationMessage, GenerationRequest, GenerationResult, GenerationStatistics, GenerationStream,
    LlamaCppAdapter, ResidentModelSnapshot, RuntimeApi, RuntimeConfig, RuntimeError,
    RuntimeService, RuntimeSnapshot, RuntimeStatus,
};
use oid_shared::{EventBus, LifecycleState, RuntimeEvent};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

static GENERATION_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Debug)]
struct ActiveGeneration {
    request_id: String,
    generation_id: String,
    model_id: String,
    cancellation: Arc<AtomicBool>,
    context_bytes: u64,
}

#[derive(Debug, Default)]
struct GenerationMemory {
    active: Option<ActiveGeneration>,
    retained_contexts: BTreeMap<String, u64>,
}

impl GenerationMemory {
    fn take_active(&mut self, cancellation: &Arc<AtomicBool>) -> Option<ActiveGeneration> {
        if self
            .active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(&active.cancellation, cancellation))
        {
            self.active.take()
        } else {
            None
        }
    }

    fn model_context_bound(&self, id: &str) -> u64 {
        let retained = self.retained_contexts.get(id).copied().unwrap_or(0);
        let active = self
            .active
            .as_ref()
            .filter(|active| active.model_id == id)
            .map_or(0, |active| active.context_bytes);
        retained.max(active)
    }

    fn context_totals(&self) -> (u64, u64) {
        let retained = self
            .retained_contexts
            .iter()
            .filter(|(id, _)| {
                self.active
                    .as_ref()
                    .is_none_or(|active| active.model_id != **id)
            })
            .fold(0_u64, |sum, (_, bytes)| sum.saturating_add(*bytes));
        let active = self.active.as_ref().map_or(0, |active| {
            active.context_bytes.max(
                self.retained_contexts
                    .get(&active.model_id)
                    .copied()
                    .unwrap_or(0),
            )
        });
        (retained, active)
    }
}

struct LoadReservation<'a>(&'a AtomicU64);

impl Drop for LoadReservation<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::Relaxed);
    }
}

#[derive(Debug)]
struct PendingGeneration {
    request: GenerationRequest,
    sender: mpsc::Sender<GenerationMessage>,
    cancellation: Arc<AtomicBool>,
    enqueued_at: Instant,
}

impl PendingGeneration {
    fn cancel(self) {
        self.cancellation.store(true, Ordering::SeqCst);
        let _ = self
            .sender
            .send(GenerationMessage::Cancelled(GenerationResult {
                request_id: self.request.request_id,
                generation_id: String::new(),
                text: String::new(),
                statistics: GenerationStatistics::default(),
            }));
    }
}

/// Runtime-owned memory and residency policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourcePolicy {
    /// Maximum number of resident models. Zero means no count limit.
    pub max_resident_models: usize,
    /// Optional hard memory budget applied in addition to physical availability.
    pub memory_budget_bytes: Option<u64>,
    /// Safety reservation retained after estimated allocations.
    pub safety_margin_bytes: u64,
    /// Optional hard dedicated-VRAM budget.
    pub gpu_memory_budget_bytes: Option<u64>,
    /// Dedicated VRAM retained for the display driver and other applications.
    pub vram_reserve_bytes: u64,
    /// Peak-load overhead applied to model weight estimates, in percent.
    pub load_peak_percent: u64,
    /// Configured allowance for runtime overhead outside weights and KV.
    pub runtime_overhead_bytes: u64,
    /// Permit a CPU load when an allowed GPU choice fails resource admission.
    pub adaptive_placement: bool,
    /// Whether idle models may be automatically unloaded for a request.
    pub automatic_eviction: bool,
    /// Maximum number of idle-model evictions for one request.
    pub recovery_budget: usize,
    /// Maximum queued/admission wait interval.
    pub admission_timeout: Duration,
    /// Minimum idle interval before automatic eviction.
    pub idle_retention: Duration,
    /// Maximum FIFO generation requests waiting behind the active request.
    pub queue_capacity: usize,
    /// Model IDs protected from automatic eviction.
    pub pinned_models: BTreeSet<String>,
}

impl Default for ResourcePolicy {
    fn default() -> Self {
        Self {
            max_resident_models: 0,
            memory_budget_bytes: None,
            safety_margin_bytes: SAFETY_MARGIN_BYTES,
            gpu_memory_budget_bytes: None,
            vram_reserve_bytes: VRAM_RESERVE_BYTES,
            load_peak_percent: 125,
            runtime_overhead_bytes: 0,
            adaptive_placement: false,
            automatic_eviction: true,
            recovery_budget: 8,
            admission_timeout: Duration::from_secs(30),
            idle_retention: Duration::ZERO,
            queue_capacity: 8,
            pinned_models: BTreeSet::new(),
        }
    }
}

impl ResourcePolicy {
    fn from_environment() -> Self {
        let mut policy = Self::default();
        if let Some(value) = std::env::var_os("TALVIK_MAX_RESIDENT_MODELS")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.max_resident_models = value;
        }
        if let Some(value) = std::env::var_os("TALVIK_MEMORY_BUDGET_BYTES")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.memory_budget_bytes = Some(value);
        }
        if let Some(value) = std::env::var_os("TALVIK_SAFETY_MARGIN_BYTES")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.safety_margin_bytes = value;
        }
        if let Some(value) = std::env::var_os("TALVIK_GPU_MEMORY_BUDGET_BYTES")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.gpu_memory_budget_bytes = Some(value);
        }
        if let Some(value) = std::env::var_os("TALVIK_VRAM_RESERVE_BYTES")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.vram_reserve_bytes = value;
        }
        if let Some(value) = std::env::var_os("TALVIK_LOAD_PEAK_PERCENT")
            .and_then(|value| value.to_str().and_then(|value| value.parse::<u64>().ok()))
        {
            policy.load_peak_percent = value.max(100);
        }
        if let Some(value) = std::env::var_os("TALVIK_RUNTIME_OVERHEAD_BYTES")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.runtime_overhead_bytes = value;
        }
        policy.adaptive_placement = std::env::var("TALVIK_ADAPTIVE_PLACEMENT")
            .is_ok_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true"));
        if let Some(value) = std::env::var_os("TALVIK_AUTOMATIC_EVICTION") {
            policy.automatic_eviction = !matches!(
                value.to_string_lossy().to_ascii_lowercase().as_str(),
                "0" | "false" | "no"
            );
        }
        if let Some(value) = std::env::var_os("TALVIK_RECOVERY_BUDGET")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.recovery_budget = value;
        }
        if let Some(value) = std::env::var_os("TALVIK_ADMISSION_TIMEOUT_SECONDS")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.admission_timeout = Duration::from_secs(value);
        }
        if let Some(value) = std::env::var_os("TALVIK_QUEUE_CAPACITY")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.queue_capacity = value;
        }
        if let Some(value) = std::env::var_os("TALVIK_IDLE_RETENTION_SECONDS")
            .and_then(|value| value.to_str().and_then(|value| value.parse().ok()))
        {
            policy.idle_retention = Duration::from_secs(value);
        }
        if let Some(value) = std::env::var_os("TALVIK_PINNED_MODELS") {
            policy.pinned_models = value
                .to_string_lossy()
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect();
        }
        policy
    }
}

/// Production runtime service used by the console and future clients.
#[derive(Clone, Debug)]
pub struct MarinaRuntime {
    config: RuntimeConfig,
    bus: EventBus,
    backends: BackendManager,
    models: ModelRegistry,
    hardware: HardwareService,
    started_at: Instant,
    loaded: Arc<Mutex<BTreeMap<String, LoadedModel>>>,
    residency_lock: Arc<Mutex<()>>,
    last_used: Arc<Mutex<BTreeMap<String, Instant>>>,
    generation_admission: Arc<Mutex<()>>,
    generation_memory: Arc<Mutex<GenerationMemory>>,
    active_load_bytes: Arc<AtomicU64>,
    worker_host_reserve_bytes: u64,
    execution: Arc<Mutex<BTreeMap<String, crate::api::ExecutionConfiguration>>>,
    pending_generations: Arc<Mutex<VecDeque<PendingGeneration>>>,
    resource_policy: ResourcePolicy,
    pressure: Arc<Mutex<crate::service_pressure::PressureState>>,
}

impl MarinaRuntime {
    /// Start Talvik's production runtime and publish its startup event.
    #[must_use]
    pub fn start(config: RuntimeConfig, bus: EventBus) -> Self {
        Self::start_with_backend(config, bus, Box::new(LlamaCppAdapter::new()))
    }

    pub(crate) fn start_with_backend(
        config: RuntimeConfig,
        bus: EventBus,
        backend: Box<dyn Backend>,
    ) -> Self {
        let hardware = HardwareService::detect(&bus);
        Self::start_with_backend_and_hardware(config, bus, backend, hardware)
    }

    fn start_with_backend_and_hardware(
        config: RuntimeConfig,
        bus: EventBus,
        backend: Box<dyn Backend>,
        hardware: HardwareService,
    ) -> Self {
        let backends = BackendManager::new(bus.clone());
        let backend_id = backend.descriptor().id;
        let worker_host_reserve_bytes = backend.worker_host_reserve_bytes();
        let _ = backends.register(backend);
        let _ = backends.enable(&backend_id);
        let models = config
            .registry_path
            .as_ref()
            .and_then(|path| ModelRegistry::open(path, bus.clone()).ok())
            .unwrap_or_else(|| ModelRegistry::in_memory(bus.clone()));
        let discovery_directories = config
            .model_directory
            .clone()
            .map_or_else(ModelDiscovery::default_directories, |directory| {
                vec![directory]
            });
        let discovery = ModelDiscovery::new(discovery_directories);
        let _ = discovery.discover(&models, &backend_id);
        for model in models.list() {
            if !matches!(
                model.status,
                ModelStatus::Registered | ModelStatus::Unavailable
            ) {
                let _ = models.set_status(&model.id, &ModelStatus::Registered);
            }
        }
        bus.publish(&RuntimeEvent::RuntimeStarted);
        bus.publish(&RuntimeEvent::HealthUpdated("Healthy".to_owned()));
        Self {
            config,
            bus,
            backends,
            models,
            hardware,
            started_at: Instant::now(),
            loaded: Arc::new(Mutex::new(BTreeMap::new())),
            residency_lock: Arc::new(Mutex::new(())),
            last_used: Arc::new(Mutex::new(BTreeMap::new())),
            generation_admission: Arc::new(Mutex::new(())),
            generation_memory: Arc::new(Mutex::new(GenerationMemory::default())),
            active_load_bytes: Arc::new(AtomicU64::new(0)),
            worker_host_reserve_bytes,
            execution: Arc::new(Mutex::new(BTreeMap::new())),
            pressure: Arc::new(Mutex::new(
                crate::service_pressure::PressureState::from_environment(),
            )),
            pending_generations: Arc::new(Mutex::new(VecDeque::new())),
            resource_policy: ResourcePolicy::from_environment(),
        }
    }

    /// Return the configured runtime name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.config.name
    }

    /// Update the versioned machine observations alongside the configured registry.
    /// This profile is diagnostic and never supplies operator settings.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the user-scoped profile cannot be recorded.
    pub fn record_machine_profile(&self, build: &serde_json::Value) -> std::io::Result<()> {
        let Some(registry) = self.config.registry_path.as_deref() else {
            return Ok(());
        };
        let hardware = self.hardware.snapshot();
        let backend = self.backends.memory_capabilities();
        let native_version = self
            .backends
            .discover()
            .into_iter()
            .find(|backend| backend.active)
            .and_then(|backend| backend.descriptor.library_version);
        let profile = crate::hardware::machine::profile(
            &hardware,
            backend.as_ref(),
            native_version.as_deref(),
            build,
        );
        crate::hardware::machine::record_profile(registry, &profile).map(|_| ())
    }

    fn touch_model(&self, id: &str) {
        if let Ok(mut last_used) = self.last_used.lock() {
            last_used.insert(id.to_owned(), Instant::now());
        }
    }

    fn finish_generation(&self, cancellation: &Arc<AtomicBool>, retain_context: bool) {
        let residency = self.residency_lock.try_lock().ok();
        if let Ok(mut memory) = self.generation_memory.lock() {
            if let Some(active) = memory.take_active(cancellation) {
                if retain_context
                    && self
                        .loaded
                        .lock()
                        .is_ok_and(|loaded| loaded.contains_key(&active.model_id))
                {
                    let retained = memory.retained_contexts.entry(active.model_id).or_default();
                    *retained = (*retained).max(active.context_bytes);
                } else {
                    memory.retained_contexts.remove(&active.model_id);
                }
            }
        }
        if residency.is_some() {
            self.reconcile_worker_losses();
        }
    }

    // Called with residency locked, so stale failure evidence cannot remove
    // a replacement installed for the same model.
    fn reconcile_worker_losses(&self) {
        for id in self.backends.take_lost_models() {
            if let Ok(mut loaded) = self.loaded.lock() {
                loaded.remove(&id);
            }
            self.forget_context(&id);
            if let Ok(mut plans) = self.execution.lock() {
                plans.remove(&id);
            }
            if let Ok(mut last_used) = self.last_used.lock() {
                last_used.remove(&id);
            }
            if let Err(error) = self.models.set_status(&id, &ModelStatus::Registered) {
                self.bus
                    .publish(&RuntimeEvent::ErrorRaised(error.to_string()));
            }
            self.bus.publish(&RuntimeEvent::WarningRaised(format!(
                "native worker for model {id} exited; residency cleared"
            )));
        }
    }

    fn refresh_worker_residency(&self) {
        if self.worker_host_reserve_bytes != 0 {
            if let Ok(_residency) = self.residency_lock.try_lock() {
                self.reconcile_worker_losses();
            }
        }
    }

    fn forget_context(&self, id: &str) {
        if let Ok(mut memory) = self.generation_memory.lock() {
            memory.retained_contexts.remove(id);
        }
    }

    fn admit_generation(&self, request: &GenerationRequest) -> Result<u64, RuntimeError> {
        let backend = self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .get(&request.model_id)
            .ok_or_else(|| RuntimeError::ResourceAdmission {
                retryable: true,
                message: "generation model is no longer resident".to_owned(),
            })?
            .placement
            .as_ref()
            .map(|placement| placement.selected_backend);
        let kv_rate = self
            .models
            .inspect(&request.model_id)
            .and_then(|model| artifact_kv_rate(&model));
        let context = context_reservation(request.options.context_size, kv_rate)?;
        if backend.is_some_and(|backend| backend != oid_model_runner::ExecutionBackend::Cpu) {
            let reserved = self
                .execution
                .lock()
                .map_err(|_| {
                    RuntimeError::ModelLifecycle("execution accounting unavailable".to_owned())
                })?
                .get(&request.model_id)
                .and_then(|plan| plan.automatic_offload)
                .map(|estimate| estimate.context_reservation_bytes);
            validate_automatic_context(context, reserved)?;
        }
        let hardware = self.hardware.snapshot();
        let accounting = self.accounting(&hardware).ok_or_else(|| {
            RuntimeError::ModelLifecycle("resource accounting unavailable".to_owned())
        })?;
        let retained_for_model = self
            .generation_memory
            .lock()
            .ok()
            .and_then(|memory| memory.retained_contexts.get(&request.model_id).copied())
            .unwrap_or(0);
        check_host_limits(
            hardware.admission_available_bytes(),
            accounting
                .resident_weight_bytes
                .saturating_add(accounting.resident_worker_host_reserve_bytes)
                .saturating_add(accounting.retained_context_bytes),
            context,
            context.saturating_sub(retained_for_model),
            &self.resource_policy,
        )?;
        Ok(context)
    }

    fn accounting(&self, hardware: &HardwareSnapshot) -> Option<crate::api::ResourceAccounting> {
        let memory = self.generation_memory.lock().ok()?;
        let loaded = self.loaded.lock().ok()?;
        let (retained_context_bytes, active_context_bytes) = memory.context_totals();
        let mut result = crate::api::ResourceAccounting {
            retained_context_bytes,
            active_context_bytes,
            active_load_bytes: self.active_load_bytes.load(Ordering::Relaxed),
            worker_host_reserve_per_model_bytes: self.worker_host_reserve_bytes,
            resident_worker_host_reserve_bytes: self
                .worker_host_reserve_bytes
                .saturating_mul(loaded.len() as u64),
            observed_dedicated_vram_bytes: Some(0),
            ..Default::default()
        };
        for model in loaded.values() {
            result.resident_weight_bytes = result
                .resident_weight_bytes
                .saturating_add(model.memory_bytes);
            result.resident_weights_unknown += usize::from(model.memory_bytes == 0);
            if model_may_use_dedicated_vram(model, hardware) {
                result.dedicated_vram_context_bound_bytes = result
                    .dedicated_vram_context_bound_bytes
                    .saturating_add(memory.model_context_bound(&model.model_id));
                result.dedicated_vram_weight_bound_bytes = result
                    .dedicated_vram_weight_bound_bytes
                    .saturating_add(model.gpu_memory_bytes.unwrap_or(model.memory_bytes));
                result.observed_dedicated_vram_bytes = result
                    .observed_dedicated_vram_bytes
                    .zip(model.gpu_memory_bytes)
                    .map(|(total, bytes)| total.saturating_add(bytes));
            }
        }
        Some(result)
    }

    fn eviction_candidate(&self, requested: &str) -> Option<String> {
        let active_id = self
            .generation_memory
            .lock()
            .ok()?
            .active
            .as_ref()
            .map(|active| active.model_id.clone());
        let pinned = &self.resource_policy.pinned_models;
        let last_used = self.last_used.lock().ok()?;
        self.loaded
            .lock()
            .ok()?
            .keys()
            .filter(|id| id.as_str() != requested)
            .filter(|id| active_id.as_deref() != Some(id.as_str()))
            .filter(|id| !pinned.contains(*id))
            .filter(|id| {
                last_used
                    .get(*id)
                    .is_none_or(|used| used.elapsed() >= self.resource_policy.idle_retention)
            })
            .min_by_key(|id| (last_used.get(*id).copied().unwrap_or(self.started_at), *id))
            .cloned()
    }

    // Returns true when recovery freed a context and kept its model resident.
    fn reclaim_under_pressure(
        &self,
        requested: &str,
        same_recovery: bool,
        rejection: &RuntimeError,
    ) -> Result<bool, RuntimeError> {
        let hardware = self.hardware.snapshot();
        let now = Instant::now();
        let try_context = {
            let mut pressure = self.pressure.lock().map_err(|_| {
                RuntimeError::ModelLifecycle("pressure state unavailable".to_owned())
            })?;
            pressure.observe(now, &hardware, &self.resource_policy);
            if hardware.admission_available_bytes().is_none() {
                pressure
                    .decision("eviction skipped: effective host telemetry is unknown".to_owned());
                return Err(RuntimeError::ResourceAdmission {
                    retryable: true,
                    message: "memory recovery deferred until fresh host telemetry is available"
                        .to_owned(),
                });
            }
            if !pressure.may_reclaim(now, same_recovery) {
                pressure.decision("eviction skipped: recovery active or cooling down".to_owned());
                return Err(RuntimeError::ResourceAdmission {
                    retryable: true,
                    message: "memory recovery is active or cooling down; retry after the configured interval".to_owned(),
                });
            }
            pressure.begin_reclaim();
            pressure.reclaim_idle_contexts && !same_recovery
        };
        let Some(candidate) = self.eviction_candidate(requested) else {
            if let Ok(mut pressure) = self.pressure.lock() {
                pressure.finish_reclaim(
                    now,
                    false,
                    "eviction skipped: no eligible idle model".to_owned(),
                );
            }
            return Err(RuntimeError::ResourceAdmission {
                retryable: true,
                message: "memory admission failed: no idle, unpinned resident model is reclaimable"
                    .to_owned(),
            });
        };
        // Try one retained context before disposing of the model itself.
        // Keep the full existing eviction budget if the retry still needs it.
        let released_context = try_context
            && self
                .generation_memory
                .lock()
                .is_ok_and(|memory| memory.retained_contexts.contains_key(&candidate))
            && self.reset_resident_context(&candidate, false).is_ok();
        let outcome = if released_context {
            Ok(())
        } else {
            RuntimeService::model_unload(self, &candidate)
        };
        let reason = match rejection {
            RuntimeError::ResourceAdmission { message, .. } => message.as_str(),
            _ => "resource admission unavailable",
        };
        let decision = if released_context {
            format!("released retained context for {candidate} after admission rejected {requested}: {reason}")
        } else if outcome.is_ok() {
            format!(
                "reclaimed idle model {candidate} after admission rejected {requested}: {reason}"
            )
        } else {
            format!("unable to reclaim idle model {candidate} after admission rejected {requested}")
        };
        if let Ok(mut pressure) = self.pressure.lock() {
            pressure.finish_reclaim(Instant::now(), outcome.is_ok(), decision.clone());
        }
        self.bus.publish(&RuntimeEvent::WarningRaised(decision));
        outcome.map(|()| released_context)
    }

    fn reset_resident_context(
        &self,
        id: &str,
        refresh_retention: bool,
    ) -> Result<(), RuntimeError> {
        let _residency_guard = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        self.reconcile_worker_losses();
        if self
            .generation_memory
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("generation unavailable".to_owned()))?
            .active
            .is_some()
        {
            return Err(RuntimeError::ModelLifecycle(
                "cannot reset context while generation is active".to_owned(),
            ));
        }
        if !self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .contains_key(id)
        {
            return Err(RuntimeError::ModelLifecycle(format!(
                "model {id} is not resident"
            )));
        }
        self.backends.reset_context(id)?;
        self.forget_context(id);
        if refresh_retention {
            self.touch_model(id);
        }
        Ok(())
    }

    fn recover_for_generation(&self, request: &GenerationRequest) -> Result<(), RuntimeError> {
        let mut attempts = 0;
        let mut pressure_reclaimed = false;
        loop {
            let loaded = self
                .loaded
                .lock()
                .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?;
            let resident = loaded.contains_key(&request.model_id);
            drop(loaded);
            let mut rejection = None;
            if resident {
                match self.admit_generation(request) {
                    Ok(_) => {
                        self.touch_model(&request.model_id);
                        return Ok(());
                    }
                    Err(
                        error @ RuntimeError::ResourceAdmission {
                            retryable: false, ..
                        },
                    ) => return Err(error),
                    Err(error) => rejection = Some(error),
                }
            }
            if attempts >= self.resource_policy.recovery_budget
                || !self.resource_policy.automatic_eviction
            {
                if resident {
                    return self.admit_generation(request).map(|_| ());
                }
                return Err(RuntimeError::ResourceAdmission {
                    retryable: true,
                    message: format!(
                        "model {} is not resident and recovery could not load it",
                        request.model_id
                    ),
                });
            }
            if !resident {
                if self.models.inspect(&request.model_id).is_none() {
                    return Err(RuntimeError::ModelNotFound(request.model_id.clone()));
                }
                let over_count = self.resource_policy.max_resident_models > 0
                    && self.loaded.lock().is_ok_and(|loaded| {
                        loaded.len() >= self.resource_policy.max_resident_models
                    });
                if over_count {
                    let Some(candidate) = self.eviction_candidate(&request.model_id) else {
                        return Err(RuntimeError::ResourceAdmission {
                            retryable: true,
                            message:
                                "resident-model limit reached and no idle model is reclaimable"
                                    .to_owned(),
                        });
                    };
                    RuntimeService::model_unload(self, &candidate)?;
                    attempts += 1;
                    continue;
                }
                match RuntimeService::model_load(self, &request.model_id) {
                    Ok(()) => {
                        self.touch_model(&request.model_id);
                        continue;
                    }
                    Err(
                        error @ RuntimeError::ResourceAdmission {
                            retryable: true, ..
                        },
                    ) => rejection = Some(error),
                    Err(error) => return Err(error),
                }
            }
            let rejection = rejection.ok_or_else(|| {
                RuntimeError::ModelLifecycle(
                    "recovery has no failed admission to act on".to_owned(),
                )
            })?;
            let released_context =
                self.reclaim_under_pressure(&request.model_id, pressure_reclaimed, &rejection)?;
            pressure_reclaimed = true;
            attempts += usize::from(!released_context);
        }
    }

    fn start_next_queued(&self) {
        let Ok(_admission) = self.generation_admission.lock() else {
            return;
        };
        self.drain_generation_queue();
    }

    // The admission lock covers the transition from pending to active so a
    // new arrival cannot jump the queue or miss request-specific cancellation.
    fn drain_generation_queue(&self) {
        if !self
            .generation_memory
            .lock()
            .is_ok_and(|memory| memory.active.is_none())
        {
            return;
        }
        loop {
            let pending = self
                .pending_generations
                .lock()
                .ok()
                .and_then(|mut queue| queue.pop_front());
            let Some(pending) = pending else { return };
            if pending.cancellation.load(Ordering::SeqCst) {
                pending.cancel();
                continue;
            }
            let waited = pending.enqueued_at.elapsed();
            if waited > self.resource_policy.admission_timeout {
                let _ = pending.sender.send(GenerationMessage::Failed(
                    RuntimeError::ResourceAdmission {
                        message: "generation admission deadline exceeded while queued".to_owned(),
                        retryable: true,
                    },
                ));
                continue;
            }
            self.bus.publish(&RuntimeEvent::WarningRaised(format!(
                "starting queued generation {} after {} ms",
                pending.request.request_id,
                waited.as_millis()
            )));
            match self.start_generation(
                pending.request,
                pending.sender.clone(),
                &pending.cancellation,
            ) {
                Ok(()) => return,
                Err(error) => {
                    let _ = pending.sender.send(GenerationMessage::Failed(error));
                }
            }
        }
    }

    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::too_many_lines)]
    fn start_generation(
        &self,
        request: GenerationRequest,
        sender: mpsc::Sender<GenerationMessage>,
        cancellation: &Arc<AtomicBool>,
    ) -> Result<(), RuntimeError> {
        self.prepare_generation_residency(&request.model_id)?;
        self.recover_for_generation(&request)?;
        let residency = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        let context_bytes = self.admit_generation(&request)?;
        let generation_id = format!(
            "talvik-gen-{}-{}",
            std::process::id(),
            GENERATION_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let mut active_generation = self
            .generation_memory
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("generation unavailable".to_owned()))?;
        if active_generation.active.is_some() {
            return Err(RuntimeError::ModelLifecycle(
                "generation capacity exhausted: one active generation is supported".to_owned(),
            ));
        }
        active_generation.active = Some(ActiveGeneration {
            request_id: request.request_id.clone(),
            generation_id: generation_id.clone(),
            model_id: request.model_id.clone(),
            cancellation: cancellation.clone(),
            context_bytes,
        });
        drop(active_generation);
        drop(residency);
        let cancel_for_worker = cancellation.clone();
        let bus = self.bus.clone();
        let backends = self.backends.clone();
        let runtime = self.clone();
        let generation_id_for_worker = generation_id.clone();
        let worker = thread::Builder::new()
            .name("talvik-generation".to_owned())
            .spawn(move || {
                let started = Instant::now();
                bus.publish(&RuntimeEvent::GenerationStarted(request.request_id.clone()));
                let backend_request = crate::backends::GenerationRequest {
                    request_id: request.request_id.clone(),
                    model_id: request.model_id.clone(),
                    input: request.prompt.clone(),
                    content: request.content.clone(),
                    options: request.options.clone(),
                    structured_output: request.structured_output.clone(),
                };
                let mut generated = String::new();
                let mut generated_tokens = 0_u64;
                let mut first = true;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    backends.generate_streaming(
                        &backend_request,
                        &mut |token| {
                            if cancel_for_worker.load(Ordering::SeqCst) {
                                return false;
                            }
                            if first {
                                bus.publish(&RuntimeEvent::FirstToken(request.request_id.clone()));
                                first = false;
                            }
                            generated.push_str(token);
                            generated_tokens += 1;
                            if sender
                                .send(GenerationMessage::Token(token.to_owned()))
                                .is_err()
                            {
                                cancel_for_worker.store(true, Ordering::SeqCst);
                                return false;
                            }
                            bus.publish(&RuntimeEvent::TokenGenerated(request.request_id.clone()));
                            true
                        },
                        &cancel_for_worker,
                    )
                }));
                let Ok(result) = result else {
                    let reset = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        backends.reset_context(&request.model_id)
                    }))
                    .is_ok_and(|reset| reset.is_ok());
                    runtime.finish_generation(&cancel_for_worker, !reset);
                    let message =
                        "generation worker unwound before completing the request".to_owned();
                    let _ = sender.send(GenerationMessage::Failed(RuntimeError::NativeBackend(
                        message.clone(),
                    )));
                    bus.publish(&RuntimeEvent::GenerationFailed(message));
                    runtime.start_next_queued();
                    return;
                };
                if cancel_for_worker.load(Ordering::SeqCst)
                    || result
                        .as_ref()
                        .is_err_and(|error| error.to_string().contains("cancelled"))
                {
                    let latency_ms = started.elapsed().as_millis();
                    let statistics = GenerationStatistics {
                        generated_tokens,
                        tokens_per_second: if latency_ms == 0 {
                            generated_tokens as f64
                        } else {
                            generated_tokens as f64 / (latency_ms as f64 / 1000.0)
                        },
                        latency_ms,
                        inference_time_ms: latency_ms,
                        metrics_known: true,
                        ..GenerationStatistics::default()
                    };
                    runtime.finish_generation(&cancel_for_worker, true);
                    let _ = sender.send(GenerationMessage::Cancelled(GenerationResult {
                        request_id: request.request_id.clone(),
                        generation_id: generation_id_for_worker.clone(),
                        text: generated,
                        statistics,
                    }));
                    bus.publish(&RuntimeEvent::GenerationCancelled(
                        request.request_id.clone(),
                    ));
                    runtime.start_next_queued();
                    return;
                }
                let statistics = match result {
                    Ok(statistics) => statistics,
                    Err(error) => {
                        let message = error.to_string();
                        runtime.finish_generation(&cancel_for_worker, true);
                        let _ = sender.send(GenerationMessage::Failed(error));
                        bus.publish(&RuntimeEvent::GenerationFailed(message));
                        runtime.start_next_queued();
                        return;
                    }
                };
                let latency_ms = started.elapsed().as_millis();
                let statistics = GenerationStatistics {
                    prompt_tokens: statistics.prompt_tokens,
                    generated_tokens: statistics.generated_tokens,
                    tokens_per_second: statistics.tokens_per_second,
                    latency_ms,
                    inference_time_ms: statistics.inference_time_ms,
                    backend_inference_time_ms: statistics.backend_inference_time_ms,
                    time_to_first_token_ms: statistics.time_to_first_token_ms,
                    prompt_evaluation_time_ms: statistics.prompt_evaluation_time_ms,
                    generation_time_ms: statistics.generation_time_ms,
                    context_tokens: statistics.context_tokens,
                    metrics_known: statistics.metrics_known,
                    termination: statistics.termination,
                    cache_hit: statistics.cache_hit,
                    reused_prompt_tokens: statistics.reused_prompt_tokens,
                    execution: statistics.execution,
                };
                let result = GenerationResult {
                    request_id: request.request_id.clone(),
                    generation_id: generation_id_for_worker,
                    text: generated,
                    statistics,
                };
                runtime.finish_generation(&cancel_for_worker, true);
                let _ = sender.send(GenerationMessage::Completed(result));
                bus.publish(&RuntimeEvent::GenerationCompleted(request.request_id));
                runtime.start_next_queued();
            });
        if let Err(error) = worker {
            if let Ok(mut memory) = self.generation_memory.lock() {
                memory.take_active(cancellation);
            }
            return Err(RuntimeError::ModelLifecycle(format!(
                "could not start generation worker: {error}"
            )));
        }
        Ok(())
    }

    fn prepare_generation_residency(&self, target: &str) -> Result<(), RuntimeError> {
        let _residency = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        self.reconcile_worker_losses();
        if self.worker_host_reserve_bytes == 0 {
            return Ok(());
        }
        // Direct llama.cpp already drops other models' idle contexts on
        // generation. Independent children need the equivalent reset here.
        let others: Vec<_> = self
            .generation_memory
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("generation unavailable".to_owned()))?
            .retained_contexts
            .keys()
            .filter(|id| id.as_str() != target)
            .cloned()
            .collect();
        for id in others {
            if let Err(error) = self.backends.reset_context(&id) {
                self.reconcile_worker_losses();
                if self
                    .loaded
                    .lock()
                    .is_ok_and(|loaded| loaded.contains_key(&id))
                {
                    return Err(error);
                }
            }
            self.forget_context(&id);
        }
        Ok(())
    }

    fn cancel_active_request(&self, request_id: &str) -> bool {
        self.generation_memory.lock().is_ok_and(|memory| {
            memory.active.as_ref().is_some_and(|active| {
                if active.request_id != request_id {
                    return false;
                }
                active.cancellation.store(true, Ordering::SeqCst);
                true
            })
        })
    }
}

impl RuntimeApi for MarinaRuntime {
    fn status(&self) -> RuntimeStatus {
        RuntimeStatus {
            state: LifecycleState::Ready,
            version: "0.1",
        }
    }
}

const SAFETY_MARGIN_BYTES: u64 = 512 * 1_048_576;
const VRAM_RESERVE_BYTES: u64 = 512 * 1_048_576;
const KV_BYTES_PER_CONTEXT_TOKEN: u64 = 16 * 1024;
const DEFAULT_CONTEXT_SIZE: u32 = 4_096;

fn model_may_use_dedicated_vram(model: &LoadedModel, hardware: &HardwareSnapshot) -> bool {
    let Some(placement) = &model.placement else {
        return model.gpu_memory_bytes.is_some();
    };
    if placement.selected_backend == oid_model_runner::ExecutionBackend::Cpu
        || placement.gpu_layers_requested == 0
    {
        return false;
    }
    let mut matches = hardware
        .accelerator_devices
        .iter()
        .filter(|device| {
            device.backend == placement.selected_backend
                && placement.selected_device.as_deref() == Some(&device.name)
        })
        .peekable();
    matches.peek().is_none() || matches.any(|device| device.shared_memory != Some(true))
}

#[derive(Default)]
struct DeviceReservation {
    models: usize,
    weight_bound: u64,
    context_bound: u64,
    unknown_weights: usize,
}

impl DeviceReservation {
    fn record(&mut self, model: &LoadedModel, memory: &GenerationMemory) {
        let bytes = model.gpu_memory_bytes.unwrap_or(model.memory_bytes);
        self.models += 1;
        self.weight_bound = self.weight_bound.saturating_add(bytes);
        self.context_bound = self
            .context_bound
            .saturating_add(memory.model_context_bound(&model.model_id));
        self.unknown_weights += usize::from(bytes == 0);
    }
    fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "resident_models": self.models,
            "weight_bound_bytes": self.weight_bound,
            "context_bound_bytes": self.context_bound,
            "unknown_weight_models": self.unknown_weights,
        })
    }
}

fn device_reservations<'a>(
    hardware: &HardwareSnapshot,
    models: impl Iterator<Item = &'a LoadedModel>,
    memory: &GenerationMemory,
) -> (BTreeMap<usize, DeviceReservation>, DeviceReservation) {
    let devices = &hardware.accelerator_devices;
    let mut reservations = BTreeMap::<usize, DeviceReservation>::new();
    let mut unattributed = DeviceReservation::default();
    for model in models.filter(|model| model_may_use_dedicated_vram(model, hardware)) {
        let unique_dedicated = model.placement.as_ref().and_then(|placement| {
            let mut matching = devices.iter().enumerate().filter(|(_, device)| {
                device.compiled
                    && device.available
                    && device.backend == placement.selected_backend
                    && placement.selected_device.as_deref() == Some(device.name.as_str())
            });
            let (index, device) = matching.next()?;
            (device.shared_memory == Some(false) && matching.next().is_none()).then_some(index)
        });
        if let Some(index) = unique_dedicated {
            reservations.entry(index).or_default().record(model, memory);
        } else {
            unattributed.record(model, memory);
        }
    }
    (reservations, unattributed)
}

fn device_reservation_inventory<'a>(
    hardware: &HardwareSnapshot,
    models: impl Iterator<Item = &'a LoadedModel>,
    memory: &GenerationMemory,
) -> serde_json::Value {
    use oid_model_runner::ExecutionBackend;
    use serde_json::json;

    let (reservations, unattributed) = device_reservations(hardware, models, memory);
    let devices = &hardware.accelerator_devices;
    let pools: Vec<_> = devices
        .iter()
        .enumerate()
        .filter(|(_, device)| device.backend != ExecutionBackend::Cpu)
        .map(|(index, device)| {
            let reservation = (device.compiled
                && device.available
                && device.shared_memory == Some(false)
                && devices
                    .iter()
                    .filter(|other| {
                        other.compiled
                            && other.available
                            && other.backend == device.backend
                            && other.name == device.name
                    })
                    .count()
                    == 1)
                .then(|| {
                    reservations.get(&index).map_or_else(
                        || DeviceReservation::default().report(),
                        DeviceReservation::report,
                    )
                });
            json!({
                "index": index,
                "backend": device.backend.as_str(),
                "device": device.name,
                "shared_memory": device.shared_memory,
                "available_bytes": device.free_memory_bytes,
                "total_bytes": device.total_memory_bytes,
                "reservation": reservation,
            })
        })
        .collect();
    json!({"devices": pools, "unattributed_dedicated_reservation": unattributed.report()})
}

#[cfg(test)]
fn admit_memory(
    available: Option<u64>,
    model_bytes: u64,
    context_size: u32,
    policy: &ResourcePolicy,
) -> Result<(), RuntimeError> {
    admit_memory_with_resident(available, 0, model_bytes, context_size, policy)
}

fn artifact_kv_rate(model: &ModelMetadata) -> Option<u64> {
    crate::models::estimate_artifact_kv_bytes_per_token(std::path::Path::new(&model.location))
        .ok()
        .flatten()
}

// Keep the previous allowance as a floor for scratch/padding uncertainty.
// Supported metadata can increase this reservation; unknown layouts retain it.
fn context_reservation(context_size: u32, kv_rate: Option<u64>) -> Result<u64, RuntimeError> {
    let rate = kv_rate
        .unwrap_or(KV_BYTES_PER_CONTEXT_TOKEN)
        .max(KV_BYTES_PER_CONTEXT_TOKEN);
    // Native attention cache rounds small contexts to 256-token units.
    let padded_tokens = u64::from(context_size).div_ceil(256) * 256;
    padded_tokens
        .checked_mul(rate)
        .ok_or_else(|| RuntimeError::ModelLifecycle("context memory estimate overflow".to_owned()))
}

#[cfg(test)]
fn admit_memory_with_resident(
    available: Option<u64>,
    resident_bytes: u64,
    incremental_model_bytes: u64,
    context_size: u32,
    policy: &ResourcePolicy,
) -> Result<(), RuntimeError> {
    admit_memory_with_kv(
        available,
        resident_bytes,
        incremental_model_bytes,
        context_size,
        None,
        policy,
    )
}

#[cfg(test)]
fn admit_memory_with_kv(
    available: Option<u64>,
    resident_bytes: u64,
    incremental_model_bytes: u64,
    context_size: u32,
    kv_rate: Option<u64>,
    policy: &ResourcePolicy,
) -> Result<(), RuntimeError> {
    let context_bytes = context_reservation(context_size, kv_rate)?;
    let incremental = incremental_model_bytes.saturating_add(context_bytes);
    check_host_limits(available, resident_bytes, incremental, incremental, policy)
}

fn check_host_limits(
    available: Option<u64>,
    resident_bytes: u64,
    additional_physical_bytes: u64,
    additional_budget_bytes: u64,
    policy: &ResourcePolicy,
) -> Result<(), RuntimeError> {
    let available = available.ok_or_else(|| {
        RuntimeError::ModelLifecycle(
            "memory admission unavailable: available system memory is unknown".to_owned(),
        )
    })?;
    let headroom = policy
        .safety_margin_bytes
        .saturating_add(policy.runtime_overhead_bytes);
    let incremental_required = additional_physical_bytes.saturating_add(headroom);
    let budget_required = resident_bytes
        .saturating_add(additional_budget_bytes)
        .saturating_add(headroom);
    if available < incremental_required {
        return Err(RuntimeError::ResourceAdmission {
            retryable: true,
            message: format!(
                "memory admission rejected: available={available} required={incremental_required} resident={resident_bytes}"
            ),
        });
    }
    if let Some(budget) = policy.memory_budget_bytes {
        if budget < budget_required {
            return Err(RuntimeError::ResourceAdmission {
                retryable: true,
                message: format!(
                    "memory budget rejected: budget={budget} required={budget_required} resident={resident_bytes}"
                ),
            });
        }
    }
    Ok(())
}

fn peak_model_footprint(weights: u64, percent: u64) -> u64 {
    u64::try_from((u128::from(weights) * u128::from(percent)).div_ceil(100)).unwrap_or(u64::MAX)
}

fn configured_placement() -> Result<oid_model_runner::PlacementRequest, RuntimeError> {
    crate::config::placement_config()
        .map(Into::into)
        .map_err(|error| {
            RuntimeError::ModelLifecycle(format!("invalid placement configuration: {error}"))
        })
}

fn cpu_fallback_placement() -> oid_model_runner::PlacementRequest {
    oid_model_runner::PlacementRequest {
        policy: oid_model_runner::PlacementPolicy::CpuOnly,
        backend: oid_model_runner::ExecutionBackend::Cpu,
        gpu_layers: Some(0),
    }
}

struct PlacementEvaluation<'a> {
    hardware: &'a HardwareSnapshot,
    accounting: crate::api::ResourceAccounting,
    policy: &'a ResourcePolicy,
    model_bytes: u64,
    context_bytes: u64,
}

impl MarinaRuntime {
    fn layer_split_preview(
        &self,
        evaluation: &PlacementEvaluation<'_>,
        configured: &oid_model_runner::PlacementRequest,
        footprint: Option<&crate::gguf::LayerFootprint>,
        facts: &crate::gguf::DiscoveryFacts,
    ) -> Result<Option<serde_json::Value>, &'static str> {
        use oid_model_runner::ExecutionBackend;

        // Preserve operator-pinned layer counts and the existing portable route.
        if configured.gpu_layers.is_some() {
            return Ok(None);
        }
        let hardware = evaluation.hardware;
        let Ok(backend) = oid_llama_cpp_adapter::LlamaCppModelRunner::planned_backend(
            configured,
            &hardware.accelerator_devices,
        ) else {
            return Ok(None);
        };
        if backend == ExecutionBackend::Cpu
            || unique_gpu_routes(&hardware.accelerator_devices, backend)
                .take(2)
                .count()
                < 2
        {
            return Ok(None);
        }
        // The pinned Qwen3 implementation uses uniform full-attention KV.
        // Require explicit block and KV metadata from the validated artifact.
        let footprint = footprint
            .filter(|footprint| {
                facts.architecture.as_deref() == Some("qwen3")
                    && facts
                        .context
                        .is_some_and(|limit| limit >= u64::from(DEFAULT_CONTEXT_SIZE))
                    && !footprint.ordered_layers.is_empty()
            })
            .ok_or(
                "layer split requires validated dense Qwen3 weights and full-attention KV evidence",
            )?;
        evaluation
            .host_load_check()
            .map_err(|_| "host preflight rejected the split candidate")?;
        if evaluation.accounting.active_load_bytes > 0 {
            return Err("a model load reservation is active; refresh placement after it finishes");
        }
        let memory = self
            .generation_memory
            .lock()
            .map_err(|_| "context reservations unavailable")?;
        let loaded = self
            .loaded
            .lock()
            .map_err(|_| "resident reservations unavailable")?;
        let (reservations, unattributed) = device_reservations(hardware, loaded.values(), &memory);
        drop(loaded);
        drop(memory);
        if unattributed.models > 0
            || reservations
                .values()
                .any(|reserved| reserved.unknown_weights > 0)
        {
            return Err("dedicated resident reservations cannot be safely attributed");
        }
        let mut devices = Vec::new();
        for device in unique_gpu_routes(&hardware.accelerator_devices, backend) {
            let (Some(false), Some(available), Some(total)) = (
                device.shared_memory,
                device.free_memory_bytes,
                device.total_memory_bytes,
            ) else {
                continue;
            };
            // The route iterates borrowed entries in the same hardware snapshot.
            let index = hardware
                .accelerator_devices
                .iter()
                .position(|entry| std::ptr::eq(entry, device))
                .ok_or("device identity changed during preview")?;
            let resident_bound = reservations.get(&index).map_or(0, |reserved| {
                reserved.weight_bound.saturating_add(reserved.context_bound)
            });
            devices.push(crate::layer_split::DeviceBudget {
                name: &device.name,
                available_bytes: available,
                total_bytes: total,
                resident_bound,
            });
        }
        let input = evaluation.split_input(footprint)?;
        let mut preview = crate::layer_split::preview(&input, &devices)?;
        preview["backend"] = serde_json::json!(backend.as_str());
        preview["context_tokens"] = serde_json::json!(DEFAULT_CONTEXT_SIZE);
        preview["physical_batch_tokens"] = serde_json::json!(
            oid_model_runner::execution_config::current_execution_settings()
                .prompt_batch(DEFAULT_CONTEXT_SIZE)
        );
        Ok(Some(preview))
    }
}

impl PlacementEvaluation<'_> {
    fn split_input<'a>(
        &self,
        footprint: &'a crate::gguf::LayerFootprint,
    ) -> Result<crate::layer_split::SplitInput<'a>, &'static str> {
        let resident = self
            .accounting
            .dedicated_vram_weight_bound_bytes
            .saturating_add(self.accounting.dedicated_vram_context_bound_bytes);
        Ok(crate::layer_split::SplitInput {
            layer_weights: &footprint.ordered_layers,
            output_weight_bound: footprint
                .other_bytes
                .checked_add(self.model_bytes.saturating_sub(footprint.tensor_bytes))
                .ok_or("non-layer weight bound overflow")?,
            kv_per_layer: self
                .context_bytes
                .div_ceil(footprint.ordered_layers.len() as u64),
            peak_percent: self.policy.load_peak_percent,
            reserve: self.policy.vram_reserve_bytes,
            runtime_overhead: self.policy.runtime_overhead_bytes,
            aggregate_headroom: self
                .policy
                .gpu_memory_budget_bytes
                .map_or(u64::MAX, |budget| budget.saturating_sub(resident)),
        })
    }

    fn executable(
        &self,
        configured: &oid_model_runner::PlacementRequest,
        footprint: Option<&crate::gguf::LayerFootprint>,
        require_native_cpu: bool,
    ) -> Result<crate::api::ExecutionConfiguration, RuntimeError> {
        self.host_load_check()?;
        let partial = footprint.map(|footprint| PartialOffload {
            footprint,
            host_weights: self.model_bytes,
            context_bytes: self.context_bytes,
            resident_gpu_context_bytes: self.accounting.dedicated_vram_context_bound_bytes,
        });
        let whole = self.gpu_weight_envelope(footprint.is_some());
        admit_load_placement(
            configured,
            self.hardware,
            self.accounting.dedicated_vram_weight_bound_bytes,
            whole,
            self.policy,
            require_native_cpu,
            partial.as_ref(),
        )
    }

    fn dedicated_load_minimum(
        &self,
        plan: &crate::api::ExecutionConfiguration,
        has_layer_footprint: bool,
    ) -> Option<u64> {
        use oid_model_runner::ExecutionBackend;

        if plan.selected.backend == ExecutionBackend::Cpu {
            return None;
        }
        let device = unique_gpu_routes(&self.hardware.accelerator_devices, plan.selected.backend)
            .find(|device| plan.device.as_deref() == Some(device.name.as_str()))?;
        if device.shared_memory != Some(false) {
            return None;
        }
        Some(plan.automatic_offload.map_or_else(
            || gpu_required_headroom(self.gpu_weight_envelope(has_layer_footprint), self.policy),
            |estimate| estimate.required_free_vram_bytes,
        ))
    }

    fn resident_host_bound(&self) -> u64 {
        self.accounting
            .resident_weight_bytes
            .saturating_add(self.accounting.resident_worker_host_reserve_bytes)
            .saturating_add(self.accounting.retained_context_bytes)
            .saturating_add(self.accounting.active_context_bytes)
            .saturating_add(self.accounting.active_load_bytes)
    }

    fn host_in_flight(&self) -> u64 {
        self.accounting
            .active_load_bytes
            .saturating_add(self.accounting.active_context_bytes)
    }

    fn cpu_context_budget(&self, kv_rate: Option<u64>, declared: Option<u32>) -> Option<u32> {
        let rate = kv_rate?.max(KV_BYTES_PER_CONTEXT_TOKEN);
        let declared = declared?;
        let available = self
            .hardware
            .admission_available_bytes()?
            .saturating_sub(self.host_in_flight());
        let budget = self.policy.memory_budget_bytes.map_or(u64::MAX, |ceiling| {
            ceiling.saturating_sub(self.resident_host_bound())
        });
        let remaining = available
            .min(budget)
            .saturating_sub(peak_model_footprint(
                self.model_bytes,
                self.policy.load_peak_percent,
            ))
            .saturating_sub(self.policy.safety_margin_bytes)
            .saturating_sub(self.policy.runtime_overhead_bytes);
        // Match native context padding in the reservation. Round down to a
        // whole allocation unit before clamping to the declared token limit.
        let tokens = (remaining / rate / 256) * 256;
        Some(u32::try_from(tokens.min(u64::from(declared))).unwrap_or(declared))
    }

    fn gpu_weight_envelope(&self, has_layer_footprint: bool) -> u64 {
        if self.policy.adaptive_placement || has_layer_footprint {
            // Without per-layer placement evidence, reserve a full context and
            // overhead estimate on the potential device as well as on the host.
            // These are alternative bounds, not a combined allocation.
            self.model_bytes
                .saturating_add(self.context_bytes)
                .saturating_add(self.accounting.dedicated_vram_context_bound_bytes)
                .saturating_add(self.policy.runtime_overhead_bytes)
        } else {
            self.model_bytes
        }
    }

    fn host_load_check(&self) -> Result<(), RuntimeError> {
        let reservation = peak_model_footprint(self.model_bytes, self.policy.load_peak_percent)
            .saturating_add(self.context_bytes)
            .saturating_add(self.accounting.worker_host_reserve_per_model_bytes);
        check_host_limits(
            self.hardware.admission_available_bytes(),
            self.resident_host_bound(),
            reservation.saturating_add(self.host_in_flight()),
            reservation,
            self.policy,
        )
    }

    fn candidate(
        &self,
        mode: &'static str,
        request: &oid_model_runner::PlacementRequest,
        require_accelerator: bool,
    ) -> crate::api::PlacementCandidate {
        use oid_model_runner::ExecutionBackend;
        let selected = oid_llama_cpp_adapter::LlamaCppModelRunner::planned_backend(
            request,
            &self.hardware.accelerator_devices,
        )
        .map(|backend| {
            if request.gpu_layers == Some(0) {
                ExecutionBackend::Cpu
            } else {
                backend
            }
        });
        let mut candidate = crate::api::PlacementCandidate {
            mode,
            backend: selected.as_ref().ok().copied(),
            gpu_layers: request.gpu_layers,
            admissible: Some(false),
            reason: String::new(),
        };
        let backend = match selected {
            Ok(ExecutionBackend::Cpu) if require_accelerator => {
                "policy and device inventory do not select an accelerator"
                    .clone_into(&mut candidate.reason);
                return candidate;
            }
            Ok(backend) => backend,
            Err(error) => {
                candidate.reason = error.to_string();
                return candidate;
            }
        };
        if let Err(error) = self.host_load_check() {
            candidate.admissible = self.hardware.admission_available_bytes().map(|_| false);
            candidate.reason = error.to_string();
            return candidate;
        }
        let unknown = request.gpu_layers != Some(0)
            && self
                .hardware
                .accelerator_devices
                .iter()
                .find(|device| {
                    device.available
                        && device.backend == backend
                        && backend != ExecutionBackend::Cpu
                })
                .is_some_and(|device| match device.shared_memory {
                    Some(false) => device.free_memory_bytes.is_none(),
                    Some(true) => false,
                    None => true,
                });
        match admit_gpu_placement(
            request,
            self.hardware,
            self.accounting.dedicated_vram_weight_bound_bytes,
            self.gpu_weight_envelope(false),
            self.policy,
        ) {
            Ok(Some(device)) if device.shared_memory.is_none() => {
                candidate.admissible = None;
                "GPU memory attribution is unknown; the configured policy permits a load"
                    .clone_into(&mut candidate.reason);
            }
            Ok(_) => {
                candidate.admissible = Some(true);
                "passes conservative admission estimates; actual allocation is unqualified"
                    .clone_into(&mut candidate.reason);
            }
            Err(error) => {
                candidate.admissible = (!unknown).then_some(false);
                candidate.reason = error.to_string();
            }
        }
        candidate
    }

    fn recommend(
        &self,
        configured: &oid_model_runner::PlacementRequest,
        layers: Option<u32>,
    ) -> crate::api::PlacementRecommendation {
        use crate::api::PlacementCandidate;
        use oid_model_runner::PlacementPolicy;
        let blocked = |mode, admissible, reason: &str| PlacementCandidate {
            mode,
            backend: None,
            gpu_layers: None,
            admissible,
            reason: reason.to_owned(),
        };
        let configured_result = self.candidate("configured", configured, false);
        let cpu = if configured.policy == PlacementPolicy::GpuRequired {
            blocked(
                "cpu",
                Some(false),
                "GPU-required policy forbids CPU fallback",
            )
        } else {
            self.candidate("cpu", &cpu_fallback_placement(), false)
        };
        let maximum_gpu = if configured.gpu_layers.is_some() {
            blocked(
                "gpu_max",
                Some(false),
                "explicit GPU layer limit is preserved",
            )
        } else {
            self.candidate("gpu_max", configured, true)
        };
        let hybrid = match layers {
            Some(total) if total > 1 && configured.gpu_layers != Some(0) => {
                let limit = configured.gpu_layers.unwrap_or(total / 2).min(total - 1);
                self.candidate(
                    "hybrid",
                    &oid_model_runner::PlacementRequest {
                        gpu_layers: Some(limit),
                        ..configured.clone()
                    },
                    true,
                )
            }
            None => blocked("hybrid", None, "artifact layer count is unknown"),
            Some(_) => blocked(
                "hybrid",
                Some(false),
                "no permitted partial GPU layer range",
            ),
        };
        let recommended = if configured_result.admissible == Some(true) {
            Some("configured")
        } else if cpu.admissible == Some(true) {
            Some("cpu")
        } else {
            None
        };
        crate::api::PlacementRecommendation {
            candidates: vec![configured_result, cpu, maximum_gpu, hybrid],
            recommended,
            adaptive_fallback_enabled: self.policy.adaptive_placement,
            model: None,
            execution: None,
            execution_rejection: None,
        }
    }
}

fn validate_automatic_context(
    requested_bytes: u64,
    reserved_bytes: Option<u64>,
) -> Result<(), RuntimeError> {
    if let Some(reserved) = reserved_bytes.filter(|reserved| requested_bytes > *reserved) {
        return Err(RuntimeError::ResourceAdmission {
            retryable: false,
            message: format!("requested context needs {requested_bytes} bytes but automatic GPU placement reserved {reserved}; reload with a suitable explicit placement to keep the requested context"),
        });
    }
    Ok(())
}

struct PartialOffload<'a> {
    footprint: &'a crate::gguf::LayerFootprint,
    host_weights: u64,
    context_bytes: u64,
    resident_gpu_context_bytes: u64,
}

impl PartialOffload<'_> {
    fn with_context(&self, weights: u64, policy: &ResourcePolicy) -> u64 {
        weights
            .saturating_add(self.context_bytes)
            .saturating_add(self.resident_gpu_context_bytes)
            .saturating_add(policy.runtime_overhead_bytes)
    }

    fn estimate(
        &self,
        device: &oid_model_runner::DeviceCapability,
        resident_gpu_bytes: u64,
        policy: &ResourcePolicy,
    ) -> Option<(u32, crate::api::AutomaticOffload)> {
        if device.shared_memory != Some(false) {
            return None;
        }
        let available = device.free_memory_bytes?;
        let budget = policy
            .gpu_memory_budget_bytes
            .map_or(u64::MAX, |budget| budget.saturating_sub(resident_gpu_bytes));
        let headroom = available.min(budget);
        let other = self.footprint.other_bytes.saturating_add(
            self.host_weights
                .saturating_sub(self.footprint.tensor_bytes),
        );
        let required = |layer_bytes: u64| {
            let gpu_weights = other.saturating_add(layer_bytes);
            let request = self.with_context(gpu_weights, policy);
            gpu_required_headroom(request, policy)
        };
        // Count the largest possible selected groups and one additional group
        // for output-slot/layer accounting differences. Never estimate a saving
        // from a proportional split or extrapolate unknown data.
        let candidates = self.footprint.largest_layers.get(1..)?;
        let layers = candidates.partition_point(|bytes| required(*bytes) <= headroom);
        let layer_bytes = *candidates.get(layers.checked_sub(1)?)?;
        Some((
            u32::try_from(layers).ok()?,
            crate::api::AutomaticOffload {
                tensor_payload_bytes: self.footprint.tensor_bytes,
                gpu_weight_bound_bytes: other.saturating_add(layer_bytes),
                host_weight_bound_bytes: self.host_weights,
                context_reservation_bytes: self.context_bytes,
                required_free_vram_bytes: required(layer_bytes),
            },
        ))
    }
}

fn automatic_layer_footprint(
    model: &ModelMetadata,
    request: &oid_model_runner::PlacementRequest,
    hardware: &HardwareSnapshot,
) -> Option<crate::gguf::LayerFootprint> {
    use oid_model_runner::{ExecutionBackend, PlacementPolicy};
    if request.gpu_layers.is_some()
        || request.policy == PlacementPolicy::CpuOnly
        || request.backend == ExecutionBackend::Cpu
        || model.vision_projector_location.is_some()
        || !hardware.accelerator_devices.iter().any(|device| {
            device.available
                && device.compiled
                && device.shared_memory == Some(false)
                && (request.backend == ExecutionBackend::Auto || request.backend == device.backend)
        })
    {
        return None;
    }
    crate::gguf::inspect_layer_footprint(std::path::Path::new(&model.location))
        .ok()
        .flatten()
}

fn admit_load_placement(
    configured: &oid_model_runner::PlacementRequest,
    hardware: &HardwareSnapshot,
    resident_gpu_bytes: u64,
    model_bytes: u64,
    policy: &ResourcePolicy,
    require_native_cpu: bool,
    partial: Option<&PartialOffload<'_>>,
) -> Result<crate::api::ExecutionConfiguration, RuntimeError> {
    use oid_model_runner::{ExecutionBackend, PlacementPolicy};
    if configured.policy == PlacementPolicy::GpuRequired
        && (configured.gpu_layers == Some(0) || configured.backend == ExecutionBackend::Cpu)
    {
        return Err(RuntimeError::InvalidRequest(
            "GPU-required placement needs a GPU backend and positive layer allowance".to_owned(),
        ));
    }
    let mut devices = hardware.accelerator_devices.clone();
    let mut decisions = Vec::new();
    let mut rejected_gpu = None;
    let mut automatic_offload = None;
    let (selected, device, fallback_reason) = loop {
        let backend =
            oid_llama_cpp_adapter::LlamaCppModelRunner::planned_backend(configured, &devices);
        if configured.gpu_layers == Some(0) || matches!(backend, Ok(ExecutionBackend::Cpu)) {
            if let Some(error) = rejected_gpu.take() {
                if !policy.adaptive_placement || configured.policy == PlacementPolicy::GpuRequired {
                    return Err(error);
                }
                break (cpu_fallback_placement(), None, Some(error.to_string()));
            }
            break (
                cpu_fallback_placement(),
                None,
                no_usable_accelerator_reason(configured),
            );
        }
        let backend = backend.map_err(|error| {
            rejected_gpu
                .take()
                .unwrap_or_else(|| RuntimeError::ResourceAdmission {
                    retryable: false,
                    message: error.to_string(),
                })
        })?;
        let request = oid_model_runner::PlacementRequest {
            backend,
            gpu_layers: Some(
                configured
                    .gpu_layers
                    .unwrap_or(i32::MAX.unsigned_abs())
                    .min(i32::MAX.unsigned_abs()),
            ),
            ..configured.clone()
        };
        let result = check_gpu_route(&devices, &request, resident_gpu_bytes, model_bytes, policy);
        decisions.push(full_gpu_decision(&request, &result));
        if result.is_err() && configured.gpu_layers.is_none() {
            if let Some((device, candidate, estimate)) =
                partial_gpu_route(partial, &devices, backend, resident_gpu_bytes, policy)
            {
                let request = oid_model_runner::PlacementRequest {
                    gpu_layers: candidate.gpu_layers,
                    ..request
                };
                decisions.push(candidate);
                automatic_offload = Some(estimate);
                break (request, Some(device), None);
            }
        }
        match result {
            Ok(device) => break (request, Some(device.name.clone()), None),
            Err(error) if configured.backend == ExecutionBackend::Auto => {
                rejected_gpu = Some(error);
                devices.retain(|device| device.backend != backend);
            }
            Err(error)
                if policy.adaptive_placement
                    && configured.policy != PlacementPolicy::GpuRequired =>
            {
                break (cpu_fallback_placement(), None, Some(error.to_string()))
            }
            Err(error) => return Err(error),
        }
    };
    if selected.backend == ExecutionBackend::Cpu {
        decisions.push(validate_cpu_route(
            &devices,
            require_native_cpu,
            fallback_reason.as_deref(),
        )?);
    }
    Ok(crate::api::ExecutionConfiguration {
        requested: configured.clone(),
        selected,
        device,
        settings: oid_model_runner::execution_config::current_execution_settings(),
        preflight_context_tokens: DEFAULT_CONTEXT_SIZE,
        host_budget_bytes: policy.memory_budget_bytes,
        vram_budget_bytes: policy.gpu_memory_budget_bytes,
        decisions,
        fallback_reason,
        automatic_offload,
    })
}

fn full_gpu_decision(
    request: &oid_model_runner::PlacementRequest,
    result: &Result<&oid_model_runner::DeviceCapability, RuntimeError>,
) -> crate::api::PlacementCandidate {
    crate::api::PlacementCandidate {
        mode: "gpu",
        backend: Some(request.backend),
        gpu_layers: request.gpu_layers,
        admissible: Some(result.is_ok()),
        reason: match result {
            Ok(device) => format!(
                "registered backend and resource bounds accepted {}",
                device.name
            ),
            Err(error) => error.to_string(),
        },
    }
}

fn no_usable_accelerator_reason(configured: &oid_model_runner::PlacementRequest) -> Option<String> {
    use oid_model_runner::{ExecutionBackend, PlacementPolicy};
    (configured.gpu_layers != Some(0)
        && configured.policy != PlacementPolicy::CpuOnly
        && (configured.policy == PlacementPolicy::GpuPreferred
            || !matches!(
                configured.backend,
                ExecutionBackend::Auto | ExecutionBackend::Cpu
            )))
    .then(|| "no requested accelerator is usable under the configured policy".to_owned())
}

fn partial_gpu_route(
    partial: Option<&PartialOffload<'_>>,
    devices: &[oid_model_runner::DeviceCapability],
    backend: oid_model_runner::ExecutionBackend,
    resident_gpu_bytes: u64,
    policy: &ResourcePolicy,
) -> Option<(
    String,
    crate::api::PlacementCandidate,
    crate::api::AutomaticOffload,
)> {
    let partial = partial?;
    let (device, (layers, estimate)) = unique_gpu_routes(devices, backend).find_map(|device| {
        partial
            .estimate(device, resident_gpu_bytes, policy)
            .map(|estimate| (device, estimate))
    })?;
    let candidate = crate::api::PlacementCandidate {
        mode: "gpu_auto_partial",
        backend: Some(backend),
        gpu_layers: Some(layers),
        admissible: Some(true),
        reason: format!(
            "validated tensor-group envelope fits dedicated memory on {}",
            device.name
        ),
    };
    Some((device.name.clone(), candidate, estimate))
}

fn validate_cpu_route(
    devices: &[oid_model_runner::DeviceCapability],
    require_native_cpu: bool,
    fallback_reason: Option<&str>,
) -> Result<crate::api::PlacementCandidate, RuntimeError> {
    use oid_model_runner::ExecutionBackend;
    if require_native_cpu
        && !devices.iter().any(|device| {
            device.backend == ExecutionBackend::Cpu && device.compiled && device.available
        })
    {
        return Err(RuntimeError::ResourceAdmission {
            retryable: false,
            message: "no usable portable CPU backend is registered; check the native library build"
                .to_owned(),
        });
    }
    Ok(crate::api::PlacementCandidate {
        mode: "cpu",
        backend: Some(ExecutionBackend::Cpu),
        gpu_layers: Some(0),
        admissible: Some(true),
        reason: fallback_reason
            .unwrap_or("portable CPU selected by policy and available backend evidence")
            .to_owned(),
    })
}

fn admit_gpu_placement<'a>(
    placement: &oid_model_runner::PlacementRequest,
    hardware: &'a HardwareSnapshot,
    resident_gpu_bytes: u64,
    model_bytes: u64,
    policy: &ResourcePolicy,
) -> Result<Option<&'a oid_model_runner::DeviceCapability>, RuntimeError> {
    let backend = oid_llama_cpp_adapter::LlamaCppModelRunner::planned_backend(
        placement,
        &hardware.accelerator_devices,
    )
    .map_err(|error| RuntimeError::ResourceAdmission {
        retryable: false,
        message: error.to_string(),
    })?;
    if backend == oid_model_runner::ExecutionBackend::Cpu || placement.gpu_layers == Some(0) {
        return Ok(None);
    }
    let selected = oid_model_runner::PlacementRequest {
        backend,
        ..placement.clone()
    };
    check_gpu_route(
        &hardware.accelerator_devices,
        &selected,
        resident_gpu_bytes,
        model_bytes,
        policy,
    )
    .map(Some)
}

fn check_gpu_route<'a>(
    devices: &'a [oid_model_runner::DeviceCapability],
    placement: &oid_model_runner::PlacementRequest,
    resident_gpu_bytes: u64,
    model_bytes: u64,
    policy: &ResourcePolicy,
) -> Result<&'a oid_model_runner::DeviceCapability, RuntimeError> {
    let mut first_error = None;
    for device in unique_gpu_routes(devices, placement.backend) {
        match admit_device_memory(
            device,
            placement.policy,
            resident_gpu_bytes,
            model_bytes,
            policy,
        ) {
            Ok(()) => return Ok(device),
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }
    Err(
        first_error.unwrap_or_else(|| RuntimeError::ResourceAdmission {
            retryable: false,
            message: "no uniquely identified usable accelerator; refresh the hardware inventory"
                .to_owned(),
        }),
    )
}

fn unique_gpu_routes(
    devices: &[oid_model_runner::DeviceCapability],
    backend: oid_model_runner::ExecutionBackend,
) -> impl Iterator<Item = &oid_model_runner::DeviceCapability> {
    let usable = move |device: &&oid_model_runner::DeviceCapability| {
        device.backend == backend && device.compiled && device.available
    };
    devices.iter().filter(usable).filter(move |device| {
        !device.name.is_empty()
            && devices
                .iter()
                .filter(usable)
                .filter(|other| other.name == device.name)
                .count()
                == 1
    })
}

fn admit_device_memory(
    device: &oid_model_runner::DeviceCapability,
    placement_policy: oid_model_runner::PlacementPolicy,
    resident_gpu_bytes: u64,
    model_bytes: u64,
    policy: &ResourcePolicy,
) -> Result<(), RuntimeError> {
    match device.shared_memory {
        None if placement_policy == oid_model_runner::PlacementPolicy::GpuRequired
            || policy.gpu_memory_budget_bytes.is_some() =>
        {
            return Err(RuntimeError::ResourceAdmission {
                retryable: false,
                message: format!(
                    "GPU memory admission unavailable: memory pool for {} is unknown",
                    device.name
                ),
            });
        }
        // Host admission accounts for shared memory.
        Some(true) | None => return Ok(()),
        Some(false) => {}
    }
    let peak_model_bytes = peak_model_footprint(model_bytes, policy.load_peak_percent);
    let incremental = gpu_required_headroom(model_bytes, policy);
    let available = device
        .free_memory_bytes
        .ok_or_else(|| RuntimeError::ResourceAdmission {
            retryable: false,
            message: format!(
                "GPU memory admission unavailable for {}: free dedicated VRAM is unknown",
                device.name
            ),
        })?;
    if available < incremental {
        return Err(RuntimeError::ResourceAdmission {
            retryable: true,
            message: format!(
                "GPU memory admission rejected: device={} available={} required={} model_peak={} reserve={}",
                device.name, available, incremental, peak_model_bytes, policy.vram_reserve_bytes
            ),
        });
    }
    if let Some(budget) = policy.gpu_memory_budget_bytes {
        let required = resident_gpu_bytes.saturating_add(incremental);
        if budget < required {
            return Err(RuntimeError::ResourceAdmission {
                retryable: true,
                message: format!(
                    "GPU memory budget rejected: budget={budget} required={required} resident={resident_gpu_bytes}"
                ),
            });
        }
    }
    Ok(())
}

fn gpu_required_headroom(model_bytes: u64, policy: &ResourcePolicy) -> u64 {
    peak_model_footprint(model_bytes, policy.load_peak_percent)
        .saturating_add(policy.vram_reserve_bytes)
}

impl RuntimeService for MarinaRuntime {
    fn status(&self) -> RuntimeStatus {
        <Self as RuntimeApi>::status(self)
    }

    #[allow(clippy::too_many_lines)]
    fn snapshot(&self) -> RuntimeSnapshot {
        self.refresh_worker_residency();

        let last_used = self
            .last_used
            .lock()
            .map(|last_used| last_used.clone())
            .unwrap_or_default();
        let resident_models = self
            .loaded
            .lock()
            .map(|loaded| {
                loaded
                    .values()
                    .map(|model| ResidentModelSnapshot {
                        id: model.model_id.clone(),
                        memory_bytes: Some(model.memory_bytes),
                        host_memory_bytes: model.host_memory_bytes,
                        gpu_memory_bytes: model.gpu_memory_bytes,
                        requested_placement: model
                            .placement
                            .as_ref()
                            .map(|placement| placement.requested_policy.as_str().to_owned()),
                        selected_backend: model
                            .placement
                            .as_ref()
                            .map(|placement| placement.selected_backend.as_str().to_owned()),
                        execution_device: model
                            .placement
                            .as_ref()
                            .and_then(|placement| placement.selected_device.clone()),
                        gpu_layers_requested: model
                            .placement
                            .as_ref()
                            .map(|placement| placement.gpu_layers_requested),
                        gpu_layers_offloaded: model
                            .placement
                            .as_ref()
                            .and_then(|placement| placement.gpu_layers_offloaded),
                        fallback_applied: model
                            .placement
                            .as_ref()
                            .is_some_and(|placement| placement.fallback_applied),
                        fallback_reason: model
                            .placement
                            .as_ref()
                            .and_then(|placement| placement.fallback_reason.clone()),
                        load_duration_ms: model.load_duration_ms,
                        idle_seconds: last_used
                            .get(&model.model_id)
                            .copied()
                            .map_or(0, |used| used.elapsed().as_secs()),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let pending_requests = self
            .pending_generations
            .lock()
            .map_or(0, |pending| pending.len());
        let active_requests = self
            .generation_memory
            .lock()
            .map_or(0, |active| usize::from(active.active.is_some()));
        RuntimeSnapshot {
            health: "Healthy",
            backend: self
                .backends
                .active_backend()
                .unwrap_or_else(|| "None".to_owned()),
            models: self.models.list().len(),
            memory: self.loaded.lock().ok().map_or_else(
                || "--".to_owned(),
                |loaded| {
                    let bytes: u64 = loaded.values().map(|model| model.memory_bytes).sum();
                    if loaded.is_empty() {
                        "--".to_owned()
                    } else {
                        format!("{} MB", bytes / 1_048_576)
                    }
                },
            ),
            loaded_model: self
                .loaded
                .lock()
                .ok()
                .and_then(|loaded| loaded.keys().next().cloned()),
            loaded_models: self
                .loaded
                .lock()
                .map(|loaded| loaded.keys().cloned().collect())
                .unwrap_or_default(),
            resident_models,
            pending_requests,
            active_requests,
            queue_capacity: self.resource_policy.queue_capacity,
            automatic_eviction: self.resource_policy.automatic_eviction,
            idle_retention_seconds: self.resource_policy.idle_retention.as_secs(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
            backend_version: self
                .backends
                .discover()
                .into_iter()
                .find(|backend| backend.active)
                .and_then(|backend| backend.descriptor.library_version),
            model_memory_bytes: self.loaded.lock().ok().and_then(|loaded| {
                (!loaded.is_empty()).then(|| loaded.values().map(|model| model.memory_bytes).sum())
            }),
            generating: self
                .generation_memory
                .lock()
                .is_ok_and(|active| active.active.is_some()),
            current_tokens_per_second: None,
            loaded_context: None,
            inference_threads: Some(crate::config::inference_threads()),
        }
    }

    fn backend_list(&self) -> Vec<BackendSummary> {
        self.backends.discover()
    }

    fn backend_health(&self, id: &str) -> Option<BackendHealth> {
        self.backends.health(id)
    }

    fn model_list(&self) -> Vec<ModelMetadata> {
        self.refresh_worker_residency();
        let resident = self
            .loaded
            .lock()
            .map(|loaded| loaded.keys().cloned().collect::<BTreeSet<_>>())
            .unwrap_or_default();
        self.models
            .list()
            .into_iter()
            .map(|mut model| {
                // Registry status is durable metadata; the resident map is
                // authoritative for whether a native model handle exists.
                // Repair stale Loaded snapshots in read projections without
                // hiding an in-flight Loading/Unloading transition.
                if model.status == ModelStatus::Loaded && !resident.contains(&model.id) {
                    model.status = ModelStatus::Registered;
                } else if model.status == ModelStatus::Registered && resident.contains(&model.id) {
                    model.status = ModelStatus::Loaded;
                }
                model
            })
            .collect()
    }

    fn model_inspect(&self, id: &str) -> Option<ModelMetadata> {
        self.refresh_worker_residency();
        self.models.inspect(id)
    }

    fn model_pull(
        &self,
        source: &str,
        model_id: Option<&str>,
        checksum: Option<&str>,
    ) -> Result<ModelMetadata, RuntimeError> {
        let directory = self
            .config
            .model_directory
            .clone()
            .or_else(|| std::env::var_os("TALVIK_MODEL_DIR").map(std::path::PathBuf::from))
            .or_else(|| std::env::var_os("MARINA_MODEL_DIR").map(std::path::PathBuf::from))
            .unwrap_or_else(|| {
                crate::config::talvik_home_directory().map_or_else(
                    || std::path::PathBuf::from(".marina/models"),
                    |home| home.join("models"),
                )
            });
        let model = ModelAcquirer::acquire(source, &directory, model_id, checksum)?;
        for stale in self.models.list() {
            if stale.id != model.id
                && stale.status == ModelStatus::Registered
                && stale
                    .location
                    .replace('\\', "/")
                    .eq_ignore_ascii_case(&model.location.replace('\\', "/"))
            {
                self.models.remove(&stale.id)?;
            }
        }
        self.models.register(model.clone())?;
        Ok(model)
    }

    #[allow(clippy::too_many_lines)]
    fn model_load(&self, id: &str) -> Result<(), RuntimeError> {
        let _residency_guard = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        self.reconcile_worker_losses();
        if self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .contains_key(id)
        {
            return Ok(());
        }
        let model = self
            .models
            .inspect(id)
            .ok_or_else(|| RuntimeError::ModelNotFound(id.to_owned()))?;
        if self.resource_policy.max_resident_models > 0
            && self
                .loaded
                .lock()
                .is_ok_and(|loaded| loaded.len() >= self.resource_policy.max_resident_models)
        {
            return Err(RuntimeError::ResourceAdmission {
                message: format!(
                    "resident-model limit reached while loading {id}; unload an idle model or use inference recovery"
                ),
                retryable: true,
            });
        }
        let configured = configured_placement()?;
        let hardware = self.hardware.snapshot();
        let kv_rate = artifact_kv_rate(&model);
        let footprint =
            kv_rate.and_then(|_| automatic_layer_footprint(&model, &configured, &hardware));
        // Bounded header analysis can outlive the original pressure snapshot.
        // Re-sample before admission and rebuild the plan against current limits.
        let hardware = if footprint.is_some() {
            self.hardware.snapshot()
        } else {
            hardware
        };
        let estimated_model_bytes = model
            .memory_requirement_mb
            .checked_mul(1_048_576)
            .ok_or_else(|| {
                RuntimeError::ModelLifecycle("model memory estimate overflow".to_owned())
            })?;
        let estimated_model_bytes = footprint
            .as_ref()
            .map_or(estimated_model_bytes, |footprint| {
                estimated_model_bytes.max(footprint.file_bytes)
            });
        let peak_estimated_model_bytes = peak_model_footprint(
            estimated_model_bytes,
            self.resource_policy.load_peak_percent,
        );
        let accounting = self.accounting(&hardware).ok_or_else(|| {
            RuntimeError::ModelLifecycle("resource accounting unavailable".to_owned())
        })?;
        let resident_bytes = accounting
            .resident_weight_bytes
            .saturating_add(accounting.resident_worker_host_reserve_bytes)
            .saturating_add(accounting.retained_context_bytes)
            .saturating_add(accounting.active_context_bytes);
        let context_bytes = context_reservation(DEFAULT_CONTEXT_SIZE, kv_rate)?;
        let evaluation = PlacementEvaluation {
            hardware: &hardware,
            accounting,
            policy: &self.resource_policy,
            model_bytes: estimated_model_bytes,
            context_bytes,
        };
        let native = self.backends.memory_capabilities();
        if native
            .as_ref()
            .is_some_and(|backend| !backend.static_gpu_layer_limit)
        {
            return Err(RuntimeError::NotImplemented(
                "native execution library is unavailable; use a native Talvik build",
            ));
        }
        let execution = evaluation.executable(&configured, footprint.as_ref(), native.is_some())?;
        let minimum_free_vram = native
            .as_ref()
            .and_then(|_| evaluation.dedicated_load_minimum(&execution, footprint.is_some()));
        if execution.automatic_offload.is_some()
            && footprint.as_ref().is_none_or(|footprint| {
                !footprint.still_matches(std::path::Path::new(&model.location))
            })
        {
            return Err(RuntimeError::ModelLifecycle(
                "model artifact changed after layer inspection; retry placement with fresh evidence"
                    .to_owned(),
            ));
        }
        let load_bytes = peak_estimated_model_bytes
            .saturating_add(context_bytes)
            .saturating_add(self.worker_host_reserve_bytes);
        self.bus.publish(&RuntimeEvent::ModelLoading(id.to_owned()));
        self.models.set_status(id, &ModelStatus::Loading)?;
        self.active_load_bytes.store(load_bytes, Ordering::Relaxed);
        let _reservation = LoadReservation(&self.active_load_bytes);
        match self
            .backends
            .load_model_with_execution_guard(&model, &execution, minimum_free_vram)
        {
            Ok(mut loaded) => {
                if let Some(actual) = loaded.placement.as_mut() {
                    actual.requested_policy = configured.policy;
                    actual.requested_backend = configured.backend;
                    if let Some(reason) = execution.fallback_reason.as_ref() {
                        actual.fallback_applied = true;
                        actual.fallback_reason = Some(reason.clone());
                    }
                }
                if let Err(error) = check_host_limits(
                    self.hardware.snapshot().admission_available_bytes(),
                    resident_bytes,
                    context_bytes.saturating_add(accounting.active_context_bytes),
                    loaded
                        .memory_bytes
                        .saturating_add(context_bytes)
                        .saturating_add(self.worker_host_reserve_bytes),
                    &self.resource_policy,
                ) {
                    let cleanup = self.backends.unload_model(id).err();
                    let _ = self.models.set_status(id, &ModelStatus::Registered);
                    if let Some(cleanup) = cleanup {
                        return Err(RuntimeError::ModelLifecycle(format!(
                            "memory admission rejected and model cleanup failed: {error}; {cleanup}"
                        )));
                    }
                    return Err(error);
                }
                self.models.set_status(id, &ModelStatus::Loaded)?;
                self.loaded
                    .lock()
                    .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
                    .insert(id.to_owned(), loaded);
                if native.is_some() {
                    if let Ok(mut plans) = self.execution.lock() {
                        plans.insert(id.to_owned(), execution);
                    }
                }
                self.touch_model(id);
                Ok(())
            }
            Err(error) => {
                // A failed candidate load has no residency reservation and
                // remains retryable. Do not leave durable metadata claiming
                // that a non-resident model is loaded or permanently failed.
                let _ = self.models.set_status(id, &ModelStatus::Registered);
                self.bus
                    .publish(&RuntimeEvent::ErrorRaised(error.to_string()));
                Err(error)
            }
        }
    }

    fn model_set_vision_projector(
        &self,
        id: &str,
        projector_path: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let _residency_guard = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        if self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .contains_key(id)
        {
            return Err(RuntimeError::ModelLifecycle(
                "unload the model before changing its vision projector".to_owned(),
            ));
        }
        if let Some(path) = projector_path {
            if !path.to_ascii_lowercase().ends_with(".gguf") {
                return Err(RuntimeError::InvalidModel(
                    "vision projector path must end in .gguf".to_owned(),
                ));
            }
            if !std::path::Path::new(path).is_file() {
                return Err(RuntimeError::InvalidModel(format!(
                    "vision projector does not exist: {path}"
                )));
            }
        }
        self.models
            .set_vision_projector(id, projector_path.map(str::to_owned))
    }

    fn model_unload(&self, id: &str) -> Result<(), RuntimeError> {
        let _residency_guard = self
            .residency_lock
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("residency unavailable".to_owned()))?;
        self.reconcile_worker_losses();
        let model = self
            .models
            .inspect(id)
            .ok_or_else(|| RuntimeError::ModelNotFound(id.to_owned()))?;
        let resident = self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .contains_key(id);
        if !resident {
            // A persisted Loaded status is only a registry snapshot; it is not
            // proof that a native handle is resident after a daemon restart or
            // a partial cleanup. Repair the snapshot and refuse to claim that
            // an unload succeeded.
            if model.status == ModelStatus::Loaded {
                let _ = self.models.set_status(id, &ModelStatus::Registered);
            }
            return Err(RuntimeError::ModelLifecycle(format!(
                "model {id} is not resident; unload did not run"
            )));
        }
        if self.resource_policy.pinned_models.contains(id) {
            return Err(RuntimeError::ModelLifecycle(format!(
                "model {id} is pinned and cannot be unloaded"
            )));
        }
        let active_model = self
            .generation_memory
            .lock()
            .map_err(|_| {
                RuntimeError::ModelLifecycle("active request state unavailable".to_owned())
            })?
            .active
            .as_ref()
            .map(|active| active.model_id.clone());
        if active_model.as_deref() == Some(id) {
            return Err(RuntimeError::ModelLifecycle(format!(
                "cannot unload model {id} while its generation is active"
            )));
        }
        self.bus
            .publish(&RuntimeEvent::ModelUnloading(id.to_owned()));
        self.models.set_status(id, &ModelStatus::Unloading)?;
        if let Err(error) = self.backends.unload_model(id) {
            let _ = self.models.set_status(id, &ModelStatus::Loaded);
            return Err(error);
        }
        self.loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?
            .remove(id);
        self.forget_context(id);
        if let Ok(mut plans) = self.execution.lock() {
            plans.remove(id);
        }
        if let Ok(mut last_used) = self.last_used.lock() {
            last_used.remove(id);
        }
        self.models.set_status(id, &ModelStatus::Registered)
    }

    fn reset_context(&self, id: &str) -> Result<(), RuntimeError> {
        self.reset_resident_context(id, true)
    }

    fn tokenize(&self, text: &str) -> Result<usize, RuntimeError> {
        let count = self.backends.tokenize(text)?;
        self.bus
            .publish(&RuntimeEvent::TokenizerReady("llama.cpp".to_owned()));
        Ok(count)
    }

    fn embeddings(&self, request: &EmbeddingsRequest) -> Result<EmbeddingsResult, RuntimeError> {
        let _admission = self.generation_admission.lock().map_err(|_| {
            RuntimeError::ModelLifecycle("embedding admission unavailable".to_owned())
        })?;
        let _residency = self.residency_lock.lock().map_err(|_| {
            RuntimeError::ModelLifecycle("embedding model residency unavailable".to_owned())
        })?;
        self.reconcile_worker_losses();
        let Some(tokens) = self
            .backends
            .embedding_token_count(request)
            .inspect_err(|_| self.reconcile_worker_losses())?
        else {
            return self.backends.embeddings(request);
        };
        let model = self
            .models
            .inspect(&request.model_id)
            .ok_or_else(|| RuntimeError::ModelNotFound(request.model_id.clone()))?;
        let hardware = self.hardware.snapshot();
        let accounting = self.accounting(&hardware).ok_or_else(|| {
            RuntimeError::ModelLifecycle("embedding accounting unavailable".to_owned())
        })?;
        // Reserve a separate transient context. The floor covers graph scratch
        // uncertainty for the native short-input contract.
        let transient = context_reservation(tokens, artifact_kv_rate(&model))?.max(64 * 1_048_576);
        check_host_limits(
            hardware.admission_available_bytes(),
            accounting
                .resident_weight_bytes
                .saturating_add(accounting.resident_worker_host_reserve_bytes)
                .saturating_add(accounting.retained_context_bytes),
            transient.saturating_add(accounting.active_context_bytes),
            transient.saturating_add(accounting.active_context_bytes),
            &self.resource_policy,
        )?;
        self.active_load_bytes.store(transient, Ordering::Relaxed);
        let _reservation = LoadReservation(&self.active_load_bytes);
        self.backends
            .embeddings(request)
            .inspect_err(|_| self.reconcile_worker_losses())
    }

    fn model_profile(&self, model_id: &str) -> Option<oid_model_runner::ModelProfile> {
        self.backends.model_profile(model_id)
    }

    fn tool_support(&self, model_id: &str) -> crate::backends::ToolSupport {
        self.backends.tool_support(model_id)
    }

    fn generate(&self, request: GenerationRequest) -> Result<GenerationStream, RuntimeError> {
        request.validate_input()?;
        if let Some(structured_output) = &request.structured_output {
            structured_output
                .validate()
                .map_err(RuntimeError::InvalidRequest)?;
        }
        if request
            .content
            .iter()
            .any(|part| matches!(part, crate::generation::ContentPart::Image(_)))
        {
            let model = self
                .models
                .inspect(&request.model_id)
                .ok_or_else(|| RuntimeError::ModelNotFound(request.model_id.clone()))?;
            if model.vision_projector_location.is_none() {
                return Err(RuntimeError::InvalidRequest(format!(
                    "model {} has no configured vision projector",
                    request.model_id
                )));
            }
        }
        // Atomically decide whether a request starts or queues. Without this
        // gate, simultaneous IDE utility and Agent requests can both observe
        // an idle runtime and one is rejected after recovery finishes.
        let _admission = self.generation_admission.lock().map_err(|_| {
            RuntimeError::ModelLifecycle("generation admission unavailable".to_owned())
        })?;
        let cancellation = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::channel();
        {
            let active = self
                .generation_memory
                .lock()
                .map_err(|_| RuntimeError::ModelLifecycle("generation unavailable".to_owned()))?;
            let mut queue = self.pending_generations.lock().map_err(|_| {
                RuntimeError::ModelLifecycle("generation queue unavailable".to_owned())
            })?;
            if active.active.is_some() || !queue.is_empty() {
                if active
                    .active
                    .as_ref()
                    .is_some_and(|active| active.request_id == request.request_id)
                    || queue
                        .iter()
                        .any(|pending| pending.request.request_id == request.request_id)
                {
                    return Err(RuntimeError::InvalidRequest(
                        "duplicate active or queued request_id".to_owned(),
                    ));
                }
                if queue.len() >= self.resource_policy.queue_capacity {
                    return Err(RuntimeError::ResourceAdmission {
                        message: "generation queue is full".to_owned(),
                        retryable: true,
                    });
                }
                queue.push_back(PendingGeneration {
                    request,
                    sender,
                    cancellation: cancellation.clone(),
                    enqueued_at: Instant::now(),
                });
                let idle = active.active.is_none();
                drop(queue);
                drop(active);
                if idle {
                    self.drain_generation_queue();
                }
                return Ok(GenerationStream::new(receiver, cancellation));
            }
        }
        self.start_generation(request, sender, &cancellation)?;
        Ok(GenerationStream::new(receiver, cancellation))
    }

    fn cancel_generation(&self) {
        if let Ok(active) = self.generation_memory.lock() {
            if let Some(active) = active.active.as_ref() {
                active.cancellation.store(true, Ordering::SeqCst);
            }
        }
    }

    fn cancel_generation_for(&self, request_id: &str) {
        if self.cancel_active_request(request_id) {
            return;
        }
        let Ok(_admission) = self.generation_admission.lock() else {
            return;
        };
        if self.cancel_active_request(request_id) {
            return;
        }
        let pending = self.pending_generations.lock().ok().and_then(|mut queue| {
            queue
                .iter()
                .position(|pending| pending.request.request_id == request_id)
                .and_then(|position| queue.remove(position))
        });
        if let Some(pending) = pending {
            pending.cancel();
        }
    }

    fn active_generation_id(&self, request_id: &str) -> Option<String> {
        self.generation_memory.lock().ok().and_then(|active| {
            active.active.as_ref().and_then(|active| {
                (active.request_id == request_id).then(|| active.generation_id.clone())
            })
        })
    }

    fn hardware(&self) -> HardwareSnapshot {
        self.hardware.snapshot()
    }

    fn resource_inventory(&self) -> crate::api::ResourceInventory {
        self.refresh_worker_residency();
        let model_directory = self
            .config
            .model_directory
            .clone()
            .or_else(|| crate::config::talvik_home_directory().map(|home| home.join("models")));
        let hardware = self.hardware.snapshot();
        let backend = self.backends.memory_capabilities();
        let mut adaptation =
            crate::hardware::machine::adaptation_inventory(&hardware, backend.as_ref());
        if let (Ok(memory), Ok(loaded)) = (self.generation_memory.lock(), self.loaded.lock()) {
            adaptation["device_reservations"] =
                device_reservation_inventory(&hardware, loaded.values(), &memory);
        }
        crate::api::ResourceInventory {
            accounting: self.accounting(&hardware),
            threads: Some(oid_model_runner::execution_config::current_thread_plan()),
            adaptation: Some(adaptation),
            hardware,
            model_storage: model_directory
                .as_deref()
                .and_then(crate::hardware::model_storage_capacity),
            budgets: Some(crate::api::MemoryBudgets {
                host_bytes: self.resource_policy.memory_budget_bytes,
                dedicated_vram_bytes: self.resource_policy.gpu_memory_budget_bytes,
                host_reserve_bytes: self.resource_policy.safety_margin_bytes,
                vram_reserve_bytes: self.resource_policy.vram_reserve_bytes,
                load_peak_percent: self.resource_policy.load_peak_percent,
                runtime_overhead_bytes: self.resource_policy.runtime_overhead_bytes,
            }),
            placement: crate::config::placement_config().ok().map(Into::into),
            backend,
        }
    }

    fn resource_pressure(
        &self,
        hardware: &HardwareSnapshot,
    ) -> Option<crate::api::ResourcePressure> {
        let now = Instant::now();
        let mut pressure = self.pressure.lock().ok()?;
        pressure.observe(now, hardware, &self.resource_policy);
        Some(pressure.report(now))
    }

    fn placement_recommendation(
        &self,
        id: &str,
    ) -> Result<crate::api::PlacementRecommendation, RuntimeError> {
        self.placement_diagnostics(id).map(|(plan, _)| plan)
    }

    fn placement_diagnostics(
        &self,
        id: &str,
    ) -> Result<crate::api::PlacementDiagnostics, RuntimeError> {
        let model = self
            .models
            .inspect(id)
            .ok_or_else(|| RuntimeError::ModelNotFound(id.to_owned()))?;
        let loaded = self
            .loaded
            .lock()
            .map_err(|_| RuntimeError::ModelLifecycle("loader unavailable".to_owned()))?;
        if loaded.contains_key(id) {
            return Err(RuntimeError::ResourceAdmission {
                retryable: false,
                message: "model already resident; current placement is reported by /api/ps"
                    .to_owned(),
            });
        }
        if self.resource_policy.max_resident_models > 0
            && loaded.len() >= self.resource_policy.max_resident_models
        {
            return Err(RuntimeError::ResourceAdmission {
                retryable: true,
                message: "resident-model limit reached; recovery or explicit unload is required"
                    .to_owned(),
            });
        }
        drop(loaded);
        if !self
            .backends
            .memory_capabilities()
            .is_some_and(|backend| backend.static_gpu_layer_limit)
        {
            return Err(RuntimeError::NotImplemented(
                "native static placement planning",
            ));
        }
        let configured = configured_placement()?;
        let hardware = self.hardware.snapshot();
        let accounting = self.accounting(&hardware).ok_or_else(|| {
            RuntimeError::ModelLifecycle("resource accounting unavailable".to_owned())
        })?;
        let path = std::path::Path::new(&model.location);
        let facts = crate::gguf::inspect(path).ok();
        let kv_rate = facts.as_ref().and_then(crate::gguf::estimate_kv);
        let footprint =
            kv_rate.and_then(|_| automatic_layer_footprint(&model, &configured, &hardware));
        let layers = facts
            .as_ref()
            .and_then(|facts| facts.block_count)
            .and_then(|count| u32::try_from(count).ok())
            .filter(|count| *count > 0);
        let model_bytes = model
            .memory_requirement_mb
            .checked_mul(1_048_576)
            .filter(|bytes| *bytes > 0)
            .ok_or_else(|| RuntimeError::ResourceAdmission {
                retryable: false,
                message:
                    "placement estimate unavailable: registered weight size is unknown or too large"
                        .to_owned(),
            })?;
        let model_bytes = footprint.as_ref().map_or(model_bytes, |footprint| {
            model_bytes.max(footprint.file_bytes)
        });
        let declared_context = facts
            .as_ref()
            .and_then(|facts| facts.context)
            .and_then(|context| u32::try_from(context).ok())
            .filter(|context| *context > 0);
        let evaluation = PlacementEvaluation {
            hardware: &hardware,
            accounting,
            policy: &self.resource_policy,
            model_bytes,
            context_bytes: context_reservation(DEFAULT_CONTEXT_SIZE, kv_rate)?,
        };
        let mut plan = evaluation.recommend(&configured, layers);
        match evaluation.executable(&configured, footprint.as_ref(), true) {
            Ok(execution) => plan.execution = Some(execution),
            Err(error) => plan.execution_rejection = Some(error.to_string()),
        }
        let facts = facts.unwrap_or_default();
        let split_footprint = footprint
            .as_ref()
            .filter(|footprint| footprint.still_matches(path));
        let split = self
            .layer_split_preview(&evaluation, &configured, split_footprint, &facts)
            .unwrap_or_else(|reason| Some(crate::layer_split::rejected(reason)));
        plan.model = Some(crate::api::ModelPlacementEvidence {
            architecture: facts.architecture,
            quantization: facts.quantization,
            experts: facts.experts,
            declared_context_tokens: declared_context,
            kv_bytes_per_token: kv_rate,
            estimated_weight_bytes: model_bytes,
            load_preflight_context_tokens: DEFAULT_CONTEXT_SIZE,
            estimated_cpu_context_token_budget: evaluation
                .cpu_context_budget(kv_rate, declared_context),
        });
        Ok((plan, split))
    }

    fn applied_execution(&self, id: &str) -> Option<crate::api::ExecutionConfiguration> {
        self.execution.lock().ok()?.get(id).cloned()
    }

    fn event_bus(&self) -> EventBus {
        self.bus.clone()
    }

    fn execute_command(&self, command: &str) -> String {
        self.bus
            .publish(&RuntimeEvent::CommandStarted(command.to_owned()));
        self.bus.publish(&RuntimeEvent::ThinkingStarted);
        self.bus.publish(&RuntimeEvent::ThinkingFinished);
        self.bus.publish(&RuntimeEvent::StreamingStarted);
        self.bus.publish(&RuntimeEvent::StreamingStopped);
        self.bus
            .publish(&RuntimeEvent::CommandCompleted(command.to_owned()));
        format!("Mock runtime received: {command}")
    }

    fn input_started(&self) {
        self.bus.publish(&RuntimeEvent::InputStarted);
    }

    fn input_stopped(&self) {
        self.bus.publish(&RuntimeEvent::InputStopped);
    }

    fn stop(&self) {
        self.bus.publish(&RuntimeEvent::RuntimeStopped);
    }
}

/// Construct Talvik's production runtime from validated configuration.
///
/// # Errors
///
/// Returns an invalid-configuration error when required configuration values
/// are empty.
pub fn start(config: RuntimeConfig, bus: EventBus) -> Result<MarinaRuntime, RuntimeError> {
    config
        .validate()
        .map_err(RuntimeError::InvalidConfiguration)?;
    Ok(MarinaRuntime::start(config, bus))
}

#[cfg(test)]
mod tests {
    use super::{
        admit_memory, MarinaRuntime, ResourcePolicy, KV_BYTES_PER_CONTEXT_TOKEN,
        SAFETY_MARGIN_BYTES,
    };
    use crate::{
        ContentPart, GenerationMessage, GenerationOptions, GenerationRequest, HardwareService,
        HardwareSnapshot, ImageInput, LlamaCppAdapter, MockBackend, ModelMetadata, ModelRegistry,
        ModelStatus, RuntimeService,
    };
    use oid_shared::{EventBus, RuntimeConfig, RuntimeEvent};
    use std::sync::atomic::AtomicBool;
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant};

    #[test]
    fn pressure_recovery_cools_down_between_requests_and_preserves_resident_models() {
        let root = temporary_root("pressure-cooldown");
        let runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("models.registry")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
            HardwareService::from_snapshot(HardwareSnapshot {
                available_ram_bytes: Some(4 * 1_073_741_824),
                ..HardwareSnapshot::default()
            }),
        );
        {
            let mut pressure = runtime.pressure.lock().unwrap();
            pressure.cooldown = Duration::from_secs(3600);
            pressure.reclaim_idle_contexts = true;
        }
        for id in ["alpha", "beta"] {
            runtime
                .models
                .register(ModelMetadata {
                    id: id.to_owned(),
                    name: id.to_owned(),
                    family: "fixture".to_owned(),
                    backend: "mock".to_owned(),
                    quantization: "fixture".to_owned(),
                    context_window: 4096,
                    memory_requirement_mb: 1,
                    capabilities: Vec::new(),
                    status: ModelStatus::Registered,
                    checksum: None,
                    location: "unused.gguf".to_owned(),
                    vision_projector_location: None,
                })
                .unwrap();
            runtime.model_load(id).unwrap();
        }
        let rejected = oid_shared::RuntimeError::ResourceAdmission {
            retryable: true,
            message: "fixture memory limit".to_owned(),
        };
        {
            let mut memory = runtime.generation_memory.lock().unwrap();
            memory.retained_contexts.insert("alpha".to_owned(), 64);
            memory.retained_contexts.insert("beta".to_owned(), 16);
        }
        assert!(runtime
            .reclaim_under_pressure("request-model", false, &rejected)
            .unwrap());
        assert_eq!(runtime.snapshot().loaded_models.len(), 2);
        {
            let memory = runtime.generation_memory.lock().unwrap();
            assert_eq!(memory.retained_contexts.get("alpha"), None);
            assert_eq!(memory.retained_contexts.get("beta"), Some(&16));
        }
        assert!(!runtime
            .reclaim_under_pressure("request-model", true, &rejected)
            .unwrap());
        let resident = runtime.snapshot().loaded_models;
        assert_eq!(resident.len(), 1);
        let error = runtime
            .reclaim_under_pressure("other-request-model", false, &rejected)
            .unwrap_err();
        assert!(error.to_string().contains("cooling down"));
        assert_eq!(runtime.snapshot().loaded_models, resident);
        assert!(
            runtime
                .resource_pressure(&runtime.hardware())
                .unwrap()
                .cooldown_remaining_ms
                > 0
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn automatic_offload_rejects_context_growth_beyond_its_reservation() {
        assert!(super::validate_automatic_context(4096, Some(4096)).is_ok());
        assert!(super::validate_automatic_context(4097, None).is_ok());
        assert!(matches!(
            super::validate_automatic_context(4097, Some(4096)),
            Err(oid_shared::RuntimeError::ResourceAdmission {
                retryable: false,
                ..
            })
        ));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn automatic_partial_offload_recalculates_from_current_vram_and_keeps_explicit_layers() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };
        let gpu = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "CUDA0".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: Some(90),
            total_memory_bytes: Some(120),
            shared_memory: Some(false),
        };
        let mut hardware = HardwareSnapshot {
            available_ram_bytes: Some(1000),
            accelerator_devices: vec![
                gpu.clone(),
                DeviceCapability {
                    backend: ExecutionBackend::Cpu,
                    name: "legacy CPU".to_owned(),
                    shared_memory: Some(true),
                    ..gpu
                },
            ],
            ..HardwareSnapshot::default()
        };
        let footprint = crate::gguf::LayerFootprint {
            tensor_bytes: 100,
            file_bytes: 104,
            largest_layers: vec![30, 55, 75, 90],
            ordered_layers: vec![20, 30, 25, 15],
            other_bytes: 10,
            modified: None,
        };
        let mut policy = ResourcePolicy {
            load_peak_percent: 100,
            safety_margin_bytes: 0,
            vram_reserve_bytes: 3,
            runtime_overhead_bytes: 1,
            gpu_memory_budget_bytes: Some(100),
            ..ResourcePolicy::default()
        };
        let request = PlacementRequest {
            backend: ExecutionBackend::Cuda,
            policy: PlacementPolicy::GpuPreferred,
            ..PlacementRequest::default()
        };
        let evaluate = |host: &HardwareSnapshot,
                        policy: &ResourcePolicy,
                        request: &PlacementRequest,
                        resident| {
            super::PlacementEvaluation {
                hardware: host,
                policy,
                accounting: crate::api::ResourceAccounting {
                    dedicated_vram_weight_bound_bytes: resident,
                    dedicated_vram_context_bound_bytes: 2,
                    ..Default::default()
                },
                model_bytes: 104,
                context_bytes: 4,
            }
            .executable(request, Some(&footprint), true)
        };
        let plan = evaluate(&hardware, &policy, &request, 0).unwrap();
        assert_eq!(plan.selected.gpu_layers, Some(1));
        assert_eq!(plan.automatic_offload.unwrap().required_free_vram_bytes, 79);
        hardware.accelerator_devices[0].free_memory_bytes = Some(101);
        assert_eq!(
            evaluate(&hardware, &policy, &request, 0)
                .unwrap()
                .selected
                .gpu_layers,
            Some(2)
        );
        assert_eq!(
            evaluate(&hardware, &policy, &request, 20)
                .unwrap()
                .selected
                .gpu_layers,
            Some(1)
        );
        let explicit = PlacementRequest {
            gpu_layers: Some(3),
            ..request.clone()
        };
        assert!(evaluate(&hardware, &policy, &explicit, 0).is_err());
        hardware.accelerator_devices[0].free_memory_bytes = Some(78);
        assert!(evaluate(&hardware, &policy, &request, 0).is_err());
        policy.adaptive_placement = true;
        assert_eq!(
            evaluate(&hardware, &policy, &request, 0)
                .unwrap()
                .selected
                .backend,
            ExecutionBackend::Cpu
        );
        hardware.accelerator_devices[0].shared_memory = Some(true);
        let shared_plan = evaluate(&hardware, &policy, &request, 0).unwrap();
        assert!(shared_plan.automatic_offload.is_none());
        hardware.available_ram_bytes = Some(50);
        assert!(evaluate(&hardware, &policy, &request, 0).is_err());
    }

    #[test]
    fn executable_configuration_tries_eligible_gpus_in_order_and_keeps_explicit_routes() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };
        let device = |backend, name: &str, shared, free| DeviceCapability {
            backend,
            name: name.to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: free,
            total_memory_bytes: Some(1024),
            shared_memory: Some(shared),
        };
        let hardware = HardwareSnapshot {
            accelerator_devices: vec![
                device(ExecutionBackend::Cuda, "CUDA0", false, Some(0)),
                device(ExecutionBackend::Vulkan, "Vulkan0", true, None),
                device(ExecutionBackend::Cpu, "CPU", true, None),
            ],
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy::default();
        let request = PlacementRequest {
            policy: PlacementPolicy::GpuPreferred,
            gpu_layers: Some(7),
            ..PlacementRequest::default()
        };
        let plan =
            super::admit_load_placement(&request, &hardware, 0, 100, &policy, true, None).unwrap();
        assert_eq!(plan.selected.backend, ExecutionBackend::Vulkan);
        assert_eq!(plan.selected.gpu_layers, Some(7));
        assert_eq!(plan.device.as_deref(), Some("Vulkan0"));
        assert_eq!(plan.decisions[0].backend, Some(ExecutionBackend::Cuda));
        assert_eq!(plan.decisions[0].admissible, Some(false));
        let explicit = PlacementRequest {
            backend: ExecutionBackend::Cuda,
            ..request
        };
        assert!(
            super::admit_load_placement(&explicit, &hardware, 0, 100, &policy, true, None).is_err()
        );
    }

    #[test]
    fn executable_configuration_uses_legacy_cpu_when_driver_has_no_usable_device() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };
        let cpu = DeviceCapability {
            backend: ExecutionBackend::Cpu,
            name: "portable CPU".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: None,
            total_memory_bytes: None,
            shared_memory: Some(true),
        };
        let display_only = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "display without native runtime".to_owned(),
            available: false,
            compiled: false,
            ..cpu.clone()
        };
        let mut hardware = HardwareSnapshot {
            accelerator_devices: vec![cpu, display_only],
            ..HardwareSnapshot::default()
        };
        let request = PlacementRequest {
            backend: ExecutionBackend::Cuda,
            policy: PlacementPolicy::GpuPreferred,
            ..PlacementRequest::default()
        };
        let policy = ResourcePolicy::default();
        let plan =
            super::admit_load_placement(&request, &hardware, 0, 100, &policy, true, None).unwrap();
        assert_eq!(plan.selected.backend, ExecutionBackend::Cpu);
        assert!(plan.fallback_reason.is_some());
        hardware.accelerator_devices.remove(0);
        let error = super::admit_load_placement(&request, &hardware, 0, 100, &policy, true, None)
            .unwrap_err();
        assert!(error.to_string().contains("no usable portable CPU backend"));
    }

    #[test]
    fn placement_context_advice_uses_headroom_limits_and_allocation_units() {
        let hardware = HardwareSnapshot {
            available_ram_bytes: Some(1 << 28),
            memory_scope: Some(crate::hardware::MemoryScope {
                limit_bytes: Some(1 << 26),
                available_bytes: Some(1 << 25),
            }),
            ..HardwareSnapshot::default()
        };
        let mut policy = ResourcePolicy {
            memory_budget_bytes: Some(20 << 20),
            safety_margin_bytes: 1 << 20,
            runtime_overhead_bytes: 1 << 20,
            load_peak_percent: 100,
            ..ResourcePolicy::default()
        };
        let estimate = |policy: &ResourcePolicy, kv, context| {
            super::PlacementEvaluation {
                hardware: &hardware,
                accounting: crate::api::ResourceAccounting {
                    resident_weight_bytes: 4 << 20,
                    ..Default::default()
                },
                policy,
                model_bytes: 2 << 20,
                context_bytes: 0,
            }
            .cpu_context_budget(kv, context)
        };
        assert_eq!(estimate(&policy, Some(16 * 1024), Some(4096)), Some(768));
        assert_eq!(estimate(&policy, Some(16 * 1024), Some(500)), Some(500));
        assert_eq!(estimate(&policy, None, Some(4096)), None);
        assert_eq!(estimate(&policy, Some(16 * 1024), None), None);
        policy.memory_budget_bytes = Some(7 << 20);
        assert_eq!(estimate(&policy, Some(16 * 1024), Some(4096)), Some(0));
    }

    #[test]
    fn placement_recommends_configured_gpu_and_evaluates_bounded_hybrid_and_cpu() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };
        let mut hardware = HardwareSnapshot {
            available_ram_bytes: Some(1_024),
            accelerator_devices: vec![DeviceCapability {
                backend: ExecutionBackend::Cuda,
                name: "device".to_owned(),
                compiled: true,
                available: true,
                free_memory_bytes: Some(512),
                total_memory_bytes: Some(512),
                shared_memory: Some(false),
            }],
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy {
            safety_margin_bytes: 0,
            vram_reserve_bytes: 0,
            ..ResourcePolicy::default()
        };
        let request = PlacementRequest {
            policy: PlacementPolicy::GpuPreferred,
            ..PlacementRequest::default()
        };
        let evaluate = |hardware: &HardwareSnapshot, request: &PlacementRequest, layers| {
            super::PlacementEvaluation {
                hardware,
                accounting: crate::api::ResourceAccounting::default(),
                policy: &policy,
                model_bytes: 100,
                context_bytes: 32,
            }
            .recommend(request, layers)
        };
        let plan = evaluate(&hardware, &request, Some(12));
        assert_eq!(plan, evaluate(&hardware, &request, Some(12)));
        assert_eq!(plan.recommended, Some("configured"));
        assert_eq!(plan.candidates[1].backend, Some(ExecutionBackend::Cpu));
        assert_eq!(plan.candidates[2].backend, Some(ExecutionBackend::Cuda));
        assert_eq!(plan.candidates[3].gpu_layers, Some(6));
        assert_eq!(plan.candidates[3].admissible, Some(true));
        let zero_layers = PlacementRequest {
            gpu_layers: Some(0),
            ..request.clone()
        };
        let plan_without_offload = evaluate(&hardware, &zero_layers, Some(12));
        assert_eq!(
            plan_without_offload.candidates[0].backend,
            Some(ExecutionBackend::Cpu)
        );
        assert_eq!(plan_without_offload.candidates[3].admissible, Some(false));
        assert_eq!(
            evaluate(&hardware, &request, None).candidates[3].admissible,
            None
        );

        hardware.accelerator_devices[0].free_memory_bytes = Some(0);
        let plan = evaluate(&hardware, &request, Some(12));
        assert_eq!(plan.candidates[2].admissible, Some(false));
        assert_eq!(plan.candidates[3].admissible, Some(false));
        assert_eq!(plan.recommended, Some("cpu"));
        let required = PlacementRequest {
            policy: PlacementPolicy::GpuRequired,
            ..request.clone()
        };
        assert_eq!(evaluate(&hardware, &required, Some(12)).recommended, None);
        hardware.available_ram_bytes = Some(0);
        assert_eq!(evaluate(&hardware, &request, Some(12)).recommended, None);
    }

    #[test]
    fn placement_applies_pressure_fallback_only_with_opt_in_and_permissive_policy() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };
        let hardware = HardwareSnapshot {
            accelerator_devices: vec![DeviceCapability {
                backend: ExecutionBackend::Cuda,
                name: "device".to_owned(),
                compiled: true,
                available: true,
                free_memory_bytes: Some(0),
                total_memory_bytes: Some(512),
                shared_memory: Some(false),
            }],
            ..HardwareSnapshot::default()
        };
        let mut policy = ResourcePolicy::default();
        let request = PlacementRequest {
            policy: PlacementPolicy::GpuPreferred,
            ..PlacementRequest::default()
        };
        assert!(
            super::admit_load_placement(&request, &hardware, 0, 100, &policy, false, None).is_err()
        );
        policy.adaptive_placement = true;
        let admitted =
            super::admit_load_placement(&request, &hardware, 0, 100, &policy, false, None).unwrap();
        assert_eq!(admitted.selected.backend, ExecutionBackend::Cpu);
        assert!(admitted.fallback_reason.unwrap().contains("device=device"));
        let required = PlacementRequest {
            policy: PlacementPolicy::GpuRequired,
            ..request
        };
        assert!(
            super::admit_load_placement(&required, &hardware, 0, 100, &policy, false, None)
                .is_err()
        );
    }

    #[test]
    fn memory_accounting_replaces_the_active_models_retained_context_reservation() {
        let mut memory = super::GenerationMemory::default();
        memory.retained_contexts.insert("alpha".to_owned(), 64);
        memory.retained_contexts.insert("beta".to_owned(), 32);
        assert_eq!(memory.context_totals(), (96, 0));
        memory.active = Some(super::ActiveGeneration {
            model_id: "alpha".to_owned(),
            request_id: "request-1".to_owned(),
            generation_id: "generation-1".to_owned(),
            cancellation: Arc::new(AtomicBool::new(false)),
            context_bytes: 128,
        });
        assert_eq!(memory.context_totals(), (32, 128));
        memory.active.as_mut().unwrap().context_bytes = 16;
        assert_eq!(memory.context_totals(), (32, 64));
    }

    #[test]
    fn memory_accounting_does_not_add_shared_gpu_weights_to_dedicated_vram() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, ModelPlacement, PlacementPolicy,
        };
        let model = crate::backends::LoadedModel {
            model_id: "example".to_owned(),
            memory_bytes: 100,
            host_memory_bytes: None,
            gpu_memory_bytes: None,
            placement: Some(ModelPlacement {
                requested_policy: PlacementPolicy::GpuPreferred,
                requested_backend: ExecutionBackend::Cuda,
                selected_backend: ExecutionBackend::Cuda,
                selected_device: Some("gpu".to_owned()),
                gpu_layers_requested: 4,
                gpu_layers_offloaded: None,
                fallback_applied: false,
                fallback_reason: None,
            }),
            load_duration_ms: None,
        };
        let mut hardware = HardwareSnapshot {
            accelerator_devices: vec![DeviceCapability {
                backend: ExecutionBackend::Cuda,
                name: "gpu".to_owned(),
                compiled: true,
                available: true,
                free_memory_bytes: None,
                total_memory_bytes: None,
                shared_memory: Some(true),
            }],
            ..HardwareSnapshot::default()
        };
        assert!(!super::model_may_use_dedicated_vram(&model, &hardware));
        let mut memory = super::GenerationMemory::default();
        memory.retained_contexts.insert(model.model_id.clone(), 64);
        let inventory = |hardware: &HardwareSnapshot| {
            super::device_reservation_inventory(hardware, [&model].into_iter(), &memory)
        };
        assert!(inventory(&hardware)["devices"][0]["reservation"].is_null());
        assert_eq!(
            inventory(&hardware)["unattributed_dedicated_reservation"]["resident_models"],
            0
        );
        hardware.accelerator_devices[0].shared_memory = None;
        assert!(super::model_may_use_dedicated_vram(&model, &hardware));
        assert_eq!(
            inventory(&hardware)["unattributed_dedicated_reservation"]["weight_bound_bytes"],
            100
        );
        hardware.accelerator_devices[0].shared_memory = Some(false);
        assert_eq!(
            inventory(&hardware)["devices"][0]["reservation"]["context_bound_bytes"],
            64
        );
        hardware
            .accelerator_devices
            .push(hardware.accelerator_devices[0].clone());
        let ambiguous = inventory(&hardware);
        assert!(ambiguous["devices"][0]["reservation"].is_null());
        assert!(ambiguous["devices"][1]["reservation"].is_null());
        assert_eq!(
            ambiguous["unattributed_dedicated_reservation"]["resident_models"],
            1
        );
    }

    #[test]
    fn memory_accounting_checks_available_headroom_and_logical_budget_separately() {
        let policy = ResourcePolicy {
            memory_budget_bytes: Some(100),
            safety_margin_bytes: 10,
            runtime_overhead_bytes: 5,
            ..ResourcePolicy::default()
        };
        assert!(super::check_host_limits(Some(25), 70, 10, 15, &policy).is_ok());
        assert!(super::check_host_limits(Some(24), 70, 10, 15, &policy).is_err());
        assert!(super::check_host_limits(Some(25), 71, 10, 15, &policy).is_err());
    }

    #[test]
    fn dedicated_vram_admission_preserves_reserve_budget_and_shared_pool_rules() {
        use oid_model_runner::{DeviceCapability, ExecutionBackend, PlacementPolicy};

        let mut device = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "fixture".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: Some(150),
            total_memory_bytes: Some(1024),
            shared_memory: Some(false),
        };
        let policy = ResourcePolicy {
            vram_reserve_bytes: 25,
            load_peak_percent: 125,
            gpu_memory_budget_bytes: Some(200),
            ..ResourcePolicy::default()
        };
        let admit = |device: &DeviceCapability, resident| {
            super::admit_device_memory(device, PlacementPolicy::GpuRequired, resident, 100, &policy)
        };
        assert!(admit(&device, 50).is_ok());
        assert!(admit(&device, 51).is_err());
        device.free_memory_bytes = Some(0);
        assert!(admit(&device, 0).is_err());
        device.shared_memory = Some(true);
        assert!(admit(&device, 0).is_ok());
        device.shared_memory = None;
        assert!(admit(&device, 0).is_err());
    }

    #[test]
    fn admission_checks_the_device_the_native_planner_will_select() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };

        let first = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "first".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: Some(0),
            total_memory_bytes: Some(1024),
            shared_memory: Some(false),
        };
        let second = DeviceCapability {
            name: "second".to_owned(),
            free_memory_bytes: Some(1024),
            ..first.clone()
        };
        let mut hardware = HardwareSnapshot {
            accelerator_devices: vec![first],
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy {
            vram_reserve_bytes: 0,
            ..ResourcePolicy::default()
        };
        let request = PlacementRequest {
            policy: PlacementPolicy::GpuPreferred,
            ..PlacementRequest::default()
        };
        let error = super::admit_gpu_placement(&request, &hardware, 0, 100, &policy).unwrap_err();
        assert!(error.to_string().contains("device=first"));
        hardware.accelerator_devices.push(second.clone());
        let plan =
            super::admit_load_placement(&request, &hardware, 0, 100, &policy, false, None).unwrap();
        assert_eq!(plan.device.as_deref(), Some("second"));
        hardware.accelerator_devices.push(second);
        assert!(super::admit_gpu_placement(&request, &hardware, 0, 100, &policy).is_err());
        hardware.accelerator_devices.pop();
        for device in &mut hardware.accelerator_devices {
            device.free_memory_bytes = Some(100);
        }
        assert!(super::admit_gpu_placement(&request, &hardware, 0, 100, &policy).is_err());
        let cpu = PlacementRequest {
            policy: PlacementPolicy::CpuOnly,
            ..request
        };
        assert!(super::admit_gpu_placement(&cpu, &hardware, 0, 100, &policy).is_ok());
    }

    #[test]
    fn full_gpu_guard_uses_the_selected_pool_and_the_same_admission_bound() {
        use oid_model_runner::{
            DeviceCapability, ExecutionBackend, PlacementPolicy, PlacementRequest,
        };

        fn evaluate<'a>(
            hardware: &'a HardwareSnapshot,
            policy: &'a ResourcePolicy,
        ) -> super::PlacementEvaluation<'a> {
            super::PlacementEvaluation {
                hardware,
                accounting: crate::api::ResourceAccounting {
                    dedicated_vram_weight_bound_bytes: 20,
                    dedicated_vram_context_bound_bytes: 15,
                    ..Default::default()
                },
                policy,
                model_bytes: 130,
                context_bytes: 10,
            }
        }

        let device = DeviceCapability {
            backend: ExecutionBackend::Cuda,
            name: "exhausted".to_owned(),
            compiled: true,
            available: true,
            free_memory_bytes: None,
            total_memory_bytes: Some(1000),
            shared_memory: Some(false),
        };
        let mut hardware = HardwareSnapshot {
            available_ram_bytes: Some(1000),
            accelerator_devices: vec![
                device.clone(),
                DeviceCapability {
                    name: "small".to_owned(),
                    free_memory_bytes: Some(100),
                    ..device.clone()
                },
                DeviceCapability {
                    name: "fit".to_owned(),
                    free_memory_bytes: Some(250),
                    ..device
                },
            ],
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy {
            adaptive_placement: true,
            safety_margin_bytes: 0,
            vram_reserve_bytes: 10,
            runtime_overhead_bytes: 5,
            gpu_memory_budget_bytes: Some(190),
            load_peak_percent: 100,
            ..ResourcePolicy::default()
        };
        let request = PlacementRequest {
            backend: ExecutionBackend::Cuda,
            policy: PlacementPolicy::GpuRequired,
            ..PlacementRequest::default()
        };
        let evaluation = evaluate(&hardware, &policy);
        let plan = evaluation.executable(&request, None, false).unwrap();
        assert_eq!(plan.device.as_deref(), Some("fit"));
        assert_eq!(evaluation.dedicated_load_minimum(&plan, false), Some(170));
        assert_eq!(
            evaluation.candidate("full", &request, true).admissible,
            Some(true)
        );

        hardware.accelerator_devices[2].free_memory_bytes = Some(169);
        assert!(evaluate(&hardware, &policy)
            .executable(&request, None, false)
            .is_err());
        hardware.accelerator_devices[2].shared_memory = Some(true);
        let evaluation = evaluate(&hardware, &policy);
        let plan = evaluation.executable(&request, None, false).unwrap();
        assert_eq!(evaluation.dedicated_load_minimum(&plan, false), None);
    }

    fn temporary_root(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "talvik-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ))
    }

    #[test]
    fn architecture_kv_reservation_keeps_floor_and_rejects_overflow() {
        assert_eq!(super::context_reservation(512, None).unwrap(), 512 * 16384);
        assert_eq!(
            super::context_reservation(512, Some(12288)).unwrap(),
            512 * 16384
        );
        assert_eq!(
            super::context_reservation(512, Some(32768)).unwrap(),
            512 * 32768
        );
        assert!(super::context_reservation(2, Some(u64::MAX)).is_err());
        assert_eq!(super::context_reservation(1, None).unwrap(), 256 * 16384);
        let policy = ResourcePolicy {
            safety_margin_bytes: 0,
            ..ResourcePolicy::default()
        };
        assert!(
            super::admit_memory_with_kv(Some(8_388_608), 0, 0, 256, Some(32768), &policy).is_ok()
        );
        assert!(
            super::admit_memory_with_kv(Some(8_388_607), 0, 0, 256, Some(32768), &policy).is_err()
        );
    }

    #[test]
    fn marina_runtime_is_deterministic_and_publishes_events() {
        let bus = EventBus::new();
        let receiver = bus.subscribe();
        let isolated_models = std::env::temp_dir().join(format!(
            "oid-runtime-empty-models-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let config = RuntimeConfig {
            model_directory: Some(isolated_models),
            ..RuntimeConfig::default()
        };
        let runtime = MarinaRuntime::start(config, bus);
        let expected_backend = if LlamaCppAdapter::native_available() {
            "llama.cpp"
        } else {
            "None"
        };
        assert_eq!(runtime.snapshot().backend, expected_backend);
        assert_eq!(runtime.snapshot().models, 0);
        let _ = runtime.execute_command("status");
        assert!(receiver
            .try_iter()
            .any(|event| matches!(event, RuntimeEvent::RuntimeStarted)));
    }

    #[test]
    fn vision_requests_require_an_explicit_projector_pairing() {
        let root = temporary_root("vision-admission");
        std::fs::create_dir_all(&root).expect("create test root");
        let runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "vision-model".to_owned(),
                name: "vision-model.gguf".to_owned(),
                family: "test".to_owned(),
                backend: "mock".to_owned(),
                quantization: "none".to_owned(),
                context_window: 1024,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Registered,
                checksum: None,
                vision_projector_location: None,
                location: root.join("vision-model.gguf").display().to_string(),
            })
            .expect("register model");
        let request = GenerationRequest {
            request_id: "vision-request".to_owned(),
            model_id: "vision-model".to_owned(),
            prompt: String::new(),
            content: vec![
                ContentPart::Text("Describe this image: ".to_owned()),
                ContentPart::Image(ImageInput {
                    media_type: "image/png".to_owned(),
                    data: vec![1, 2, 3],
                }),
            ],
            options: GenerationOptions::default(),
            structured_output: None,
        };
        assert!(matches!(
            runtime.generate(request),
            Err(oid_shared::RuntimeError::InvalidRequest(message))
                if message.contains("no configured vision projector")
        ));
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn projector_configuration_is_validated_and_locked_to_model_residency() {
        let root = temporary_root("vision-pairing");
        std::fs::create_dir_all(&root).expect("create test root");
        let model_artifact = root.join("vision-model.gguf");
        std::fs::write(&model_artifact, b"vision model").expect("write model fixture");
        let projector = root.join("mmproj.gguf");
        std::fs::write(&projector, b"projector").expect("write projector fixture");
        let runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "vision-model".to_owned(),
                name: "vision-model.gguf".to_owned(),
                family: "test".to_owned(),
                backend: "mock".to_owned(),
                quantization: "none".to_owned(),
                context_window: 1024,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Registered,
                checksum: None,
                vision_projector_location: None,
                location: model_artifact.display().to_string(),
            })
            .expect("register model");

        assert!(runtime
            .model_set_vision_projector("vision-model", Some("missing.bin"))
            .is_err());
        runtime
            .model_set_vision_projector(
                "vision-model",
                Some(projector.to_str().expect("projector path")),
            )
            .expect("configure projector");
        runtime.model_load("vision-model").expect("load model");
        assert!(runtime
            .model_set_vision_projector("vision-model", None)
            .is_err());
        runtime.model_unload("vision-model").expect("unload model");
        runtime
            .model_set_vision_projector("vision-model", None)
            .expect("clear projector");
        assert_eq!(
            runtime
                .model_inspect("vision-model")
                .expect("inspect model")
                .vision_projector_location,
            None
        );
        assert_eq!(
            runtime
                .model_inspect("vision-model")
                .expect("inspect model")
                .memory_requirement_mb,
            std::fs::metadata(&model_artifact)
                .expect("model file size")
                .len()
                .div_ceil(1_048_576)
        );
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn startup_clears_persisted_transient_model_statuses() {
        let root = std::env::temp_dir().join(format!(
            "oid-runtime-status-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create root");
        let registry_path = root.join("registry.db");
        let registry = ModelRegistry::open(&registry_path, EventBus::new()).expect("open registry");
        registry
            .register(ModelMetadata {
                id: "stale-model".to_owned(),
                name: "stale-model.gguf".to_owned(),
                family: "unknown".to_owned(),
                backend: "llama.cpp".to_owned(),
                quantization: "unknown".to_owned(),
                context_window: 0,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Loaded,
                checksum: None,
                vision_projector_location: None,
                location: root.join("stale-model.gguf").display().to_string(),
            })
            .expect("register stale model");
        drop(registry);

        let runtime = MarinaRuntime::start(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(registry_path),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
        );

        assert_eq!(runtime.model_list()[0].status, ModelStatus::Registered);
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn model_pull_imports_local_artifact_into_configured_store() {
        let root = std::env::temp_dir().join(format!(
            "oid-model-pull-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let source = root.join("source.gguf");
        let destination = root.join("models");
        let registry = root.join("registry.db");
        std::fs::create_dir_all(&root).expect("create root");
        std::fs::write(&source, b"GGUF").expect("write source");
        let config = RuntimeConfig {
            model_directory: Some(destination.clone()),
            registry_path: Some(registry),
            ..RuntimeConfig::default()
        };
        let runtime = MarinaRuntime::start(config, EventBus::new());
        let model = runtime
            .model_pull(
                source.to_str().expect("source path"),
                Some("local-demo"),
                None,
            )
            .expect("pull local model");
        assert_eq!(model.id, "local-demo");
        assert!(destination.join("source.gguf").is_file());
        assert_eq!(runtime.model_list().len(), 1);
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn memory_admission_rejects_unknown_and_insufficient_capacity() {
        let policy = ResourcePolicy::default();
        assert!(admit_memory(None, 0, 1, &policy).is_err());
        assert!(admit_memory(Some(512 * 1_048_576), 256 * 1_048_576, 32_768, &policy).is_err());
        assert!(admit_memory(Some(2 * 1_073_741_824), 256 * 1_048_576, 4_096, &policy).is_ok());
    }

    #[test]
    fn memory_admission_accepts_exact_boundary_and_rejects_one_byte_below() {
        let model_bytes: u64 = 1_596_822_528;
        let context_size = 4_096;
        let context_bytes = u64::from(context_size) * KV_BYTES_PER_CONTEXT_TOKEN;
        let required = model_bytes
            .saturating_add(context_bytes)
            .saturating_add(SAFETY_MARGIN_BYTES);

        let policy = ResourcePolicy::default();
        assert!(admit_memory(Some(required), model_bytes, context_size, &policy).is_ok());
        assert!(admit_memory(Some(required - 1), model_bytes, context_size, &policy).is_err());
    }

    #[test]
    fn resident_model_is_not_counted_as_a_new_physical_allocation() {
        let policy = ResourcePolicy::default();
        let resident = 1_596_822_528;
        let available = 67_108_864 + SAFETY_MARGIN_BYTES;
        assert!(
            super::admit_memory_with_resident(Some(available), resident, 0, 4_096, &policy,)
                .is_ok()
        );
    }

    #[test]
    fn worker_reservations_count_resident_and_candidate_overhead_once() {
        let hardware = HardwareSnapshot {
            available_ram_bytes: Some(1024),
            ..HardwareSnapshot::default()
        };
        let policy = ResourcePolicy {
            safety_margin_bytes: 0,
            load_peak_percent: 100,
            memory_budget_bytes: Some(40),
            ..ResourcePolicy::default()
        };
        let mut evaluation = super::PlacementEvaluation {
            hardware: &hardware,
            policy: &policy,
            accounting: crate::api::ResourceAccounting {
                resident_weight_bytes: 7,
                resident_worker_host_reserve_bytes: 10,
                worker_host_reserve_per_model_bytes: 10,
                retained_context_bytes: 3,
                ..crate::api::ResourceAccounting::default()
            },
            model_bytes: 6,
            context_bytes: 4,
        };
        assert!(evaluation.host_load_check().is_ok());
        evaluation.accounting.worker_host_reserve_per_model_bytes += 1;
        assert!(matches!(
            evaluation.host_load_check(),
            Err(RuntimeError::ResourceAdmission { .. })
        ));
    }

    #[test]
    fn aggregate_budget_includes_resident_models_once() {
        let policy = ResourcePolicy {
            memory_budget_bytes: Some(2_000),
            safety_margin_bytes: 100,
            ..ResourcePolicy::default()
        };
        assert!(super::admit_memory_with_resident(Some(10_000), 1_000, 0, 0, &policy).is_ok());
        assert!(super::admit_memory_with_resident(Some(10_000), 1_900, 1, 0, &policy).is_err());
    }

    #[test]
    fn context_reset_requires_a_resident_idle_model() {
        let root = std::env::temp_dir().join(format!(
            "oid-runtime-context-reset-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create root");
        let runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
            HardwareService::from_snapshot(HardwareSnapshot {
                available_ram_bytes: Some(2 * 1_073_741_824),
                ..HardwareSnapshot::default()
            }),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "alpha".to_owned(),
                name: "alpha.gguf".to_owned(),
                family: "test".to_owned(),
                backend: "mock".to_owned(),
                quantization: "test".to_owned(),
                context_window: 4096,
                memory_requirement_mb: 1,
                capabilities: vec!["chat".to_owned()],
                status: ModelStatus::Registered,
                checksum: None,
                vision_projector_location: None,
                location: root.join("alpha.gguf").display().to_string(),
            })
            .expect("register model");

        assert!(runtime.reset_context("alpha").is_err());
        runtime.model_load("alpha").expect("load model");
        runtime
            .reset_context("alpha")
            .expect("resident idle context should reset");
        assert!(runtime.reset_context("missing").is_err());

        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = Some(super::ActiveGeneration {
            request_id: "client-request".to_owned(),
            generation_id: "generation-1".to_owned(),
            model_id: "active".to_owned(),
            cancellation: Arc::new(AtomicBool::new(false)),
            context_bytes: 0,
        });
        assert!(runtime.reset_context("alpha").is_err());
        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = None;
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"alpha".to_owned()));
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn retention_selects_expired_lru_and_respects_pinning_and_active_requests() {
        let mut runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig::default(),
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime.resource_policy.idle_retention = Duration::from_secs(60);
        runtime.loaded.lock().expect("loaded lock").extend([
            (
                "alpha".to_owned(),
                crate::backends::LoadedModel {
                    model_id: "alpha".to_owned(),
                    memory_bytes: 1,
                    host_memory_bytes: Some(1),
                    gpu_memory_bytes: None,
                    placement: None,
                    load_duration_ms: None,
                },
            ),
            (
                "beta".to_owned(),
                crate::backends::LoadedModel {
                    model_id: "beta".to_owned(),
                    memory_bytes: 1,
                    host_memory_bytes: Some(1),
                    gpu_memory_bytes: None,
                    placement: None,
                    load_duration_ms: None,
                },
            ),
        ]);
        let expired = Instant::now()
            .checked_sub(Duration::from_secs(120))
            .expect("test duration is representable");
        runtime
            .last_used
            .lock()
            .expect("last-used lock")
            .extend([("alpha".to_owned(), expired), ("beta".to_owned(), expired)]);

        assert_eq!(runtime.eviction_candidate("none").as_deref(), Some("alpha"));
        runtime
            .resource_policy
            .pinned_models
            .insert("alpha".to_owned());
        assert_eq!(runtime.eviction_candidate("none").as_deref(), Some("beta"));
        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = Some(super::ActiveGeneration {
            request_id: "client-request".to_owned(),
            generation_id: "generation".to_owned(),
            model_id: "beta".to_owned(),
            cancellation: Arc::new(AtomicBool::new(false)),
            context_bytes: 0,
        });
        assert_eq!(runtime.eviction_candidate("none"), None);
    }

    #[test]
    fn retention_keeps_recent_idle_models_until_the_expiry_boundary() {
        let mut runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig::default(),
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime.resource_policy.idle_retention = Duration::from_secs(60);
        runtime.loaded.lock().expect("loaded lock").insert(
            "recent".to_owned(),
            crate::backends::LoadedModel {
                model_id: "recent".to_owned(),
                memory_bytes: 1,
                host_memory_bytes: Some(1),
                gpu_memory_bytes: None,
                placement: None,
                load_duration_ms: None,
            },
        );
        runtime
            .last_used
            .lock()
            .expect("last-used lock")
            .insert("recent".to_owned(), Instant::now());
        assert_eq!(runtime.eviction_candidate("none"), None);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn simultaneous_generation_requests_queue_without_rejection_or_lost_wakeup() {
        let root = temporary_root("concurrent-generation");
        std::fs::create_dir_all(&root).expect("create test root");
        let bus = EventBus::new();
        let events = bus.subscribe();
        let runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            bus,
            Box::new(MockBackend),
            HardwareService::from_snapshot(HardwareSnapshot {
                available_ram_bytes: Some(8 * 1024 * 1024 * 1024),
                ..HardwareSnapshot::default()
            }),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "concurrent".to_owned(),
                name: "concurrent.gguf".to_owned(),
                family: "test".to_owned(),
                backend: "mock".to_owned(),
                quantization: "test".to_owned(),
                context_window: 4096,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Registered,
                checksum: None,
                vision_projector_location: None,
                location: root.join("concurrent.gguf").display().to_string(),
            })
            .expect("register model");
        runtime.model_load("concurrent").expect("load model");
        // Recreate an idle handoff window with a waiter already in the queue.
        let request = |id: &str| GenerationRequest {
            request_id: id.to_owned(),
            model_id: "concurrent".to_owned(),
            prompt: "synthetic".to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        };
        let (sender, receiver) = mpsc::channel();
        runtime
            .pending_generations
            .lock()
            .unwrap()
            .push_back(super::PendingGeneration {
                request: request("first"),
                sender,
                cancellation: Arc::new(AtomicBool::new(false)),
                enqueued_at: Instant::now(),
            });
        let second = runtime.generate(request("second")).unwrap();
        for id in ["first", "second"] {
            let mut found = false;
            for _ in 0..32 {
                if let RuntimeEvent::GenerationStarted(started) =
                    events.recv_timeout(Duration::from_secs(2)).unwrap()
                {
                    assert_eq!(started, id);
                    found = true;
                    break;
                }
            }
            assert!(found, "no start event for {id}");
        }
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(2)),
            Ok(GenerationMessage::Token(_))
        ));
        assert!(
            matches!(receiver.recv_timeout(Duration::from_secs(2)), Ok(GenerationMessage::Completed(result)) if result.request_id == "first")
        );
        assert!(matches!(
            second.recv_timeout(Duration::from_secs(2)),
            Ok(GenerationMessage::Token(_))
        ));
        assert!(
            matches!(second.recv_timeout(Duration::from_secs(2)), Ok(GenerationMessage::Completed(result)) if result.request_id == "second")
        );
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let workers = (0..8)
            .map(|worker| {
                let runtime = runtime.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let mut errors = Vec::new();
                    for round in 0..8 {
                        barrier.wait();
                        let request = GenerationRequest {
                            request_id: format!("request-{worker}-{round}"),
                            model_id: "concurrent".to_owned(),
                            prompt: "hello".to_owned(),
                            content: Vec::new(),
                            options: GenerationOptions::default(),
                            structured_output: None,
                        };
                        match runtime.generate(request) {
                            Ok(stream) => loop {
                                match stream.recv_timeout(Duration::from_secs(5)) {
                                    Ok(GenerationMessage::Completed(_)) => break,
                                    Ok(GenerationMessage::Token(_)) => {}
                                    other => {
                                        errors.push(format!("{other:?}"));
                                        break;
                                    }
                                }
                            },
                            Err(error) => errors.push(error.to_string()),
                        }
                    }
                    errors
                })
            })
            .collect::<Vec<_>>();
        let errors = workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("worker thread"))
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "concurrent requests failed: {errors:?}");
        assert!(runtime
            .pending_generations
            .lock()
            .expect("queue")
            .is_empty());
        std::fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn queue_capacity_and_admission_deadline_are_bounded() {
        let mut runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig::default(),
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime.resource_policy.queue_capacity = 1;
        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = Some(super::ActiveGeneration {
            request_id: "active".to_owned(),
            generation_id: "generation".to_owned(),
            model_id: "fixture-model".to_owned(),
            cancellation: Arc::new(AtomicBool::new(false)),
            context_bytes: 0,
        });
        let request = |id: &str| GenerationRequest {
            request_id: id.to_owned(),
            model_id: "model".to_owned(),
            prompt: "prompt".to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        };
        let queued = runtime
            .generate(request("queued"))
            .expect("queue one request");
        assert!(matches!(
            runtime.generate(request("active")),
            Err(oid_shared::RuntimeError::InvalidRequest(_))
        ));
        assert!(matches!(
            runtime.generate(request("queued")),
            Err(oid_shared::RuntimeError::InvalidRequest(_))
        ));
        assert!(matches!(
            runtime.generate(request("overflow")),
            Err(oid_shared::RuntimeError::ResourceAdmission { .. })
        ));
        runtime.cancel_generation_for("queued");
        assert_eq!(runtime.snapshot().pending_requests, 0);
        assert!(matches!(queued.recv_timeout(Duration::from_secs(2)),
            Ok(GenerationMessage::Cancelled(result)) if result.request_id == "queued"));
        assert!(!runtime
            .generation_memory
            .lock()
            .unwrap()
            .active
            .as_ref()
            .unwrap()
            .cancellation
            .load(std::sync::atomic::Ordering::SeqCst));
        let (sender, receiver) = mpsc::channel();
        runtime
            .pending_generations
            .lock()
            .expect("queue lock")
            .push_back(super::PendingGeneration {
                request: request("expired"),
                sender,
                cancellation: Arc::new(AtomicBool::new(false)),
                enqueued_at: Instant::now()
                    .checked_sub(Duration::from_secs(31))
                    .expect("test duration is representable"),
            });
        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = None;
        runtime.start_next_queued();
        assert!(matches!(
            receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("deadline response"),
            GenerationMessage::Failed(oid_shared::RuntimeError::ResourceAdmission { .. })
        ));
        queued.cancel();
    }

    #[test]
    fn rejected_model_load_preserves_existing_resident_model() {
        let root = std::env::temp_dir().join(format!(
            "oid-runtime-memory-admission-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create root");
        let bus = EventBus::new();
        let available = 600 * 1_048_576;
        let hardware = HardwareService::from_snapshot(HardwareSnapshot {
            available_ram_bytes: Some(available),
            ..HardwareSnapshot::default()
        });
        let runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            bus,
            Box::new(MockBackend),
            hardware,
        );
        for (id, memory_requirement_mb) in [("alpha", 1), ("beta", 64)] {
            runtime
                .models
                .register(ModelMetadata {
                    id: id.to_owned(),
                    name: format!("{id}.gguf"),
                    family: "test".to_owned(),
                    backend: "mock".to_owned(),
                    quantization: "test".to_owned(),
                    context_window: 4096,
                    memory_requirement_mb,
                    capabilities: vec!["chat".to_owned()],
                    status: ModelStatus::Registered,
                    checksum: None,
                    vision_projector_location: None,
                    location: root.join(format!("{id}.gguf")).display().to_string(),
                })
                .expect("register model");
        }

        runtime.model_load("alpha").expect("alpha load");
        assert!(runtime.model_load("beta").is_err());
        assert_eq!(runtime.snapshot().loaded_models, vec!["alpha".to_owned()]);
        assert_eq!(
            runtime.model_inspect("beta").expect("beta").status,
            ModelStatus::Registered
        );
        assert_eq!(runtime.snapshot().health, "Healthy");

        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn generation_recovers_by_eviction_and_reloads_registered_models() {
        let root = std::env::temp_dir().join(format!(
            "oid-runtime-recovery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create root");
        let mut runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
            HardwareService::from_snapshot(HardwareSnapshot {
                // Leave enough headroom for the post-eviction model load peak;
                // the one-resident limit, not an impossible memory budget, is
                // what this recovery scenario is exercising.
                available_ram_bytes: Some(1_024 * 1_048_576),
                ..HardwareSnapshot::default()
            }),
        );
        runtime.resource_policy.max_resident_models = 1;
        runtime.resource_policy.idle_retention = std::time::Duration::ZERO;
        for id in ["alpha", "beta"] {
            runtime
                .models
                .register(ModelMetadata {
                    id: id.to_owned(),
                    name: format!("{id}.gguf"),
                    family: "test".to_owned(),
                    backend: "mock".to_owned(),
                    quantization: "test".to_owned(),
                    context_window: 4096,
                    memory_requirement_mb: if id == "alpha" { 1 } else { 64 },
                    capabilities: vec!["chat".to_owned()],
                    status: ModelStatus::Registered,
                    checksum: None,
                    vision_projector_location: None,
                    location: root.join(format!("{id}.gguf")).display().to_string(),
                })
                .expect("register model");
        }
        runtime.model_load("alpha").expect("alpha load");
        runtime
            .resource_policy
            .pinned_models
            .insert("alpha".to_owned());
        let pinned_error = runtime.generate(GenerationRequest {
            request_id: "pinned-rejection".to_owned(),
            model_id: "beta".to_owned(),
            prompt: "hello".to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        });
        assert!(matches!(
            pinned_error,
            Err(oid_shared::RuntimeError::ResourceAdmission { .. })
        ));
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"alpha".to_owned()));
        runtime.resource_policy.pinned_models.clear();
        let first = runtime
            .generate(GenerationRequest {
                request_id: "active".to_owned(),
                model_id: "alpha".to_owned(),
                prompt: "hello".to_owned(),
                content: Vec::new(),
                options: GenerationOptions::default(),
                structured_output: None,
            })
            .expect("active generation");
        let queued = runtime
            .generate(GenerationRequest {
                request_id: "queued".to_owned(),
                model_id: "alpha".to_owned(),
                prompt: "queued".to_owned(),
                content: Vec::new(),
                options: GenerationOptions::default(),
                structured_output: None,
            })
            .expect("queued generation");
        runtime.cancel_generation_for("queued");
        assert_eq!(runtime.snapshot().pending_requests, 0);
        first.cancel();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            assert!(!remaining.is_zero(), "active generation did not terminate");
            match first.recv_timeout(remaining) {
                Ok(
                    GenerationMessage::Completed(_)
                    | GenerationMessage::Cancelled(_)
                    | GenerationMessage::Failed(_),
                ) => break,
                Ok(GenerationMessage::Token(_)) => {}
                Err(error) => panic!("active generation did not terminate: {error}"),
            }
        }
        let queued_message = queued
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("queued generation did not terminate");
        assert!(matches!(
            queued_message,
            GenerationMessage::Completed(_)
                | GenerationMessage::Cancelled(_)
                | GenerationMessage::Failed(_)
        ));
        let active_deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while runtime.snapshot().active_requests != 0 {
            assert!(
                std::time::Instant::now() < active_deadline,
                "active generation slot was not released"
            );
            std::thread::yield_now();
        }
        assert_eq!(runtime.eviction_candidate("beta").as_deref(), Some("alpha"));
        let request = |id: &str| GenerationRequest {
            request_id: format!("request-{id}"),
            model_id: id.to_owned(),
            prompt: "hello".to_owned(),
            content: Vec::new(),
            options: GenerationOptions {
                max_tokens: 1,
                ..GenerationOptions::default()
            },
            structured_output: None,
        };
        let stream = runtime.generate(request("beta")).expect("beta recovers");
        stream.cancel();
        let _ = stream.recv_timeout(std::time::Duration::from_secs(2));
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"beta".to_owned()));
        assert_eq!(
            runtime.model_inspect("alpha").expect("alpha").status,
            ModelStatus::Registered
        );

        let stream = runtime.generate(request("alpha")).expect("alpha reloads");
        stream.cancel();
        let _ = stream.recv_timeout(std::time::Duration::from_secs(2));
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"alpha".to_owned()));
        assert_eq!(
            runtime.model_inspect("beta").expect("beta").status,
            ModelStatus::Registered
        );

        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn unload_rejects_nonresident_model_and_repairs_stale_loaded_status() {
        let root = temporary_root("unload-stale-status");
        std::fs::create_dir_all(&root).expect("create test root");
        let runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "qwen2.5-0.5b-instruct-q4_k_m".to_owned(),
                name: "qwen2.5-0.5b-instruct-q4_k_m.gguf".to_owned(),
                family: "qwen".to_owned(),
                backend: "mock".to_owned(),
                quantization: "q4".to_owned(),
                context_window: 4096,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Loaded,
                checksum: None,
                vision_projector_location: None,
                location: root.join("qwen.gguf").display().to_string(),
            })
            .expect("register stale model");

        let error = runtime
            .model_unload("qwen2.5-0.5b-instruct-q4_k_m")
            .expect_err("stale status must not report a successful unload");
        assert!(error.to_string().contains("is not resident"));
        assert_eq!(
            runtime
                .model_inspect("qwen2.5-0.5b-instruct-q4_k_m")
                .expect("model remains registered")
                .status,
            ModelStatus::Registered
        );
        assert_eq!(runtime.model_list()[0].status, ModelStatus::Registered);
        assert_eq!(runtime.snapshot().loaded_models, Vec::<String>::new());
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn unload_reports_pinned_and_active_lifecycle_blocks_explicitly() {
        let root = temporary_root("unload-blocked");
        std::fs::create_dir_all(&root).expect("create test root");
        let mut runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(MockBackend),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "qwen".to_owned(),
                name: "qwen.gguf".to_owned(),
                family: "qwen".to_owned(),
                backend: "mock".to_owned(),
                quantization: "q4".to_owned(),
                context_window: 4096,
                memory_requirement_mb: 1,
                capabilities: vec!["text".to_owned()],
                status: ModelStatus::Registered,
                checksum: None,
                vision_projector_location: None,
                location: root.join("qwen.gguf").display().to_string(),
            })
            .expect("register model");
        runtime.model_load("qwen").expect("load model");

        runtime
            .resource_policy
            .pinned_models
            .insert("qwen".to_owned());
        let pinned = runtime
            .model_unload("qwen")
            .expect_err("pinned model must not unload");
        assert!(pinned.to_string().contains("pinned"));
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"qwen".to_owned()));

        runtime.resource_policy.pinned_models.clear();
        runtime
            .generation_memory
            .lock()
            .expect("active lock")
            .active = Some(super::ActiveGeneration {
            request_id: "client-request".to_owned(),
            generation_id: "generation-1".to_owned(),
            model_id: "qwen".to_owned(),
            cancellation: Arc::new(AtomicBool::new(false)),
            context_bytes: 0,
        });
        let active = runtime
            .model_unload("qwen")
            .expect_err("active model must not unload");
        assert!(active.to_string().contains("generation is active"));
        assert!(runtime
            .snapshot()
            .loaded_models
            .contains(&"qwen".to_owned()));
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    #[test]
    fn multiple_resident_models_are_independently_loadable_and_unloadable() {
        let root = std::env::temp_dir().join(format!(
            "oid-runtime-multi-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create root");
        let bus = EventBus::new();
        let runtime = MarinaRuntime::start_with_backend(
            RuntimeConfig {
                model_directory: Some(root.join("models")),
                registry_path: Some(root.join("registry.db")),
                ..RuntimeConfig::default()
            },
            bus,
            Box::new(MockBackend),
        );
        for id in ["alpha", "beta"] {
            runtime
                .models
                .register(ModelMetadata {
                    id: id.to_owned(),
                    name: format!("{id}.gguf"),
                    family: "test".to_owned(),
                    backend: "mock".to_owned(),
                    quantization: "test".to_owned(),
                    context_window: 4096,
                    memory_requirement_mb: 1,
                    capabilities: vec!["chat".to_owned()],
                    status: ModelStatus::Registered,
                    checksum: None,
                    vision_projector_location: None,
                    location: root.join(format!("{id}.gguf")).display().to_string(),
                })
                .expect("register model");
            runtime.model_load(id).expect("load model");
        }
        assert_eq!(
            runtime.snapshot().loaded_models,
            vec!["alpha".to_owned(), "beta".to_owned()]
        );
        let snapshot = runtime.snapshot();
        assert_eq!(snapshot.resident_models.len(), 2);
        assert_eq!(snapshot.pending_requests, 0);
        assert_eq!(snapshot.active_requests, 0);
        assert!(snapshot
            .resident_models
            .iter()
            .all(|model| model.memory_bytes == Some(1_048_576)));
        runtime.model_unload("alpha").expect("unload alpha");
        assert_eq!(runtime.snapshot().loaded_models, vec!["beta".to_owned()]);
        runtime.model_unload("beta").expect("unload beta");
        assert_eq!(runtime.snapshot().loaded_models, Vec::<String>::new());
        std::fs::remove_dir_all(root).expect("remove test data");
    }

    use crate::backends::{Backend, BackendDescriptor, BackendHealth, LoadedModel, StreamChunk};
    use oid_shared::RuntimeError;

    #[cfg(unix)]
    #[test]
    #[allow(clippy::too_many_lines)]
    fn supervised_worker_exit_releases_model_and_context_and_keeps_other_model() {
        let root = temporary_root("supervised-worker");
        let mut runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(root),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(crate::native_worker::SupervisedBackend::fixture()),
            HardwareService::from_snapshot(HardwareSnapshot {
                available_ram_bytes: Some(4 * 1_073_741_824),
                accelerator_devices: vec![oid_model_runner::DeviceCapability {
                    backend: oid_model_runner::ExecutionBackend::Cpu,
                    name: "portable CPU".to_owned(),
                    compiled: true,
                    available: true,
                    free_memory_bytes: None,
                    total_memory_bytes: None,
                    shared_memory: Some(true),
                }],
                ..HardwareSnapshot::default()
            }),
        );
        for id in ["alpha", "beta"] {
            runtime
                .models
                .register(ModelMetadata {
                    id: id.to_owned(),
                    name: id.to_owned(),
                    family: "fixture".to_owned(),
                    backend: "llama.cpp".to_owned(),
                    quantization: "fixture".to_owned(),
                    context_window: 4096,
                    memory_requirement_mb: 1,
                    capabilities: Vec::new(),
                    status: ModelStatus::Registered,
                    checksum: None,
                    location: "unused.gguf".to_owned(),
                    vision_projector_location: None,
                })
                .unwrap();
            runtime.model_load(id).unwrap();
        }
        runtime
            .resource_policy
            .pinned_models
            .insert("beta".to_owned());
        assert_eq!(
            runtime
                .accounting(&runtime.hardware.snapshot())
                .unwrap()
                .resident_worker_host_reserve_bytes,
            128 * 1_048_576
        );
        let request = |id: &str, prompt: &str| GenerationRequest {
            request_id: format!("{id}-{prompt}"),
            model_id: id.to_owned(),
            prompt: prompt.to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        };
        let stream = runtime.generate(request("alpha", "abort")).unwrap();
        let wait = Duration::from_secs(3);
        assert!(
            matches!(stream.recv_timeout(wait), Ok(GenerationMessage::Token(token)) if token == "owned chunk")
        );
        assert!(matches!(
            stream.recv_timeout(wait),
            Ok(GenerationMessage::Failed(RuntimeError::NativeBackend(_)))
        ));
        assert!(
            stream.recv_timeout(wait).is_err(),
            "faulted stream must have one terminal message"
        );
        assert_eq!(
            runtime.models.inspect("alpha").unwrap().status,
            ModelStatus::Registered
        );
        {
            let memory = runtime.generation_memory.lock().unwrap();
            assert!(memory.active.is_none());
            assert_eq!(memory.model_context_bound("alpha"), 0);
        }
        assert_eq!(runtime.snapshot().loaded_models, ["beta"]);
        assert!(runtime
            .model_unload("beta")
            .unwrap_err()
            .to_string()
            .contains("pinned"));
        assert_eq!(
            runtime
                .accounting(&runtime.hardware.snapshot())
                .unwrap()
                .resident_worker_host_reserve_bytes,
            64 * 1_048_576
        );
        let next = runtime.generate(request("beta", "normal")).unwrap();
        assert!(matches!(
            next.recv_timeout(wait),
            Ok(GenerationMessage::Token(_))
        ));
        assert!(
            matches!(next.recv_timeout(wait), Ok(GenerationMessage::Completed(result)) if result.request_id == "beta-normal")
        );
        assert!(
            runtime
                .generation_memory
                .lock()
                .unwrap()
                .model_context_bound("beta")
                > 0
        );
        runtime.model_load("alpha").unwrap();
        let restored = runtime.generate(request("alpha", "normal")).unwrap();
        assert!(matches!(
            restored.recv_timeout(wait),
            Ok(GenerationMessage::Token(_))
        ));
        assert!(matches!(
            restored.recv_timeout(wait),
            Ok(GenerationMessage::Completed(_))
        ));
        assert_eq!(
            runtime
                .generation_memory
                .lock()
                .unwrap()
                .model_context_bound("beta"),
            0
        );
        assert_eq!(runtime.snapshot().loaded_models, ["alpha", "beta"]);
    }

    struct FailingWorker;
    impl Backend for FailingWorker {
        fn descriptor(&self) -> BackendDescriptor {
            MockBackend.descriptor()
        }
        fn initialize(&self) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn shutdown(&self) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn health(&self) -> BackendHealth {
            BackendHealth::Healthy
        }
        fn list_models(&self) -> Result<Vec<String>, RuntimeError> {
            Ok(Vec::new())
        }
        fn load_model(&self, model: &ModelMetadata) -> Result<LoadedModel, RuntimeError> {
            MockBackend.load_model(model)
        }
        fn unload_model(&self, _id: &str) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn reset_context(&self, _id: &str) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn cancel_generation(&self, id: &str) -> Result<(), RuntimeError> {
            MockBackend.cancel_generation(id)
        }
        fn embeddings(
            &self,
            request: &crate::backends::EmbeddingsRequest,
        ) -> Result<crate::backends::EmbeddingsResult, RuntimeError> {
            MockBackend.embeddings(request)
        }
        fn tool_support(&self, id: &str) -> crate::backends::ToolSupport {
            MockBackend.tool_support(id)
        }
        fn generate_stream(
            &self,
            request: &crate::backends::GenerationRequest,
        ) -> Result<Vec<StreamChunk>, RuntimeError> {
            assert_ne!(request.request_id, "fault", "synthetic worker unwind");
            MockBackend.generate_stream(request)
        }
    }
    #[test]
    fn worker_unwind_fails_its_request_and_releases_admission() {
        let runtime = MarinaRuntime::start_with_backend_and_hardware(
            RuntimeConfig {
                model_directory: Some(temporary_root("worker-fault")),
                ..RuntimeConfig::default()
            },
            EventBus::new(),
            Box::new(FailingWorker),
            HardwareService::from_snapshot(HardwareSnapshot {
                available_ram_bytes: Some(4 * 1_073_741_824),
                ..HardwareSnapshot::default()
            }),
        );
        runtime
            .models
            .register(ModelMetadata {
                id: "worker-fixture".to_owned(),
                name: "worker-fixture".to_owned(),
                family: "fixture".to_owned(),
                backend: "mock".to_owned(),
                quantization: "fixture".to_owned(),
                context_window: 4096,
                memory_requirement_mb: 1,
                capabilities: Vec::new(),
                status: ModelStatus::Registered,
                checksum: None,
                location: "unused.gguf".to_owned(),
                vision_projector_location: None,
            })
            .unwrap();
        let request = |id: &str| GenerationRequest {
            request_id: id.to_owned(),
            model_id: "worker-fixture".to_owned(),
            prompt: "synthetic".to_owned(),
            content: Vec::new(),
            options: GenerationOptions::default(),
            structured_output: None,
        };
        let stream = runtime.generate(request("fault")).unwrap();
        assert!(matches!(
            stream.recv_timeout(Duration::from_secs(2)).unwrap(),
            GenerationMessage::Failed(RuntimeError::NativeBackend(message)) if message.contains("unwound")
        ));
        {
            let memory = runtime.generation_memory.lock().unwrap();
            assert!(memory.active.is_none());
            assert_eq!(memory.model_context_bound("worker-fixture"), 0);
        }
        let next = runtime.generate(request("next")).unwrap();
        assert!(matches!(
            next.recv_timeout(Duration::from_secs(2)),
            Ok(GenerationMessage::Token(_))
        ));
        assert!(matches!(
            next.recv_timeout(Duration::from_secs(2)),
            Ok(GenerationMessage::Completed(_))
        ));
    }
}
