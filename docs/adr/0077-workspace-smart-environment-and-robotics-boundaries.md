# ADR-0077: Workspace, smart environment, and robotics boundaries

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS integrations architecture
- Scope: Workspace assistant scope, environmental integration boundaries, and robotics safety contracts
- Related: ADR-0068, ADR-0069, ADR-0071, ADR-0073
- Related work packages: Proposed backlog subject

## Context and problem statement

Workspace assistance, smart-environment control, and robotics actuation have
different risk classes but share key requirements: explicit authorization scope,
capability manifests, and independent safety controls.

## Constraints

- Workspace access is scoped, not global by default.
- Read-only observation and physical actuation are distinct permissions.
- Model output cannot directly execute device or robotic commands.
- Manufacturer safety controls and physical interlocks remain authoritative.

## Considered alternatives

1. Single broad integration permission for all external systems.
2. Autonomous direct actuation from model-generated commands.
3. Delay all contracts until a specific hardware SDK is chosen.

## Decision

Define separate integration contracts:

1. **Workspace assistant contract**
   - scoped project/document/channel access,
   - context boundaries and lifecycle,
   - evidence-linked summaries and draft outputs.
2. **Smart environment contract**
   - device identity, trust establishment, capability manifests,
   - read-vs-actuate permission split,
   - safe state and revocation behavior.
3. **Robotics contract**
   - robot identity/authentication/capability discovery,
   - movement/task authorization,
   - cancellation, emergency stop, and independent physical interlocks.

## Rationale

This preserves flexibility while preventing authority overreach and unsafe
physical-control assumptions.

## Ownership boundaries

- Marina coordinates and delegates bounded tasks.
- Node/device/robot adapters enforce local safety and authorization constraints.
- Guardian governs permissions and actuation policy.

## Security and privacy implications

- Prevents unrestricted access to repositories, documents, and communications.
- Requires explicit trust establishment for each device/robot capability.
- Ensures actuation remains separately gated from observation.

## Operational implications

Requires integration registries, capability manifests, revocation workflows, and
partition-safe actuation fail modes.

## Failure modes

- Workspace connector obtains blanket access outside declared scope.
- Device/robot performs actuation after stale delegation expiry.
- Emergency-stop path depends on Marina availability.

## Trade-offs

- Stronger safety/governance with slower integration rollout.

## Migration strategy

1. Start with read-only workspace assistance.
2. Add read-only smart-environment telemetry.
3. Add bounded actuation after safety interlock qualification.
4. Add robotics only after platform-neutral control contracts and safety tests.

## Testable acceptance criteria

1. Workspace access enforcement blocks out-of-scope repositories/documents/channels.
2. Smart-environment control rejects model text without typed authorized command envelope.
3. Safety-sensitive device actions require explicit actuation grants and local safety checks.
4. Robotics emergency-stop remains enforceable when Marina/network/Talvik unavailable.
5. Partition tests prove stale delegation cannot continue physical actuation indefinitely.

## Required evidence

Scope-enforcement tests, typed-command validation tests, interlock tests,
partition/revocation tests, and emergency-stop drills.

## Open questions

- Initial protocol qualification priorities (MQTT/Matter and robotics platforms TBD).
