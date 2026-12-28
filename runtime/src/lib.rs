//! Intelligent Runtime foundation.
//!
//! Phase 1 defines the control-plane boundaries and startup lifecycle. It does
//! not implement inference, backend integration, Linux operations, or hardware
//! probing.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod api;
pub mod auth;
pub mod backends;
pub mod config;
pub mod core;
pub mod generation;
mod gguf;
pub mod hardware;
mod layer_split;
pub mod lifecycle;
pub mod logging;
pub mod models;
pub mod native_llama;
#[cfg(unix)]
mod native_worker;
pub mod security;
pub mod service;
mod service_pressure;
pub mod training;

pub use api::{ResidentModelSnapshot, RuntimeApi, RuntimeService, RuntimeSnapshot};
pub use backends::{
    Backend, BackendDescriptor, BackendHealth, BackendManager, BackendSummary, LoadedModel,
    MockBackend,
};
pub use core::Runtime;
pub use generation::{
    ContentPart, GenerationMessage, GenerationOptions, GenerationRequest, GenerationResult,
    GenerationStatistics, GenerationStream, GenerationTermination, ImageInput, StructuredOutput,
};
pub use hardware::{HardwareService, HardwareSnapshot};
pub use models::{ModelAcquirer, ModelMetadata, ModelRegistry, ModelStatus};
pub use native_llama::LlamaCppAdapter;
pub use oid_shared::{LifecycleState, RuntimeConfig, RuntimeError, RuntimeEvent, RuntimeStatus};
pub use service::{MarinaRuntime, ResourcePolicy};
pub use training::{
    DatasetDiagnostic, DatasetError, DatasetFormat, DatasetImportRequest, DatasetLimits,
    DatasetRegistry, DatasetValidationReport, DatasetVersion, TrainingBackendCapabilities,
    TrainingConfig, TrainingJobState, TrainingMethod,
};

// Shared serving facts contain no engine-native handles.
pub use oid_model_runner::{
    CacheStrategy, ExecutionBackend, ExpertInfo, ModelProfile, ReasoningFormat, ToolFormat,
};

pub use oid_model_runner::output::{ParsedText, ReasoningStreamParser};
