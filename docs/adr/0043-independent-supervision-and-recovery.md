# ADR-0043: Independent supervision and recovery

- Status: Proposed
- Related: ADR-0006, ADR-0023, WP-0056, WP-0062

## Context
Service liveness does not prove task progress, and a watchdog must not escalate.

## Decision
Sentinel-guided supervision follows:

Observe → Detect → Diagnose → Construct recovery plan → Authorize →
Execute → Verify → Record → Escalate if unresolved.

Detection scope includes service failure, restart loops, task stalls,
deadlocks, disk exhaustion, memory pressure, resource contention, model-load
failures, inference degradation, configuration drift, failed upgrades, node
unavailability, partitions, corrupted state, abandoned operations, and
unexpected performance degradation.

Recovery classes:

- deterministic recovery,
- model-assisted diagnosis,
- operator-directed recovery,
- preauthorized low-risk recovery,
- explicit-approval high-impact recovery.

Interrupted mutating operations must not be silently replayed.

## Alternatives and consequences
Process watchdogs alone miss logical stalls; policy-aware supervision adds state
and evidence. Recovery may produce an unverified state rather than a false success.
Cooldowns, retry limits, escalation thresholds, and loop prevention are required.

## Migration, acceptance, open questions
Extend operation journal and runtime health; accept crash, stall, cancellation,
and reconciliation tests. Open: watchdog placement on image boot.

## Linux foundation reconciliation — 2026-11-09

Clarify supervision ownership: systemd owns process/service lifecycle and
restart; the existing coordinator owns operation progress and reconciliation.
A separate process supervisor is not authorized. Linux recovery remains
available without model or OS-management services. WP-0088 validates boot
failure and recovery; logical-stall handling remains later work.

Evidence and approval boundaries: [reconciliation report](../reports/MARINAOS-LINUX-FOUNDATION-RECONCILIATION-2026-11-09.md).
