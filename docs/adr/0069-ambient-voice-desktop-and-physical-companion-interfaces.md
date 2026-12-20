# ADR-0069: Ambient, voice, desktop, and physical companion interfaces

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Human-interface expansion beyond CLI
- Related: ADR-0053, ADR-0062, ADR-0066
- Related work packages: Proposed backlog subject

## Context and problem statement

MarinaOS plans optional voice, ambient sensing, desktop companion, and future
physical companion interfaces that require strict consent and safety controls.

## Architectural drivers

- Optional multimodal interaction.
- Consent-first sensing boundaries.
- Local-first privacy and degradable operation.

## Considered alternatives

- Always-on sensing by default.
- Deferring all interface architecture until implementation phase.

## Proposed decision

Define these as optional interface adapters to Marina cognitive/orchestration
planes with explicit session purpose, consent, indicators, stop controls,
bounded retention, and revocable leases. Push-to-talk local-first voice is the
initial default posture; always-listening modes require separate approval.

## Rationale

Early boundary definition prevents surveillance-like defaults and authority
confusion across modalities.

## Architectural boundaries

- Interface layers are clients; they are not independent Marina identities.
- Capture capability does not imply execution authority.

## Security and privacy implications

Requires explicit data-egress controls and strict separation between observation
and action authorization.

## Operational/resource/migration implications

Adds device-driver, latency, and accessibility qualification requirements.

## Consequences and trade-offs

- **Positive:** extensible multimodal roadmap with governance built in.
- **Negative:** higher implementation complexity and hardware qualification cost.

## Failure modes

- Hidden or non-revocable sensing sessions.
- Raw media disclosure to external services without approval.

## Dependencies

ADR-0042 governance, ADR-0065 memory lifecycle, ADR-0066 bounded initiative.

## Testable acceptance criteria

1. Capture sessions show visible indicators and enforce stop/revocation controls.
2. Voice/ambient services degrade safely when models/network are unavailable.

## Required implementation evidence

Consent-flow tests, privacy-retention tests, and offline degradation tests.

## Supersession relationships

Consolidates prior companion draft themes (C001–C012) into canonical ADR stream.

## Open questions

- Toolkit/compositor qualifications and physical companion hardware selection.
