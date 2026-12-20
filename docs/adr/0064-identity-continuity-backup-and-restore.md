# ADR-0064: Identity continuity, backup, and restore

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Identity export/import continuity contracts
- Related: ADR-0063, ADR-0051, ADR-0060
- Related work packages: Proposed backlog subject

## Context and problem statement

Persistent Marina identity requires secure portability and recoverability across
hardware failures, reinstallations, and migrations.

## Architectural drivers

- Signed/encrypted identity portability.
- Restore safety and anti-fork controls.
- Independent reauthorization after restore.

## Considered alternatives

- Plain backup export without integrity or encryption requirements.
- Auto-restoring prior credentials and machine trust after import.

## Proposed decision

Identity exports are versioned, signed, and encrypted artifacts with integrity
metadata. Restore operations enter quarantine state until integrity checks,
schema migration, and explicit reauthorization complete.

## Rationale

Quarantined restore protects against stolen/poisoned backups and stale trust
material.

## Architectural boundaries

- Restored identity does not auto-restore prior credentials or capability grants.
- Credential rebinding is separate from identity restoration.

## Security and privacy implications

Backup protection, key management, and restore authorization become critical
security controls.

## Operational/resource/migration implications

Requires backup policy, key rotation, migration tooling, and periodic restore drills.

## Consequences and trade-offs

- **Positive:** safer disaster recovery and portability.
- **Negative:** additional operator workflow during restores.

## Failure modes

- Identity fork from concurrent restore/write operations.
- Restore of tampered backup without verification.

## Dependencies

ADR-0063 identity schema and ADR-0042 governance policy.

## Testable acceptance criteria

1. Restored identity is blocked until integrity and migration checks pass.
2. Machine capabilities remain unauthorized until explicit rebinding.

## Required implementation evidence

Backup/restore integration tests including tampering, replay, and fork scenarios.

## Supersession relationships

None.

## Open questions

- Key custody model and cryptographic algorithm policy ownership.
