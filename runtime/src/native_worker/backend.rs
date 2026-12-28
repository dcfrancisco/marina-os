use super::{process::Worker, Command, Load, Reply, WORKER_ARG};
use crate::backends::{
    Backend, BackendDescriptor, BackendHealth, BackendMemoryCapabilities, EmbeddingsRequest,
    EmbeddingsResult, GenerationRequest, LoadedModel, StreamChunk, ToolSupport,
};
use crate::{GenerationStatistics, LlamaCppAdapter, ModelMetadata, ModelProfile, RuntimeError};
use oid_model_runner::{execution_config::current_execution_settings, PlacementRequest};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command as Process;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const STARTUP: Duration = Duration::from_secs(5);
const LOAD: Duration = Duration::from_secs(300);
const RPC: Duration = Duration::from_secs(30);

struct Resident {
    worker: Mutex<Worker>,
    profile: Option<ModelProfile>,
    tools: ToolSupport,
}

pub(crate) struct SupervisedBackend {
    executable: PathBuf,
    request_timeout: Duration,
    residents: Mutex<BTreeMap<String, Arc<Resident>>>,
    #[cfg(test)]
    fixture: bool,
}

impl SupervisedBackend {
    pub(crate) fn new(executable: PathBuf, request_timeout: Duration) -> Self {
        Self {
            executable,
            request_timeout,
            residents: Mutex::default(),
            #[cfg(test)]
            fixture: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self {
            fixture: true,
            ..Self::new(PathBuf::from("python3"), Duration::from_secs(2))
        }
    }

    fn resident(&self, id: &str) -> Result<Arc<Resident>, RuntimeError> {
        self.residents
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?
            .get(id)
            .cloned()
            .ok_or_else(|| RuntimeError::ModelNotFound(id.to_owned()))
    }

    fn load(&self, load: Load) -> Result<LoadedModel, RuntimeError> {
        let id = load.model.id.clone();
        let mut residents = self
            .residents
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?;
        if residents.contains_key(&id) {
            return Err(RuntimeError::ModelLifecycle(
                "model worker already exists".to_owned(),
            ));
        }

        // Execute the running daemon binary directly. No client input
        // controls the executable, arguments or inherited environment.
        let mut process = Process::new(&self.executable);
        process.arg(WORKER_ARG).env_clear();
        for name in [
            "HOME",
            "TMPDIR",
            "LD_LIBRARY_PATH",
            "DYLD_LIBRARY_PATH",
            "CUDA_VISIBLE_DEVICES",
            "NVIDIA_VISIBLE_DEVICES",
            "HIP_VISIBLE_DEVICES",
            "ROCR_VISIBLE_DEVICES",
            "GPU_DEVICE_ORDINAL",
            "GGML_VK_VISIBLE_DEVICES",
            "ZE_AFFINITY_MASK",
            "ONEAPI_DEVICE_SELECTOR",
            "TALVIK_QUALIFIED_GPU_BACKENDS",
            "TALVIK_MAX_CHECKPOINT_HOST_BYTES",
        ] {
            if let Some(value) = std::env::var_os(name) {
                process.env(name, value);
            }
        }
        #[cfg(test)]
        if self.fixture {
            process = Process::new(&self.executable);
            process.args(["-c", include_str!("fixture.py"), "backend"]);
        }
        let mut worker = Worker::spawn(process, &id, STARTUP)?;
        match worker.call(Command::Load(Box::new(load)), LOAD)? {
            Reply::Loaded {
                model,
                profile,
                tools,
            } if model.model_id == id => {
                residents.insert(
                    id,
                    Arc::new(Resident {
                        worker: Mutex::new(worker),
                        profile,
                        tools,
                    }),
                );
                Ok(model)
            }
            _ => Err(worker.fail("load reply does not match worker model ownership")),
        }
    }

    fn call<T>(
        &self,
        id: &str,
        command: Command,
        decode: impl FnOnce(Reply) -> Option<T>,
    ) -> Result<T, RuntimeError> {
        let resident = self.resident(id)?;
        let mut worker = resident
            .worker
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?;
        let reply = worker.call(command, RPC)?;
        decode(reply).ok_or_else(|| worker.fail("unexpected native worker command reply"))
    }
}

impl Backend for SupervisedBackend {
    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor {
            id: "llama.cpp".to_owned(),
            name: "llama.cpp (supervised)".to_owned(),
            version: "oid-model-runner-v1 / worker-v1".to_owned(),
            library_version: None,
        }
    }

    fn memory_capabilities(&self) -> Option<BackendMemoryCapabilities> {
        #[cfg(test)]
        if self.fixture {
            return Some(BackendMemoryCapabilities {
                id: "llama.cpp".to_owned(),
                static_gpu_layer_limit: true,
            });
        }
        LlamaCppAdapter::new().memory_capabilities()
    }

    fn initialize(&self) -> Result<(), RuntimeError> {
        #[cfg(test)]
        if self.fixture {
            return Ok(());
        }
        LlamaCppAdapter::new().initialize()
    }

    fn health(&self) -> BackendHealth {
        LlamaCppAdapter::new().health()
    }

    fn shutdown(&self) -> Result<(), RuntimeError> {
        for id in self.list_models()? {
            self.unload_model(&id)?;
        }
        Ok(())
    }

    fn list_models(&self) -> Result<Vec<String>, RuntimeError> {
        Ok(self
            .residents
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?
            .keys()
            .cloned()
            .collect())
    }

    fn worker_host_reserve_bytes(&self) -> u64 {
        64 * 1_048_576
    }

