# MarinaOS consolidated architecture model (Phase 2, 2026-12-20)

This document defines the authoritative architecture baseline after Phase 2
reconciliation. It is an architecture contract, not implementation evidence.
All new or materially revised decisions remain **Proposed** pending founder review.

## Authoritative logical subjects

- **MarinaOS:** independently installable Linux operating system and deployment environment.
- **Marina:** one persistent logical intelligence (proposed).
- **Talvik:** independent inference runtime.
- **Guardian:** independent authority for authorization and policy enforcement.
- **Sentinel:** logical responsibility for observation, anomaly detection, and evidence.
- **Orchestrator:** logical responsibility for goals/plans/skills/tasks/verification/recovery.
- **Node agents:** authenticated managed-system execution and observation components.
- **Avery:** independent Beyond Chat reference implementation; optional compatibility source.

These are logical responsibilities, not a requirement to create one service per name.

## Layered model and boundaries

1. Human interfaces (CLI, companion, voice, ambient, future physical).
2. Marina cognitive plane (identity, memory, reflection, personality).
3. Orchestrator + Sentinel (planning, execution coordination, verification, evidence).
4. Intelligence execution (Talvik local-first, optional remote providers).
5. Distributed nodes and specialist agents (bounded delegation).
6. Linux operating environment and native package/service controls.
7. Guardian authority as cross-cutting enforcement.

## Flow semantics (legend)

- **Control flow:** intended task/operation direction.
- **Authorization flow:** grants/approvals/constraints and revocation.
- **Execution flow:** concrete effectful operation requests.
- **Data flow:** inputs/outputs/observations.
- **Telemetry flow:** health/status/evidence emissions.
- **Verification flow:** independent outcome checks.

No diagram in this document implies model-generated text is executable authority.

## System context with explicit Guardian boundaries

```mermaid
flowchart LR
    Human[Human operator] --> IF[Interfaces]
    IF --> Marina[Marina cognitive core]
    Marina --> Orch[Orchestrator]
    Orch --> Talvik[Talvik local runtime]
    Orch --> Remote[Optional remote inference]
    Orch --> Exec[Capability executors]
    Exec --> Linux[Linux / managed systems]
    Linux --> Sentinel[Sentinel verification + evidence]
    Sentinel --> Human

    Guardian[Guardian authority] -. authorization .-> IF
    Guardian -. authorization .-> Marina
    Guardian -. authorization .-> Orch
    Guardian -. authorization .-> Exec
    Guardian -. egress policy .-> Remote
    Guardian -. sensing policy .-> IF
```

## Governed operation path (required contract)

```mermaid
flowchart LR
    C[Marina cognitive core] --> P[Typed operation proposal]
    P --> G[Guardian policy and authorization evaluation]
    G --> A[Approved execution contract]
    A --> E[Independently validating executor]
    E --> T[OS service or managed device]
    T --> V[Independent verification]
    V --> R[Evidence and audit record]
```

## Trust and authority boundaries

```mermaid
flowchart TB
    M[Model output\nuntrusted data]
    O[Orchestrator]
    G[Guardian]
    X[Executor]
    S[Sentinel verification]
    L[Linux authority boundary]

    M --> O
    O --> G
    G --> X
    X --> L
    X --> S
    S --> O
    M -. cannot grant authority .-> X
```

## Distributed execution with node-local authorization

```mermaid
flowchart LR
    Core[Marina + Orchestrator] -->|delegation proposal| Guard[Guardian]
    Guard -->|leased delegation contract| NodeA[Node agent A]
    Guard -->|leased delegation contract| NodeB[Node agent B]
    NodeA -->|local authz recheck| ExecA[Node-local executor A]
    NodeB -->|local authz recheck| ExecB[Node-local executor B]
    ExecA --> HostA[Managed host A]
    ExecB --> HostB[Managed host B]
    NodeA -->|telemetry| Core
    NodeB -->|telemetry| Core
```

## Remote inference with separate egress-policy boundary

```mermaid
flowchart LR
    Request[Inference request] --> Route[Routing decision]
    Route --> Local[Talvik local model]
    Route --> EgressGate[Guardian egress policy gate]
    EgressGate --> RemoteProvider[Remote provider adapter]
    RemoteProvider --> Result[Inference result]
    Local --> Result
    Result --> Audit[Route provenance + audit]
```

