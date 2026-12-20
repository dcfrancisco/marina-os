# ADR-0053: Linux distribution product boundary

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: MarinaOS Linux product boundary
- Related: ADR-0001, ADR-0006, ADR-0014, ADR-0036, ADR-0050, ADR-0052
- Related work packages: WP-0088, WP-0089

## Context and problem statement

MarinaOS needs a stable product boundary that prevents scope drift between Linux
operating-system responsibilities and optional intelligence services.

## Architectural drivers

- Independent bootable Linux baseline.
- Optional intelligence with no boot/login dependency.
- Clear ownership for packaging, recovery, diagnostics, and release claims.

## Considered alternatives

- Keep runner-first framing as product baseline.
- Collapse Linux and inference services into one mandatory runtime.

## Proposed decision

MarinaOS is the Linux operating-system product. The Linux foundation remains
useful without Talvik, models, network access, voice, or ambient features.
Talvik remains optional and independently installable.

## Rationale

This keeps core administration and recovery reliable when intelligence services
are unavailable and preserves existing accepted security and lifecycle contracts.

## Architectural boundaries

- Linux/systemd/package manager remain authoritative for OS behavior.
- Intelligence services are add-on capabilities, never startup prerequisites.
- Model output remains untrusted data.

## Security and privacy implications

Avoids implicit privilege expansion from model services into OS authority.

## Operational/resource/migration implications

No automatic runtime dependency between Linux boot and inference runtime.
Migration work is documentation and packaging alignment only.

## Consequences and trade-offs

- **Positive:** truthful release claims, stronger recovery posture.
- **Negative:** slower rollout of AI-dependent UX in early milestones.

## Failure modes

- Mislabeling optional services as mandatory startup gates.
- Qualification evidence conflating package tests with OS boot qualification.

## Dependencies

ADR-0050/0052 plus WP-0088/0089 qualification evidence.

## Testable acceptance criteria

1. VM boot, login, and diagnostics succeed offline with Talvik absent.
2. Packaging/docs do not claim Talvik as boot prerequisite.

## Required implementation evidence

Disposable VM install/boot/reboot logs and package ownership validation.

## Supersession relationships

Clarifies product boundary portions of historical runner-first sequencing.

## Open questions

- Final public naming strategy between MarinaOS and OID compatibility names.
