//! Provider-neutral local LLM runtime abstraction, CPU-first `llama.cpp` subprocess
//! backend with hard timeout/cancellation/resource cleanup, and deterministic mock backend.

use chrono::Utc;
use command_config::ModelConfig;
use command_core::ports::LocalLlmRuntime;
use command_core::{
    GgufMetadataSummary, InferenceBackend, IntelligenceError, LlmStructuredProposal,
    ModelDescriptor, ModelRuntimeState, ModelRuntimeStatus, NormalizedRequest,
};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::gguf::inspect_gguf_metadata;
use crate::prompt::build_interpretation_prompt;
use crate::validation::{LLM_PROPOSAL_SCHEMA, validate_untrusted_llm_response};
use crate::{ModelLifecycleManager, verify_gguf_artifact};

/// Parameters passed to any provider-neutral `InferenceEngine` implementation.
#[derive(Debug, Clone)]
pub struct InferenceRequest {
    pub prompt: String,
    pub json_schema: String,
    pub context_window: u32,
    pub max_tokens: u32,
    pub cpu_threads: u16,
    pub timeout: Duration,
    pub cancel_token: Arc<AtomicBool>,
}

/// Raw untrusted inference output plus timing/throughput metrics.
#[derive(Debug, Clone)]
pub struct RawInferenceResponse {
    pub raw_output: String,
    pub elapsed_ms: u64,
    pub estimated_tokens: u32,
    pub tokens_per_second: f32,
    pub backend: InferenceBackend,
}

/// Provider-neutral inference runtime trait isolating Kerno from `llama.cpp` internals.
pub trait InferenceEngine: Send + Sync {
    fn load(&self) -> Result<ModelRuntimeStatus, IntelligenceError>;
    fn unload(&self);
    fn status(&self) -> ModelRuntimeStatus;
    fn infer(&self, request: &InferenceRequest) -> Result<RawInferenceResponse, IntelligenceError>;
}

#[derive(Debug, Clone)]
struct LoadedModelState {
    descriptor: ModelDescriptor,
    model_path: PathBuf,
    gguf_metadata: GgufMetadataSummary,
    binary_path: PathBuf,
    loaded_at_ms: u64,
}

/// Probes a local `llama-cli` / `llama-completion` executable for its version string
/// using separated argv (`--version`, never a shell) with a hard 1.5s timeout.
#[must_use]
pub fn probe_llama_cli_version(binary_path: &Path) -> Option<String> {
    if !binary_path.is_file() {
        return None;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let argv = vec!["--version".to_owned()];
    let res = LlamaCppProcessBackend::spawn_and_monitor(
        binary_path,
        &argv,
        Duration::from_millis(1500),
        &cancel,
    )
    .ok()?;
    res.raw_output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|s| s.chars().take(120).collect())
}

/// Real CPU-first `llama.cpp` local inference runtime using an isolated `llama-cli` /
/// `llama-completion` subprocess with separated argv arrays (NEVER a shell),
/// strict GGUF + SHA-256 verification before load, wall-clock timeout, and cooperative cancellation.
#[derive(Debug)]
pub struct LlamaCppProcessBackend {
    config: ModelConfig,
    lifecycle: ModelLifecycleManager,
    loaded: Mutex<Option<LoadedModelState>>,
    unloaded_by_user: AtomicBool,
    inference_in_progress: AtomicBool,
    last_inference_error: Mutex<Option<String>>,
    custom_command_override: Option<(PathBuf, Vec<String>)>,
}

impl LlamaCppProcessBackend {
    #[must_use]
    pub fn new(config: ModelConfig) -> Self {
        let lifecycle = ModelLifecycleManager::new(config.clone());
        Self {
            config,
            lifecycle,
            loaded: Mutex::new(None),
            unloaded_by_user: AtomicBool::new(false),
            inference_in_progress: AtomicBool::new(false),
            last_inference_error: Mutex::new(None),
            custom_command_override: None,
        }
    }

