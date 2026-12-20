# MarinaOS consolidated architecture model (2026-12-20)

This document reconciles current Linux-foundation priorities with the expanded
Marina cognitive architecture vision. It is an architecture contract, not an
implementation claim.

## Layered logical model

1. **Human interfaces:** CLI, desktop companion, voice, ambient interfaces,
   future physical companion.
2. **Marina cognitive plane:** identity, personality, context, memory,
   reflection, curiosity, learning.
3. **Planning and orchestration:** goals, intent, planning, skills, delegation,
   task lifecycle.
4. **Intelligence execution:** model gateway, Talvik, optional external
   adapters, model evaluation and training integration.
5. **Governance (cross-cutting):** Guardian policy, authorization, approval,
   verification, audit, independent enforcement.
6. **Distributed control:** node agents, device adapters, scheduling, node
   state coordination.
7. **Operating environment:** Linux, systemd, packages, storage, network,
   hardware, recovery.

## System context diagram

```mermaid
flowchart LR
    Human[Human operators] --> Interfaces[CLI/Desktop/Voice/Ambient]
    Interfaces --> Marina[Marina logical intelligence]
    Marina --> Orchestration[Planning and orchestration]
    Orchestration --> Gateway[Model gateway]
    Gateway --> Talvik[Talvik runtime]
    Gateway --> Remote[Optional remote inference]
    Orchestration --> Capabilities[Capabilities and skills]
    Capabilities --> Linux[Linux operating environment]
    Guardian[Guardian governance] -.policy + authorization.-> Interfaces
    Guardian -.policy + authorization.-> Orchestration
    Guardian -.policy + authorization.-> Capabilities
    Guardian -.egress + model policy.-> Gateway
```

## Logical component architecture

```mermaid
flowchart TB
    subgraph L1[Layer 1 - Interfaces]
      CLI[CLI]
      Desktop[Desktop companion]
      Voice[Voice service]
      Ambient[Ambient interfaces]
      Physical[Future physical companion]
    end
    subgraph L2[Layer 2 - Cognitive plane]
      Identity[Identity store]
      Context[Context assembly]
      Memory[Memory system]
      Reflection[Reflection + curiosity]
      Personality[Personality + commitments]
    end
    subgraph L3[Layer 3 - Orchestration]
      Goals[Goals and tasks]
      Planner[Planner]
      Skills[Skill/capability registry]
      Coordinator[Execution coordinator]
    end
    subgraph L4[Layer 4 - Intelligence execution]
      Gateway[Model gateway]
      Talvik[Talvik runtime]
      Providers[Optional external providers]
      Training[Training/evaluation subsystem]
    end
    subgraph L6[Layer 6 - Distributed]
      NodeMgr[Node control]
      Agents[Node agents]
    end
    subgraph L7[Layer 7 - Operating environment]
      Linux[Linux + systemd + packages]
      HW[Hardware + devices]
      Recovery[Recovery paths]
    end
    Guardian[Layer 5 - Guardian]
    L1 --> L2 --> L3 --> L4
    L3 --> L6 --> L7
    L3 --> L7
    Guardian -.cross-cutting enforcement.-> L1
    Guardian -.cross-cutting enforcement.-> L2
    Guardian -.cross-cutting enforcement.-> L3
    Guardian -.cross-cutting enforcement.-> L4
    Guardian -.cross-cutting enforcement.-> L6
    Guardian -.cross-cutting enforcement.-> L7
```

## Deployment architecture

```mermaid
flowchart LR
    subgraph PrimaryHost[Primary MarinaOS host]
      IF[CLI/Desktop/Voice]
      Core[Marina cognitive + orchestration]
      Gov[Guardian policy + evidence]
      OS[Linux services]
      TalvikLocal[Talvik optional local runtime]
      IF --> Core --> Gov
      Core --> OS
      Core --> TalvikLocal
    end
    subgraph NodeA[Managed node A]
      AgentA[Node agent]
      OSA[Local OS]
    end
    subgraph NodeB[Managed node B]
      AgentB[Node agent]
      OSB[Local OS]
    end
    Core <--> AgentA
    Core <--> AgentB
    AgentA --> OSA
    AgentB --> OSB
    Core --> TalvikRemote[Optional remote inference]
```

