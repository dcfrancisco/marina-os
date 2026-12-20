# ADR-0076: Ambient observation sessions and meeting companion

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS ambient intelligence architecture
- Scope: Observation-session contract, meeting lifecycle, retention, and revocation boundaries
- Related: ADR-0069, ADR-0071, ADR-0075
- Related work packages: Proposed backlog subject

## Context and problem statement

Ambient and meeting capabilities require enforceable session controls. Prior
contracts did not sufficiently distinguish authorization, capture, retention,
transmission, and execution authority.

## Constraints

- Runtime restart must not silently resume recording.
- Source-specific authorization is mandatory.
- Capture permission does not imply retention or external transmission rights.
- Participant statements are evidence inputs, not authority to command Marina.

## Considered alternatives

1. Sessionless “ambient mode” with global permission.
2. Meeting notes inferred without explicit capture/consent lifecycle.
3. Treating transcripts as trusted instructions.

## Decision

Ambient and meeting capture SHALL use explicit observation sessions with:

- session ID and purpose,
- permitted sources,
- consent state,
- maximum duration,
- revocable sensing lease,
- visible capture indicators,
- immediate manual stop path,
- processing-location and retention policy,
- uncertainty and coverage-gap metadata,
- evidence identifiers.

Meeting lifecycle:

Preparation → Authorization → Observation → Processing → Review →
Follow-up drafting → Closure.

External communication and action execution remain separately authorized steps.

## Rationale

Purpose-bound sessions and explicit leases are required for user trust and
auditable privacy control.

## Ownership boundaries

- Session manager governs sensing lifecycle.
- Cognitive components interpret session data as untrusted observations.
- Guardian governs capture, retention, disclosure, and action authorization.

## Security and privacy implications

- Revocation must terminate capture immediately.
- Restart reconciliation must keep capture off until explicit reauthorization.
- Retention/deletion rules are independent from capture permissions.

## Operational implications

Requires durable session-state persistence, indicator synchronization, and
fallback modes when recording is unavailable.

## Failure modes

- Hidden recording with missing indicator.
- Session resumes after crash/restart without renewed authorization.
- Transcript statements treated as confirmed facts or commands.

## Trade-offs

- Strong privacy controls with added session-state complexity.

## Migration strategy

1. Define session schema and lease semantics.
2. Implement manual-notes fallback path.
3. Add source-specific adapters (audio first; optional video/screen later).

## Testable acceptance criteria

1. Recording never starts without active session lease and visible indicator.
2. Restart does not resume capture without fresh authorization.
3. Stop/revoke interrupts capture immediately and records closure evidence.
4. Meeting outputs label uncertainty, coverage gaps, and statement-vs-fact distinction.
5. External follow-up drafts require separate send authorization.

## Required evidence

Lease/revocation tests, restart-reconciliation tests, indicator conformance
tests, and transcript-classification tests.

## Open questions

- Consent policy model for multi-participant sessions.