## Ambient sensing and revocation path

```mermaid
flowchart LR
    Need[Observation need] --> Auth[Guardian sensing authorization]
    Auth --> Lease[Revocable sensing lease]
    Lease --> Capture[Hardware capture activation]
    Capture --> Process[Interpretation]
    Process --> Store[Retention policy]
    Lease --> Revoke[Manual or policy revocation]
    Revoke --> Stop[Immediate capture stop]
```

## Robotics / physical actuation safety boundaries

```mermaid
flowchart LR
    Task[Authorized robot task request] --> Guard[Guardian actuation policy]
    Guard --> Envelope[Typed movement/action envelope]
    Envelope --> Adapter[Robot adapter]
    Adapter --> Interlock[Independent physical safety interlock]
    Interlock --> Robot[Robot actuators]
    Robot --> Telemetry[Robot telemetry + safety events]
    Telemetry --> Verify[Independent verification and audit]
```

## Identity continuity lifecycle

```mermaid
flowchart LR
    Active[Active identity state] --> Backup[Signed + encrypted backup]
    Backup --> Restore[Restore request]
    Restore --> Verify[Integrity + schema verification]
    Verify --> Quarantine[Restore quarantine]
    Quarantine --> Reauth[Reauthorize grants and delegates]
    Reauth --> Resume[Resumed identity]
```

## Continuous learning lifecycle

```mermaid
flowchart LR
    Obs[Observed event] --> Classify[Classify learning domain]
    Classify --> Candidate[Candidate change]
    Candidate --> Evaluate[Independent evaluation]
    Evaluate -->|approved| Promote[Authorized promotion]
    Evaluate -->|rejected| Reject[Reject + rationale]
    Promote --> Monitor[Post-promotion monitoring]
    Reject --> Monitor
```

## Governed self-evolution lifecycle

```mermaid
flowchart LR
    Detect[Detect improvement opportunity] --> Hypothesis[Improvement hypothesis]
    Hypothesis --> Baseline[Baseline and impact analysis]
    Baseline --> Build[Immutable candidate artifact]
    Build --> Eval[Independent security + regression evaluation]
    Eval --> Auth[Independent deployment authorization]
    Auth --> Stage[Staged deployment]
    Stage --> Observe[Post-deployment monitoring]
    Observe --> Rollback[Rollback on explicit trigger]
```

## Degraded operation and recovery lifecycle

```mermaid
flowchart LR
    Healthy[Healthy operation] --> Fault[Observe fault]
    Fault --> Diagnose[Diagnose condition]
    Diagnose --> Plan[Recovery plan]
    Plan --> Auth[Recovery authorization]
    Auth --> Execute[Execute recovery]
    Execute --> Verify[Verify outcome]
    Verify -->|success| Healthy
    Verify -->|failure| Escalate[Escalate with evidence]
```

## Candidate intelligent laboratory deployment (proposed)

```mermaid
flowchart TB
    subgraph ControlPlane[Primary control segment]
      MarinaHost[Primary Marina identity host]
      GuardianHost[Guardian and evidence services]
      Storage[Artifact + backup storage]
    end
    subgraph NodeSegment[Managed node segment]
      DevNodes[Development nodes]
      ManagedLinux[Managed Linux nodes]
      InferenceNodes[Inference candidate nodes]
      TrainingNodes[Training candidate nodes]
    end
    subgraph TestSegment[Isolated qualification segment]
      TestVMs[VM/isolated test environments]
    end

    MarinaHost <--> GuardianHost
    MarinaHost <--> DevNodes
    MarinaHost <--> ManagedLinux
    MarinaHost <--> InferenceNodes
    MarinaHost <--> TrainingNodes
    GuardianHost <--> Storage
    DevNodes <--> TestVMs
```

All node roles/capacities above are candidate assignments pending qualification.

## Non-negotiable safety contracts

1. Model output is never direct execution authority.
2. Executors must independently validate authorization before effectful action.
3. Authorization is bound to principal, operation, parameters, target, and time window.
4. Expired/revoked/stale/incomplete authorization fails closed.
5. Optional remote inference is separately gated by egress policy.
6. Sensor capture requires explicit authorization and revocable leases.
7. Physical actuation requires independent safety interlocks.
8. Linux foundation operation remains possible when optional cognitive services are unavailable.
