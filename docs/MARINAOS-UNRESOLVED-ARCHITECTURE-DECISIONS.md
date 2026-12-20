# MarinaOS unresolved architecture decisions register

Status values: Open, In review, Deferred.

| Topic | Status | Current options | Blocking dependency |
| --- | --- | --- | --- |
| Identity storage technology | Open | SQL/event-store/document-store hybrid | ADR-0063 acceptance |
| Identity event-log format | Open | append-only journal vs structured event bus | ADR-0063/0064 |
| Identity signing/encryption key ownership | Open | user-held keys vs service-managed keys | ADR-0064 |
| Backup RPO/RTO targets | Open | daily/weekly with restore drills | ADR-0060/0064 |
| Memory storage/retrieval stack | Open | relational + vector index vs unified store | ADR-0065 |
| Single-writer failover protocol | Open | lease-based fencing vs consensus lock service | ADR-0063 |
| Distributed node transport | Open | mTLS gRPC vs message bus with signed envelopes | ADR-0068 |
| Credential lifecycle and rotation model | Open | short-lived certs vs signed tokens | ADR-0058/0068 |
| Personality adaptation evaluation metrics | Open | human review + policy tests + outcome scoring | ADR-0066 |
| Learning acceptance criteria | Open | confidence/benefit thresholds + rollback | ADR-0066/0067 |
| Improvement deployment authority | Open | user-only vs delegated governance roles | ADR-0067 |
| Automated recovery boundaries | Open | read-only auto recovery vs bounded mutate recovery | ADR-0056/0060 |
| Local model registry format ownership | In review | Talvik-only authority vs mirrored read cache | ADR-0011/0068 |
| Routing policy expression language | Open | static policy files vs signed policy bundles | ADR-0011/0068 |
| Training backend selection | Deferred | CPU-first LoRA path vs external trainers | ADR-0020 |
| Voice processing technologies | Deferred | local STT/TTS adapters first | ADR-0069 |
| Camera/presence sensing controls | Deferred | explicit session lease model | ADR-0069 |
| Native desktop toolkit qualification | Deferred | GTK4/Wayland-first vs multi-toolkit | ADR-0069 |
| Physical companion hardware | Deferred | off-the-shelf dev board vs custom device | ADR-0069 |
| Smart-home protocol commitments | Deferred | MQTT/Matter candidates | ADR-0068/0069 |
| Robotics platform integration | Deferred | Toyota platform TBD, safety gateway mandatory | ADR-0068/0069 |
| Commercial deployment topology | Open | per-customer isolated control plane vs federated | ADR-0070 |
| Customer retention policy defaults | Open | strict minimization vs configurable retention classes | ADR-0065/0070 |
| Regulatory compliance ownership | Open | product security office vs per-deployment operators | ADR-0070 |