## Trust boundaries

```mermaid
flowchart LR
    User[Authenticated user]
    Model[Model output\nuntrusted]
    Orchestrator[Orchestration]
    Executor[Capability executor]
    Guardian[Guardian policy]
    Linux[Linux privilege boundary]
    User --> Orchestrator
    Model --> Orchestrator
    Orchestrator --> Guardian
    Guardian --> Executor
    Executor --> Linux
    Model -.cannot grant privilege.-> Executor
```

## Intent execution lifecycle

```mermaid
stateDiagram-v2
    [*] --> Observed
    Observed --> Planned
    Planned --> Authorized
    Authorized --> AwaitingApproval
    AwaitingApproval --> Executing
    Authorized --> Executing
    Executing --> Verifying
    Verifying --> Completed
    Verifying --> RollbackRequired
    RollbackRequired --> RolledBack
    RollbackRequired --> Escalated
    Completed --> [*]
    RolledBack --> [*]
    Escalated --> [*]
```

## Cognitive learning lifecycle

```mermaid
stateDiagram-v2
    [*] --> Observe
    Observe --> Classify
    Classify --> Hypothesize
    Hypothesize --> Evaluate
    Evaluate --> Accepted
    Evaluate --> Rejected
    Accepted --> Integrate
    Integrate --> Monitor
    Monitor --> Observe
    Rejected --> Observe
```

## Governed self-improvement lifecycle

```mermaid
flowchart LR
    Detect[Detect limitation] --> Hypothesis[Form hypothesis]
    Hypothesis --> Proposal[Create improvement proposal]
    Proposal --> Candidate[Build immutable candidate]
    Candidate --> Eval[Evaluate vs baseline]
    Eval --> Review[Independent review]
    Review -->|Approved| Deploy[Staged deploy]
    Review -->|Rejected| Archive[Archive as rejected]
    Deploy --> Monitor[Monitor + verify]
    Monitor -->|Regressions| Rollback[Rollback]
```

## Model promotion lifecycle

```mermaid
flowchart LR
    Dataset[Registered dataset] --> Train[Training/fine-tuning run]
    Train --> Candidate[Candidate model/adapter]
    Candidate --> Eval[Evaluation + safety checks]
    Eval --> Governance[Promotion authorization]
    Governance -->|Approved| Registry[Promoted model registry]
    Governance -->|Rejected| Hold[Hold candidate]
    Registry --> Runtime[Talvik/model gateway availability]
```

## Identity backup and restore lifecycle

```mermaid
flowchart LR
    Active[Active identity state] --> Export[Signed+encrypted export]
    Export --> Backup[Backup storage]
    Backup --> Restore[Restore request]
    Restore --> Verify[Integrity + signature + schema checks]
    Verify --> Quarantine[Restore quarantine]
    Quarantine --> Reauth[Reauthorize capabilities]
    Reauth --> Resume[Resume active identity]
```

## Distributed node enrollment lifecycle

```mermaid
flowchart LR
    Discover[Node discovery] --> Register[Enrollment request]
    Register --> Attest[Identity + policy attestation]
    Attest --> Approve[Guardian approval]
    Approve --> Provision[Credential provisioning]
    Provision --> Active[Active managed node]
    Active --> Rotate[Credential rotation]
    Active --> Revoke[Revocation/retirement]
```

## Ambient sensing lifecycle

```mermaid
flowchart LR
    Request[Purpose-bound sensing request] --> Consent[User consent]
    Consent --> Session[Session start with visible indicator]
    Session --> Capture[Bounded capture]
    Capture --> Interpret[Interpretation]
    Interpret --> Retain[Retention policy]
    Session --> Stop[Manual stop/revoke]
    Stop --> Delete[Delete/minimize according to policy]
```

## Degraded operation and recovery lifecycle

```mermaid
flowchart LR
    Healthy[Healthy operation] --> Fault[Detect fault]
    Fault --> Diagnose[Diagnose]
    Diagnose --> Plan[Recovery plan]
    Plan --> Authorize[Authorize recovery action]
    Authorize --> Recover[Execute recovery]
    Recover --> Verify[Verify outcome]
    Verify -->|Success| Healthy
    Verify -->|Failure| Escalate[Escalate with evidence]
```
