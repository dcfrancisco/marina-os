# ADR-0007: Hardware-Aware Runtime

- Status: Accepted

## Context

Model feasibility and performance depend on available CPU, GPU, NPU, device memory, system memory, topology, and live health. A backend-neutral runtime that ignores hardware cannot make reliable admission or model-selection decisions.

## Decision

The runtime detects and normalizes available CPU, GPU, NPU, and memory resources. It uses those facts, model manifests, quantization variants, policy, and current load to select a compatible model and placement automatically. Hardware-specific behavior remains behind the hardware abstraction and backend adapters.

The initial Hardware Service reports operating system, architecture, CPU,
logical/physical cores, RAM, and available SIMD capabilities with explicit
GPU/NPU placeholders. Discovery is a platform service, not a vendor
optimization layer.

## Consequences

The runtime can make useful choices across heterogeneous machines and reject impossible requests before loading. Discovery is platform-specific, information can be incomplete, and automatic selection must expose its rationale and allow policy-bounded overrides.

## Alternatives Considered

- Requiring users to select devices and model variants shifts complex systems knowledge to every client.
- Leaving placement entirely to backends prevents consistent quotas, observability, and cross-backend policy.
- Supporting only CPU execution would simplify the first version but fail the project’s local-performance and accelerator goals.

## Future Considerations

Research NUMA, unified memory, device loss, multi-device placement, NPU APIs, thermal/power constraints, and quality-aware quantization selection.

## Talvik product requirement

Talvik is the standalone, resource-governed inference runtime for
heterogeneous machines, including progressively qualified native packages,
container and edge deployments. MarinaOS is the intelligent governed OS
environment with independent Linux-first startup. Cloud AI owns intelligent
provider access, Agent Builder owns agent creation and orchestration, and
DeliveryOS owns AI-native software delivery. Changes to ownership require
founder approval.

Talvik automatically discovers the machine it can see, assesses a requested
model against compatible execution routes, and derives safe settings for
supported configurations. This extends the accepted hardware service and
backend-neutral planner. The selected model, quantization and requested
execution semantics remain explicit. Automatic tuning must never silently
substitute a model, change a quantization or reduce a requested context.

The precedence is enforced security and resource ceilings, explicit operator
settings, compatible machine-specific settings, automatic selection, then safe
defaults. Machine observations and any automatic settings are versioned and
kept separately from operator overrides. Performance results may be reused
only after revalidating their hardware, driver, native build, model and
resource scope. Unknown evidence cannot establish compatibility. Reconfiguring
active workloads needs an explicit policy and a safe transition.

Portable CPU remains the baseline when compatible with the installed native
libraries. Discovery itself cannot acquire models, install packages or drivers,
request elevation, or change system settings. Existing explicitly configured
model acquisition retains its own lifecycle and policy.

Implementation and verification are tracked in
[WP-RUNTIME-003](../work-packages/WP-RUNTIME-003-talvik-hardware-adaptation.md)
and the Talvik cumulative capability matrix.
