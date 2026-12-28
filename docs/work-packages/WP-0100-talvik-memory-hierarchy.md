# WP-0100 · Talvik hardware-aware memory hierarchy

Related ADRs are ADR-0003, ADR-0007 and ADR-0029. This slice implements the
inventory and static admission portion of CAP-042 and feeds subsequent work
on CAP-043 and CAP-049.

## Native dependency evidence

The Linux setup and tagged release workflows pin llama.cpp to `b12060`. The
official tag resolves to `e4b6c8ca6a6e8da70248da30709e897e7cc8615e`.
This independently confirms the historical source reference. A trusted build
record tying the installed libraries to that commit is still unavailable.

The local native interface exposes ggml device classes and total/free memory,
an ordered device list, a GPU layer limit, device splitting, tensor buffer
overrides, and loading modes for memory mapping, locking and direct I/O. Its
lazy mode covers architecture-marked tensors and depends on memory mapping.
Talvik already supplies static device and layer controls while leaving native
loading defaults in place. This slice adds no new native symbols or loader
controls. The inspected flags alone do not establish a Talvik-controlled NVMe
tier, expert residency, prefetch, or runtime tensor migration.

### Release ABI evidence

The archive host's installed ELF exports the model loader, decode, context
batch/sequence queries and sequence memory/state operations. It also exposes
internal C++ split-state, memory breakdown and MoE-cache symbols. The ELF
build ID and SONAME identify the inspected binary. They cannot establish
`b12060` provenance, struct layout, or a stable C ABI for individual experts.
The official tag was fetched at depth one into a disposable development
checkout. `scripts/check-talvik-native-layout.py` compiled and ran two small
layout-only probes against the pinned headers and actual Rust definitions.
All seven structs and all 84 field offsets and sizes matched on Linux x86-64,
including MTMD, after aligning C field names and correcting the scheduler
callback signature. No native library was loaded by the probes.

| Contract | Pinned source evidence and Talvik boundary |
| --- | --- |
| Devices and layers | `include/llama.h` accepts a null-terminated ordered device list and weights in a `llama_max_devices()`-length split array (16 in `src/llama.cpp`). `src/llama-model.cpp` normalizes cumulative weights as floats, then uses a strict upper bound over the offloaded suffix of repeating layers plus the output slot. Input weights stay on CPU. |
| Tensor split and identity | Row split uses a backend split buffer when available. Tensor mode constructs a meta-device and has separate architecture restrictions. ggml exposes device name and optional device ID. A snapshot index is ephemeral. |
| Context and KV | The public parameters set logical batch, physical batch, and sequence limits. `src/llama-context.cpp` pads context capacity to 256, defaults to F16 K/V and enables KQV offload. For conventional attention, `src/llama-kv-cache.cpp` uses the assigned layer's device buffer when KQV is offloaded. Shared, recurrent, SWA and MLA layouts need separate accounting. |
| Expert cache and transfers | The C surface has experimental `moe_cache_size` and model tensor-buffer overrides. `src/llama-context.cpp` and `src/llama-moe-cache.cpp` manage routed IDs and cache copies internally, including asynchronous ggml transfers and synchronization. There is no public per-expert residency, transfer or cancel contract or predictive NVMe scheduling API. Lazy reads can use mmap. |
| Speculation and concurrency | Public MTP fields and sequence-aware batch and memory operations are building blocks. The draft and verify scheduler is implemented in the upstream C++ common layer. Device-level pipeline parallelism has separate capability gates. Talvik request isolation and continuous batching still need their own scheduler integration. |

Before enabling expert management, expose bounded read-only routing and
transfer counters from a versioned C shim at the upstream scheduler boundary.
Any external prefetch operation would additionally require device ownership,
completion and cancellation, and cache invalidation semantics. Qualify the
existing upstream cache before introducing a separate algorithm.

The pinned cache requires GPU backends, a MoE model, and GPU-assigned layers
whose complete routed weight sets are host-resident. It rejects tensor
parallelism. A Talvik integration must admit those host weights, device cache
slots and host slot maps before combining the documented tensor buffer
overrides with the experimental context setting. It also needs diagnostics
for native refusal or cache bypass. The upstream cache's on-demand copies
remain distinct from explicit storage-tier movement and predictive prefetch.

