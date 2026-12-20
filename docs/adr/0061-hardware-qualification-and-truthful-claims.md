# ADR-0061: Hardware qualification and truthful claims

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Qualification evidence, claim policy, and status taxonomy boundaries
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

Architecture governance SHALL use four independent status dimensions. They must
not be collapsed into a single maturity ladder.

1. **ADR status** (decision governance)
   - Proposed, Accepted, Rejected, Withdrawn, Superseded.
2. **Implementation status** (build/product realization)
   - Not started, Designed, Contract defined, Source present, Built,
     Implemented, Deferred.
3. **Verification status** (test/qualification evidence)
   - Not tested, Unit tested, Integration tested, Container tested,
     VM qualified, Hardware qualified, Failed, Blocked.
4. **Release status** (distribution/disposition)
   - Unreleased, Experimental, Release candidate, Released, Deprecated, Retired.

Claims SHALL cite the relevant status per dimension and evidence source.

## Rationale

Truthful evidence boundaries prevent unsafe deployment assumptions.

## Architectural boundaries

- An accepted ADR may have no implementation.
- A built component may have failed verification.
- A tested component may remain unreleased.
- Withdrawn/superseded ADR status is not an implementation maturity label.
- Talvik optional-service qualification does not imply Linux foundation release readiness.

## Security and privacy implications

Prevents unsupported deployment assumptions that can weaken security posture.

## Operational/resource/migration implications

Requires ongoing evidence collection discipline and reporting maintenance.

## Consequences and trade-offs

- **Positive:** transparent readiness communication.
- **Negative:** more formal reporting overhead.

## Failure modes

- Documentation drift where one dimension is reported as another.
- Overgeneralized claims from container-only or source-only evidence.
- Using ADR acceptance to imply release readiness.

## Dependencies

Release process discipline and WP-0088/0089 evidence artifacts.

## Testable acceptance criteria

1. Release docs and matrices report all four dimensions separately.
2. No hardware-qualified claim appears without hardware-run evidence artifacts.
3. No accepted ADR is described as implemented without implementation evidence.
4. No implementation status is described as released without release evidence.

## Required implementation evidence

Traceability and implementation-evidence matrices updated per release cycle.

## Supersession relationships

Extends release-claim constraints in ADR-0052.

## Open questions

- Final hardware test matrix breadth for early production releases.
