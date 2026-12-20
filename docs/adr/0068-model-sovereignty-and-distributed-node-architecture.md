# ADR-0068: Model sovereignty and distributed node architecture

- Status: Proposed
- Date: 2026-12-20 (amended 2026-12-20, Phase 2 reconciliation)
- Owner: MarinaOS architecture
- Scope: Parent architecture record linking model sovereignty and distributed-node domains
- Related: ADR-0011, ADR-0020, ADR-0047, ADR-0063, ADR-0072, ADR-0073
- Related work packages: Proposed backlog subject

## Context and problem statement

This ADR originally combined two distinct lifecycle domains:

1. model sovereignty / artifact governance; and
2. distributed node identity, delegation, and execution.

They have different owners, threat surfaces, test strategies, and rollout
cadences.

## Architectural drivers

- Preserve one coherent parent narrative while reducing decision overload.
- Maintain traceability for prior references to ADR-0068.
- Avoid premature supersession before replacement ADRs are accepted.

## Considered alternatives

- Keep all concerns in one ADR indefinitely.
- Supersede ADR-0068 immediately when split ADRs are proposed.

## Proposed decision

ADR-0068 remains as the **parent architecture record**. Detailed contracts are
split into:

- ADR-0072 — model sovereignty and artifact supply-chain governance.
- ADR-0073 — distributed node identity, delegation, and execution governance.

ADR-0068 is not superseded at this stage. Supersession can be considered only
after successor ADRs are accepted and cross-references are updated.

## Rationale

This preserves historical continuity while enabling clearer and independently
verifiable decisions.

## Architectural boundaries

- Talvik remains inference runtime authority, not policy/governance authority.
- Node execution authority remains bounded by Guardian policy contracts.
- Model output cannot directly authorize node actions.

## Security and privacy implications

Separation clarifies controls for licensing/provenance on one side and
authentication/revocation/partition handling on the other.

## Operational/resource implications

Separate workstreams, test suites, and release gates become possible without
breaking historical references.

## Consequences and trade-offs

- **Positive:** improved clarity, ownership, and verification.
- **Negative:** temporary multi-ADR navigation overhead.

## Failure modes

- Split ADRs drift without parent cross-reference maintenance.
- Consumers assume split implies acceptance.

## Dependencies

ADR-0063 identity architecture and ADR-0071 authorization enforcement.

## Testable acceptance criteria

1. ADR-0072 and ADR-0073 provide explicit contracts and acceptance criteria.
2. Traceability docs map both domains separately while preserving ADR-0068 references.
3. No supersession claim is made until founder acceptance of successor ADRs.

## Required implementation evidence

Decision-trace updates, matrix updates, and future domain-specific verification artifacts.

## Supersession relationships

Parent record retained; not superseded.

## Open questions

- Acceptance order for ADR-0072 and ADR-0073.