The target sizing shim exercises the engine's existing cache initialization
using the pinned host-expert buffer override. For Qwen2/Qwen3 MoE it compares
cache disabled with the requested cache budget on the same dedicated GPU.
Both probes use `no_alloc` and preserve routing and model weights. The
gate requires stable device identity, a positive device context delta
within the requested cache size, and separate host and GPU headroom. This
is qualification preparation for the real native cache. It does not enable
Talvik's production cache, run inference, observe hits or transfers, or
implement NVMe residency.

The saved paired evidence carries the native library receipt, model digest,
physical device identity, context/batch, and operator budgets. The qualification
helper checks these against candidate artifacts and the requested cache plan
without invoking native sizing again. A candidate with mismatched identity,
configuration, or failed sizing cannot reuse the evidence. A guarded production
activation still needs current resource reservations, actual cache behavior,
cancellation, lifecycle invalidation and failure recovery on a target.

Before enabling new native execution modes, compare the pinned C
`llama_model_params`, `llama_context_params` and batch declarations with
the Rust layouts field by field. For splits, verify device ordering, split
weight interpretation, each backend's buffer allocation, KV ownership and
failure cleanup. For MoE, verify whether the exact revision exposes routed
expert identity, a cancellable residency operation and lifetime guarantees.
For advanced execution, check the associated decode and sequence APIs and
draft/context ownership. Context flags, native batching parameters and an
internal C++ symbol alone do not establish those contracts.

`scripts/talvik-native-evidence.py` binds a clean exact local tag and staged
native artifact digests in a portable evidence file. Compare it against
evidence from the trusted build job before running candidate checks. Three
synthetic offline tests cover matching evidence, changed bytes, dirty and
wrong revisions, missing tag and missing libraries.

## Implemented slice

- Authenticated `GET /v1/resources` exposes host RAM, native device pools,
  configured placement, backend layer-limit support and existing budget
  controls. Linux model-store capacity is sampled for one directory and direct
  NVMe backing is reported only when sysfs identifies it.
- Host RAM remains the admission pool for CPU and known shared accelerators.
  Dedicated VRAM admission uses the same backend ordering and first-device
  rule as native load. It keeps existing peak and reserve estimates. Unknown
  pool class fails admission for GPU-required placement or when an explicit
  dedicated VRAM budget cannot be enforced. Storage capacity is diagnostic.
- The scheduler, registry, eviction, model lifecycle and inference protocols
  retain their existing ownership. `/api/ps` remains the model-level view.

## Verification record

The locked offline checks on the Phenom used the installed native libraries
and a disposable Cargo target directory. The two adapter library suites
passed 30 tests. The runtime passed five admission, four hardware, and three
mock eviction/residency regressions. The daemon resource JSON fixture also
passed. Strict Clippy for the runtime, the native adapter crates and the
`talvikd` test targets, workspace formatting, and `git diff --check` passed.
The hardware probe used the temporary filesystem. No models ran, and the
opt-in native model fixtures remained ignored.

## Qualification obligations

Use deterministic pool fixtures for zero and unknown capacity, shared RAM,
budget boundaries, same-device preflight, CPU fallback and wire shape. Qualify
real CPU, discrete GPU, shared GPU and NVMe observations on their relevant
targets. Verify packaged scope enforcement and memory reporting with precise
artifact, native backend and hardware identification. The first slice does
not claim per-tensor allocation, oversubscription, NVMe model streaming,
predictive expert loading or dynamic tensor placement.

CAP-042 retains its full acceptance criterion of observed allocation and
transfer across supported memory tiers with bounded pressure and recovery.
Inventory and admission are partial implementation milestones. GPU container
qualification (CAP-026) remains a separate WP-0100 obligation, including a
native GPU-container smoke run on a supported host.

## Adaptive runtime pressure and recovery

The runtime classifies effective host and dedicated VRAM headroom on demand
using existing hardware snapshots. The host threshold is the safety margin
plus runtime overhead. The device threshold is the VRAM reserve. Shared
accelerator memory is represented by the host pool. Recovery from either
pressure status requires the relevant threshold plus
`TALVIK_PRESSURE_HYSTERESIS_BYTES` (default 128 MiB).

An enabled automatic-eviction policy may reclaim an idle resident model
after a retryable memory rejection using the existing LRU and per-request
recovery budget. `TALVIK_PRESSURE_COOLDOWN_SECONDS` (default 2) limits
pressure-driven eviction between recovery attempts for separate requests.
The explicit resident-count policy retains its existing path. Fresh host
telemetry is required for pressure recovery. Unknown device capacity cannot
justify eviction. A measured dedicated VRAM shortage at native pre-load
validation can enter bounded recovery. Generic native load failures keep
their existing error path.

