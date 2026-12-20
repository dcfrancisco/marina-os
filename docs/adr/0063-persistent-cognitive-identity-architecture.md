# ADR-0063: Persistent cognitive identity architecture

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Marina identity and cognitive-plane boundaries
- Related: ADR-0036, ADR-0044, ADR-0053, ADR-0062
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina is intended as a persistent logical intelligence whose continuity must
survive model, hardware, and deployment changes without conflating identity with
inference engine state.

## Architectural drivers

- Identity continuity across migrations.
- Separation of identity, memory, skills, and model runtime.
- Governance and auditability of identity changes.

## Considered alternatives

- Bind identity directly to active model weights/runtime.
- Treat each deployment node as an independent Marina personality by default.

## Proposed decision

Define a single authoritative Marina logical identity as a governed data
contract independent from Talvik/model artifacts. Initial architecture uses one
authoritative writer and explicit reader replicas or exports.

## Rationale

Separating identity from model/runtime permits upgrades and migrations without
identity reset and preserves governance controls.

## Architectural boundaries

- Identity is not a model artifact.
- Node agents do not inherit independent Marina identities by default.
- Guardian/policy controls govern identity mutation workflows.

## Security and privacy implications

Identity mutation, export, and restore require explicit authorization and audit.

## Operational/resource/migration implications

Requires versioned schemas, migrations, backup/restore procedures, and writer
fencing to prevent forks.

## Consequences and trade-offs

- **Positive:** durable user continuity contract.
- **Negative:** higher complexity for schema evolution and recovery.

## Failure modes

- Identity fork from concurrent writers.
- Inadvertent identity reset during model/runtime upgrade.

## Dependencies

ADR-0064 identity continuity specification and governance controls in ADR-0042.

## Testable acceptance criteria

1. Identity persists across process/OS restarts and model replacement.
2. Restores do not automatically restore prior machine authorizations.

## Required implementation evidence

Schema/version tests, restore quarantine tests, and identity-fork prevention tests.

## Supersession relationships

Extends high-level identity proposal language from ADR-0036/0038.

## Open questions

- Storage engine and consensus/locking mechanism for writer authority.
