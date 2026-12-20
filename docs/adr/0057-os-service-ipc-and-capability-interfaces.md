# ADR-0057: OS service IPC and capability interfaces

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Local service IPC and capability interface contracts
- Related: ADR-0041, ADR-0042, ADR-0053
- Related work packages: WP-0104

## Context and problem statement

MarinaOS needs authenticated local IPC between clients and OS services with
typed capability requests and explicit authority checks.

## Architectural drivers

- Least privilege.
- Auditable capability execution.
- Backward-compatible local tooling.

## Considered alternatives

- Raw shell pass-through as service protocol.
- Remote-first API for core local administration.

## Proposed decision

Use authenticated local IPC (Unix-domain socket for Linux baseline) and typed
capability schemas. Each request must include requester identity, operation
intent, scope, and correlation ID. Executors validate authorization
independently at execution time.

## Rationale

Typed local IPC keeps Linux-native behavior while preserving policy and audit
requirements.

## Architectural boundaries

- IPC contract is transport-facing; it does not define business logic ownership.
- Capability schemas do not grant privilege by themselves.

## Security and privacy implications

Peer identity and policy checks are mandatory; model text cannot bypass them.

## Operational/resource/migration implications

Requires versioned schema evolution and compatibility behavior for clients.

## Consequences and trade-offs

- **Positive:** explicit and testable trust boundary.
- **Negative:** schema/compatibility maintenance overhead.

## Failure modes

- UID/group checks inconsistent across service and client.
- Capability schema drift causing unsafe fallback behavior.

## Dependencies

ADR-0042 privilege model and WP-0104 execution-contract work.

## Testable acceptance criteria

1. Unauthorized peers are rejected with auditable reasons.
2. Read-only and mutating capabilities follow declared schema and policy paths.

## Required implementation evidence

Integration tests for authentication, policy enforcement, version mismatch, and
audit correlation.

## Supersession relationships

Refines IPC/capability boundaries implied by ADR-0041 and ADR-0042.

## Open questions

- Long-term cross-node transport and credential format.