Placement is reevaluated on a new authorized load. Resident contexts keep
their model identity, context, quantization, and placement while active. The
runtime preserves reservations, pins, and idle retention. The existing
admission policy and diagnostic snapshots continue to detect changes caused
by other processes. Native allocation failure classification beyond measurable
shortage, observed target pressure and recovery, and live tier movement
remain open. See the [target qualification runbook](../reports/TALVIK-QUALIFICATION-RUNBOOK.md).

Offline verification on the archive host passed 29 distinct focused tests,
including pressure transitions, lost telemetry, duplicate dedicated devices,
shared-pool accounting, cooldown, LRU and pinning, active reservation
protection, lifecycle placement, pre-load guard behavior, and the additive
HTTP schema. Scoped strict Clippy, workspace formatting, and diff checks
also passed. No model execution or target memory-transfer measurements were
performed.

## Unified resource accounting

The runtime records resident weight estimates once, tracks the logical
load-peak and active-context reservations, and retains a per-model context
high-water estimate until a confirmed reset or unload. Active and retained
context estimates for the same model are combined by maximum. Failed and
cancelled work can leave a conservative high-water estimate because backend
allocation release is not independently observed. Existing FIFO, resident
count, pinning and bounded LRU recovery remain authoritative. Active eviction
protection now follows the model ID even when it differs from the request ID.

Host availability is compared with incremental reservations. The logical
budget also includes resident estimates. GPU admission excludes known shared
pools from the dedicated VRAM bound. A conservative GPU weight bound for
unknown native attribution is not added to the resident weight total as
another physical allocation. Host process RSS, device availability, estimated
weights and logical reservations remain separate observations. Actual KV and
scratch allocations remain unknown. `TALVIK_RUNTIME_OVERHEAD_BYTES` adds a
configurable logical allowance to the existing host safety margin and
defaults to zero for compatibility.

Locked offline verification passed 14 focused checks for accounting, admission,
LRU recovery, residency, context reset, queueing and the resource response.
Strict Clippy for the runtime and daemon test targets, workspace formatting,
and diff checks passed. Native allocation and target hardware qualification
remain open.

## Static recommendations and opt-in adaptive placement

`GET /v1/models/{id}/placement` evaluates registered nonresident models using
the existing admission checks and a single inventory snapshot. It explains
the configured, CPU, maximum GPU offload and static hybrid candidates.
Hybrid evaluation uses the existing `n_gpu_layers` control and, where
available, a bounded header-only layer count. A partial layer count never
discounts the whole-model VRAM envelope. The local host ABI inspection
supports the existing control, and this slice adds no native symbols or
unverified offload controls. Exact release-pin confirmation remains open.

`TALVIK_ADAPTIVE_PLACEMENT=1` enables the CPU alternative at load after a
retryable GPU admission failure, provided the configured policy permits CPU
and host admission has passed. The GPU envelope then includes conservative
context and runtime-overhead allowances. The backend receives the admitted
request directly. A CPU fallback preserves the requested backend and policy
in model diagnostics and reports the reason. Both default and opt-in modes
still use the existing residency limit, pinning and bounded LRU recovery.

Real-model embedding execution, pooled and encoder embedding obligations,
packaged client checks, exact `b12060` binary provenance, target hardware,
GPU containers, and MarinaOS M0 qualification remain open. This work neither
requires nor establishes runtime tensor relocation, model streaming from
NVMe, or predictive expert loading.

| Verification layer | Status |
| --- | --- |
| Source implementation | Placement recommendation, admitted backend request, and opt-in resource fallback implemented. Dedicated VRAM context bounds exclude models on known shared pools. |
| Offline verification | 17 focused runtime and daemon checks passed with the installed native library and a temporary Cargo target. They cover deterministic options, insufficient capacity, opt-in policy, shared memory, queueing, LRU, pinning, reset and additive wire responses. Strict scoped Clippy, workspace formatting, and diff checks passed. |
| Native model and packaged qualification | Open. No model ran. Observed layer, weight and KV allocation and packaged route and client behavior require a candidate with the exact native dependency. |
| Target-hardware qualification | Open. Require measurements and recovery evidence on the intended systems, including the independent GPU container obligation and full CAP-042 tier-transfer criterion. |

## Automatic partial offload

