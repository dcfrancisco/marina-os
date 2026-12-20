# ADR-0065: Memory and knowledge lifecycle governance

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Cognitive memory and knowledge controls
- Related: ADR-0044, ADR-0063
- Related work packages: Proposed backlog subject

## Context and problem statement

Marina requires long-term memory capabilities without treating all observations
as authoritative or retaining all data indefinitely.

## Architectural drivers

- Provenance and confidence-aware retrieval.
- Deletion/correction propagation.
- Protection against memory poisoning and stale context.

## Considered alternatives

- Single undifferentiated transcript memory.
- Automatic retention of all conversational/system observations.

## Proposed decision

Define governed memory classes (episodic, semantic, procedural, working,
preferences, policy references, hypotheses, historical records) with per-entry
provenance, authority, confidence, validity window, and retention controls.

Learning-domain contract (cross-reference ADR-0066):

- knowledge acquisition,
- episodic accumulation,
- semantic learning,
- procedural learning,
- user preference adaptation,
- personality adaptation,
- skill/tool/context/workflow/routing/resource/decision adaptation,
- model adaptation/training linkage.

Each domain must declare input authorization, validation path, promotion
authority, and reversibility/rollback.

## Rationale

Typed memory classes and metadata are required for safe retrieval and
decision-making.

## Architectural boundaries

- Learned instructions cannot override policy governance.
- Memory retrieval never grants action authority.
- Learning outcomes cannot automatically modify permissions, trusted policies,
  or software state.

## Security and privacy implications

Supports data minimization, access control, and deletion propagation across
indexes/embeddings/derived summaries.

## Operational/resource/migration implications

Requires lifecycle jobs for expiration, archival, correction, and deletion.

## Consequences and trade-offs

- **Positive:** higher retrieval integrity and auditability.
- **Negative:** increased storage and governance complexity.

## Failure modes

- Stale memory causing unsafe mutation recommendations.
- Deleted records remaining in derived stores.

## Dependencies

ADR-0063 identity boundaries and ADR-0042 governance enforcement.

## Testable acceptance criteria

1. Memory entries include provenance and authority metadata.
2. Deletion/correction propagates to derived memory representations.

## Required implementation evidence

Memory lifecycle tests for poisoning resistance, stale-data handling, and
deletion propagation.

## Supersession relationships

Extends ADR-0044 beyond short-term context handling.

## Open questions

- Storage engine and retrieval strategy selection.
