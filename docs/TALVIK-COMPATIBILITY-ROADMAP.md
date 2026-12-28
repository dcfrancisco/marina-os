# Talvik Compatibility and Differentiation Roadmap

Status update, 2026-11-01: [current report](reports/TALVIK-STATUS-2026-11-01.md). Native embedded Jinja execution is committed in `5d5925b`; full VS Code build execution, current full-request latency parity and cross-platform RC gates remain open. The implementation slice below records the earlier roadmap baseline, not a replacement for current per-build evidence.

Date: 2026-10-29

## Development sequence

The capability audit is the development baseline. Restoration and extension
have separate work packages and can proceed independently when their
dependencies and verification boundaries allow it.

| Phase | Objective and first deliverables |
| --- | --- |
| 1 — Restore | Recover accepted behavior. Start with CAP-009 and CAP-015 native embeddings in [WP-0111](work-packages/WP-0111-talvik-working-runner-stabilization.md#phase-1-embedding-restoration) and retain the original client fixtures. Track each other confirmed regression with its original contract and a reproducing test. |
| 2 — Stabilize | Finish bounded context growth, cancellation, crash containment, and the selected client, packaging, and upgrade gates in WP-0098 and WP-0111. |
| 3 — Extend | Implement the advanced inference work packages below in independently verifiable slices. Keep the single-active portable CPU path available as the compatibility baseline. |
| 4 — Qualify | Validate the exact artifacts on the Ryzen 7 5700X/RTX 5060 Ti and Minisforum M1 Pro targets. Record build and model identities, observed placement, memory, latency, throughput, and recovery. Keep the Phenom as the historical portable CPU baseline. |

Every feature builds on the existing architecture, preserves accepted
capabilities and backward compatibility, adds regression tests, updates the
[cumulative capability matrix](TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md), and
provides an independently runnable acceptance check. Use pinned backend
facilities where they meet the contract. Keep native types inside the adapter
and retain explicit unknowns for unmeasured capabilities. Review changes to
accepted architectural invariants through the relevant ADR before changing
default behavior.

### Phase 3 work packages

| Work package | Capabilities | First independently verifiable result |
| --- | --- | --- |
| Memory placement and tiers · WP-0100 | CAP-042 tiered VRAM, RAM and NVMe; CAP-043 dynamic tensor placement | Inventory pinned backend placement controls and observable memory tiers. Prove placement and bounded failure for one supported configuration before introducing migration. |
| MoE residency and prefetch · CAP-044/045 | Expert residency and caching; predictive expert loading | Run one identified MoE model, then measure demand-driven expert residency, cache hits, and evictions. Evaluate predictive loading against that baseline with bounded overhead. |
| Hardware-aware kernels · WP-0098/0106 | CAP-037 hardware-aware kernel optimization | Use backend kernel dispatch and optional optimized builds. Compare the same model and workload with the portable build on each target. |
| Speculative decoding · CAP-046 | Backend draft/verification support | Check the pinned backend interface first. Measure correctness, cancellation, acceptance rate, and overhead against the same non-speculative configuration. |
| KV cache lifecycle · WP-0098 | CAP-047 dynamic KV cache management | Establish bounded growth, accounting, reset, cleanup and isolation before making adaptive cache behavior available. |
| Scheduling · WP-0094 | CAP-020 concurrent inference scheduling; CAP-048 continuous batching | Establish safe context and request ownership. Add measured opt-in concurrency, then interleave requests only where the backend supports it and fairness, cancellation and memory bounds pass. |
| Adaptive admission · WP-0093 | CAP-049 adaptive resource admission | Compare observations to existing reservations in diagnostics first. Require deterministic decisions and prove that unknown telemetry cannot weaken configured limits. |
| Backend expansion · WP-0103 | CAP-029 multiple inference backends | Qualify one additional adapter with the existing Rust contract, explicit selection and capability-specific fallbacks. |
| Distributed coordination · CAP-050 | Cross-machine workload coordination | Establish a permitted-node contract, then verify bounded delegation, cancellation and recovery with existing policy and evidence boundaries. Track ADR-0073 as proposed until accepted. |

## Product target

Talvik is a standalone, hardware-adaptive and resource-governed local
inference runtime. A user can select a compatible model and obtain a safe,
explainable execution plan. Manual controls remain available within operator
ceilings and security policy. The same backend-neutral control plane serves
laptops, workstations, servers, edge systems and compatible containers as
each environment is qualified. MarinaOS retains its independent Linux
startup and qualification. Product responsibilities and integration are
recorded in [ADR-0007](adr/0007-hardware-aware-runtime.md).

Talvik aims for high-fidelity interoperability with the declared local model
inference surfaces of the OpenAI API and Ollama. Compatibility means that
clients can rely on the documented endpoint semantics, schemas, streams,
errors, cancellation, and model-dependent capabilities. It does not mean
reimplementing either product, its user interface, hosted services, or
internal architecture.

The target excludes OpenAI account, billing, fine-tuning, and other
platform-administration APIs, along with Ollama cloud account and hosted
features. Those boundaries are detailed in
[WP-0108](./work-packages/WP-0108-openai-inference-api-compatibility.md) and
[WP-0109](./work-packages/WP-0109-talvik-ollama-model-runner-api.md).

Compatibility claims must name the API profile, endpoint, model/backend, SDK,
and platform actually qualified. An endpoint existing is not proof of
compatibility, and a model capability must never be reported merely because a
different resident model supports it.

## Current implementation slice

The OpenAI Chat Completions edge accepts automatic, disabled, required, and
function-specific tool choice. Forced choices are prompted and validated
against model output; `parallel_tool_calls: false` is enforced. Tool-call IDs
are distinct and incoming results are correlated to preceding assistant calls.
The Python and JavaScript qualifiers exercise the choice modes and result
round trip. Tool capability is queried for the selected model, and Windows
local-path and standard `file://` model acquisition is covered by runtime
tests.

Focused Windows HTTP tests pass. A local Qwen 2.5 0.5B passed raw
non-streaming required and function-specific choice probes. One streaming
`auto` request returned a tool-call chunk and `[DONE]`; two streaming
`required` attempts returned a 502 when the model did not emit a tool call.
Official SDK probes, dependable forced-choice behavior, incremental
tool-call streaming, broader Responses semantics, and a real VS Code Agent
session remain open.

## Independent development tracks

**Release qualification.** January 2027 is the intended development
deployment, subject to target availability and acceptance gates. Talvik's
standalone gates include exact llama.cpp b12060 provenance, native CPU and GPU
execution, decoder/pooled/encoder embedding obligations, packaged OpenAI and
Ollama SDK coverage, the GPU container run, native installation and upgrade,
rollback and recovery, bounded context growth, request isolation, and native
crash containment. Preserve the independent MarinaOS M0 offline install,
boot, and lifecycle gate. The [qualification runbook](reports/TALVIK-QUALIFICATION-RUNBOOK.md),
[WP-0098](work-packages/WP-0098-talvik-native-inference-performance.md) and
[WP-0111](work-packages/WP-0111-talvik-working-runner-stabilization.md)
govern the evidence. Research milestones have their own acceptance criteria.

**Advanced capability development.** Advance in this order while preserving
parallel work already accepted in Phase 3 and the authoritative matrix.

1. Adaptive runtime resource management (CAP-049/057).
2. Broader GGUF architecture, weight, and KV placement support (CAP-001/043/047).
3. Multi-GPU placement (CAP-059).
4. MoE expert activation, residency, and caching (CAP-044/062).
5. Managed VRAM, RAM, and NVMe tier movement (CAP-042/043).
6. NVMe-backed expert streaming with observable transfers and bounded I/O (CAP-042/044).
7. Predictive expert prefetch and resource allocation (CAP-045/058).
8. Speculative decoding and continuous batching (CAP-046/048).
9. Measured hardware-specific optimization (CAP-037/060).
10. Governed distributed inference (CAP-050).

The [capability matrix](TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md) retains
the detailed core inference, lifecycle, hardware and backend targets,
memory, optimization, governance, distribution, and performance contracts.

| Permanent baseline area | Existing tracking |
| --- | --- |
| Core runtime and client interoperability | CAP-001–024, CAP-027, CAP-030–033, CAP-035/038–041, CAP-051/052/064. Keep Rust, the backend-neutral API, CLI and Unix IPC, and structured output in the existing runtime and API contracts. |
| Hardware adaptation and backend targets | CAP-025/029/037/053–057/059/066, ADR-0007 and WP-RUNTIME-003. CPU, CUDA, ROCm, Vulkan, Intel/SYCL, Metal and unified memory, and NPU paths require separate compatibility and execution evidence. |
| Memory hierarchy and advanced optimization | CAP-042–050, CAP-058/059/062/063. Source planning, measured allocations, and actual tier transfer remain separately evidenced. |
| Governance and reliability | CAP-004/017/028/034/049/050/057/065, WP-0071 and WP-0093. Preserve supervisor and standalone boundaries and existing request and resource contract authority. |
| Distribution and performance | CAP-005/026/036/060/061, WP-0065 and WP-0105. Preserve offline paths and independent native package, container, and benchmark gates. |

## Build order

### P0 — Complete client and platform qualification

- Run the Python and JavaScript OpenAI and Ollama clients, including embedding
  and tool-call probes, on each supported native platform.
- Keep evidence per OS, architecture, SDK version, model, and API route.
- Run the newly added native macOS Intel job as well as Linux x86_64, macOS
  arm64, and Windows x86_64; the previous matrix run covered only the latter
  three targets.
- Qualify an actual VS Code Custom Endpoint text-chat session and, separately,
  an Agent-mode tool-call round trip. SDK success alone does not establish IDE
  compatibility.
- Fix platform-specific failures before starting lifecycle API work.

### P0 — Finish tool-call contract and model capability correctness

- Qualify forced/function-specific choices and single-call behavior against
  real models and clients; validate tool-definition shape and incomplete
  histories. Nested JSON Schema constraints remain unvalidated.
- Correlate tool-call IDs and results across parallel calls and verify
  streaming terminal behavior.
- Qualify the selected-model tool capability check, which now replaces the
  previous aggregate of resident models; see CAP-038 in the
  [capability matrix](./TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md).
- Test tools against multiple tool-capable and non-tool-capable templates.
  Model-generated function quality is not fully deterministic, so qualification
  must separate protocol behavior from model quality.

### P1 — Complete the declared OpenAI inference profile

- Finish Chat Completions parameter validation, standard response metadata,
  usage accounting, errors, tool-call streaming, and recognized-field handling.
- Complete legacy Completions or narrow the published compatibility claim to
  the exact supported subset.
- Implement Responses streaming, continuation, and tools, or return clear
  unsupported errors and keep those features outside the completed profile.
- Report truthful model metadata and measured embedding usage; define
  dimensions and input constraints.
- Add multimodal inference only when a backend-neutral contract and a real
  capable backend exist. Do not claim image/audio/video support from text-only
  paths.

### P1 — Complete the local Ollama inference profile

- Close `/api/chat`, `/api/generate`, and embedding option, stream, error,
  cancellation, and metadata gaps.
- Define truthful `keep_alive`/expiry behavior and expose only measured or
  configured residency data.
- Verify interoperability against official Python and JavaScript clients and
  raw protocol fixtures on every supported platform.

### P1 — Add safe Ollama-shaped artifact lifecycle operations

After the client/platform qualification gate passes:

1. Implement verified pull with trusted source policy, digest checks,
   bounded storage, progress, interruption recovery, and durable registry
   updates.
2. Implement copy and delete with artifact ownership, alias semantics,
   active-request and pinning protection, authorization, and recovery tests.
3. Keep Modelfile creation, registry push, and blob distribution in separate
   slices because they need their own artifact and credential contracts.

### P2 — Expand backends and modalities deliberately

- Add another inference engine only through a backend-neutral adapter and
  capability contract.
- Add image, audio, video, structured-output, and other model-specific features
  only when their semantics are implemented and qualified end to end.
- Keep cloud-provider credential routing separate from local inference and
  define its policy, isolation, health, and cost contracts before adding it.

## Talvik differentiators to build on

Compatibility is the dependable entry point; Talvik's value should come from
runtime behavior around the model:

- Explainable model selection based on policy, model capabilities, health, and
  available memory.
- Safe admission, bounded queues, cancellation, and recovery under resource
  pressure.
- Verified artifact acquisition, provenance, explicit ownership, and safe
  lifecycle operations.
- Per-client authorization, request ownership, and useful diagnostics without
  logging prompts, responses, or credentials.
- A stable native API for capabilities that do not fit an OpenAI or Ollama
  compatibility edge.

Some foundations already exist, including local bearer authentication,
resource admission, request cancellation, runtime metrics, model residency,
and recovery logic. Each still needs the contract and platform evidence named
in its work package before it is advertised as production-ready.

## Current continuation · Supervised native execution

Continued `feature/talvik-restoration-memory-hierarchy` from `818d1b7`.
The source dependency remains llama.cpp b12060,
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. Trusted package provenance
and native execution require separate target evidence.

| Commit | Implemented and checked offline |
| --- | --- |
| `0428661` | Opt-in Unix model workers, private versioned IPC, model/sequence ownership, request deadlines, cancellation, kill/reap, and retirement of confirmed lost residency. Synthetic process tests cover malformed frames, startup timeouts, unexpected exits, aborts and cancellation. The existing direct path remains available. |
| `b86e10a` | Worker host reserves are counted separately from weights and KV. Context handoff keeps the one-idle-context policy and one-active FIFO baseline. The synthetic runtime fixture preserves the unaffected pinned model, clears the failed slot and allows a later load. |
| `cfb237c` | Target-only draft pair preflight uses upstream vocabulary compatibility and checks both decoder context limits. Optional `libllama-common` bytes are covered by the build receipt. Offline checks cover syntax against pinned headers and synthetic receipt verification. |

Scoped strict Clippy and formatting passed. The actual daemon worker
entry negotiated readiness and shut down without loading a model.
All 66 capability records and historical criteria remain tracked.

**Next source task.** After a staged b12060 common library is available,
wire the reviewed upstream speculative orchestration behind the existing
backend and worker boundary. Admit draft and target allocations atomically
under operator limits, own their contexts and cancellation by request, and
verify ordinary-generation fallback and draft acceptance/rejection telemetry
with synthetic fixtures before allowing real execution. Keep the current
serialized baseline. Multiple native slots still need independent context
admission and measured isolation. Windows supervision, native discovery
isolation in the parent, production expert caching, predictive prefetch,
managed transfers and multi-GPU qualification remain open.

**Next target task.** Run the [supervised native worker procedure](reports/TALVIK-QUALIFICATION-RUNBOOK.md#supervised-native-worker-acceptance)
on the trusted Ryzen/RTX and Minisforum candidates. Preserve January 2027
as a conditional objective with native and packaged embedding/SDK, upgrade,
context/isolation, GPU container and fault-containment gates. CAP-042 still
requires measured allocation, transfer and recovery. MarinaOS M0 remains
independent. Target availability, candidate promotion, and the existing
[founder decisions](MARINAOS-UNRESOLVED-ARCHITECTURE-DECISIONS.md) remain open.

## Previous continuation · Native reliability and embedding expansion

Continued `feature/talvik-restoration-memory-hierarchy` from `9946f39`.
The verified upstream source remains llama.cpp b12060,
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. This slice used the
existing source evidence. Archive-host library provenance and target
execution remain open.

| Commit | Implemented and checked offline |
| --- | --- |
| `93c6c8f` | Rust worker unwind fails the owning request, releases admission and attempts a single reset. The synthetic fault fixture recovers and accepts a new request. Direct native execution is preserved. |
| `fcba91c` | CPU routes handle declared mean, CLS and last-token pooling, including the encoder-only native encode path. The unpooled decoder route remains. The service checks token demand and reserves transient host memory. Two offline embedding fixtures pass. Two real-model fixtures remain target-only. |
| `ba18340` | FIFO handoff uses the original cancellation token and stream and retains one active request. All 35 focused runtime service tests pass, including queue saturation, deadlines, admission recovery and pinning protections. |
| `18e722c` | Saved MoE sizing binds to candidate libraries, model, device, context, batch and budgets. Five synthetic sizing fixtures and three library receipt fixtures pass. Production cache activation remains gated. |

Scoped strict Clippy, formatting, and the preservation check against all
66 capabilities passed. No model execution, benchmarks or full workspace
builds ran on the archive host.

**Next executable source task.** Extend the existing native adapter with an
opt-in supervised child under ADR-0026 and WP-0098. Start with a synthetic
child over a private framed channel. Verify binding of a request to its
worker, failure on EOF or nonzero exit, cooperative cancellation with a
bounded terminate-and-reap deadline, and reservation cleanup after process
exit. Retain direct execution until the worker path passes its own acceptance.

Speculative decoding remains open (CAP-046). The pin exposes MTP model and
context primitives in `include/llama.h`. Draft/target validation, draft
generation and acceptance use the C++ orchestration in `common/speculative.h`,
excluded by the release build. A reviewed adapter around verified
orchestration must own the two reservations and contexts and provide
cancellation and ordinary-generation fallback before exposing an execution
control. Parallel scheduling, expert telemetry, predictive loading, managed
NVMe transfers and multi-GPU execution retain their own acceptance criteria.

**Next target task.** Build a trusted candidate and run the packaged CPU
and single-accelerator checks in the [qualification runbook](reports/TALVIK-QUALIFICATION-RUNBOOK.md).
The Ryzen/RTX workstation and Minisforum remain primary targets. Actual
access, candidate scope, and the existing [founder decisions](MARINAOS-UNRESOLVED-ARCHITECTURE-DECISIONS.md)
remain open. Gate the January 2027 release on trusted b12060 artifacts,
real native execution and embeddings, packaged SDKs, applicable GPU and
container evidence, installation and upgrade, context growth and isolation,
and native crash containment. Multi-GPU qualification is independent of
CPU and single-accelerator deployment. MarinaOS M0 stays independently gated.

## Previous continuation · Target sizing and native cache preparation

Continued `feature/talvik-restoration-memory-hierarchy` from `e1cb5ba`.
The clean shallow upstream checkout still resolves `b12060` to
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. The Linux x86-64
layout probe again matched seven C/Rust structs and 84 fields. Archive-host
library provenance and live target allocation remain unverified.

| Slice | Evidence |
| --- | --- |
| Layer split sizing · `70f482c` | `scripts/qualify-talvik-layer-split.py` checks a trusted library receipt and a model digest, then compares planned order, independent weight/KV reservations, and safety margins with upstream `no_alloc` buffer sizing. Native dispatch stays disabled. |
| Existing native MoE cache · `e53c962` | Paired sizing runs use the same host expert placement on one identified GPU. They compare cache disabled and configured under explicit host and device ceilings. Actual cache activity, transfer telemetry, and runtime enablement stay open. |
| Portable resource estimation · `76b09f9` | Original Gemma full-attention F16 KV now feeds the existing conservative reservation. Unknown or alternate layouts retain their fallback estimates. |

Offline checks covered 17 GGUF fixtures, split planning, the HTTP placement
response, four qualification fixtures, strict scoped Clippy, formatting,
and pinned C++ syntax. No candidate native sizing, inference, or full build
ran on the archive host. The sizing helper excludes unified-memory routes
from its dedicated-device measurements. General Metal and Minisforum
compatibility gates remain in the target matrix.

**Next executable task.** On the trusted candidate build, save a fresh
dense Qwen3 split preview and run the [sizing procedure](reports/TALVIK-QUALIFICATION-RUNBOOK.md#1-record-identities-and-prepare-native-dependencies)
on a dedicated multi-GPU target. Run the paired cache sizing on a dedicated
GPU with a verified Qwen MoE artifact. Use the reports to wire guarded
per-device dispatch and qualify the native cache with real allocations,
contention and recovery. A passing sizing result alone does not activate
either feature.

January 2027 development deployment remains conditional on trusted native
build evidence, real inference and embeddings, packaged SDK clients, GPU and
container execution, upgrade, isolation and fault containment. CAP-042's
observed cross-tier allocation, transfer and recovery criteria are intact.
The Ryzen and Minisforum targets and the independent MarinaOS M0 offline
acceptance track remain active.

## Previous continuation · Pinned dependency and split planning

Continued `feature/talvik-restoration-memory-hierarchy` from `27ce84e`.
The official `b12060` tag resolves to
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. A depth-one checkout was
retrieved into disposable development storage. The archived installation
remains of unverified binary provenance.

| Slice | Evidence and remaining gate |
| --- | --- |
| Pinned ABI · `d690363` | The header probe matched seven C/Rust structs and 84 field offsets and widths on Linux x86-64. Corrected the scheduler callback signature and aligned MTMD field names. The check did not link or execute llama.cpp. |
| Layer split · `a22d508` | Dense Qwen3 split previews use pinned layer ordering, output slot, per-device KV and independent capacity with the aggregate policy ceiling. Two- and three-device fixtures passed. Native split dispatch stays disabled pending per-device buffer and runtime evidence. Existing single-device, partial, shared-memory and CPU routes remain available. |
| MoE memory evidence · `3b2a06a` | Qwen2 MoE shared and routed weights and conventional F16 KV now feed reporting and conservative context estimation. The pinned engine exposes an experimental host-expert cache. Qualify overrides and actual allocations before enabling it. Expert telemetry and transfer control need the versioned upstream boundary described in WP-0100. |
| Release evidence | Unix candidate jobs now preserve the pinned tag, compare headers before build and retain the library digest receipt. Workflow syntax and evidence fixtures passed offline. A hosted run and real target qualification remain open. |

**Next executable task.** Run the candidate evidence job on an authorized
build host. Verify the native library digests on the authorized target,
then measure a dense Qwen3 split with the pinned upstream `no_alloc` model
and context sizing path from `common/fit.cpp`. Capture device ownership,
weights, KV and graph scratch separately. Use that evidence to wire guarded
native layer-split dispatch. Then qualify the upstream MoE cache with explicit
host expert placement and bounded device and host reservations.

CAP-042 still requires actual observed transfer and recovery across supported
memory tiers. NVMe streaming, predictive prefetch, expert telemetry, and
additional scheduling modes have separate acceptance gates. January 2027
remains conditional on native inference and embeddings, packaged OpenAI and
Ollama clients, GPU and container, installation and upgrade, isolation and
fault containment, and the [target hardware matrix](reports/TALVIK-QUALIFICATION-RUNBOOK.md#target-qualification-matrix).
MarinaOS M0 retains its independent offline lifecycle acceptance.

## Previous continuation · Native execution and release preparation

Continued `feature/talvik-restoration-memory-hierarchy` from `cefabb1`.
The current checkout is reported by `git rev-parse HEAD`.

| Work | Evidence and remaining gate |
| --- | --- |
| Native contract · `11454fb` | Added a local tag and staged-library digest verifier. Installed ELF exports establish only scoped binary evidence. No authorized exact `b12060` checkout and trusted installed-build evidence were available. Field layout, split and expert contracts remain open. |
| Device load guard · `33afe1f` | Full and partial loads use the same selected-device headroom before FFI. Three-device and stale-device fixtures passed. Single-device loading, CPU fallback, and shared host admission remain in place. Cross-device splitting requires verified per-device buffer and KV bounds. |
| GGUF resource evidence · `84c5573` | Qwen3 MoE adds F16 KV sizing and verified routed-only, unfused expert payloads. Admission still charges full artifact size. Other Qwen, Gemma, Mistral/Mixtral, DeepSeek and GPT-OSS variants need their own layout evidence. |
| Native expert and memory-tier boundaries | The current wrapper has no verified expert access or movement operation. First require a stable backend hook that emits layer/expert IDs for the executed route, then a bounded residency operation with destination identity, completion, cancellation and invalidation. Keep static placement, mmap, and OS caching separate from controlled transfers. CAP-042's original measured allocation, transfer and recovery acceptance remains open. |
| Text runtime · `dc78270` | A failed preferred text context allocation can retry once without reducing the request budget. The serialized scheduler and ownership rules remain. Speculative decoding, continuous batching, concurrent modes, governed prefix sharing and measured machine tuning retain their own gates. |
| Release preparation | Unix isolated smoke tooling verifies optional upgrades, package digests, installed bytes, IPC health, and retained state. Synthetic test evidence only. The real release still requires exact native build evidence, native and embedding execution, packaged SDKs, GPU/container checks, real install/upgrade, isolation and fault containment. |

All 66 capability records and prior acceptance subcriteria remain intact.
Offline evidence includes fifteen GGUF tests and the storage wire fixture,
selected-device, allocation and recovery tests, three native-evidence script
tests and three release-smoke fixtures. Scoped strict Clippy, formatting and
diff checks passed. The Phenom was used for offline development only.

**Next executable task.** On an authorized checkout of the exact
`b12060` tag, capture the staged native evidence and compare the C and Rust
parameter layouts. Verify per-layer device assignment and per-device KV
allocation before adding a two-device split candidate. Independently, run
the clean/upgrade package checks on available Ryzen/RTX and Minisforum/Intel
targets under the [qualification runbook](reports/TALVIK-QUALIFICATION-RUNBOOK.md).
January 2027 remains conditional on those gates. The independent MarinaOS M0
offline install, boot and lifecycle qualification retains its own track.

## Previous continuation · 2026-12-28

Continued the feature branch from `1448b26`. The committed source slices are
`e406a8f` (dense Qwen3 placement), `3857d17` (independent accelerator
admission and device reservation diagnostics), `3fcd67f` (Gemma 4 expert
payload), `cf379e6` (idle context reclamation) and `2c4cc3e` (recurrent
checkpoint host ceiling). Use `git rev-parse HEAD` for the current revision.

| Stage | Result and remaining dependency |
| --- | --- |
| A · Model architecture | Dense Qwen3 static weight-group and F16 KV estimation now feeds the existing load planner. Qwen3.5, Gemma, Mistral, DeepSeek and GPT-OSS need independent attention, grouping and native allocator evidence before broadening automatic partial placement. |
| B · Multiple accelerators | Talvik plans a one-device load against independent headroom and revalidates that device at the native boundary. Identified device reservations and unattributed bounds are separate. Cross-device splits need exact native layer placement and KV buffer bounds, then a multi-GPU target result. |
| C · MoE resource evidence | Gemma 4 expert diagnostics distinguish routed, shared, and logical active payload while preserving full model admission. Other expert formats and observed router activity remain open. |
| D · Memory hierarchy | Opt-in context reclamation precedes model eviction under existing LRU and pressure policy. Transfers of live model weights require a backend operation with explicit completion, destination, cancellation and failure semantics. Existing mappings and host cache do not satisfy CAP-042. |
| E · Expert caching and prefetch | Open. The current adapter cannot observe executed expert IDs or request bounded individual expert transfers. Require a verified native access and residency contract before adding a production cache or predictor. |
| F · Execution optimization | Added a bounded per-context recurrent checkpoint payload ceiling. Speculative decoding, continuous batching, concurrent scheduling, governed prefix sharing, and measured machine-specific optimization retain their existing gates. |

Offline fixture checks covered GGUF validation, per-device admission and
reservations, shared memory, unavailable or ambiguous device evidence,
retention, eviction, context reset, prompt-prefix rules, checkpoint buffer
bounds, and the daemon storage schema. Scoped strict Clippy, formatting,
diff, and all 66 capability preservation checks passed. Native inference,
data transfers and benchmarks were outside the archive host's scope.

**Next implementation task.** Confirm the exact `b12060` layer-split and KV
allocation rules from authorized local source. Then add a bounded two-device
layer-split admission fixture with independent weight and KV ceilings and
pre-load identity validation. If that source is unavailable, continue
independently with a verified static GGUF layout while keeping the split gate open.

The [target matrix](reports/TALVIK-QUALIFICATION-RUNBOOK.md#target-qualification-matrix)
still tracks the archive Phenom, Ryzen/RTX workstation, and Minisforum/Intel
workstation. January 2027 remains conditional on hardware access and native,
package, SDK, embedding, GPU/container, context isolation, crash containment,
and independent MarinaOS M0 acceptance. Advanced research remains a separate
track. Artifact policy, distributed coordination and M0 package ownership
retain their existing founder decision records.

## Previous continuation record · 2026-12-27

| Item | Continuation evidence |
| --- | --- |
| Branch and baseline | `feature/talvik-restoration-memory-hierarchy`, continuing from `1da1650`. Runtime slice `0bef539` and Rust API compatibility slice `b0b5c2c`. Use `git rev-parse HEAD` for the current checkout and `git log -1 -- docs/TALVIK-COMPATIBILITY-ROADMAP.md` for this record's revision. |
| Source implementation | Request-driven host and dedicated VRAM pressure classification, explicit unknown and stale samples, hysteresis, and cooldown-aware bounded LRU recovery. Placement is reevaluated from fresh evidence on a new authorized load. Active contexts, model and quantization identity, requested context, pins, reservations, existing fallback policy, and retention remain protected. |
| Offline verification | 29 distinct focused fixture tests, strict scoped Clippy, workspace formatting, and diff checks passed. The preservation checker retained all prior capability rows and eight named subcriteria from `1da1650`. |
| Native and release status | Exact b12060, native model and embedding modes, packaged SDKs, GPU/container, installation/upgrade/rollback and recovery, isolation/containing native faults, and the independent MarinaOS M0 offline lifecycle remain open. CAP-042 still requires measured allocation and transfer across tiers with bounded pressure and recovery. Generic native allocation failures lack a reliable classification for automatic eviction. |
| Next implementation slice | Extend bounded GGUF weight-group and KV estimates and their placement fixtures to one additional backend-supported model architecture. Reject unsupported layouts and retain explicit unknowns. Continue release preparation independently when target access permits. |
| Targets | Phenom development support, Ryzen/RTX GPU workstation, and high-memory Minisforum/Intel are tracked in the [target qualification matrix](reports/TALVIK-QUALIFICATION-RUNBOOK.md#target-qualification-matrix). The [independent M0 reconciliation](reports/MARINAOS-LINUX-FOUNDATION-RECONCILIATION-2026-11-09.md) owns the Linux foundation gaps. |
| Open decisions | Confirm available target hardware and release-candidate scope against actual evidence. Preserve the open matters in the [founder decision register](MARINAOS-UNRESOLVED-ARCHITECTURE-DECISIONS.md), including ADR-0072 artifact policy and proposed ADR-0073 node coordination, and the package-ownership decision in the M0 reconciliation. Any authorization for live or proactive reconfiguration remains separate. |

## Acceptance rule

Talvik may claim a profile complete only when every in-scope endpoint and
behavior is either implemented and qualified or explicitly excluded by the
published profile. Unsupported recognized features must fail clearly; they
must not be silently ignored or return success-shaped placeholders.

Detailed endpoint status and evidence:

- [OpenAI compatibility](./TALVIK-OPENAI-COMPATIBILITY.md)
- [Ollama compatibility](./TALVIK-OLLAMA-COMPATIBILITY.md)
- [Capability matrix](./TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md)
