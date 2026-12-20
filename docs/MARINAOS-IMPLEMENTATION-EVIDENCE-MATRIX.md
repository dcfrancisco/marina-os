# MarinaOS implementation evidence matrix (Phase 2, 2026-12-20)

Status dimensions follow ADR-0061 and are intentionally independent:

- **ADR status:** Proposed / Accepted / Rejected / Withdrawn / Superseded
- **Implementation status:** Not started / Designed / Contract defined / Source present / Built / Implemented / Deferred
- **Verification status:** Not tested / Unit tested / Integration tested / Container tested / VM qualified / Hardware qualified / Failed / Blocked
- **Release status:** Unreleased / Experimental / Release candidate / Released / Deprecated / Retired

| Area | ADR(s) | ADR status | Implementation status | Verification status | Release status | Evidence notes |
| --- | --- | --- | --- | --- | --- | --- |
| Linux foundation product boundary | 0053, 0056 | Proposed | Contract defined | Not tested (full gate) | Unreleased | Architecture/documentation only |
| Ubuntu 24.04 image and installer pipeline | 0054, 0059 | Proposed | Source present | Container tested / VM partial | Experimental | Full install/boot/recovery gate incomplete |
| Package ownership and update governance | 0055, 0051, 0060 | Proposed | Source present | Integration tested (partial) | Experimental | Interrupted update and rollback gate incomplete |
| Local IPC read-only diagnostics boundary | 0057 | Proposed | Source present | Unit tested (reported) | Experimental | Privileged mutation remains out of scope |
| Linux privilege enforcement model | 0058, 0071 | Proposed | Contract defined | Not tested end-to-end | Unreleased | Executor-side independent checks not fully evidenced |
| Talvik optional runtime | 0011, 0015, 0025, 0046 | Accepted/Proposed mix | Implemented | Integration tested (partial by platform) | Experimental | Optional to Stream A baseline |
| Persistent identity continuity | 0063, 0064 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Memory and learning governance | 0065, 0066 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Governed self-improvement | 0067 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Model sovereignty supply chain | 0068, 0072 | Proposed | Designed | Not tested | Unreleased | Split ADRs introduced in Phase 2 |
| Distributed node governance | 0068, 0073 | Proposed | Designed | Not tested | Unreleased | Split ADRs introduced in Phase 2 |
| Native companion interfaces | 0069, 0074 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Voice subsystem | 0069, 0075 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Ambient observation/meeting companion | 0069, 0076 | Proposed | Designed | Not tested | Unreleased | Contracts only |
| Workspace/smart environment/robotics | 0077 | Proposed | Designed/Deferred mix | Not tested | Unreleased | Future integration boundary |
| Intelligent laboratory deployment | 0078 | Proposed | Designed | Not tested | Unreleased | Candidate architecture only |
| Commercial isolation | 0070 | Proposed | Designed | Not tested | Unreleased | Domain isolation contracts only |
| Threat model baseline | 0058, 0065, 0067, 0070, 0071 | Proposed | Contract defined | Not tested (comprehensive) | Unreleased | Threat table expanded; implementation varies by row |
