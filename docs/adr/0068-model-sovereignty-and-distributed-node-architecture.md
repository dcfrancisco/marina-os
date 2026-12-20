# ADR-0068: Model sovereignty and distributed node architecture

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Provider independence, model supply chain, and multi-node control
- Related: ADR-0011, ADR-0020, ADR-0047, ADR-0063
- Related work packages: Proposed backlog subject

## Context and problem statement

MarinaOS needs a long-term architecture for provider independence, model supply
chain integrity, and one logical Marina coordinating multiple authorized nodes.

## Architectural drivers

- Offline-capable operation and provider independence.
- Cryptographic model/artifact provenance.
- Multi-node enrollment, trust, and bounded delegation.

## Considered alternatives

- Single-provider mandatory architecture.
- Fully autonomous subordinate agents with inherited central authority.

## Proposed decision

Adopt provider-neutral model governance and distributed control contracts:

- Verified model artifact registries with provenance/licensing metadata.
- Optional remote providers with explicit egress policy.
- One authoritative Marina identity supervising authenticated node agents.
- Independent node-local essential operation when central Marina is unavailable.

## Rationale

This balances sovereignty and resilience without forcing monolithic deployment.

## Architectural boundaries

- Talvik remains inference runtime authority, not OS governance authority.
- Node agents execute bounded capabilities and validate local authorization.

## Security and privacy implications

Requires encrypted/authenticated transport, replay protection, credential
rotation, and node revocation workflows.

## Operational/resource/migration implications

Introduces node lifecycle, topology health, and distributed audit complexity.

## Consequences and trade-offs

- **Positive:** resilient multi-environment operation and vendor flexibility.
- **Negative:** higher coordination and security-operations complexity.

## Failure modes

- Identity fork across distributed writers.
- Compromised node continuing unauthorized operations after revocation failure.

## Dependencies

ADR-0063 identity authority and ADR-0042 governance enforcement.

## Testable acceptance criteria

1. Node enrollment/revocation flows are authenticated and auditable.
2. Provider outage does not block baseline local operation.

## Required implementation evidence

Distributed enrollment tests, revocation tests, and model artifact integrity
validation evidence.

## Supersession relationships

Consolidates candidate topics previously scattered across roadmap and proposal docs.

## Open questions

- Transport protocol and credential format for node coordination.
