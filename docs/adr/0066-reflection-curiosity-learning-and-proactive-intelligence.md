# ADR-0066: Reflection, curiosity, learning, and proactive intelligence

- Status: Proposed
- Date: 2026-12-20 (amended 2026-12-20, Phase 2 reconciliation)
- Owner: MarinaOS cognitive architecture
- Scope: Reflection, curiosity, initiative, and bounded learning behavior
- Related: ADR-0045, ADR-0065, ADR-0067, ADR-0069, ADR-0071
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina must proactively help when useful while remaining policy-bounded,
interruptible, and evidence-driven. Prior language did not sufficiently define
initiative lifecycle, budgets, topic boundaries, or suppression controls.

## Architectural drivers

- Useful initiative without uncontrolled autonomy.
- Evidence-based reflection and bounded curiosity loops.
- Explicit authorization and budget checks before investigation.
- User-configurable proactive behavior and notification suppression.

## Considered alternatives

- No proactive behavior (safe but low utility).
- Unbounded autonomous investigations (high-risk and non-governable).

## Proposed decision

Marina SHALL use the bounded initiative lifecycle:

Observe → Recognize gap/anomaly → Define investigation purpose →
Check authorization and budget → Investigate → Evaluate findings →
Update permitted knowledge stores → Report where relevant.

Required controls:

1. Relevance classification and topic boundaries.
2. Schedules, time limits, CPU/memory/network budgets.
3. Sensitive-data and egress policy enforcement.
4. Duplicate-investigation detection and deduplication.
5. Immediate interruption and safe termination.
6. Notification suppression and opt-out controls.
7. Clear distinction between observed outcomes and model explanations.

Curiosity is never implicit authorization for additional data collection.

## Rationale

Structured initiative provides proactive value while preserving user authority,
privacy constraints, and operating reliability.

## Architectural boundaries

- Initiative cannot grant privileges or bypass Guardian authority.
- Learned observations cannot directly modify policy or approval requirements.
- Proactive sensing must comply with observation-session controls (ADR-0076).

## Security and privacy implications

- Additional data access requires explicit scoped authorization.
- Investigations must preserve redaction and audit correlation.
- External reporting/communication remains separately authorized.

## Operational/resource implications

- Requires schedulers, queues, budgets, and interruption plumbing.
- Requires auditable lifecycle records and suppression-state persistence.

## Consequences and trade-offs

- **Positive:** practical initiative with explicit governance.
- **Negative:** operational complexity and tuning burden.

## Failure modes

- Repeated irrelevant investigations (budget drain).
- Hidden data collection under vague “curiosity.”
- Model-generated explanation treated as observed fact.
- Investigation continues after authorization expiration.

## Dependencies

ADR-0065 memory governance, ADR-0067 improvement governance, ADR-0071 authority model.

## Testable acceptance criteria

1. Investigations enforce scope/time/resource/network limits.
2. Expired/revoked authorization immediately terminates ongoing investigation.
3. Duplicate-investigation suppression prevents repeated identical probes.
4. Reporting clearly distinguishes observations, inferences, and uncertainties.
5. Proactive assistance can be disabled or suppressed without breaking core operation.

## Required implementation evidence

Behavioral tests for curiosity scheduling, interruption, suppression, authorization
expiry, and evidence classification.

## Supersession relationships

Extends ADR-0045 from recommendation-only proactive assistance to governed initiative.

## Open questions

- Quantitative utility thresholds per proactive domain.
