# ADR-0062: Deferred AI and model integration boundary

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: AI integration sequencing after Linux foundation
- Related: ADR-0011, ADR-0046, ADR-0053, ADR-0056
- Related work packages: WP-0072, WP-0076, WP-0088

## Context and problem statement

The expanded Marina vision requires sophisticated cognitive capabilities, but
MarinaOS must remain operationally useful before AI integration milestones.

## Architectural drivers

- Foundation-first delivery.
- Optional intelligence with bounded authority.
- Explicit sequencing between OS and cognitive architecture.

## Considered alternatives

- Parallel mandatory AI integration during foundation bootstrap.
- Postpone all AI architecture until after OS release.

## Proposed decision

AI/model integration remains deferred behind M0 Linux foundation acceptance.
The architecture is documented now, but implementation and release claims for
cognitive services require later staged qualification.

## Rationale

Separates architecture planning from premature implementation commitments while
protecting foundation scope and release integrity.

## Architectural boundaries

- No model dependency for boot/login/admin/recovery.
- Talvik remains optional package and independent runtime.

## Security and privacy implications

Avoids introducing high-risk AI authority paths before governance boundaries are
fully verified.

## Operational/resource/migration implications

Allows phased resource planning for cognitive services after foundation release.

## Consequences and trade-offs

- **Positive:** preserves M0 focus and reduces release risk.
- **Negative:** delays integrated AI-user experience milestones.

## Failure modes

- Architecture docs interpreted as implementation completion.
- Optional services accidentally promoted to mandatory startup dependencies.

## Dependencies

M0 acceptance evidence and governance ADR updates.

## Testable acceptance criteria

1. Foundation release gates are AI-independent.
2. Cognitive milestones are tracked in separate roadmap stream and evidence.

## Required implementation evidence

Roadmap stream separation and explicit gating references in release docs.

## Supersession relationships

Formalizes deferral expectations implied by ADR-0053 and ADR-0056.

## Open questions

- Trigger conditions for transitioning from deferred to active cognitive phases.
