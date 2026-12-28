//! Public runtime API boundary.

use crate::generation::{GenerationRequest, GenerationStream};
use crate::{
    backends::{BackendHealth, BackendSummary, EmbeddingsRequest, EmbeddingsResult, ToolSupport},
    hardware::{HardwareSnapshot, ModelStorageCapacity},
    models::ModelMetadata,
    RuntimeStatus,
};
use oid_shared::{EventBus, RuntimeEvent};

/// Configured RAM and dedicated VRAM controls used by admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryBudgets {
    /// Aggregate host RAM budget in bytes.
    pub host_bytes: Option<u64>,
    /// Dedicated VRAM budget in bytes.
    pub dedicated_vram_bytes: Option<u64>,
    /// Host safety margin in bytes.
    pub host_reserve_bytes: u64,
    /// Dedicated VRAM safety margin in bytes.
    pub vram_reserve_bytes: u64,
    /// Estimated model load peak as a percentage of the registered size.
    pub load_peak_percent: u64,
    /// Configured allowance for runtime overhead outside weights and KV.
    pub runtime_overhead_bytes: u64,
}

/// Serving estimates and logical reservations. Pool estimates are admission
/// bounds and are not additive when native placement is unknown.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ResourceAccounting {
    /// Sum of known resident weight sizes, counted once per model.
    pub resident_weight_bytes: u64,
    /// Estimated process overhead reserved for each admitted worker.
    pub worker_host_reserve_per_model_bytes: u64,
    /// Estimated overhead for all currently resident process workers.
    pub resident_worker_host_reserve_bytes: u64,
    /// Models without a known weight size.
    pub resident_weights_unknown: usize,
    /// Conservative dedicated VRAM weight bound, excluding known shared pools.
    pub dedicated_vram_weight_bound_bytes: u64,
    /// Context upper bound for resident models that may use dedicated VRAM.
    pub dedicated_vram_context_bound_bytes: u64,
    /// Observed per-model VRAM subtotal, only when every relevant value is known.
    pub observed_dedicated_vram_bytes: Option<u64>,
    /// Best-effort high-water context estimates outside the active reservation.
    pub retained_context_bytes: u64,
    /// Active context reservation including any retained estimate for that model.
    pub active_context_bytes: u64,
    /// Peak weights and initial context reserved for a load in progress.
    pub active_load_bytes: u64,
}

/// Status of a memory pool relative to configured pressure margins.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MemoryPressure {
    /// Reliable headroom is at or above the relevant threshold.
    Normal,
    /// Reliable headroom is below the pressure or hysteresis exit threshold.
    Pressured,
    /// A previous reading exists but current capacity is unavailable.
    Stale,
    /// No usable reading has been observed.
    #[default]
    Unknown,
}

impl MemoryPressure {
    /// Stable diagnostics label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Pressured => "pressured",
            Self::Stale => "stale",
            Self::Unknown => "unknown",
        }
    }
}

/// Pressure status and telemetry for one memory pool.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PressurePool {
    /// Most recent usable reading, absent when current evidence is stale or unknown.
    pub available_bytes: Option<u64>,
    /// Classified pressure state.
    pub status: MemoryPressure,
    /// Age of the most recent known reading.
    pub last_known_age_ms: Option<u128>,
}

/// Request-driven pressure diagnostics. Admission uses live limits.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResourcePressure {
    /// Effective host pool pressure, including shared accelerators.
    pub host: PressurePool,
    /// Dedicated pools by backend and device label.
    pub dedicated_devices: Vec<(usize, String, String, PressurePool)>,
    /// Time remaining before a new pressure recovery may evict.
    pub cooldown_remaining_ms: u128,
    /// Most recent request-scoped recovery decision.
    pub last_decision: Option<String>,
}

/// Runtime resource diagnostics. Storage capacity is never inference memory.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResourceInventory {
    /// Host RAM and initialized device inventory from one observation.
    pub hardware: HardwareSnapshot,
    /// Filesystem capacity for the model-store directory, when known.
    pub model_storage: Option<ModelStorageCapacity>,
    /// RAM and VRAM controls when the service owns admission.
    pub budgets: Option<MemoryBudgets>,
    /// Configured placement, when available.
    pub placement: Option<oid_model_runner::PlacementRequest>,
    /// Active backend and the placement controls it exposes.
    pub backend: Option<crate::backends::BackendMemoryCapabilities>,
    /// Logical accounting, separate from process RSS and native device counters.
    pub accounting: Option<ResourceAccounting>,
    /// CPU worker policy for the next new context, when provided.
    pub threads: Option<oid_model_runner::execution_config::ThreadPlan>,
    /// Read-only backend and device evidence collected for adaptation.
    pub adaptation: Option<serde_json::Value>,
}

