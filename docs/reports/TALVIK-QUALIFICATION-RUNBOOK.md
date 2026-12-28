# Talvik manual qualification runbook

This is a continuation checklist, not a record of completed acceptance. See the [status report](TALVIK-STATUS-2026-11-01.md) for captured results. Recurring tests have been cancelled; run these checks manually and sequentially, with no simultaneous IDE inference or other benchmark.

## Target qualification matrix

The specifications below identify planned environments. Record observed
hardware, OS, limits, drivers, native library identities, models, and package
versions before marking any target qualified.

| Environment | Declared configuration | Qualification scope |
| --- | --- | --- |
| Archive and development-support host | AMD Phenom II X6 1055T, legacy x86-64, Ubuntu 26.04, 2 TB HDD archive | Bounded offline source checks in disposable build locations. Inference, training, containers, and benchmarks are outside this host's qualification scope. Preserve the archive, mounts, links, Docker, and services. |
| Primary GPU workstation | Ryzen 7 5700X, 64 GB DDR4, NVIDIA RTX 5060 Ti OC with 16 GB VRAM, 2 TB NVMe, Ubuntu 24.04 intended | Qualify CPU/CUDA execution, automatic partial offload, admission, pressure recovery, and performance. Managed NVMe execution retains its separate transfer gate. Actual availability pending. |
| High-memory workstation | Minisforum M1 Pro, Intel Core Ultra 9, 128 GB RAM, two 2 TB NVMe drives | Qualify CPU execution, compatible Intel acceleration, shared-memory accounting, and large-model residency. Advanced memory hierarchy remains a separate gate. Actual availability pending. |
| Future targets | Legacy CPU-only and low-memory laptops, modern x86-64 and ARM64, Apple Silicon, NVIDIA/AMD/Intel accelerators, high-memory workstations, multi-GPU servers, edge and supported container environments | Qualify supported Linux, Windows, and macOS packages and each backend, architecture, driver, and resource-limit combination individually. |

Record source implementation, offline checks, native model runs, target-hardware
qualification, and release acceptance as separate evidence. For measured
performance, retain model and workload identities and reproducible procedures
for first-token time, prompt and decode throughput, peak host and device memory,
physical placement, KV behavior, concurrency, expert cache and storage
transfers, pressure recovery, output fidelity, and energy when measurable.

For the current memory and cache changes, capture the selected native device
against independently observed device bytes, dense Qwen3 accepted layer and
KV sizes, Gemma 4 model identity and actual expert activation when observable,
and the effect of optional idle-context release. Verify recurrent warm/cold
output parity under a default, reduced, and zero checkpoint budget. Keep
multi-GPU split and CAP-042 transfer acceptance open until their own measured
tests pass. Prior fixture results only cover source behavior.

## January 2027 candidate profiles

Use the same package and native library identity throughout each candidate run.
Both profiles require installation, upgrade and recovery evidence, native
execution, decoder/pooled/encoder embedding evidence for the advertised modes,
packaged OpenAI and Ollama clients, context growth and isolation, and native
worker crash containment. Qualify each accelerator, OS and package separately.

| Deployment profile | Additional evidence |
| --- | --- |
| Standalone CPU | On an authorized target, record portable CPU startup, model execution, admission and recovery. On a supported legacy CPU, record the actual instruction set and native package compatibility. |
| Standalone single accelerator | On the Ryzen/RTX target, record CUDA loading, dedicated VRAM limits, automatic partial offload, allocation, recovery and CPU fallback. On the Minisforum, qualify CPU first and any compatible Intel accelerator separately, with shared-memory accounting. |
| GPU container | Preserve the original WP-0100 GPU container qualification obligation. Record image, device exposure, limit enforcement, native library identity and actual GPU execution. |
| Multiple GPUs and managed memory tiers | Qualify independently. Neither profile gates a CPU or single-accelerator deployment. Keep CAP-042's observed allocation, tier transfers, bounded pressure and recovery criteria intact. |

MarinaOS M0 remains a separate offline installation, boot and lifecycle
acceptance track. Record failed and deferred gates against the exact profile
and artifact. January 2027 remains conditional on hardware availability
and successful acceptance.

### Supervised native worker acceptance

The offline `private_worker_negotiates_and_shuts_down_without_loading_a_model`
startup test exercises the actual daemon's private child entry point. On the
authorized target, run the candidate daemon in a disposable state directory
with `TALVIK_SUPERVISED_NATIVE=1`. Capture parent and worker process identities
and the exact CPU or GPU route. Repeat normal generation, embeddings, context
reset, and cancellation in supervised and direct mode against the same model
artifacts and request options.

