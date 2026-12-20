# ADR-0074: Native companion architecture and state machine

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS interface architecture
- Scope: Native desktop companion runtime, state model, and privacy controls
- Related: ADR-0069, ADR-0071
- Related work packages: Proposed backlog subject

## Context and problem statement

Prior companion consolidation omitted key contracts from companion drafts
(C001-C012), including native state-machine behavior, degraded modes, and
authoritative rendering metadata boundaries.

## Constraints

- Native Rust implementation.
- User-scoped service; no boot/login dependency.
- systemd user-service lifecycle where appropriate.
- Local authenticated IPC.
- Optional GUI, text-mode fallback required.
- Companion is an interface to Marina, not a separate intelligence identity.

## Considered alternatives

1. Browser-first mandatory companion.
2. Always-on privileged system companion service.
3. Animation/interaction state coupled directly to model text stream.

## Decision

Companion architecture SHALL provide:

1. Native user-scoped process with authenticated local IPC.
2. Three independent state axes:
   - interaction state,
   - conversation/task state,
   - system-task state.
3. Independent animation state with authoritative frame metadata.
4. Explicit audio/privacy states and reduced-motion mode.
5. Resource-conscious rendering and accessibility requirements.
6. Safe startup/shutdown and degraded text-mode operation.

## Rationale

State separation prevents misleading UI behavior and keeps desktop interaction
safe under degraded inference/runtime conditions.

## Ownership boundaries

- Companion renders state and handles interaction.
- Marina cognitive/orchestration layers provide bounded data/events.
- Guardian governs privileged operation requests.

## Security and privacy implications

- IPC identity and permissions must be enforced locally.
- Audio/privacy indicators must reflect actual runtime state, not inferred state.
- No implicit sensor or execution authority from UI interaction alone.

## Operational implications

Requires compositor-capability detection, fallback logic, and lifecycle
management in user session context.

## Failure modes

- UI indicates speaking/listening when runtime is idle.
- Animation state diverges from operation state.
- Companion fails hard when GUI stack unavailable.

## Trade-offs

- Better trust and reliability at the cost of more state-contract complexity.

## Migration strategy

1. Define protocol/state contracts and text-mode baseline.
2. Add optional graphical layer with reduced-motion/accessibility support.
3. Qualify compositor-specific behaviors as optional capabilities.

## Testable acceptance criteria

1. Companion runs as user-scoped service and does not gate boot/login.
2. State axes remain independent under concurrent interaction and task events.
3. Reduced-motion mode and text-mode fallback are functional.
4. Privacy/audio indicators reflect runtime truth state.
5. IPC auth rejects unauthorized peers.

## Required evidence

State-machine tests, IPC auth tests, degraded-mode tests, and UI truth-state
conformance tests.

## Open questions

- Final toolkit strategy (GTK4/Wayland candidates remain unqualified).
