# MarinaOS unresolved architecture decisions register (Phase 2)

Status values: Open, In review, Deferred.

| Topic | Status | Current options | Blocking dependency |
| --- | --- | --- | --- |
| Guardian execution-contract signing/validation profile | Open | detached signed envelope vs service-issued lease token | ADR-0071 |
| Authorization replay defense persistence model | Open | nonce registry vs bounded idempotency keys | ADR-0057, ADR-0071 |
| Identity storage engine and writer fencing | Open | lease-fencing store vs consensus lock service | ADR-0063 |
| Identity key custody | Open | user-held keys vs managed keys with escrow policy | ADR-0064 |
| Personality continuity evaluation rubric | Open | rule-based continuity checks vs scored behavioral suite | ADR-0063, ADR-0066 |
| Memory storage/retrieval implementation | Open | relational+index hybrid vs unified store | ADR-0065 |
| Learning domain promotion thresholds | Open | per-domain fixed thresholds vs adaptive policy thresholds | ADR-0066, ADR-0067 |
| Independent evaluator role model | Open | single-operator dual-control vs multi-role approval | ADR-0067 |
| Model artifact signature trust roots | Open | repository-pinned roots vs deployment-managed roots | ADR-0072 |
| License policy taxonomy and enforcement detail | In review | strict deny-by-default vs conditional allow with legal review | ADR-0072 |
| Node coordination transport profile | Open | mTLS gRPC-style RPC vs signed message bus | ADR-0073 |
| Delegation lease duration defaults | Open | short fixed lease vs risk-tiered lease policy | ADR-0073 |
| Partition continuation policy per capability class | Open | read-only continue vs bounded mutate with lease | ADR-0073 |
| Native companion toolkit qualification | Deferred | GTK4/Wayland-first vs multi-toolkit strategy | ADR-0074 |
| Voice wake-word policy | Deferred | disabled by default vs opt-in local keyword model | ADR-0075 |
| Meeting consent model | Open | host-consent baseline vs participant-consent policy tiers | ADR-0076 |
| Workspace scope declaration model | Open | per-project static grants vs time-bound dynamic grants | ADR-0077 |
| Smart-environment protocol adoption | Deferred | MQTT-first vs Matter-first vs adapter mix | ADR-0077 |
| Robotics platform adapter strategy | Deferred | platform-neutral contract only vs vendor-specific first adapter | ADR-0077 |
| Laboratory network segmentation approach | Open | dedicated VLAN segmentation vs host-based isolation first | ADR-0078 |
| Commercial topology | Open | fully isolated per-tenant control plane vs federated management plane | ADR-0070 |
| Compliance ownership split | Open | product security owned baseline vs deployment-operator overlays | ADR-0070 |
