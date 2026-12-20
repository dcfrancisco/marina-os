# MarinaOS threat model (consolidated, proposed)

This model is an architecture baseline and does not imply implementation
completion of controls.

| Asset | Threat | Attack surface | Preventive control | Detective control | Recovery control | Residual risk | Related ADRs |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Linux host authority | Privilege escalation | IPC/capability executors | Least privilege, independent authz checks | Audit/evidence correlation | Manual/automatic bounded recovery | Misconfiguration drift | 0042, 0057, 0058 |
| Policy authority | Prompt injection into execution | Planner/model outputs | Model output untrusted; typed capability contracts | Policy decision logs | Reject/rollback unauthorized ops | Social engineering | 0042, 0067 |
| Memory integrity | Memory poisoning/stale retrieval | Memory store/retrieval pipeline | Provenance/confidence/validity metadata | Retrieval trace + contradiction checks | Correction/supersession/deletion | Latent poisoned summaries | 0065 |
| Identity continuity | Identity theft/fork | Backup/export/import flows | Signed+encrypted exports, single writer, fencing | Identity lineage logs | Quarantine restore + rebinding | Key compromise | 0063, 0064 |
| Model supply chain | Malicious model artifacts | Import/pull registry path | Integrity verification + source policy | Artifact provenance logs | Withdrawal/replacement procedures | Unknown model vulnerabilities | 0068 |
| Credentials | Credential leakage/replay | Local sockets, node channels | Credential scoping + rotation + replay protection | Auth failure telemetry | Revocation and re-issue | Endpoint compromise | 0057, 0068 |
| Node coordination | Compromised node agent | Node enrollment transport | Mutual auth + bounded delegation | Node health/anomaly telemetry | Node revocation/quarantine | Insider misuse | 0068 |
| Ambient interfaces | Unauthorized sensing | Audio/video/screen capture | Consent/session lease/visible indicators | Session audit trails | Immediate revoke/stop/delete | User misconfiguration | 0069 |
| Physical operations | Unsafe actuation | Future robotics/device adapters | Independent safety interlocks + policy gates | Safety event logs | Emergency stop + escalation | Mechanical/environmental risk | 0068, 0069 |
| Commercial isolation | Cross-customer leakage | Shared infra/control plane | Identity/memory/credential domain separation | Tenant-bound audit partitioning | Tenant-level incident containment | Human operator error | 0070 |

## Verification expectations

Each release/milestone must identify which controls are **implemented** versus
**proposed** and attach evidence references in the implementation matrix.