1. Make models A and B resident. Establish a warm context on A and begin a
   stream on B. Terminate only B's recorded worker after the first chunk.
2. Verify one terminal result for B, no replay, and continued daemon health.
   Verify A stayed resident and its worker identity did not change. Any
   previous idle context may have been cleared by the one-idle-context policy.
3. Confirm B's PID is reaped and its weight, context and process reservations
   are cleared. With admission permitted, explicitly reload B or submit a
   fresh request. Verify B acquires a new worker identity.
4. Exercise normal cancellation and a deliberately unresponsive worker.
   Record cancellation latency, termination, reaping, state cleanup and the
   next FIFO request's outcome. Repeat under the candidate's RAM and VRAM limits.

Keep result, worker/PID and resource evidence for CPU and each advertised
accelerator. The direct baseline and parent hardware probing still cross
the native library in the daemon. A worker smoke test cannot qualify those
paths, OS-specific process behavior, release packaging, or real native faults.

## 1. Record identities and prepare native dependencies

Record `git rev-parse HEAD`, `git status --short`, `talvik --json version`, running daemon identity, model SHA-256, native source pin, native library hashes and host/device details. The source commit and installed daemon must not be inferred from each other. For the reported Intel installation the API base is `http://127.0.0.1:11435/v1`; `/readyz` is a service check, not inference acceptance.

Preserve the local `b12060` tag in the trusted native build checkout. Capture
the source revision and staged library digests there, before packaging.

```sh
python3 scripts/talvik-native-evidence.py --source /path/to/llama.cpp \
  --libraries /path/to/staging/lib > talvik-native-build.json
```

Retain the evidence with the build record. On the authorized target, repeat
with the matching local source and extracted candidate library directory, and
add `--expect /path/to/trusted/talvik-native-build.json`. This checks bytes
against a trusted build record. The record and matching tag alone do not
establish struct ABI or that a running daemon loaded those bytes. Keep loader
and execution checks separate.

The official `b12060` tag resolves to
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. Before native target tests, run
`python3 scripts/check-talvik-native-layout.py --source /path/to/llama.cpp`
with the target C and Rust compilers. It compares the actual Rust declarations
with the pinned headers without linking a native library or building upstream.
The archive host passed the Linux x86-64 layout check. Native build identity
and execution on candidate targets remain separate.

The Unix release build now fetches only the pinned tag, runs the layout
probe before compiling the native backend, and retains
`native-build-evidence.json` with the candidate workflow artifacts. Verify
the candidate's native library directory against that receipt before
qualification. This workflow change was checked offline and awaits a
hosted candidate run.

On an authorized Unix host with at least two dedicated CUDA or Vulkan GPUs, save the
current dense Qwen3 model placement response as `placement.json`. Use the
same driver, device visibility and trusted staged candidate libraries that
will be used by the daemon. Run the no-allocation qualification probe with
the model's independently recorded digest:

```sh
python3 scripts/qualify-talvik-layer-split.py \
  --source /path/to/llama.cpp --libraries /path/to/candidate/lib \
  --expect /path/to/native-build-evidence.json --plan placement.json \
  --model /path/to/qwen3.gguf --model-sha256 "$MODEL_SHA256" > split-sizing.json
```

The command compiles a small qualification-only shim, checks distinct
physical GPU identities in admitted order, and reports native weight, context
and scratch predictions plus unassigned buffers. A nonzero exit or nonempty
`findings` means the preview did not pass. A passing no-allocation estimate
still needs actual per-device allocation, contention and recovery evidence
before dispatch is enabled. Run only synthetic fixtures on the Phenom.

For the pinned experimental cache, pass `--moe-plan moe-sizing.json` in
place of `--plan` and use a verified Qwen2 or Qwen3 MoE model. Record the
authorized single dedicated CUDA or Vulkan device and explicit byte budgets. This is an
example schema, with byte values to be chosen for the candidate:

```json
{
  "backend": "cuda",
  "device": "CUDA0",
  "context_tokens": 4096,
  "physical_batch_tokens": 128,
  "cache_bytes": 268435456,
  "host_budget_bytes": 34359738368,
  "gpu_budget_bytes": 12884901888,
  "device_safety_reserve_bytes": 536870912
}
```

The probe compares cache disabled and configured with the same host
routed-expert override. It reports both simulated scratch and context
buffer sizes. Device context delta is a cache allocation estimate. Cache
hits, accuracy, transfer observations, cancellation, and predictive loading
still require separate target evidence.

