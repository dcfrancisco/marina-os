# ADR-0054: Ubuntu LTS baseline and supported architectures

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Baseline OS qualification targets
- Related: ADR-0014, ADR-0050, ADR-0052
- Related work packages: WP-0088, WP-0089

## Context and problem statement

The repository contains mixed historical Debian and Ubuntu evidence. The target
baseline must be explicit, measurable, and truthful.

## Architectural drivers

- Reproducible qualification target.
- Clear architecture support policy.
- Preserved historical evidence without false equivalence.

## Considered alternatives

- Multi-distro baseline in M0.
- Rolling-distribution baseline.

## Proposed decision

Ubuntu 24.04 LTS amd64 is the M0 qualification baseline. Debian bookworm BIOS
image artifacts remain historical evidence only. Additional architectures or
distributions require explicit approved qualification decisions.

## Rationale

A single baseline minimizes ambiguity and prevents unsupported compatibility
claims while preserving historical prototypes for traceability.

## Architectural boundaries

- Baseline applies to OS qualification, not optional Talvik standalone releases.
- Container success does not prove installation/boot/hardware support.

## Security and privacy implications

Reduces unsupported platform drift that can introduce unverified security gaps.

## Operational/resource/migration implications

Concentrates validation resources on one architecture/distribution first.

## Consequences and trade-offs

- **Positive:** focused release readiness criteria.
- **Negative:** deferred support for non-baseline targets.

## Failure modes

- Treating CI/container checks as equivalent to VM or hardware qualification.
- Claiming unsupported architectures as “compatible.”

## Dependencies

WP-0088 installer/boot evidence and WP-0089 package ownership consistency.

## Testable acceptance criteria

1. Baseline VM install + boot + login + reboot evidence is recorded.
2. Docs label other targets as deferred/proposed unless qualified.

## Required implementation evidence

QEMU/VM logs, image checksums, and explicit architecture support matrix.

## Supersession relationships

Clarifies baseline portions of ADR-0050 and release-claim scope in ADR-0052.

## Open questions

- Timing for arm64/x86_32 and non-Ubuntu support evaluation.
