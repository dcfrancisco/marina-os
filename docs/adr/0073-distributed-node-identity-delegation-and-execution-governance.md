# ADR-0073: Distributed node identity, delegation, and execution governance

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS distributed governance architecture
- Scope: Node identity, enrollment, delegation, revocation, and partition behavior
- Related: ADR-0040, ADR-0058, ADR-0063, ADR-0068, ADR-0071
- Related work packages: Proposed backlog subject

## Context and problem statement

MarinaOS needs distributed execution across managed systems without unrestricted
privilege inheritance or indefinite stale authority during partitions.

## Constraints

- Marina remains one persistent coordinating identity.
- Node agents are authenticated execution/observation components.
- Delegation is bounded and revocable, not unrestricted privilege inheritance.
- Local node functionality must remain possible when central Marina is unavailable.

## Considered alternatives

1. Permanent trusted node authority once enrolled.
2. Stateless fire-and-forget delegation with no lease/expiry.
3. Full central dependency where nodes cannot operate when disconnected.

## Decision

Distributed node architecture SHALL define:

1. Node identity and attested enrollment workflow.
2. Credential issuance, rotation, and revocation.
3. Capability discovery and typed execution contracts.
4. Delegation leases with explicit expiration and scope.
5. Partition-tolerant behavior with bounded local continuation.
6. Telemetry buffering and reconciliation after reconnect.
7. Node retirement and trust withdrawal workflow.

Node-local executors independently validate delegation scope and expiry before action.

## Rationale

This balances resilience and safety by allowing bounded disconnected behavior
without indefinite authority continuation.

## Ownership boundaries

- Guardian issues policy/delegation constraints.
- Marina orchestrates and supervises delegated tasks.
- Node agents enforce local authorization at execution time.

## Security implications

- Strong identity and revocation controls reduce stale-authority abuse.
- Replay protection and correlation IDs support incident investigation.
- Compromised nodes can be isolated and retired.

## Operational implications

Requires enrollment service, credential lifecycle operations, topology/state
synchronization, and partition-handling runbooks.

## Data lifecycle implications

Task ownership, telemetry buffers, reconciliation events, and revocation records
are durable audit artifacts.

## Failure modes

- Node executes commands beyond delegated scope.
- Partition causes indefinite privileged execution under expired lease.
- Credential rotation failure blocks safe operation.
- Reconnect reconciliation duplicates non-idempotent operations.

## Trade-offs

- Strong distributed governance with added protocol and operations complexity.

## Migration strategy

1. Start with read-only observation delegation.
2. Introduce lease-based delegated mutations for low-risk capabilities.
3. Add partition/reconciliation handling and negative-path tests.
4. Expand capability classes only with verified revocation/expiry behavior.

## Testable acceptance criteria

1. Enrollment requires authenticated identity and policy approval.
2. Revoked or expired node credentials are rejected by executors.
3. Partition behavior enforces lease expiry and bounded local continuation.
4. Reconciliation prevents duplicate non-idempotent execution.
5. Node retirement removes active delegation and credentials.

## Required evidence

Enrollment/rotation/revocation tests, partition simulations, replay tests, and
telemetry reconciliation traces.

## Related ADRs

Parent link: ADR-0068. Model-governance counterpart: ADR-0072.

## Open questions

- Canonical transport/profile for secure node messaging.
- Lease duration defaults by capability risk class.