/// One static placement option considered for a registered model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlacementCandidate {
    /// Stable candidate name.
    pub mode: &'static str,
    /// Selected execution backend when determinable.
    pub backend: Option<oid_model_runner::ExecutionBackend>,
    /// Requested static layer limit, when applicable.
    pub gpu_layers: Option<u32>,
    /// Whether the candidate passes conservative admission. Unknown is explicit.
    pub admissible: Option<bool>,
    /// Reason for the result, including which estimates or restrictions apply.
    pub reason: String,
}

/// Bounded model metadata and advisory CPU context capacity for a load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelPlacementEvidence {
    /// Reported architecture from the artifact header.
    pub architecture: Option<String>,
    /// Reported quantization from the artifact header.
    pub quantization: Option<&'static str>,
    /// Dense or expert architecture evidence, when explicitly available.
    pub experts: Option<oid_model_runner::ExpertInfo>,
    /// Context ceiling declared by the model.
    pub declared_context_tokens: Option<u32>,
    /// Scoped attention KV payload estimate, when supported.
    pub kv_bytes_per_token: Option<u64>,
    /// Registered weight estimate used for admission.
    pub estimated_weight_bytes: u64,
    /// Context used by the existing load preflight.
    pub load_preflight_context_tokens: u32,
    /// Advisory host-only token budget; never applied to a request.
    pub estimated_cpu_context_token_budget: Option<u32>,
}

/// Read-only placement plan from one hardware and accounting snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlacementRecommendation {
    /// Candidates in stable presentation order.
    pub candidates: Vec<PlacementCandidate>,
    /// Recommended candidate name, when admission has a result.
    pub recommended: Option<&'static str>,
    /// Whether resource-driven CPU fallback is enabled for future loads.
    pub adaptive_fallback_enabled: bool,
    /// Model evidence, when available for this plan.
    pub model: Option<ModelPlacementEvidence>,
    /// Live execution validation. Preview settings are never replayed on load.
    pub execution: Option<ExecutionConfiguration>,
    /// Why a preview could not produce an executable configuration.
    pub execution_rejection: Option<String>,
}

/// Existing placement plan paired with an optional read-only split preview.
pub type PlacementDiagnostics = (PlacementRecommendation, Option<serde_json::Value>);

/// Execution settings evaluated against current hardware and admission policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionConfiguration {
    /// Operator request before any permitted fallback.
    pub requested: oid_model_runner::PlacementRequest,
    /// Frozen request passed to the backend.
    pub selected: oid_model_runner::PlacementRequest,
    /// Accelerator identity checked at load, when applicable.
    pub device: Option<String>,
    /// Settings used for contexts created for the model.
    pub settings: oid_model_runner::execution_config::ExecutionSettings,
    /// Context reserved at load without changing any generation request.
    pub preflight_context_tokens: u32,
    /// Configured host RAM ceiling.
    pub host_budget_bytes: Option<u64>,
    /// Configured dedicated VRAM ceiling.
    pub vram_budget_bytes: Option<u64>,
    /// Alternatives considered in deterministic order.
    pub decisions: Vec<PlacementCandidate>,
    /// Reason a policy-authorized CPU fallback was selected.
    pub fallback_reason: Option<String>,
    /// Estimated and reserved bytes for a validated automatic partial offload.
    pub automatic_offload: Option<AutomaticOffload>,
}

/// Conservative admission evidence for a static partial GPU load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AutomaticOffload {
    /// Validated bytes in the artifact's tensor payload.
    pub tensor_payload_bytes: u64,
    /// Largest-group weight envelope, including non-layer tensors and artifact overhead.
    pub gpu_weight_bound_bytes: u64,
    /// Host weight envelope retained even when layers are offloaded.
    pub host_weight_bound_bytes: u64,
    /// Full context estimate, with no assumed per-layer GPU/host division.
    pub context_reservation_bytes: u64,
    /// Required device headroom including context, runtime overhead and reserves.
    pub required_free_vram_bytes: u64,
}

