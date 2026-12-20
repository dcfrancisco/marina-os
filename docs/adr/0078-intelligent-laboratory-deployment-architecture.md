# ADR-0078: Intelligent laboratory deployment architecture

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS deployment architecture
- Scope: Founder laboratory as staged qualification environment
- Related: ADR-0053, ADR-0056, ADR-0061, ADR-0073
- Related work packages: Proposed backlog subject

## Context and problem statement

MarinaOS needs a realistic multi-machine qualification environment before
commercialization. Existing documentation lacked a concrete proposed topology.

## Constraints

- Candidate hardware roles must remain proposed until qualified.
- Ordered/planned hardware is not assumed delivered.
- Machine capability is not assumed without evidence.
- Stream A Linux foundation qualification remains non-blocked by Stream B experiments.

## Considered alternatives

1. Single-host-only qualification approach.
2. Permanent hard-coded role assignment per machine.
3. Commercial deployment assumptions without lab validation.

## Decision

Define a proposed laboratory architecture with candidate role pools:

- primary Marina identity host,
- development nodes,
- managed Linux nodes,
- inference nodes,
- training nodes,
- artifact and backup storage,
- isolated test environments,
- monitoring/telemetry network segment.

Role assignment is dynamic and evidence-based, not tied permanently to one device.

## Rationale

A staged lab architecture enables distributed management, local inference, and
recovery qualification before broader deployment.

## Ownership boundaries

- Linux/systemd remain authoritative for host operation.
- Guardian governs distributed delegation and high-impact operations.
- Lab orchestration does not bypass production governance requirements.

## Security implications

Requires network segmentation, credential scoping, and backup protection.

## Operational implications

Needs repeatable qualification runs, capacity tracking, and role reassignment
playbooks based on measured hardware characteristics.

## Failure modes

- Role assumptions exceed measured hardware capability.
- Shared lab credentials leak across nodes.
- Missing backup validation creates false recovery confidence.

## Trade-offs

- Better pre-production confidence with increased operational overhead.

## Migration strategy

1. Qualify Stream A Linux baseline on lab nodes first.
2. Add optional Stream B capability experiments incrementally.
3. Promote only capabilities with reproducible lab evidence.

## Testable acceptance criteria

1. At least one bootable/recoverable Linux baseline node is maintained independently of Talvik.
2. Distributed management tests include partition and revocation scenarios.
3. Inference and training roles are assigned only after measured qualification.
4. Backup restore drills verify integrity and recovery procedure.
5. Evidence links each role claim to explicit test artifacts.

## Required evidence

Lab topology records, qualification logs, restore-drill outputs, and segmented
network/revocation test artifacts.

## Open questions

- Initial network segmentation scheme and role-assignment automation approach.
