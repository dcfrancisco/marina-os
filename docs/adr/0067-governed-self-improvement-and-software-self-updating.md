# ADR-0067: Governed self-improvement and software self-updating

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Improvement lifecycle and controlled update proposals
- Related: ADR-0051, ADR-0060, ADR-0066
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina is expected to propose improvements to software, skills, routing, and
configuration without self-authorizing deployment or policy changes.

## Architectural drivers

- Separation of proposal and deployment authority.
- Reproducible evaluation and rollback.
- Protection against recursive error amplification.

## Considered alternatives

- Automatic self-deployment of generated changes.
- Restrict system to static behavior with no adaptation proposals.

## Proposed decision

Use a governed improvement lifecycle:

Observe → Hypothesize → Propose → Isolate candidate → Evaluate →
Authorize → Deploy staged rollout → Monitor → Roll back if needed.

All candidate changes are immutable versioned artifacts with lineage and
evaluation evidence.

## Rationale

This allows adaptation while preserving independent governance boundaries.

## Architectural boundaries

- Self-improvement cannot modify security authority or approval policy directly.
- Guardian/policy updates require separate governance workflow.

## Security and privacy implications

Requires sandboxed evaluation, security review, and strict approval controls.

## Operational/resource/migration implications

Needs evaluation infrastructure, candidate stores, and rollback orchestration.

## Consequences and trade-offs

- **Positive:** controlled evolution with accountability.
- **Negative:** slower deployment vs autonomous self-modification.

## Failure modes

- Candidate deployment without independent evaluation.
- Feedback loops reinforcing regressions.

## Dependencies

ADR-0066 adaptation boundaries and ADR-0051/0060 update contracts.

## Testable acceptance criteria

1. No candidate can deploy without explicit approval and evaluation evidence.
2. Rollback path exists and is exercised for each deployed candidate class.

## Required implementation evidence

Evaluation reproducibility logs, approval artifacts, and rollback drill results.

## Supersession relationships

None.

## Open questions

- Final authority model for improvement approval roles.