When the operator leaves the GPU layer count unset, Talvik can reduce it
after whole-model admission fails on an eligible dedicated GPU. The planner
uses complete, validated `blk.N` groups in single-file Llama and Qwen2 GGUF
headers without a paired projector and with a supported KV estimate.
Unknown tensor types, incomplete groups,
split artifacts and unsupported architectures keep the whole-model admission
and fallback path. The cached host source shows layer and output-slot
assignment through the existing `n_gpu_layers` option. The tagged source now
confirms this contract. Candidate linkage and measured allocation stay open.

Admission uses the largest repeating groups for the proposed layer count
plus an extra group, all non-layer tensors, and known weight estimate
overhead. It budgets the full estimated context without assuming a KV split.
Configured overhead, load peak and VRAM margins apply. Host preflight still
reserves the full model. Subsequent admissions keep a conservative full-weight
charge for resident GPU models. Shared devices use the host pool. These
bounds are estimates and require native allocation qualification.

Talvik refreshes hardware after bounded artifact inspection, checks artifact
size and modification time, and rechecks dedicated headroom before FFI for
automatic partial loads. Each fresh load recalculates placement. A context
beyond the admitted automatic GPU envelope returns an explicit error without
evicting unrelated models. Existing device order, authorized CPU fallback,
residency, pinning and bounded recovery apply. Registered backend routes are
assessed through the single-device load path. Multi-GPU tensor splitting
remains open despite support for split controls in the inspected host header.

The cumulative matrix assigns individual evidence to VRAM/RAM movement,
expert residency, classification, caching and prefetch, managed NVMe model
and expert streaming, asynchronous transfers and bandwidth-aware scheduling.
The original full CAP-042 criterion still requires observed allocation and
transfer across supported tiers with bounded pressure and recovery. Native
load and target qualification, GPU containers, native embeddings and
packaged SDKs, exact native revision and MarinaOS M0 remain open.

Nineteen focused locked offline checks passed on the Phenom. They cover
validated and incomplete tensor groups, stale artifact and device evidence,
VRAM and host limits, explicit overrides, legacy CPU and shared-device
fallback, residency, eviction, context reservations and response compatibility.
Strict scoped Clippy, formatting and diff checks passed. Native inference,
model transfer and target-hardware performance were not exercised.

### Dense Qwen3 static placement

Single-file dense `qwen3` headers can use the same bounded layer placement
with explicitly declared K and V widths, scalar head counts and complete
tensor extents. Qwen3 head width can differ from embedding width divided by
query heads. Expert tensor markers or metadata, sliding-window declarations,
unsupported tensor types and incomplete layer groups keep automatic partial
placement unavailable. Qwen3.5, Gemma, Mistral, DeepSeek and GPT-OSS require
separate evidence for cache layout, tensor grouping and backend execution.
Historical Qwen3 execution evidence does not qualify this placement path.

Thirteen GGUF fixture tests and the existing automatic partial offload
regression passed offline, with scoped strict Clippy. The real-artifact
fixture remained ignored. This is a static estimate and does not close
native Qwen3 allocation or CAP-042 transfer qualification.

### Independent accelerator pools

Talvik tries each uniquely named, usable device within the selected backend
in its reported order. It selects a device that independently passes
admission. When no whole-model candidate fits, the existing automatic
partial-offload rules may choose a fitting device. The native adapter
resolves the selected name again within its backend before passing the
existing one-device list to llama.cpp. Missing or ambiguous names cannot
reuse the plan. Shared devices use host admission and the operator's
dedicated VRAM ceiling retains its aggregate meaning.

`/v1/resources` reports per-device capacity, logical resident weights and
context bounds, and an unattributed dedicated reservation bucket under
`hardware_adaptation.device_reservations`. Missing or ambiguous placement
cannot be attributed to a particular device. Physical available bytes
remain distinct from logical bounds. Each load uses a single device pool.

The cached host ABI exposes a device list and tensor split controls, but
safe cross-device splitting needs measured per-device worst-case buffer
bounds and target results on the verified source revision. No split execution
or physical device topology is claimed here. Admission, placement,
accounting, pressure and native guard fixtures verify this source slice.

### Dedicated headroom revalidation

Full and automatic partial GPU loads now pass the admitted minimum free
bytes to the existing native guard. It rechecks the selected device by name
within its backend immediately before loading. Other devices cannot satisfy
that guard. Shared memory still uses host admission, and an unavailable
guard does not become a dedicated reservation. CPU fallback and registry
recovery retain the existing policy. Placement previews report the selected
device's memory evidence when a route succeeds.

Offline fixtures cover three devices with different headroom, the boundary
including context and reserves where policy calls for them, shared pools,
and a native fixture where another device cannot rescue a stale selected
device. Layer and tensor splitting remain pending exact native allocation
semantics and multi-GPU qualification.