The paired report binds sizing to the verified build receipt, model digest,
physical device identity, context, batch and cache budgets. Before using it
for a target execution experiment, repeat the same command with
`--verify-moe-sizing /path/to/paired-sizing.json --device-identity "$DEVICE_ID"`.
Obtain `DEVICE_ID` independently for the current physical device. This check
compares the saved report with candidate artifacts and configuration without
loading llama.cpp. Capture current headroom and revalidate reservations
before any allocation. A successful evidence check leaves execution disabled.

On an authorized Linux target, use a separate trusted b12060 staging build
with shared libraries and `LLAMA_BUILD_COMMON=ON` for the independent-draft
vocabulary probe. Record a native build receipt including `libllama-common`
and verify the staged libraries against it. Record the SHA-256 of the exact
target and draft artifacts. The regular release still builds with
`LLAMA_BUILD_COMMON=OFF`.

```sh
c++ -std=c++17 -I"$LLAMA_SOURCE/include" -I"$LLAMA_SOURCE/ggml/include" \
  -I"$LLAMA_SOURCE/common" runtime/adapters/llama-cpp/sys/native/qualification-speculative.cpp \
  -L"$STAGING_LIB" -lllama-common -lllama -lggml -lggml-base -o "$WORK/qualification-speculative"
LD_LIBRARY_PATH="$STAGING_LIB" timeout --kill-after=2s 120s "$WORK/qualification-speculative" \
  "$STAGING_LIB" "$TARGET_GGUF" "$DRAFT_GGUF" "$CONTEXT_TOKENS"
```

The probe uses the upstream tokenizer compatibility check and validates
both decoder context limits. Exit 2 means the pair was rejected. It loads
vocabularies only. Record one compatible and one incompatible pair. A pass
does not reserve weights or KV or exercise speculative decoding. Target/draft
buffers and contexts, cancellation, ordinary-generation fallback, draft
acceptance telemetry and output equivalence remain CAP-046 obligations.

Use the platform setup helper to build the pinned llama.cpp and chat-template libraries. For an existing pinned checkout, the extra renderer can be built with:

```sh
LLAMA_CPP_ROOT=/path/to/pinned/llama.cpp \
LLAMA_CPP_INSTALL_DIR="$HOME/.marina/lib" \
bash scripts/setup-chat-template.sh
```

Requires CMake and the native C++ toolchain. `CMAKE_COMMAND` can select an explicit CMake executable. Keep the renderer and ggml libraries from matching native sources. On Windows use `scripts/setup-llama-windows.ps1`; qualify its DLL loading on Windows itself.

## 2. Check and build the source

On the captured macOS Intel environment, Rust 1.88.0 and the installed native library directory were used:

```sh
export LLAMA_CPP_LIB_DIR="$HOME/.marina/lib"
export LLAMA_CPP_REQUIRED=1
export LLAMA_CPP_MTMD_REQUIRED=1
export LLAMA_CPP_CHAT_TEMPLATE_REQUIRED=1
export DYLD_LIBRARY_PATH="$LLAMA_CPP_LIB_DIR"
cargo +1.88.0 fmt --all -- --check
cargo +1.88.0 test --workspace --locked
cargo +1.88.0 clippy -p oid-llama-cpp-sys -p oid-console --all-targets --locked -- -D warnings
cargo +1.88.0 build --release --locked -p oid-console \
  --bin talvikd --bin talvik --bin oid-console --bin oid-marina-chat
```

`DYLD_LIBRARY_PATH` is for developer qualification, not a substitute for packaged loader-path validation. Other platforms need their own loader setup. The explicit required flags prevent a missing native dependency from silently producing a control-plane-only qualification build.

Ignored real-model tests need their model variables and `--ignored --nocapture`. The captured fixtures are:

| Test filter | Required variables |
| --- | --- |
| `tool_system_layout_matches_the_loaded_template` | `MARINA_TEST_GGUF`, `TALVIK_TEST_TOOL_ORDER=client-first` for the tested Qwen3 artifact, `tools-first` for the tested Qwen3.5 artifact |
| `persistent_context_reuses_a_compatible_prompt_prefix` | `MARINA_TEST_GGUF` (tested attention model) |
| `recurrent_checkpoint_reuse_matches_cold_output_and_clears_on_cancel` | `TALVIK_TEST_RECURRENT_GGUF` |
| `vision_input_uses_image_content_and_recovers_after_cancellation` | `TALVIK_TEST_VISION_GGUF`, `TALVIK_TEST_VISION_PROJECTOR` |
| `loaded_profile_applies_tokenizer_metadata_without_duplicate_bos` | `TALVIK_TEST_PROFILE_GGUF` |

Run each with `cargo +1.88.0 test -p oid-llama-cpp-sys --locked FILTER -- --ignored --nocapture`. Supply existing local GGUF/projector paths; fixture names and explicit model expectations do not mean all GGUF families are supported.

