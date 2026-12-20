# MarinaOS architecture traceability matrix (2026-12-20)

| Architectural requirement | Source/historical decision | Existing ADR | Proposed new/amended ADR | Existing component | Implementation status | Verification status | Dependencies | Open questions | Review priority |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Linux product boundary | 2026-11-09 reconciliation | 0050, 0052 | 0053 | packaging/image scripts | CONTRACT DEFINED | NOT TESTED (full M0) | WP-0088/0089 | Final naming migration timing | High |
| Ubuntu 24.04 amd64 baseline | Reconciliation + image docs | 0050 | 0054 | image manifest + builder | SOURCE PRESENT | VM QUALIFIED: no | WP-0088 | Expansion architecture support plan | High |
| Layered package ownership | Package conflict findings | 0046, 0052 | 0055 | package scripts | SOURCE PRESENT | TESTED (rootless dpkg), VM: no | WP-0089 | Migration/replace policy | High |
| Boot/degraded operation split | readiness findings | 0043, 0050 | 0056 | systemd units/readiness scripts | CONTRACT DEFINED | NOT TESTED for full M0 | WP-0088 | Readiness API format | High |
| Authenticated local IPC | governance model | 0041, 0042 | 0057 | marinaos-core read-only slice | SOURCE PRESENT | TESTED (unit), distro: no | WP-0104 | Cross-node transport | High |
| Linux privilege architecture | security principles | 0006, 0042 | 0058 | policy/evidence/coordinator crates | SOURCE PRESENT | TESTED (crate scope) | WP-0071 | Policy distribution ownership | High |
| Installer/image pipeline | image implementation report | 0050, 0052 | 0059 | build scripts/tests | SOURCE PRESENT | VM boot gate partial | WP-0088 | ISO strategy timing | High |
| Upgrade/migration/rollback | update ADR scope | 0051 | 0060 | package lifecycle scripts | CONTRACT DEFINED | NOT TESTED end-to-end | WP-0089 | RTO/RPO targets | High |
| Truthful claim policy | qualification reporting | 0052 | 0061 | reports/matrices | CONTRACT DEFINED | N/A docs | release process | Hardware matrix breadth | Medium |
| Deferred AI boundary | scope directives | 0038, 0053 | 0062 | roadmap/docs | CONTRACT DEFINED | N/A docs | M0 completion | Trigger to activate AI phases | High |
| Persistent Marina identity | expanded product vision | 0036, 0044 | 0063 | none authoritative yet | PROPOSED | DEFERRED | post-M0 | storage + writer fencing | High |
| Identity continuity/restore | expanded product vision | none | 0064 | none | PROPOSED | DEFERRED | 0063 | key custody | High |
| Memory lifecycle governance | expanded product vision | 0044 | 0065 | context/memory docs only | PROPOSED | DEFERRED | 0063 | storage/retrieval stack | High |
| Reflection/curiosity/learning | expanded product vision | 0045 | 0066 | none | PROPOSED | DEFERRED | 0065 | adaptation metrics | Medium |
| Governed self-improvement | expanded product vision | 0051 | 0067 | none | PROPOSED | DEFERRED | 0066 | approval authority model | Medium |
| Model sovereignty + nodes | expanded product vision | 0011, 0047 | 0068 | Talvik foundations | CONTRACT DEFINED (partial) | TESTED (local runtime only) | post-M0 | transport + revocation details | Medium |
| Ambient/voice/companions | companion drafts C001–C012 | none canonical | 0069 | none | PROPOSED | DEFERRED | post-M0 | toolkit/hardware selection | Medium |
| Commercial identity isolation | expanded product vision | none | 0070 | none | PROPOSED | DEFERRED | 0063, 0065 | tenant topology | Medium |

