# ADR-0071: Guardian independent authorization and execution enforcement

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS security and governance architecture
- Scope: Independent authority model for operation authorization and execution
- Related: ADR-0006, ADR-0009, ADR-0021, ADR-0039, ADR-0040, ADR-0041, ADR-0042, ADR-0057, ADR-0058, ADR-0067, ADR-0068, ADR-0069
- Related work packages: Proposed backlog subject

## Context and problem statement

Prior ADRs established policy and privilege separation but did not fully define
Guardian independence across local/distributed execution, nor explicit handling
for stale, revoked, or unavailable authorization in all operation classes.

## Constraints

- A model, planner, or subordinate agent cannot grant itself authority.
- Request payload identity or privilege claims are never authoritative.
- Guardian policy must remain outside autonomous self-modification authority.
- No second competing policy engine is introduced without explicit justification.

## Considered alternatives

1. Orchestrator-only authorization checks.
2. Payload-signed grants trusted by executors without independent validation.
3. Decentralized ad hoc policy checks per capability with no common contract.

## Decision

Guardian is the independent authority for:

- authentication, authorization, capability admission, privilege separation,
  user approvals, delegation, resource budgets, execution constraints,
  data access, data egress, agent operation, distributed execution,
  model/software promotion, sensor activation, and physical actuation gating.

Execution path contract:

1. Typed operation proposal.
2. Guardian policy and authorization evaluation.
3. Approved execution contract (operation, parameters, target, principal, validity window, constraints).
4. Executor-side independent validation before action.
5. Execution, verification, and evidence/audit persistence.

## Authorization contract requirements

Every mutating or sensitive operation must bind authorization to:

- authenticated principal;
- exact operation type;
- normalized parameters;
- explicit target;
- permitted execution window;
- budget/constraint envelope;
- revocation/reference state.

Replay protection is required where operation semantics need it.

## Handling invalid authorization states

- **Expired/revoked/stale/incomplete/unavailable authorization:** fail closed.
- **Unreachable Guardian policy service:** fail closed for privileged mutation;
  optionally allow pre-declared low-risk read-only operations with explicit
  degraded-state evidence.
- **Distributed partition:** node executors enforce lease expiry and bounded
  local continuation rules; no indefinite stale authority.

## Rationale

Independent enforcement at each execution boundary is required to prevent
prompt-injection, delegated privilege confusion, and stale-authority execution.

## Ownership boundaries

- Guardian defines policy semantics and authorization contracts.
- Orchestrator plans and requests but does not confer authority.
- Executors validate and enforce authority at action time.
- Sentinel verifies postconditions and emits evidence.

## Security implications

- Prevents model text from becoming command authority.
- Reduces blast radius of compromised orchestrator/client components.
- Enforces revocation and temporal bounds.

## Operational implications

- Requires durable policy/version references in execution contracts.
- Requires revocation propagation, clock/window handling, and correlated audit.

## Data lifecycle implications

Authorization artifacts are security evidence with retention, redaction, and
tamper-evidence requirements separate from conversational data.

## Resource implications

Adds policy-check latency and cache complexity; bounded caches need explicit
TTL and revocation semantics.

## Failure modes

- Executor skips local authorization recheck.
- Grant-token replay against a different target/operation.
- Clock skew causes incorrect validity handling.
- Partitioned node continues privileged actions after lease expiry.

## Trade-offs

- Strong security guarantees with added implementation complexity and latency.

## Migration strategy

1. Standardize execution-contract schema and validator in local IPC boundary.
2. Require executor recheck on high-risk operations first.
3. Expand to distributed node executors with lease and revocation controls.
4. Add promotion/sensing/actuation gate validations before enabling those capabilities.

## Testable acceptance criteria

1. Executors reject requests with missing/expired/revoked/stale grants.
2. Replay attempts against different parameters/targets are denied.
3. Authorization unavailability fails closed for privileged mutation.
4. Distributed nodes stop privileged execution when delegation lease expires.
5. Negative tests prove model output cannot directly invoke privileged executors.

## Required evidence

- Authorization contract fixtures, replay tests, revocation tests.
- Partition and clock-skew behavior tests.
- Executor-side independent validation traces.

## Related ADRs

ADR-0057 (IPC contract), ADR-0058 (Linux privilege), ADR-0073 (distributed nodes).

## Related work packages

WP-0104 and future distributed governance packages (proposed).

## Open questions

- Cryptographic format for execution contracts and revocation checks.
- Policy cache strategy for disconnected but time-bounded read-only operations.
