# MarinaOS cognitive architecture overview (proposed, Phase 2)

Status: architecture proposal only. This document does not claim implementation.

## Logical responsibilities

1. **Marina identity core:** stable commitments, personality profile, capability awareness.
2. **Memory and knowledge governance:** typed stores with provenance, confidence, validity.
3. **Orchestrator:** goals, plans, skills, delegation, execution supervision.
4. **Sentinel:** observation, anomaly detection, verification, evidence correlation.
5. **Guardian:** independent policy and authorization authority.
6. **Talvik / inference gateways:** model execution only, not authority.

## Continuous learning domains

Marina learning is split into distinct domains with explicit governance:

1. knowledge acquisition,
2. episodic experience accumulation,
3. semantic learning,
4. procedural learning,
5. user preference adaptation,
6. personality adaptation,
7. skill refinement,
8. tool-selection improvement,
9. context-assembly improvement,
10. workflow optimization,
11. inference-routing improvement,
12. resource-allocation improvement,
13. decision-strategy improvement,
14. model adaptation and training.

Each domain must declare whether changes are data, behavior, configuration,
software, or machine-learning artifacts.

## Learning governance contract

For every domain, architecture requires:

- authorized input sources and provenance,
- data classification and validation,
- candidate generation and evaluation plan,
- independent promotion authority,
- reversibility and rollback path,
- monitoring and failure handling.

Learning from conversation or observation does not automatically create trusted
instructions, policy updates, or new privileges.

## Curiosity, reflection, and initiative lifecycle

Observe → Recognize gap/anomaly → Set purpose → Check authorization/budget →
Investigate → Evaluate findings → Update permitted knowledge → Report.

Mandatory controls:

- relevance filters and topic boundaries,
- schedule/time/resource limits,
- network and sensitive-data restrictions,
- duplicate investigation detection,
- suppressible proactive behavior,
- interruption-safe termination.

## Personality and identity evolution boundaries

- **Stable:** identity commitments and authoritative continuity lineage.
- **Mutable:** communication style, tendencies, preferences, and interaction patterns.
- **Bounded:** adaptation cannot alter Guardian policy authority or user control.
- **Portable:** model replacement may change expression quality but must not reset identity history.

Personality continuity is recorded identity continuity, not a claim of
consciousness or identical behavior.

## Governed self-evolution lifecycle

Marina may propose improvements, but each candidate requires:

- stable candidate ID,
- explicit hypothesis and baseline,
- impact/security analysis,
- independent evaluation and regression testing,
- independent deployment authorization,
- post-deployment monitoring and rollback triggers.

Candidate generators cannot be sole approvers. Recursive improvement cycles
must terminate on explicit budget/time/failure conditions.

## Design constraints

1. Guardian authority is independent and non-self-modifiable by autonomous loops.
2. Model outputs are untrusted data.
3. Privileged execution requires executor-side authorization rechecks.
4. Linux foundation operation remains available when optional cognitive services are unavailable.
