# ADR-0067: Governed self-improvement and software self-updating

- Status: Proposed
- Date: 2026-12-20 (amended 2026-12-20, Phase 2 reconciliation)
- Owner: MarinaOS architecture
- Scope: Improvement lifecycle, independent evaluation, and controlled deployment
- Related: ADR-0051, ADR-0060, ADR-0066, ADR-0071
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina should identify improvements to knowledge, workflows, skills, routing,
configuration, and software, but must never become sole authority for safety or
benefit decisions.

## Architectural drivers

- Separation of proposal and deployment authority.
- Independent reproducible evaluation.
- Regression/poisoning/manipulation resistance.
- Explicit rollback and termination of recursive improvement cycles.

## Considered alternatives

- Automatic self-deployment of generated changes.
- No improvement proposals at all.

## Proposed decision

Every improvement candidate SHALL follow this governed lifecycle:

1. **Candidate registration** with stable candidate identity.
2. **Hypothesis statement** and baseline reference.
3. **Change classification** (data, config, software, model, workflow, policy-adjacent).
4. **Impact analysis** (security, reliability, cost, privacy, compatibility).
5. **Evaluation plan** with acceptance/rejection criteria.
6. **Independent evaluation** with reproducible artifacts.
7. **Security review** and regression review.
8. **Deployment authorization** by independent authority.
9. **Staged deployment and monitoring**.
10. **Rollback or promotion** decision with explicit conditions.

The candidate generator cannot be the sole approver or evaluator.

## Rationale

This enables controlled engineering evolution rather than unrestricted recursive
self-modification.

## Architectural boundaries

- Improvements cannot modify Guardian authority, approval requirements, or policy
  enforcement paths without separate governance process.
- Evaluation criteria and datasets are independently governed artifacts.
- Training completion or code generation never implies automatic production activation.

## Security and privacy implications

The architecture must prevent candidates from:

- manipulating evaluation datasets,
- weakening tests,
- reducing approval gates,
- concealing regressions,
- self-promoting under degraded reviewer availability.

## Operational/resource implications

Requires candidate registry, immutable artifact store, evaluation workers,
review queues, and rollback playbooks.

## Consequences and trade-offs

- **Positive:** measurable adaptation with strong governance.
- **Negative:** slower rollout and increased review overhead.

## Failure modes

- Circular self-approval path.
- Evaluation harness drift invisible to reviewers.
- Endless recursive proposal loops with no stop condition.

## Dependencies

ADR-0066 bounded initiative, ADR-0051/0060 update lifecycle, ADR-0071 authority model.

## Testable acceptance criteria

1. Every candidate has stable ID, hypothesis, baseline, and evaluation plan.
2. No candidate deploys without independent evaluation + authorization artifacts.
3. Negative tests detect attempts to weaken approval/test controls.
4. Recursive improvement cycles terminate on explicit stop conditions
   (budget/time/failure thresholds).
5. Rollback drills exist for each deployed candidate class.

## Required implementation evidence

Candidate lineage logs, reproducibility outputs, security/regression reviews,
approval artifacts, monitoring records, and rollback drill evidence.

## Supersession relationships

Expands the initial proposal in this ADR; no status change.

## Open questions

- Final role model for independent approvers/evaluators in single-operator deployments.
