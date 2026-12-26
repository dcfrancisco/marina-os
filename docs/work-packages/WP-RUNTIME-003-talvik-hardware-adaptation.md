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

## Qualification boundaries

Use offline discovery, accounting, configuration and policy fixtures on the
Phenom. Native inference and platform optimization require authorized target
environments. Preserve exact `b12060` confirmation, native embeddings and
packaged SDK checks, CAP-042 tier transfer and recovery, GPU container smoke
qualification and independent MarinaOS M0 acceptance. Hardware discovery
does not install software, acquire models or modify system settings.
