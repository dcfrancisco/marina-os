# ADR-0058: Linux security and privilege architecture

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS security architecture
- Scope: Privilege boundaries and enforcement points
- Related: ADR-0006, ADR-0042, ADR-0043, ADR-0057
- Related work packages: WP-0071, WP-0104

## Context and problem statement

MarinaOS needs a consolidated security architecture for privilege separation
across users, services, capabilities, and optional intelligence runtimes.

## Architectural drivers

- Independent enforcement of authorization.
- Explicit trust boundaries at points of action.
- Auditable, recoverable security decisions.

## Considered alternatives

- Centralized orchestration-only enforcement.
- Broad root service with downstream trust.

## Proposed decision

Adopt Linux-native least-privilege enforcement:

- Dedicated service accounts and groups.
- Narrow file/socket permissions.
- systemd hardening profile per service.
- Independent policy validation at each executor.
- Immutable evidence records for privileged actions.

Natural-language inputs never establish privileges.

## Rationale

Defense-in-depth requires each executor to enforce policy, even when requests
arrive from trusted orchestration paths.

## Architectural boundaries

- Guardian/policy decisions are advisory unless executor-side checks pass.
- Talvik and model runtimes never receive implicit root authority.

## Security and privacy implications

Reduces blast radius for service compromise and prompt-injection attempts.

## Operational/resource/migration implications

Requires explicit service hardening, identity management, and key/credential
lifecycle ownership.

## Consequences and trade-offs

- **Positive:** stronger resistance to privilege escalation.
- **Negative:** higher integration and operational complexity.

## Failure modes

- Capability invoked without local authorization recheck.
- Over-permissive service units or socket ACLs.

## Dependencies

ADR-0057 IPC contracts and ADR-0042 policy model.

## Testable acceptance criteria

1. Privileged operations fail when authorization context is missing or stale.
2. Service isolation constraints are enforced and auditable.

## Required implementation evidence

Security tests for escalation attempts, replay, and compromised-client scenarios.

## Supersession relationships

Consolidates Linux enforcement expectations across ADR-0006/0042/0043.

## Open questions

- Final policy distribution and signing authority model.
