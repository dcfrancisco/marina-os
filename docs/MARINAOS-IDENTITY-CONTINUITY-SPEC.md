# MarinaOS identity continuity specification (proposed, Phase 2)

## Scope

Defines continuity requirements for one persistent Marina identity across
restarts, model replacements, migrations, backup/restore, and multi-node usage.

## Identity contract

### Stable commitments

- identity manifest ID and lineage,
- governance commitments,
- authority boundaries,
- continuity metadata and compatibility versioning.

### Mutable characteristics

- personality traits and communication preferences,
- behavioral tendencies,
- preference confidence and uncertainty,
- user-correction history,
- reflective self-model and known limitations.

## Required data classes

- identity manifest (authoritative),
- personality profile and version history,
- preference model and confidence,
- memory references/metadata,
- adaptation and correction logs,
- capability awareness/limitations register,
- model-association references (non-authoritative for identity).

## Continuity requirements

1. Versioned schema with explicit migration contracts.
2. One authoritative writer with writer-fencing.
3. Signed and encrypted exports.
4. Integrity verification before import.
5. Restore quarantine before reactivation.
6. Independent reauthorization of capabilities/delegations after restore.
7. Identity-fork detection and reconciliation.
8. Personality-change workflow with rollback support.
9. Behavioral continuity evaluation after model changes.

## Personality and behavior continuity

- Personality remains independent of any single model runtime.
- Model changes require continuity evaluation and recorded deltas.
- Continuity does not require identical behavior, only governed identity/history coherence.

## Prohibited coupling

- Identity state must not be derived solely from model weights/checkpoints.
- Personality adaptation must not modify security policy or user authority.
- Conversation content must not become identity commitments without governance review.

## Verification expectations

- tamper and replay resistance on backups,
- concurrent-writer/fork tests,
- migration/restore rollback tests,
- post-model-change behavioral continuity checks.

## Open design questions

- storage engine and event format,
- key custody model,
- multi-node writer coordination strategy.