## 3. Install without duplicate daemons

Check for active/pending requests first. Finish or explicitly cancel only the test request you own before replacing binaries. Back up the current binaries, atomically replace them with the clean release, and restart the existing service manager entry. On this Mac that entry is `com.talvik.talvikd`; do not launch a second foreground daemon alongside it. Preserve configuration, registry, models and private credentials. Verify the service is ready, the running build matches the release, and only one managed daemon owns the configured socket/HTTP port.

Package checks must verify `oid-chat-template` is included and resolves without checkout paths or developer loader overrides. Existing archives are historical until rebuilt, hashed and smoke-tested.

On an authorized Unix target use the existing isolated archive smoke test:

```sh
bash scripts/smoke-release-install.sh /path/to/candidate.tar.gz /path/to/previous.tar.gz
```

Omit the previous archive for a clean installation check. A neighboring
`.sha256` file is checked before extraction. Use trusted package inputs.
The script compares installed client, daemon and native library bytes,
requires healthy IPC after each install, and checks model and state
preservation after upgrade and uninstall. It uses a disposable prefix and
does not load models. Capture the output per target alongside the native
build evidence. Windows and native execution retain their separate gates.

## 4. Exercise the installed API

The existing qualification scripts read the private local token without displaying it. Do not paste tokens or raw authorization headers into reports.

```sh
TALVIK_TEST_REPORT=/tmp/talvik-action-selection.json \
  python3 scripts/test-talvik-action-selection.py
TALVIK_TEST_CODER_MODEL=qwen3-1.7b-q4_k_m \
TALVIK_TEST_REPORT=/tmp/talvik-native-api.json \
  python3 scripts/test-talvik-native-api.py
```

The selection script defaults to the Qwen3.5 4B candidate; use `TALVIK_TEST_MODEL` only for an explicitly recorded alternative. Both scripts depend on the locally configured model IDs, endpoint and matching assets. Inspect failures rather than counting transport completion as a pass. These probes do not execute a project build; their tool-result continuation is synthetic.

Check ordinary chat, vision, automatic and required tools, well-formed complete arguments, streamed finish reasons and `[DONE]`, correlated result continuation, cancellation and a succeeding next request. Record exact model, build, settings and results. Use the broader recovery/SDK qualifiers listed in compatibility work packages before asserting the whole API profile is qualified.

For embedding qualification on trusted candidate libraries, run the ignored
`legacy_embedding_returns_a_vector_from_an_unpooled_decoder` fixture with
`TALVIK_TEST_EMBEDDING_GGUF`. Run
`declared_embedding_mode_returns_expected_native_width` separately for each
verified CPU fixture with `TALVIK_TEST_POOLED_GGUF`,
`TALVIK_TEST_EMBEDDING_DIM`, and `TALVIK_TEST_POOLING` (1 mean, 2 CLS, 3
last). Set `TALVIK_TEST_ENCODER=1` for an encoder-only fixture. Use
`cargo test -p oid-llama-cpp-sys <fixture> -- --ignored` only on an authorized
target. Record model identity, routing, output width and numerical comparison
with the pinned backend. Repeat single and batched inputs through the packaged
OpenAI and Ollama clients, including oversized and unsupported mode responses.
Pooled accelerator execution and hybrid encoder–decoder models remain open.

## 5. Prove the real VS Code workflow

Follow the [preset setup notes](../examples/vscode/README.md). Start a fresh conversation in the known Maven workspace using **Talvik Coding**, and send exactly:

```text
build this project, don't check anything. just build
```

Require a terminal tool invocation, command equivalent to `mvn -DskipTests package` (or the existing wrapper), actual exit status, BUILD SUCCESS, and skipped tests. Inspect the tool transcript: no file inspections, edits, `clean`, `install`, or test goals. The model's final prose is not execution evidence. Client approval prompts remain in force.

Test Ask independently with a self-contained question. Test **Talvik Plan** with a read-only planning request; require actual read results for file claims and no edits or terminal commands. Preserve sanitized command/result evidence and elapsed time. If any model narrates instead of calling a tool, record failure and keep the RC gate open.

## 6. Measure and decide

Use the same GGUF digest, native CPU/device settings, context, token budget, sampling, thinking control and full structured IDE request for Talvik and Ollama. Record template-induced input-token differences. Run without competing inference; measure cold load, cold/warm prefill, TTFT, decode throughput, queue delay, total tool-loop time and peak memory. Test repeated and changed-user prefixes and utility-model switches separately.

Do not infer a cold latency win from a cache-hit probe. Do not qualify GPU inference from device discovery. Publish per-build results and remaining failures; promote an RC only after the named IDE, API, recovery, performance and platform/install gates pass.
