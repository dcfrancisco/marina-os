# ADR-0060: Upgrade, state migration, rollback, and recovery

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Upgrade/migration/recovery contracts
- Related: ADR-0051, ADR-0055, ADR-0059
- Related work packages: WP-0089

## Context and problem statement

MarinaOS needs clear separation of package upgrades, state migrations, and
rollback/recovery behavior across OS foundation and optional intelligence layers.

## Architectural drivers

- Predictable upgrade outcomes.
- State retention guarantees.
- Controlled rollback without false success claims.

## Considered alternatives

- Best-effort in-place upgrades without migration contracts.
- Unified rollback mechanism spanning unrelated lifecycles.

## Proposed decision

Define separate upgrade lanes with explicit migration contracts:

1. OS foundation packages/configuration.
2. Optional Talvik runtime and model state.
3. Cognitive/identity schema data (future).

Interrupted updates must produce auditable incomplete states and guided recovery
actions, not silent rollback assumptions.

## Rationale

Isolation prevents one layer’s failure from corrupting unrelated state.

## Architectural boundaries

- apt/dpkg own package transaction semantics.
- Application-level migration tooling must be explicit and versioned.

## Security and privacy implications

Migration and rollback tooling must preserve authorization and audit trails.

## Operational/resource/migration implications

Requires migration manifests, compatibility windows, and retained recovery tools.

## Consequences and trade-offs

- **Positive:** safer updates and clearer failure handling.
- **Negative:** additional migration bookkeeping and validation workload.

## Failure modes

- Partial migration with no compatibility guard.
- Rollback restoring binaries but leaving incompatible state schema.

## Dependencies

ADR-0051 policy plus package layering from ADR-0055.

## Testable acceptance criteria

1. Interrupted update scenarios remain recoverable with explicit operator steps.
2. State migrations are versioned, reversible where declared, and logged.

## Required implementation evidence

Disposable VM upgrade interruption tests and recovery runbooks.

## Supersession relationships

Provides concrete migration/rollback structure for ADR-0051.

## Open questions

- Recovery objective targets and backup cadence ownership.