/// Deterministic service data used by clients such as the Phase 2 console.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSnapshot {
    /// Runtime health label.
    pub health: &'static str,
    /// Active backend label.
    pub backend: String,
    /// Number of installed models.
    pub models: usize,
    /// Display value for available memory.
    pub memory: String,
    /// Currently loaded model, if any.
    pub loaded_model: Option<String>,
    /// All resident models in stable identifier order.
    pub loaded_models: Vec<String>,
    /// Resident model details reported by the runtime-owned scheduler.
    pub resident_models: Vec<ResidentModelSnapshot>,
    /// Number of requests waiting for the single active generation slot.
    pub pending_requests: usize,
    /// Number of active generations.
    pub active_requests: usize,
    /// Configured maximum FIFO queue capacity.
    pub queue_capacity: usize,
    /// Whether bounded automatic idle-model eviction is enabled.
    pub automatic_eviction: bool,
    /// Configured idle retention in seconds.
    pub idle_retention_seconds: u64,
    /// Seconds since the mock/runtime service started.
    pub uptime_seconds: u64,
    /// Backend-reported library information.
    pub backend_version: Option<String>,
    /// Memory used by the loaded model.
    pub model_memory_bytes: Option<u64>,
    /// Whether a generation is currently active.
    pub generating: bool,
    /// Current generation throughput.
    pub current_tokens_per_second: Option<f64>,
    /// Current context usage.
    pub loaded_context: Option<u64>,
    /// CPU threads used for inference, when known.
    pub inference_threads: Option<u32>,
}

/// Truthful scheduler-owned information about one resident model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResidentModelSnapshot {
    /// Registered model identifier.
    pub id: String,
    /// Backend-reported or registry-estimated resident bytes, when measurable.
    pub memory_bytes: Option<u64>,
    /// Host memory attributable to the model, when measured.
    pub host_memory_bytes: Option<u64>,
    /// Dedicated device memory attributable to the model, when measured.
    pub gpu_memory_bytes: Option<u64>,
    /// Requested placement policy.
    pub requested_placement: Option<String>,
    /// Backend selected successfully for this resident model.
    pub selected_backend: Option<String>,
    /// Selected device label, when known.
    pub execution_device: Option<String>,
    /// Requested GPU layer count.
    pub gpu_layers_requested: Option<u32>,
    /// Actual GPU layer count, only when verified.
    pub gpu_layers_offloaded: Option<u32>,
    /// Whether an observable fallback was applied.
    pub fallback_applied: bool,
    /// Original reason for fallback.
    pub fallback_reason: Option<String>,
    /// Model load duration in milliseconds, when measured.
    pub load_duration_ms: Option<u128>,
    /// Seconds since the runtime last used this resident model.
    pub idle_seconds: u64,
}