    /// Creates a process-harness instance pointing at an explicit local executable + base argv
    /// for testing real OS process spawning, timeout killing, and cancellation cleanup without
    /// downloading multi-hundred-megabyte GGUF weights.
    #[must_use]
    pub fn with_subprocess_harness(
        config: ModelConfig,
        executable: PathBuf,
        base_args: Vec<String>,
    ) -> Self {
        let lifecycle = ModelLifecycleManager::new(config.clone());
        Self {
            config,
            lifecycle,
            loaded: Mutex::new(None),
            unloaded_by_user: AtomicBool::new(false),
            inference_in_progress: AtomicBool::new(false),
            last_inference_error: Mutex::new(None),
            custom_command_override: Some((executable, base_args)),
        }
    }

    fn resolve_llama_binary(&self) -> Option<PathBuf> {
        if let Some(ref explicit) = self.config.llama_cli_path
            && explicit.is_file()
        {
            return Some(explicit.clone());
        }
        let candidates = if std::env::consts::EXE_EXTENSION.is_empty() {
            ["llama-cli", "llama-completion"]
        } else {
            ["llama-cli.exe", "llama-completion.exe"]
        };
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            for bin in candidates {
                let full = dir.join(bin);
                if full.is_file() {
                    return Some(full);
                }
            }
        }
        None
    }

    fn spawn_and_monitor(
        executable: &Path,
        argv: &[String],
        timeout: Duration,
        cancel_token: &Arc<AtomicBool>,
    ) -> Result<RawInferenceResponse, IntelligenceError> {
        if cancel_token.load(Ordering::SeqCst) {
            return Err(IntelligenceError::InferenceCancelled);
        }

        let start = Instant::now();
        let mut child = Command::new(executable)
            .args(argv)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                IntelligenceError::ModelUnavailable(format!(
                    "failed to spawn local inference executable `{}`: {e}",
                    executable.display()
                ))
            })?;

        let mut stdout_pipe = child.stdout.take();
        let stdout_handle = thread::spawn(move || -> String {
            let mut buf = String::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_string(&mut buf);
            }
            buf
        });

        let mut stderr_pipe = child.stderr.take();
        let stderr_handle = thread::spawn(move || -> String {
            let mut buf = String::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_string(&mut buf);
            }
            buf
        });

        let exit_status = loop {
            if cancel_token.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(IntelligenceError::InferenceCancelled);
            }
            if start.elapsed() >= timeout {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(IntelligenceError::InferenceTimeout {
                    timeout_ms: u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX),
                });
            }

            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(Duration::from_millis(10)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(IntelligenceError::InternalFailure(format!(
                        "process wait error: {e}"
                    )));
                }
            }
        };

        let raw_stdout = stdout_handle.join().unwrap_or_default();
        let raw_stderr = stderr_handle.join().unwrap_or_default();
        let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(0);

        if !exit_status.success() {
            return Err(IntelligenceError::ModelLoadingFailure(format!(
                "local llama.cpp process exited with status {exit_status}: {}",
                raw_stderr.trim()
            )));
        }

        let estimated_tokens = u32::try_from(raw_stdout.split_whitespace().count()).unwrap_or(0);
        let secs = (elapsed_ms.max(1) as f32) / 1000.0;
        let tps = (estimated_tokens as f32) / secs;

        Ok(RawInferenceResponse {
            raw_output: raw_stdout,
            elapsed_ms,
            estimated_tokens,
            tokens_per_second: tps,
            backend: InferenceBackend::LlamaCppCpu,
        })
    }
}

