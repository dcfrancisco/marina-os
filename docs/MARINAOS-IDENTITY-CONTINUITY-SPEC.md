# MarinaOS identity continuity specification (proposed)

## Scope

Defines continuity requirements for one persistent Marina identity across
restarts, migrations, hardware replacement, and model/runtime changes.

## Identity data classes

- Identity manifest (authoritative)
- Personality and behavioral commitments
- Preferences
- Memory references and metadata
- Reflection and improvement lineage
- Environmental bindings
- Skills and capability mappings
- Model configuration references (non-authoritative for identity)

## Continuity requirements

1. Versioned identity schema with explicit migration steps.
2. One authoritative writer in initial architecture.
3. Signed and encrypted identity exports.
4. Integrity verification before import.
5. Restore quarantine before reactivation.
6. Independent reauthorization of capabilities after restore.
7. Writer fencing and anti-fork controls.
8. Reversible personality-change workflow.

## Non-requirements

- No claim of consciousness.
- No automatic restoration of prior machine credentials/permissions.

## Open design questions

- Storage engine.
- Key ownership/custody model.
- Event-log format and replication strategy.

