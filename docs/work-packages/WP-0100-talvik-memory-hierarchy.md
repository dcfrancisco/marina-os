# WP-0100 · Talvik hardware-aware memory hierarchy

Related ADRs are ADR-0003, ADR-0007 and ADR-0029. This slice implements the
inventory and static admission portion of CAP-042 and feeds subsequent work
on CAP-043 and CAP-049.

## Native dependency evidence

The Linux setup and tagged release workflows pin llama.cpp to `b12060`. The
local source retained for the previously qualified host library is
`e4b6c8ca6a6e8da70248da30709e897e7cc8615e`. Its local object store does
not resolve `b12060`, so the header inspection establishes evidence for the
host ABI only. Recheck the exact release source during candidate qualification.

The local native interface exposes ggml device classes and total/free memory,
an ordered device list, a GPU layer limit, device splitting, tensor buffer
overrides, and loading modes for memory mapping, locking and direct I/O. Its
lazy mode covers architecture-marked tensors and depends on memory mapping.
Talvik already supplies static device and layer controls while leaving native
loading defaults in place. This slice adds no new native symbols or loader
controls. The inspected flags alone do not establish a Talvik-controlled NVMe
tier, expert residency, prefetch, or runtime tensor migration.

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
