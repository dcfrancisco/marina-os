# ADR-0075: Voice interaction subsystem architecture

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS interface architecture
- Scope: Voice capture, STT/TTS adapters, playback, interruption, and authorization boundaries
- Related: ADR-0069, ADR-0071, ADR-0076
- Related work packages: Proposed backlog subject

## Context and problem statement

Voice architecture must be separated from presentation concerns and define
truthful runtime state, explicit capture authorization, and interruption paths.

## Constraints

- No continuous microphone capture by default.
- Explicit activation: push-to-talk baseline.
- Optional wake-word requires separate authorization.
- Local-first processing preferred; external processing explicit and authorized.

## Considered alternatives

1. Always-listening by default.
2. UI-simulated speaking/listening not coupled to runtime state.
3. Single opaque “voice mode” without explicit subsystem boundaries.

## Decision

Voice subsystem SHALL define independent components for:

1. microphone activation and lease control,
2. voice activity detection,
3. STT adapters,
4. response streaming orchestration,
5. TTS adapters,
6. playback controller,
7. barge-in/interruption,
8. mute/device-disconnect/session-expiration handling.

Generated text, synthesized audio, and actual playback state are separate tracked states.

## Rationale

This prevents privacy ambiguity and false interaction signals while supporting
graceful degraded operation.

## Ownership boundaries

- Voice subsystem handles capture/transcription/synthesis/playback state.
- Marina cognitive plane handles reasoning over transcribed content.
- Guardian governs capture authorization, egress, and action authorization.

## Security and privacy implications

- Capture lease required before audio acquisition.
- Capture authorization does not imply retention or external transmission rights.
- Device failures and state transitions must be auditable.

## Operational implications

Requires device discovery lifecycle, streaming control, and interruption-safe
state transitions.

## Failure modes

- Hidden background recording.
- Audio playback indicated without real output.
- Barge-in ignored during long playback.
- Device disconnect leads to stale “listening” state.

## Trade-offs

- More subsystem complexity for clearer privacy and reliability boundaries.

## Migration strategy

1. Push-to-talk + local STT/TTS baseline.
2. Add optional wake-word with explicit opt-in and lease controls.
3. Add external processing adapters with strict egress policy.

## Testable acceptance criteria

1. Microphone capture starts only with active authorized lease.
2. UI and logs distinguish text generation, synthesis, and playback.
3. Barge-in interrupts playback and running voice-response stream safely.
4. Device disconnect transitions to safe idle state with user-visible signal.
5. Session expiry revokes capture even if conversation remains open.

## Required evidence

Voice state-machine tests, lease/revocation tests, device lifecycle tests,
and playback-truth conformance tests.

## Open questions

- Wake-word privacy budget defaults and local model qualification strategy.
