# ADR-0056: Boot readiness and degraded operation

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Startup/readiness contracts and degraded modes
- Related: ADR-0006, ADR-0043, ADR-0050, ADR-0052
- Related work packages: WP-0088

## Context and problem statement

MarinaOS needs explicit readiness semantics so optional intelligence failures do
not block startup, login, administration, or recovery.

## Architectural drivers

- Reliable boot and local administration.
- Honest readiness signals.
- Bounded recovery behavior.

## Considered alternatives

- Global readiness tied to inference runtime availability.
- Implicit best-effort startup without degraded-state reporting.

## Proposed decision

Define separate readiness planes:

- **OS readiness:** boot target reached, login path available, core diagnostics
  functional.
- **Foundation service readiness:** marinaosd and marinaosctl available.
- **Intelligence readiness (optional):** Talvik/model services available.

System operation must continue when optional intelligence readiness is degraded.

## Rationale

Separating readiness planes prevents false “system down” states caused by
optional service issues.

## Architectural boundaries

- systemd remains process supervisor.
- Recovery coordinator handles operation reconciliation, not boot orchestration.

## Security and privacy implications

Degraded mode must fail closed for privileged operations lacking policy context.

## Operational/resource/migration implications

Adds explicit health reporting and degraded-state documentation requirements.

## Consequences and trade-offs

- **Positive:** resilient startup behavior.
- **Negative:** more nuanced health/reporting implementation.

## Failure modes

- Optional service health mistakenly gating OS readiness.
- Automatic retries causing restart storms.

## Dependencies

ADR-0043 and WP-0088 qualification scenarios.

## Testable acceptance criteria

1. Boot/login/recovery pass with Talvik disabled or absent.
2. Readiness endpoints/reporting distinguish OS and intelligence states.

## Required implementation evidence

VM boot logs, service-health logs, and degraded-mode recovery traces.

## Supersession relationships

Clarifies readiness semantics referenced in ADR-0050/0052.

## Open questions

- Final readiness transport/format for external observers.