impl InferenceEngine for LlamaCppProcessBackend {
    fn load(&self) -> Result<ModelRuntimeStatus, IntelligenceError> {
        let start = Instant::now();
        let inspected = self.lifecycle.inspect_status();
        let (Some(descriptor), Some(path_str)) = (&inspected.active_model, &inspected.model_path)
        else {
            return Err(IntelligenceError::ModelUnavailable(
                inspected
                    .diagnostic_message
                    .unwrap_or_else(|| "no verified local GGUF model installed".to_owned()),
            ));
        };

        let model_path = PathBuf::from(path_str);
        if inspected.state != ModelRuntimeState::InstalledNotLoaded
            && inspected.state != ModelRuntimeState::Ready
        {
            return Err(IntelligenceError::ModelLoadingFailure(
                inspected.diagnostic_message.unwrap_or_else(|| {
                    format!("model state {:?} cannot be loaded", inspected.state)
                }),
            ));
        }

        // Re-verify SHA-256 and parse binary GGUF header right before activation
        let _sha = verify_gguf_artifact(descriptor, &model_path)
            .map_err(|e| IntelligenceError::ModelLoadingFailure(e.to_string()))?;
        let gguf_meta = inspect_gguf_metadata(&model_path)
            .map_err(|e| IntelligenceError::ModelLoadingFailure(e.to_string()))?;

        let binary_path = self.resolve_llama_binary().ok_or_else(|| {
            IntelligenceError::ModelUnavailable(
                "verified GGUF file present, but `llama-cli` / `llama-completion` executable was not found in config or PATH"
                    .to_owned(),
            )
        })?;

        let loaded_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(0);
        self.unloaded_by_user.store(false, Ordering::SeqCst);
        if let Ok(mut err_guard) = self.last_inference_error.lock() {
            *err_guard = None;
        }
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = Some(LoadedModelState {
                descriptor: descriptor.clone(),
                model_path,
                gguf_metadata: gguf_meta.clone(),
                binary_path,
                loaded_at_ms: loaded_ms,
            });
        }

        Ok(self.status())
    }

    fn unload(&self) {
        self.unloaded_by_user.store(true, Ordering::SeqCst);
        if let Ok(mut err_guard) = self.last_inference_error.lock() {
            *err_guard = None;
        }
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    fn status(&self) -> ModelRuntimeStatus {
        if self.inference_in_progress.load(Ordering::SeqCst) {
            return ModelRuntimeStatus {
                state: ModelRuntimeState::InferenceInProgress,
                active_model: self
                    .loaded
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.descriptor.clone())),
                backend: InferenceBackend::LlamaCppCpu,
                model_path: self
                    .loaded
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.model_path.display().to_string())),
                gguf_metadata: self
                    .loaded
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.gguf_metadata.clone())),
                last_verified_at: Some(Utc::now()),
                diagnostic_message: Some("local LLM inference is currently in progress".to_owned()),
            };
        }
        if let Ok(guard) = self.loaded.lock()
            && let Some(ref state) = *guard
        {
            if let Ok(err_guard) = self.last_inference_error.lock()
                && let Some(ref err_msg) = *err_guard
            {
                return ModelRuntimeStatus {
                    state: ModelRuntimeState::InferenceFailed,
                    active_model: Some(state.descriptor.clone()),
                    backend: InferenceBackend::LlamaCppCpu,
                    model_path: Some(state.model_path.display().to_string()),
                    gguf_metadata: Some(state.gguf_metadata.clone()),
                    last_verified_at: Some(Utc::now()),
                    diagnostic_message: Some(err_msg.clone()),
                };
            }
            return ModelRuntimeStatus {
                state: ModelRuntimeState::Ready,
                active_model: Some(state.descriptor.clone()),
                backend: InferenceBackend::LlamaCppCpu,
                model_path: Some(state.model_path.display().to_string()),
                gguf_metadata: Some(state.gguf_metadata.clone()),
                last_verified_at: Some(Utc::now()),
                diagnostic_message: Some(format!(
                    "llama.cpp CPU runtime ready (binary={}, load_check_ms={})",
                    state.binary_path.display(),
                    state.loaded_at_ms
                )),
            };
        }
        let mut inspected = self.lifecycle.inspect_status();
        let has_binary = self.resolve_llama_binary().is_some();
        if inspected.state == ModelRuntimeState::InstalledNotLoaded {
            if !has_binary {
                inspected.state = ModelRuntimeState::RuntimeUnavailable;
                inspected.diagnostic_message = Some(
                    "verified GGUF model found, but optional llama.cpp runtime binary is not installed; Kerno Core Edition remains fully operational"
                        .to_owned(),
                );
            } else if self.unloaded_by_user.load(Ordering::SeqCst) {
                inspected.state = ModelRuntimeState::ModelUnloaded;
                inspected.diagnostic_message = Some(
                    "local model was explicitly unloaded; Kerno Core Edition remains fully operational"
                        .to_owned(),
                );
            }
        } else if inspected.state == ModelRuntimeState::NotInstalled && has_binary {
            inspected.state = ModelRuntimeState::ModelNotConfigured;
            inspected.diagnostic_message = Some(
                "llama.cpp runtime detected, but no local GGUF model is configured yet; Kerno Core Edition remains fully operational"
                    .to_owned(),
            );
        }
        inspected
    }

    fn infer(&self, request: &InferenceRequest) -> Result<RawInferenceResponse, IntelligenceError> {
        if let Some((ref exe, ref base_args)) = self.custom_command_override {
            return Self::spawn_and_monitor(exe, base_args, request.timeout, &request.cancel_token);
        }

        let state = {
            let guard = self.loaded.lock().map_err(|_| {
                IntelligenceError::InternalFailure("model runtime lock poisoned".to_owned())
            })?;
            guard.clone()
        };

        let loaded = match state {
            Some(s) => s,
            None => {
                self.load()?;
                self.loaded
                    .lock()
                    .map_err(|_| {
                        IntelligenceError::InternalFailure("model runtime lock poisoned".to_owned())
                    })?
                    .clone()
                    .ok_or_else(|| {
                        IntelligenceError::ModelUnavailable(
                            "local model not loaded after load attempt".to_owned(),
                        )
                    })?
            }
        };

        let argv = vec![
            "-m".to_owned(),
            loaded.model_path.display().to_string(),
            "-ngl".to_owned(),
            "0".to_owned(), // CPU-first inference (no discrete GPU required)
            "--threads".to_owned(),
            request.cpu_threads.to_string(),
            "--ctx-size".to_owned(),
            request.context_window.to_string(),
            "-n".to_owned(),
            request.max_tokens.to_string(),
            "--temp".to_owned(),
            "0".to_owned(),
            "--no-display-prompt".to_owned(),
            "--json-schema".to_owned(),
            request.json_schema.clone(),
            "-p".to_owned(),
            request.prompt.clone(),
        ];

        self.inference_in_progress.store(true, Ordering::SeqCst);
        let outcome = Self::spawn_and_monitor(
            &loaded.binary_path,
            &argv,
            request.timeout,
            &request.cancel_token,
        );
        self.inference_in_progress.store(false, Ordering::SeqCst);
        if let Err(ref err) = outcome {
            if let Ok(mut err_guard) = self.last_inference_error.lock() {
                *err_guard = Some(err.to_string());
            }
        } else if let Ok(mut err_guard) = self.last_inference_error.lock() {
            *err_guard = None;
        }
        outcome
    }
}

