# ADR-0069: Ambient, voice, desktop, and physical companion interfaces

- Status: Proposed
- Date: 2026-12-20 (amended 2026-12-20, Phase 2 reconciliation)
- Owner: MarinaOS architecture
- Scope: Parent interface ADR for companion, voice, and observation subsystems
- Related: ADR-0053, ADR-0062, ADR-0066, ADR-0074, ADR-0075, ADR-0076, ADR-0077
- Related work packages: Proposed backlog subject

## Context and problem statement

This ADR consolidated multiple interface proposals but lacked several critical
contracts and mixed distinct lifecycle domains.

## Architectural drivers

- Preserve one coherent parent interface architecture.
- Separate concerns with different security and qualification requirements.
- Keep multimodal expansion optional and non-blocking for Linux foundation work.

## Considered alternatives

- Keep all companion/voice/ambient/workspace concerns in one ADR.
- Defer all interface architecture until implementation.

## Proposed decision

ADR-0069 remains the **parent interface record**. Detailed contracts are split:

- ADR-0074 — native companion architecture and state machine.
- ADR-0075 — voice interaction subsystem architecture.
- ADR-0076 — ambient observation sessions and meeting companion contract.
- ADR-0077 — workspace assistant boundaries, plus smart environment/robotics boundary contracts.

ADR-0069 remains proposed and is not superseded.

## Rationale

The split provides clearer ownership and verification boundaries without losing
historical continuity.

## Architectural boundaries

- Interface layers are clients of Marina; they are not independent cognitive identities.
- Capture capability does not imply retention, disclosure, transmission, or action authority.
- No interface may treat model-generated text as direct executable command authority.

## Security and privacy implications

Requires explicit consent, revocation, visibility indicators, retention policy,
egress controls, and independent safety controls for physical actuation domains.

## Operational/resource implications

Adds device lifecycle handling, degraded text-mode fallbacks, and accessibility
requirements across companion/voice/ambient interfaces.

## Consequences and trade-offs

- **Positive:** clearer contracts and safer multimodal planning.
- **Negative:** additional ADR and traceability maintenance.

## Failure modes

- Hidden or non-revocable sensing sessions.
- Voice or companion state diverging from actual runtime state.
- Capture permission being reused as execution permission.

## Dependencies

ADR-0042 governance, ADR-0065 memory lifecycle, ADR-0066 initiative controls, ADR-0071 authority model.

## Testable acceptance criteria

1. Split ADRs define concrete controls and acceptance tests for each interface domain.
2. Degraded operation remains possible when optional multimodal services are unavailable.
3. Parent/child ADR references remain coherent and indexed.

## Required implementation evidence

Consent-flow tests, privacy-retention tests, degraded-mode tests, and interface
state/reality conformance tests.

## Supersession relationships

Parent record retained; not superseded.

## Open questions

- Acceptance order and milestone gating for ADR-0074 through ADR-0077.