    fn take_lost_models(&self) -> Vec<String> {
        let Ok(mut residents) = self.residents.lock() else {
            return Vec::new();
        };
        let mut lost = Vec::new();
        residents.retain(|id, resident| {
            let reaped = resident
                .worker
                .try_lock()
                .is_ok_and(|mut worker| worker.reaped());
            if reaped {
                lost.push(id.clone());
            }
            !reaped
        });
        lost
    }

    fn load_model(&self, model: &ModelMetadata) -> Result<LoadedModel, RuntimeError> {
        let placement = crate::config::placement_config().map_err(RuntimeError::InvalidModel)?;
        self.load_model_with_placement(model, &placement.into())
    }

    fn load_model_with_placement(
        &self,
        model: &ModelMetadata,
        placement: &PlacementRequest,
    ) -> Result<LoadedModel, RuntimeError> {
        self.load(Load {
            model: model.clone(),
            placement: placement.clone(),
            settings: current_execution_settings().into(),
            device: None,
            minimum_free_vram: None,
        })
    }

    fn load_model_with_execution(
        &self,
        model: &ModelMetadata,
        plan: &crate::api::ExecutionConfiguration,
    ) -> Result<LoadedModel, RuntimeError> {
        self.load_model_with_execution_guard(model, plan, None)
    }

    fn load_model_with_execution_guard(
        &self,
        model: &ModelMetadata,
        plan: &crate::api::ExecutionConfiguration,
        minimum_free_vram: Option<u64>,
    ) -> Result<LoadedModel, RuntimeError> {
        self.load(Load {
            model: model.clone(),
            placement: plan.selected.clone(),
            settings: plan.settings.into(),
            device: plan.device.clone(),
            minimum_free_vram: minimum_free_vram.or_else(|| {
                plan.automatic_offload
                    .map(|estimate| estimate.required_free_vram_bytes)
            }),
        })
    }

    fn unload_model(&self, id: &str) -> Result<(), RuntimeError> {
        let mut residents = self
            .residents
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?;
        let resident = residents
            .get(id)
            .ok_or_else(|| RuntimeError::ModelNotFound(id.to_owned()))?;
        let mut worker = resident
            .worker
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?;
        let result = worker.shutdown();
        if worker.reaped() {
            drop(worker);
            residents.remove(id);
            return Ok(());
        }
        result
    }

    fn reset_context(&self, id: &str) -> Result<(), RuntimeError> {
        self.call(id, Command::Reset, |reply| {
            matches!(reply, Reply::Ack).then_some(())
        })
    }

    fn supports_structured_output(&self) -> bool {
        LlamaCppAdapter::native_available()
    }

    fn generate_stream(
        &self,
        request: &GenerationRequest,
    ) -> Result<Vec<StreamChunk>, RuntimeError> {
        let mut chunks = Vec::new();
        self.generate_streaming(
            request,
            &mut |text| {
                chunks.push(StreamChunk {
                    request_id: request.request_id.clone(),
                    text: text.to_owned(),
                    done: false,
                });
                true
            },
            &AtomicBool::new(false),
        )?;
        chunks.push(StreamChunk {
            request_id: request.request_id.clone(),
            text: String::new(),
            done: true,
        });
        Ok(chunks)
    }

    fn generate_streaming(
        &self,
        request: &GenerationRequest,
        callback: &mut dyn FnMut(&str) -> bool,
        cancellation: &AtomicBool,
    ) -> Result<GenerationStatistics, RuntimeError> {
        let resident = self.resident(&request.model_id)?;
        let mut worker = resident
            .worker
            .lock()
            .map_err(|_| RuntimeError::BackendManagerUnavailable)?;
        worker.generate(
            request.clone(),
            callback,
            cancellation,
            self.request_timeout,
        )
    }

    fn cancel_generation(&self, _: &str) -> Result<(), RuntimeError> {
        // The runtime scheduler owns the request token passed to generate_streaming.
        Ok(())
    }

    fn tokenize(&self, text: &str) -> Result<usize, RuntimeError> {
        let id = self.list_models()?.into_iter().next().ok_or_else(|| {
            RuntimeError::Tokenization("there is no resident native worker".to_owned())
        })?;
        self.call(&id, Command::Tokenize(text.to_owned()), |reply| {
            if let Reply::TokenCount(count) = reply {
                Some(count)
            } else {
                None
            }
        })
    }

    fn embeddings(&self, request: &EmbeddingsRequest) -> Result<EmbeddingsResult, RuntimeError> {
        self.call(
            &request.model_id,
            Command::Embed(request.clone()),
            |reply| {
                if let Reply::Embedding(vector) = reply {
                    Some(vector)
                } else {
                    None
                }
            },
        )
    }

    fn embedding_token_count(
        &self,
        request: &EmbeddingsRequest,
    ) -> Result<Option<u32>, RuntimeError> {
        self.call(
            &request.model_id,
            Command::EmbeddingTokens(request.clone()),
            |reply| {
                if let Reply::EmbeddingTokens(count) = reply {
                    Some(count)
                } else {
                    None
                }
            },
        )
    }

    fn model_profile(&self, id: &str) -> Option<ModelProfile> {
        self.resident(id).ok()?.profile.clone()
    }

    fn tool_support(&self, id: &str) -> ToolSupport {
        self.resident(id).map_or_else(
            |_| ToolSupport {
                supported: false,
                reason: "model has no resident worker".to_owned(),
            },
            |resident| resident.tools.clone(),
        )
    }
}
