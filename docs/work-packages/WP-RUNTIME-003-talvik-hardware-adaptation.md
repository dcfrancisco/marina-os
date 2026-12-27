# WP-RUNTIME-003 · Talvik universal hardware adaptation

ADR-0007 is the product requirement. This work builds on the hardware service,
model registry, native adapter, admission and placement in WP-0100.

| Stage | Existing capability and incremental work | Acceptance |
| --- | --- | --- |
| Observe and bound | Existing CPU/SIMD, RAM, native devices and model-store diagnostics. Extend with vendor, reported topology, NUMA and visible Linux cgroup-v2 memory ceilings. | Fixture coverage for legacy, incomplete and constrained hosts. Effective headroom never exceeds known host or visible cgroup headroom. |
| Choose execution | Existing portable CPU and qualified CUDA, Vulkan and Metal route selection. Layer-limit, hybrid recommendations and allowed CPU fallback remain governed by current admission. | Separate installed hardware, driver evidence, initialized devices, and model/backend qualification. Preserve deterministic fallback and explicit GPU-required rejection. |
| Configure | CPU workers use visible logical parallelism under an optional enforced ceiling and share the decision with native contexts. | Verify settings and reasons. Batch, context, residency and layer tuning must stay inside supported backend controls and cannot silently change requested model behavior. |
| Persist and validate | Maintain versioned machine observations separately from overrides. Treat missing native or driver identity as insufficient to reuse model performance decisions. | Invalidate optimization on meaningful changes. Qualify driver/native, environment and model identities before tuning results can be reused. |
| Adapt at runtime | Use current pressure and existing reservations and LRU. Extend thermal, contention and performance adaptation only after instrumented evidence. | Bounded, observable, policy-controlled transitions with no interruption of active requests by default. |

## Initial source slice

On Linux, process admission observes finite `memory.max` and current usage
along the visible standard cgroup-v2 hierarchy. A finite ceiling with unknown
usage cannot be treated as free capacity. Unobserved or unsupported hierarchies
retain host-only admission. Container identity, hidden ancestors, cgroup v1,
VM attribution, thermal/power limits, centralized driver and non-Linux
resource-limit discovery remain separate verification obligations.

`TALVIK_THREADS` retains the explicit worker override. A positive
`TALVIK_MAX_INFERENCE_THREADS` is an operator ceiling. Invalid ceiling values
use a one-worker safe default. Text, embedding and vision context creation
share the worker plan. Existing text, model, scheduling and residency behavior
is preserved. Changing the plan does not reconfigure an active context.

Ten focused worker policy, topology, filesystem and memory-scope tests
passed offline, with strict scoped Clippy and workspace formatting. Model
execution and target-hardware qualification remain open.

## Machine profile and backend evidence

Linux discovery inspects at most 256 visible PCI entries and records display
and processing-accelerator vendor IDs, binding names and reported driver
versions. An incomplete scan leaves PCI evidence unknown. Hardware and driver
observations cannot enable a backend. A route is available only when the
linked runtime reports a usable device. Unavailable, undetected, unsupported
and unknown are distinct results. Portable CPU fallback and acceleration
qualification retain the existing placement policy.

Talvik records a versioned diagnostic profile beside the configured daemon
registry at startup. The profile contains stable machine, resource-limit,
driver, device and build evidence, and CPU worker defaults before operator
settings. Changes to the schema or to observed inputs replace the prior
profile. Transient free memory is excluded. Missing native-library identity
remains unknown; profile contents are never loaded as configuration or reused
as optimization evidence. Exact model- and runtime-version-aware invalidation
will be required before automatic reuse of measured tuning results.

Fourteen focused hardware, placement and resource-response tests passed
offline, including temporary-directory profile replacement, missing CUDA
runtime evidence and discrete/shared-device fixtures. Strict scoped Clippy,
formatting and diff checks passed. No daemon was started to verify persistence.

## Model-aware placement evidence

The existing placement route now reads one bounded model header for
architecture, quantization, expert metadata, layer count, declared context
and scoped KV estimation. Explicitly unknown expert, context and quantization
facts remain unknown. From the same admission inputs it derives a conservative
CPU context budget rounded to the native reservation unit. This is advice,
with no change to quality, explicit context requests, batch configuration or
movement of resident models.

Three placement fixtures and one placement response fixture passed offline.
They cover constrained context headroom, allocation-unit rounding, unknown
model limits, deterministic route candidates, and policy-gated CPU fallback.
Strict scoped Clippy and formatting passed. Native and target validation are
open.

## Qualification boundaries

Use offline discovery, accounting, configuration and policy fixtures on the
Phenom. Native inference and platform optimization require authorized target
environments. Preserve exact `b12060` confirmation, native embeddings and
packaged SDK checks, CAP-042 tier transfer and recovery, GPU container smoke
qualification and independent MarinaOS M0 acceptance. Hardware discovery
does not install software, acquire models or modify system settings.

## Runtime adaptation milestone

CAP-049 and CAP-057 now have offline evidence for on-demand host and dedicated
VRAM pressure classification, stale handling, hysteresis, and bounded LRU
recovery using the existing lifecycle and reservation rules. New authorized
loads reevaluate the plan. Performance and thermal adaptation and measured
pressure relief are still qualification obligations. The current evidence
and configuration controls are recorded in [WP-0100](WP-0100-talvik-memory-hierarchy.md#adaptive-runtime-pressure-and-recovery).

## Executable configuration

Load admission constructs a fresh execution configuration from current host
and device observations, the existing weight and context reservations, and
operator policy. It resolves an automatic GPU request to a concrete eligible
backend and selects a fitting, uniquely named device using that backend's
reported order. If that backend has no eligible placement, an automatic
request can try the next backend in the existing order. Explicit GPU backend
choices stay within the chosen family.
Existing policy governs CPU fallback after resource or native-load failure.

The same configuration is passed to the native adapter. The adapter checks
the selected device again before FFI loading; a changed or ambiguous device
cannot receive the old plan. Context creation uses the captured worker
settings and the text physical batch ceiling. The ceiling is bounded by the
existing 512-token native limit and actual allocated context, with an optional
enforced lower limit. Embedding and vision keep their existing batch behavior.
No new llama.cpp symbols or unverified offload controls are used.

Placement previews and diagnostic machine profiles are never replayed.
Revalidation uses live evidence on each load, and resident configurations
are discarded on unload. Profile schema 2 records the portable batch default
separately from operator settings and replaces an older profile on the next
daemon capture. Resident API diagnostics separate the validated
settings, the settings used after fallback, and observed backend allocations.
Model identity, quantization, requested context and quality settings are
preserved. Native execution, target performance, exact `b12060` confirmation,
embeddings and packaged SDKs, full CAP-042 transfer and recovery, GPU container
qualification and independent MarinaOS M0 acceptance remain open.

Fifty-one locked offline checks passed, covering legacy CPU, discrete and shared-device selection,
driver absence, constrained memory, explicit overrides, stale device and
profile evidence, fallback, eviction, residency and compatibility response
shape. Strict scoped Clippy, formatting and diff checks passed. Real-model
execution, live allocation telemetry and target validation remain open.
