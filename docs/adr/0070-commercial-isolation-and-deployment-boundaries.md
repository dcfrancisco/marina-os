# ADR-0070: Commercial isolation and deployment boundaries

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Founder instance vs commercial/customer deployments
- Related: ADR-0063, ADR-0065, ADR-0068
- Related work packages: Proposed backlog subject

## Context and problem statement

MarinaOS needs architecture boundaries between founder R&D identity and future
commercial customer deployments.

## Architectural drivers

- Identity and data isolation.
- Independent governance per customer/deployment.
- Controlled sharing of software improvements.

## Considered alternatives

- Shared global identity and memory across customers.
- Full duplication with no shared improvement path.

## Proposed decision

Each commercial deployment receives an independent logical Marina identity,
memory domain, credential domain, policy domain, enrollment domain, and backup
scope. Cross-deployment memory transfer is prohibited by default.

## Rationale

Isolation is required for trust, security, and future compliance posture.

## Architectural boundaries

- Founder R&D memories/context are not commercial product assets.
- Shared skills/improvements require explicit review and approval.

## Security and privacy implications

Enforces cross-customer data and credential isolation by architecture contract.

## Operational/resource/migration implications

Adds tenant/domain management and release-channel governance complexity.

## Consequences and trade-offs

- **Positive:** clear isolation and safer commercialization path.
- **Negative:** more complex deployment and support operations.

## Failure modes

- Accidental cross-tenant memory or credential leakage.
- Shared deployment defaults inheriting founder-specific policy context.

## Dependencies

ADR-0063 identity contract and ADR-0065 memory governance.

## Testable acceptance criteria

1. Cross-tenant memory access is blocked by default.
2. Credentials and backups are scoped per deployment identity domain.

## Required implementation evidence

Tenant isolation tests, policy-domain separation tests, and backup-scope audits.

## Supersession relationships

None.

## Open questions

- Commercial deployment topology and compliance ownership model.