/// Deterministic mock inference backend strictly for unit/router/validation testing.
///
/// NOTE: Mock tests NEVER count as proof of real GGUF model inference quality.
#[derive(Debug, Clone)]
pub enum MockBehavior {
    ReturnJson(String),
    SimulateTimeout,
    SimulateUnavailable,
    SimulateError(String),
}

#[derive(Debug)]
pub struct MockInferenceBackend {
    behavior: MockBehavior,
    loaded: AtomicBool,
}

impl MockInferenceBackend {
    #[must_use]
    pub const fn new(behavior: MockBehavior) -> Self {
        Self {
            behavior,
            loaded: AtomicBool::new(true),
        }
    }
}

impl InferenceEngine for MockInferenceBackend {
    fn load(&self) -> Result<ModelRuntimeStatus, IntelligenceError> {
        if matches!(self.behavior, MockBehavior::SimulateUnavailable) {
            self.loaded.store(false, Ordering::SeqCst);
            return Err(IntelligenceError::ModelUnavailable(
                "mock model configured unavailable".to_owned(),
            ));
        }
        self.loaded.store(true, Ordering::SeqCst);
        Ok(self.status())
    }

    fn unload(&self) {
        self.loaded.store(false, Ordering::SeqCst);
    }

    fn status(&self) -> ModelRuntimeStatus {
        let state = if matches!(self.behavior, MockBehavior::SimulateUnavailable) {
            ModelRuntimeState::NotInstalled
        } else if self.loaded.load(Ordering::SeqCst) {
            ModelRuntimeState::Ready
        } else {
            ModelRuntimeState::InstalledNotLoaded
        };
        ModelRuntimeStatus {
            state,
            active_model: None,
            backend: InferenceBackend::MockTestBackend,
            model_path: None,
            gguf_metadata: None,
            last_verified_at: Some(Utc::now()),
            diagnostic_message: Some("deterministic mock backend (test-only)".to_owned()),
        }
    }

