# MarinaOS roadmap and qualification matrix

Current product sequencing uses two linked but independently tracked streams.

- Stream A cannot be blocked by Stream B.
- Stream B must reuse Stream A governance/security boundaries.

## Stream A — Linux distribution foundation

| Milestone | Scope | Primary owner(s) | Current status |
| --- | --- | --- | --- |
| A0 | Repository and ADR/WP reconciliation | docs + architecture | In progress |
| A1 | Core package composition and ownership | WP-0089, ADR-0055 | Partial evidence |
| A2 | Ubuntu 24.04 amd64 image + installer pipeline | WP-0088, ADR-0054/0059 | Not qualified |
| A3 | Offline boot/login/diagnostics without Talvik | WP-0088, ADR-0053/0056 | Not qualified |
| A4 | Upgrade/recovery/state-retention qualification | WP-0089, ADR-0060 | Not qualified |
| A5 | Release provenance/signing/hardware truth policy | ADR-0052/0061 | Not qualified |

## Stream B — Optional cognitive architecture

| Milestone | Scope | Primary ADR references | Current status |
| --- | --- | --- | --- |
| B0 | Cognitive contracts + threat model | 0063, 0065, 0058 | Proposed |
| B1 | Persistent identity continuity contracts | 0063, 0064 | Proposed |
| B2 | Governed memory lifecycle | 0065 | Proposed |
| B3 | Bounded reflection/proactive assistance | 0066 | Proposed |
| B4 | Distributed node observation/control contracts | 0068 | Proposed |
| B5 | Governed self-improvement lifecycle | 0067 | Proposed |
| B6 | Ambient/voice/companion interfaces | 0069 | Proposed |
| B7 | Commercial deployment isolation | 0070 | Proposed |
| B8 | Robotics/smart-environment extensions | 0068, 0069 | Deferred |

## Qualification constraints

1. **No milestone is accepted from source presence alone.**
2. VM/container/hardware scopes must be labeled separately.
3. Optional intelligence qualification does not imply Linux foundation
   qualification.
4. Proposed ADRs remain proposed until explicit founder acceptance.

## Current gate summary

- M0-equivalent Stream A gates are still incomplete.
- Stream B remains architecture planning and risk modeling only.
- External OIP/DeliveryOS dependencies remain excluded.

See also:

- [Linux foundation reconciliation](reports/MARINAOS-LINUX-FOUNDATION-RECONCILIATION-2026-11-09.md)
- [Master ADR reconciliation 2026-12-20](reports/MARINAOS-MASTER-ADR-RECONCILIATION-2026-12-20.md)
- [Implementation evidence matrix](MARINAOS-IMPLEMENTATION-EVIDENCE-MATRIX.md)
