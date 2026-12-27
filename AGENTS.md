# MarinaOS assistant and multi-agent instructions

> Current direction (2026-11-09): MarinaOS is the Linux operating-system
> product. M0 prioritizes an independently installable and bootable Ubuntu 24.04
> LTS amd64 foundation. Talvik is optional and cannot gate Linux startup.
> OIP and Delivery One/Delivery OS are outside this project. Historical sections
> below retain compatibility and implementation history; conflicting priority
> statements are superseded by the [Linux foundation reconciliation](docs/reports/MARINAOS-LINUX-FOUNDATION-RECONCILIATION-2026-11-09.md).

This file is the durable briefing for AI assistants working in this repository.
Read it before acting. Do not ask the user to restate this project context when
the task is covered here.

## Mission

MarinaOS is the Linux operating-system product and intelligent deployment
environment. Marina is the persistent logical intelligence (proposed), and
Talvik (provisional name) is the cross-platform standalone model-runner service
for Linux, macOS, and Windows. OID is a historical/client identity and remains
an implementation compatibility layer in current source.
The product goal is a computer users can prompt to inspect, plan, operate,
verify, recover, and maintain itself under explicit policy and human approval
boundaries.
The runtime owns model lifecycle, policy, hardware awareness, streaming,
cancellation, observability, and recoverability. The console is a client and
must not own runtime state or backend-native handles.

The near-term product proof is a trustworthy local model service: load a local
model, run an independently addressable streaming request, cancel it, observe
health/metrics, and expose a small compatibility API. The long-term product is
an OID-owned router that can select local or remote backends by capability,
policy, health, and resource fit.

## Current truth

- The workspace builds a native llama.cpp boundary behind `LLAMA_CPP_LIB_DIR`.
- GGUF discovery, multi-model load/unload, tokenization, streaming generation,
  cancellation, persistent per-model native context reuse, sampling controls,
  and generation metrics exist in code.
- The current runner is CPU-first with one active generation, bounded queueing,
  memory admission, and model residency. It is a standalone local model
  service; remaining usability work must be implemented and measured rather
  than deferred behind milestone paperwork.
- The governed operation lifecycle (plan, approval, execution, verification,
  rollback, evidence) is a separate foundation and must remain intact.
- Reference local runner is an interoperability target and reference UX, not OID's internal
  architectural boundary. OID must not require Reference local runner to run local models.
- The model runner is independently installable: `talvikd` is the daemon,
  `talvik` is its client, and `oid-console` is an optional client.
- The canonical user installation is `$HOME/.marina` on Linux/macOS and the
  equivalent per-user Talvik home on Windows; binaries, native libraries, and
  models do not belong in the source repository.
- Talvik must expose a versioned API usable by MarinaOS/OID, AI assistants, and other
  system clients; OpenAI-compatible HTTP is an edge, not the internal API.
- Only Talvik is a cross-platform release for Linux, macOS, and Windows. OID
  and the AI desktop/OS are Linux-first; a dedicated OID model may be served
  by Talvik but must never bypass OID policy, approval, evidence, or skills.
- Guardian authority is independent: model output, orchestration, and
  subordinate agents never self-authorize privileged execution.
- New or amended ADRs in the 0063+ cognitive/distributed/interface architecture
  stream are proposals until founder acceptance.
- Linux foundation work (Stream A) takes precedence over optional cognitive
  implementation work (Stream B).

## Working rules

1. Inspect the repository and relevant ADR/WP before changing architecture.
2. Prefer small, reviewable slices with tests and documentation updated in the
   same change.
3. Preserve backend neutrality: no llama.cpp, Reference local runner, provider SDK, tensor, or
   native pointer types may cross the runtime API.
4. Preserve security and recoverability: model artifacts, requests, routing
   choices, approvals, failures, and lifecycle transitions need explicit policy
   and observable evidence.
5. Do not let planning or qualification paperwork block feasible runtime
   improvements. If an implementation changes an architectural invariant, add
   or update an ADR and link the implementing WP in the same slice.
6. Do not claim a feature is complete because a placeholder compiles. State
   whether it is implemented, contract-only, unavailable without a native
   dependency, or intentionally deferred.
7. Run the narrowest relevant checks first, then workspace checks when practical:
   `cargo fmt --all -- --check`, `cargo test --workspace`, and strict Clippy.

## Talvik capability preservation

Talvik development follows Restore, Stabilize, Extend, and Qualify. Restoration
and extension can proceed in separate work packages with explicit dependencies.
Build every feature on the existing architecture, reuse backend capabilities
where appropriate, preserve accepted behavior and backward compatibility, add
regression tests, update the cumulative capability matrix, and provide an
independently runnable acceptance check. Record execution evidence before
qualifying a model, backend, platform, or performance claim.

Use the [Talvik roadmap](docs/TALVIK-COMPATIBILITY-ROADMAP.md) and
[cumulative capability matrix](docs/TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md).
Use the current continuation section in the roadmap before repeating any
architecture review. Keep the release qualification and advanced development
tracks independent.

Accepted requirements accumulate. Preserve historical acceptance criteria,
test coverage, public contracts, and qualification evidence. No request
implicitly weakens an existing obligation. Removals, replacements, changes
to product ownership, and weaker requirements need explicit founder approval.
Keep the original record and link the approval and migration or regression
evidence. Record deferred work under the original identifier and acceptance
criteria. Keep source, offline, native, target and release evidence distinct.
Keep failing acceptance tests available and record the failure with the
owning work package. Partial implementation and research results do not
close the original acceptance gate.

The Markdown capability matrix is authoritative. Regenerate its JSON
projection with `python3 scripts/check-talvik-capabilities.py --write` and
run the checker against the pre-change baseline using `--against <local-ref>`.

## Multi-agent protocol

Agents may work in parallel only when their write sets are disjoint. Use these
lanes:

- **Architecture/docs:** ADRs, roadmap, WPs, `AGENTS.md`, and inventory.
- **Runner:** `crates/model-runner`, `runtime/adapters/llama-cpp`, and native
  FFI safety/tests.
- **Runtime control plane:** `runtime/src`, model registry, admission, routing,
  API, lifecycle, and persistence.
- **Console/client:** `console/`, command grammar, transport, and rendering.
- **Verification:** tests, benchmarks, Linux validation, and compatibility
  fixtures.

Every agent must report: files changed, decisions made, tests run, known gaps,
and the next dependency. The coordinating agent integrates overlapping changes,
updates the ADR/WP status, and is the only agent that declares a milestone done.
Never have two agents edit the same file concurrently.

## Required handoff format

```text
Outcome:
Files changed:
Evidence/tests:
Decisions or assumptions:
Remaining risks:
Next dependency:
```

## Canonical references

- Project brief: `docs/PROJECT-OPERATING-BRIEF.md`
- Architecture: `ARCHITECTURE.md`, `runtime/ARCHITECTURE.md`
- Decisions: `docs/adr/README.md`
- Work packages: `docs/work-packages/README.md`
- Runtime plan: `runtime/ROADMAP.md`, `runtime/BACKLOG.md`
