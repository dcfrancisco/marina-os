# ADR-0061: Hardware qualification and truthful claims

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Qualification evidence and claim policy
- Related: ADR-0007, ADR-0047, ADR-0052, ADR-0054
- Related work packages: WP-0088, WP-0089

## Context and problem statement

MarinaOS needs a strict claim policy so source presence or partial tests are not
misrepresented as boot, install, or hardware support evidence.

## Architectural drivers

- Evidence-based release claims.
- Clear distinction between concept, implementation, and qualification.
- Reduced support risk and ambiguity.

## Considered alternatives

- Claim capability from source/tests alone.
- Collapse VM and hardware qualification into one status.

## Proposed decision

Use explicit implementation and verification states:

- CONCEPT, PROPOSED, CONTRACT DEFINED, SOURCE PRESENT, BUILT, TESTED,
  VM QUALIFIED, HARDWARE QUALIFIED, RELEASED, DEFERRED, WITHDRAWN, SUPERSEDED.

Claims must cite the highest achieved evidence class and must not imply higher
classes without recorded proof.

## Rationale

Truthful evidence boundaries prevent unsafe deployment assumptions.

## Architectural boundaries

- Qualification status is independent from ADR acceptance status.
- Talvik optional-service qualification does not imply OS foundation quality.

## Security and privacy implications

Prevents unsupported deployment assumptions that can weaken security posture.

## Operational/resource/migration implications

Requires ongoing evidence collection discipline and reporting maintenance.

## Consequences and trade-offs

- **Positive:** transparent readiness communication.
- **Negative:** more formal reporting overhead.

## Failure modes

- Documentation drift where status labels outpace evidence.
- Overgeneralized claims from container-only tests.

## Dependencies

Release process discipline and WP-0088/0089 evidence artifacts.

## Testable acceptance criteria

1. Release docs and matrices map each claim to evidence class and artifact.
2. No hardware-qualified claim appears without hardware-run evidence.

## Required implementation evidence

Traceability and implementation-evidence matrices updated per release cycle.

## Supersession relationships

Extends release-claim constraints in ADR-0052.

## Open questions

- Final hardware test matrix breadth for early production releases.
