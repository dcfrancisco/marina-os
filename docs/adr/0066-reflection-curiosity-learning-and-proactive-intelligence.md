# ADR-0066: Reflection, curiosity, learning, and proactive intelligence

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Bounded cognitive adaptation behaviors
- Related: ADR-0045, ADR-0065, ADR-0062
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina’s long-term direction includes reflective and proactive behavior that
must remain bounded by policy, resources, and user authority.

## Architectural drivers

- Useful initiative without uncontrolled autonomy.
- Inspectable learning outcomes.
- Resource/time/network bounded investigations.

## Considered alternatives

- No proactive behavior.
- Unbounded autonomous investigations and adaptation loops.

## Proposed decision

Support policy-bounded reflection and curiosity loops for identifying
limitations, uncertainty, and improvement opportunities. Proactive actions are
split into observe, recommend, and act phases, with action requiring explicit
authorization per capability/risk class.

## Rationale

Controlled initiative improves utility while preserving governance boundaries.

## Architectural boundaries

- Learning/adaptation does not auto-expand privilege.
- Proactive sensing is consent-bounded and revocable.

## Security and privacy implications

Requires strict notification, consent, data-egress, and budget enforcement.

## Operational/resource/migration implications

Needs scheduling budgets, interruption controls, and evaluation records.

## Consequences and trade-offs

- **Positive:** adaptive assistance under control.
- **Negative:** complexity in evaluation and suppression policies.

## Failure modes

- Repetitive or irrelevant investigations consuming resources.
- Reinforcing incorrect conclusions from unverified outcomes.

## Dependencies

ADR-0045 proactive policy, ADR-0065 memory governance.

## Testable acceptance criteria

1. Investigations enforce scope, time, and resource limits.
2. Learning proposals record evidence and acceptance/rejection outcomes.

## Required implementation evidence

Behavioral tests covering bounded curiosity, interruption, and adaptation review.

## Supersession relationships

Extends ADR-0045 from basic proactive assistance to governed adaptation.

## Open questions

- Quantitative metrics for “beneficial” adaptation acceptance.