    fn infer(&self, request: &InferenceRequest) -> Result<RawInferenceResponse, IntelligenceError> {
        if request.cancel_token.load(Ordering::SeqCst) {
            return Err(IntelligenceError::InferenceCancelled);
        }
        match &self.behavior {
            MockBehavior::ReturnJson(json) => Ok(RawInferenceResponse {
                raw_output: json.clone(),
                elapsed_ms: 1,
                estimated_tokens: u32::try_from(json.split_whitespace().count()).unwrap_or(1),
                tokens_per_second: 100.0,
                backend: InferenceBackend::MockTestBackend,
            }),
            MockBehavior::SimulateTimeout => Err(IntelligenceError::InferenceTimeout {
                timeout_ms: u64::try_from(request.timeout.as_millis()).unwrap_or(1000),
            }),
            MockBehavior::SimulateUnavailable => Err(IntelligenceError::ModelUnavailable(
                "mock backend unavailable".to_owned(),
            )),
            MockBehavior::SimulateError(msg) => {
                Err(IntelligenceError::ModelLoadingFailure(msg.clone()))
            }
        }
    }
}

/// High-level `LocalLlmRuntime` facade combining prompt construction, provider-neutral
/// `InferenceEngine`, and 8-stage untrusted JSON proposal validation.
pub struct LocalLlmBoundary {
    config: ModelConfig,
    engine: Arc<dyn InferenceEngine>,
}

impl std::fmt::Debug for LocalLlmBoundary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalLlmBoundary")
            .field("config", &self.config)
            .field("status", &self.engine.status().state)
            .finish()
    }
}

impl LocalLlmBoundary {
    /// Creates the default production boundary wired to `LlamaCppProcessBackend`.
    #[must_use]
    pub fn new(config: ModelConfig) -> Self {
        let engine = Arc::new(LlamaCppProcessBackend::new(config.clone()));
        Self { config, engine }
    }

    /// Creates a boundary backed by any provider-neutral `InferenceEngine` (e.g. mock or alternate backend).
    #[must_use]
    pub fn with_engine(config: ModelConfig, engine: Arc<dyn InferenceEngine>) -> Self {
        Self { config, engine }
    }

    pub fn load(&self) -> Result<ModelRuntimeStatus, IntelligenceError> {
        self.engine.load()
    }

    pub fn unload(&self) {
        self.engine.unload();
    }

    /// Executes an inference call with explicit cooperative cancellation support and returns
    /// both the validated proposal and raw inference metrics.
    pub fn propose_with_metrics(
        &self,
        request: &NormalizedRequest,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(LlmStructuredProposal, RawInferenceResponse), IntelligenceError> {
        let prompt = build_interpretation_prompt(request);
        let infer_req = InferenceRequest {
            prompt,
            json_schema: LLM_PROPOSAL_SCHEMA.to_owned(),
            context_window: self.config.context_window,
            max_tokens: self.config.max_output_tokens,
            cpu_threads: self.config.cpu_threads,
            timeout: Duration::from_millis(self.config.inference_timeout_ms),
            cancel_token,
        };

        let raw = self.engine.infer(&infer_req)?;
        let proposal = validate_untrusted_llm_response(&raw.raw_output)
            .map_err(|e| IntelligenceError::InvalidLlmOutput(e.to_string()))?;

        Ok((proposal, raw))
    }
}

impl LocalLlmRuntime for LocalLlmBoundary {
    fn status(&self) -> ModelRuntimeStatus {
        self.engine.status()
    }

    fn propose_structured_action(
        &self,
        request: &NormalizedRequest,
    ) -> Result<LlmStructuredProposal, IntelligenceError> {
        let cancel = Arc::new(AtomicBool::new(false));
        let (proposal, _) = self.propose_with_metrics(request, cancel)?;
        Ok(proposal)
    }
}