### Pinned layer-split admission preview

The existing model placement route can estimate a b12060 contiguous layer
split for validated dense Qwen3 weights on two to sixteen named, dedicated
devices within the selected backend. The plan follows current device order,
sets the full repeating-layer plus output slot count, and encodes ordered
slot counts as a 16-entry native split-weight array. The output slot budgets
non-layer and artifact overhead and has no KV. Each repeating slot budgets
its per-layer share of padded full-attention F16 KV with the existing
reservation floor.

The estimate checks observed device free memory, total capacity less existing
device reservations, and the unchanged aggregate GPU ceiling. Shared pools
and unresolved device identities are excluded. Unattributed residents,
active load reservations, missing artifact evidence, overflow, and insufficient
capacity yield no split candidate. Two- and three-device deterministic tests
cover per-device weight/KV, the output slot, ceilings and insufficient pools.

Dispatch is disabled. Before binding these parameters to an actual model
load, measure the pinned backend's per-device buffer, allocator padding
and graph scratch with the `no_alloc` model/context probe or equivalent
trusted measurement. Native pre-load revalidation and post-load accounting
must include every selected device before enabling split execution.

The target-only qualification size probe now uses the pinned
`llama-ext.h` staging interface to read model, context and compute buffer
sizes from a `no_alloc` context. It verifies ordered dedicated devices and
distinct physical identities, accounts for host and unattributed buffers,
and compares each result to the admitted preview, including the device
safety reserve. It does not decode. Native dispatch stays disabled.
The archive host compiled the probe with `-fsyntax-only` against b12060 and
ran synthetic plan and sizing-report fixtures. A trusted-library target run
is required before using this evidence to change runtime admission.

### Gemma 4 expert payload accounting

The existing bounded GGUF storage inspection reports declared expert counts,
routed block count, routed and shared weight bytes, and a logical per-token
payload for validated single-file Gemma 4 MoE layouts. The estimate counts
the declared routed fraction and charges routers, scales, shared experts
and all other tensors in full. Missing declarations, unknown types,
inconsistent shapes, incomplete files or ambiguous fused and separate weight
groups do not establish an active payload. Runtime admission continues to
charge the full model. No model-router changes, observed expert activation,
native expert residency, or cache mechanism were introduced.

Fourteen GGUF fixture tests and the daemon storage diagnostic passed offline.
The real-artifact fixture remained ignored.

### Qwen MoE resource evidence

For a single-file `qwen3moe` header with valid routing counts and explicit,
scalar full-attention dimensions, Talvik estimates F16 KV payload for the
existing context reservation. The artifact diagnostic adds per-token routed
weight evidence only when every repeating block has the recognized unfused
router and expert weight shapes and storage extents validate. Unknown or
alternate layouts do not gain selective offload or expert-size-based
admission. Model admission continues to budget the whole artifact.

The pinned `src/models/qwen2moe.cpp` and `qwen3moe.cpp` establish the
unfused routed tensor names and shapes. A Qwen2 MoE header also needs the
shared router and gate, up and down tensors. Its conventional attention
width derives from embedding width and query heads. The estimate charges
the full shared branch and all router tensors. Alternate layouts remain
unknown. Sixteen GGUF fixtures and the daemon storage diagnostic passed
offline. Real inference, expert access, native KV allocation and other Qwen
MoE, Gemma, Mistral, Mixtral, DeepSeek and GPT-OSS layout evidence stay open.

### Idle-context reclamation before model eviction

With `TALVIK_RECLAIM_IDLE_CONTEXTS=1` and automatic eviction enabled, one
retryable pressure rejection can release a retained context via the existing
backend reset operation before unloading model weights. Recovery uses the
existing idle LRU candidate and cooldown. A successful context release keeps
the model resident, removes its logical context reservation, and retries
admission with fresh evidence. It preserves the remaining eviction budget.
The option defaults off. Pins, active requests, idle retention, and the
explicit model-count limit keep their existing protection.

The native reset path releases context memory. This is lifecycle reclamation
and does not migrate resident model tensors or restore them from another
tier. The inspected loading flags cover static placement and filesystem
mapping. An engine operation with observable transfer completion, tier
identity, cancellation and recovery is still needed for CAP-042. Expert cache
integration also needs an observer for actual routed experts and a compatible
expert residency operation. Fixture results establish control flow and
reservation updates. Actual memory reclaimed remains a target measurement.