/// Runtime-facing service contract used by clients.
pub trait RuntimeService: Send + Sync {
    /// Return the current runtime lifecycle status.
    fn status(&self) -> RuntimeStatus;
    /// Return deterministic service information.
    fn snapshot(&self) -> RuntimeSnapshot;
    /// List registered backend descriptors.
    fn backend_list(&self) -> Vec<BackendSummary>;
    /// Return backend health by identifier.
    fn backend_health(&self, id: &str) -> Option<BackendHealth>;
    /// List registered model metadata.
    fn model_list(&self) -> Vec<ModelMetadata>;
    /// Inspect model metadata by identifier.
    fn model_inspect(&self, id: &str) -> Option<ModelMetadata>;
    /// Pull or import a local/remote GGUF artifact and register it.
    ///
    /// # Errors
    ///
    /// Returns an error when acquisition, validation, checksum verification,
    /// or registry persistence fails.
    fn model_pull(
        &self,
        source: &str,
        model_id: Option<&str>,
        checksum: Option<&str>,
    ) -> Result<ModelMetadata, oid_shared::RuntimeError>;
    /// Load a registered model through the active backend.
    ///
    /// # Errors
    ///
    /// Returns an error when the model is unknown or the backend rejects it.
    fn model_load(&self, id: &str) -> Result<(), oid_shared::RuntimeError>;
    /// Pair a registered text model with a local GGUF vision projector.
    ///
    /// Pass `None` to remove an existing projector pairing. A resident model
    /// must be unloaded before its pairing can be changed.
    ///
    /// # Errors
    ///
    /// Returns an error when the model or projector is invalid, the model is
    /// resident, or registry persistence fails.
    fn model_set_vision_projector(
        &self,
        id: &str,
        projector_path: Option<&str>,
    ) -> Result<(), oid_shared::RuntimeError> {
        let _ = (id, projector_path);
        Err(oid_shared::RuntimeError::NotImplemented(
            "vision projector configuration",
        ))
    }
    /// Unload the active model.
    ///
    /// # Errors
    ///
    /// Returns an error when the model is not loaded or the backend rejects it.
    fn model_unload(&self, id: &str) -> Result<(), oid_shared::RuntimeError>;
    /// Drop any retained prompt/KV state for a resident model.
    ///
    /// # Errors
    ///
    /// Returns an error when the model is not resident or cannot be reset
    /// safely.
    fn reset_context(&self, _id: &str) -> Result<(), oid_shared::RuntimeError> {
        Err(oid_shared::RuntimeError::NotImplemented(
            "inference context reset",
        ))
    }
    /// Count tokens using the active backend tokenizer.
    ///
    /// # Errors
    ///
    /// Returns an error when no tokenizer is available or tokenization fails.
    fn tokenize(&self, text: &str) -> Result<usize, oid_shared::RuntimeError>;
    /// Compute an embedding vector through the active backend.
    ///
    /// # Errors
    ///
    /// Returns an authentication, admission, or backend capability error when
    /// the active runtime cannot compute embeddings.
    fn embeddings(
        &self,
        request: &EmbeddingsRequest,
    ) -> Result<EmbeddingsResult, oid_shared::RuntimeError> {
        let _ = request;
        Err(oid_shared::RuntimeError::NotImplemented("embeddings"))
    }
    /// Inspect a resident model without loading it. Unknown backends return None.
    fn model_profile(&self, _model_id: &str) -> Option<oid_model_runner::ModelProfile> {
        None
    }
    /// Report whether the active backend can execute structured tool calls.
    fn tool_support(&self, _model_id: &str) -> ToolSupport {
        ToolSupport {
            supported: false,
            reason: "tool calls are not supported by the active backend".to_owned(),
        }
    }
    /// Start an independent non-blocking generation.
    ///
    /// # Errors
    ///
    /// Returns an error when no model is loaded or generation cannot be admitted.
    fn generate(
        &self,
        request: GenerationRequest,
    ) -> Result<GenerationStream, oid_shared::RuntimeError>;
    /// Cancel the active generation, if one exists.
    fn cancel_generation(&self);
    /// Cancel a specific generation by its request identifier.
    fn cancel_generation_for(&self, request_id: &str) {
        let _ = request_id;
        self.cancel_generation();
    }
    /// Return the independent Marina generation ID for an active request.
    fn active_generation_id(&self, _request_id: &str) -> Option<String> {
        None
    }
    /// Return normalized hardware information.
    fn hardware(&self) -> HardwareSnapshot;
    /// Return resource diagnostics without loading models.
    fn resource_inventory(&self) -> ResourceInventory {
        ResourceInventory {
            hardware: self.hardware(),
            ..ResourceInventory::default()
        }
    }
    /// Classify pressure from the hardware snapshot used for the resource inventory.
    fn resource_pressure(&self, _hardware: &HardwareSnapshot) -> Option<ResourcePressure> {
        None
    }
    /// Evaluate static placement options for a registered model without loading it.
    ///
    /// # Errors
    ///
    /// Returns an error if the model is unknown or planning is unavailable.
    fn placement_recommendation(
        &self,
        _id: &str,
    ) -> Result<PlacementRecommendation, oid_shared::RuntimeError> {
        Err(oid_shared::RuntimeError::NotImplemented(
            "placement recommendation",
        ))
    }
    /// Return the existing placement plan and any disabled layer-split preview.
    ///
    /// # Errors
    /// Returns an error if the model is unknown or planning is unavailable.
    fn placement_diagnostics(
        &self,
        id: &str,
    ) -> Result<PlacementDiagnostics, oid_shared::RuntimeError> {
        self.placement_recommendation(id).map(|plan| (plan, None))
    }
    /// Configuration committed for a resident model, when supported by its adapter.
    fn applied_execution(&self, _id: &str) -> Option<ExecutionConfiguration> {
        None
    }
    /// Return an event publisher handle.
    fn event_bus(&self) -> EventBus;
    /// Publish a command lifecycle sequence and return mock output.
    fn execute_command(&self, command: &str) -> String;
    /// Publish that the user is editing input.
    fn input_started(&self);
    /// Publish that the user stopped editing input.
    fn input_stopped(&self);
    /// Publish a shutdown event.
    fn stop(&self);
    /// Publish a single event for a client-side lifecycle action.
    fn publish(&self, event: RuntimeEvent) {
        self.event_bus().publish(&event);
    }
}

/// Read-only service API exposed by the runtime orchestrator.
pub trait RuntimeApi {
    /// Return the current service status.
    fn status(&self) -> RuntimeStatus;
}
