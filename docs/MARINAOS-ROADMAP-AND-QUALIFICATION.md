# MarinaOS roadmap and qualification matrix (Phase 2, proposed)

This roadmap preserves the dual-stream architecture:

- **Stream A:** Linux distribution foundation (release-gating stream).
- **Stream B:** optional cognitive architecture and governed intelligence.

Stream B must not block Stream A release qualification.

## Qualification evidence requirements (all streams)

Each milestone acceptance record must include:

1. qualifying commit SHA,
2. exact acceptance criteria,
3. exact validation commands,
4. test results and exit status,
5. evidence references and log artifact paths,
6. artifact checksums/signatures where applicable,
7. hardware/firmware scope tested,
8. known limitations and unresolved risks,
9. explicit milestone acceptance decision,
10. annotated milestone tag reference (without moving/reusing historical tags),
11. release artifact verification evidence,
12. installation and recovery documentation references.

## Stream A — Linux distribution foundation

| Milestone | Scope | Status | Qualification gate summary |
| --- | --- | --- | --- |
| A0 | Reconciled architecture and migration baseline | In progress | ADR/docs complete; implementation unchanged |
| A1 | Package ownership and service composition | In progress | Conflict, upgrade, and ownership tests required |
| A2 | Ubuntu 24.04 amd64 image + installer | Not qualified | Boot/install/recovery evidence in VM required |
| A3 | Offline boot/login/diagnostics without Talvik | Not qualified | Must prove Linux utility with Talvik absent |
| A4 | Upgrade/state migration/rollback/recovery | Not qualified | Interrupted update and rollback drills required |
| A5 | Release governance and truthful claims | Not qualified | Signing/provenance/hardware claim discipline required |

### Historical M0 acceptance crosswalk

The roadmap at `78a33bf57898aa3a353da294d205a65d5f19a2f9` is available
locally. The original M0 criteria below remain required in a single acceptance
record. The A0–A5 milestones supply evidence for that decision. M0 remains
unaccepted.

| Historical criterion | Stream A evidence owner | Outstanding evidence |
| --- | --- | --- |
| Correct staging and preserve Debian history while migrating to Ubuntu 24.04 amd64 | A0, A2 · WP-0088 | Recorded staging fixtures pass; qualify assembly of the corrected release image. |
| Single package and boot-unit ownership, package migration and retained state | A1, A4 · WP-0089 | Retain container and ownership results; verify migration and service composition on the installed system. |
| Pinned image inputs, build and package provenance, final artifact hashes | A2, A5 · WP-0088 and ADR-0052 | Record these for the final image and installer. |
| Firmware-specific offline disposable-VM installation and boot, authenticated administration, ordinary login and diagnostics with Talvik absent | A2, A3 · WP-0088, ADR-0050/0052 | The first image reached authenticated login and failed systemd readiness. Qualify installation separately from booting a prebuilt disk, then complete the offline lifecycle. |
| Service recovery, interrupted-update recovery, reboot and state retention with OS principal authorization | A3, A4 · WP-0088/0089, ADR-0042/0043/0051 | Run the service restart and update recovery drills, verify authorization and retained state across reboot. |
| Verified release artifacts, signing, checksums, supported hardware and firmware, installation and recovery instructions, and recorded limitations | A5 · ADR-0052 | Tie evidence to the qualifying commit and artifact identities before acceptance and an annotated milestone tag. |

## Stream B — optional cognitive architecture milestones (proposed)

| Milestone | Scope | Status |
| --- | --- | --- |
| B0 | Local inference integration (optional) | Proposed |
| B1 | Read-only lab assistant | Proposed |
| B2 | Voice interaction subsystem | Proposed |
| B3 | Proactive cognition (bounded curiosity/reflection) | Proposed |
| B4 | Governed distributed actions and node delegation | Proposed |
| B5 | Intelligent self-healing (Sentinel-guided) | Proposed |
| B6 | Training and evaluation governance | Proposed |
| B7 | Continuous learning domains and promotion controls | Proposed |
| B8 | Software self-improvement lifecycle | Proposed |
| B9 | Ambient workspace assistant | Proposed |
| B10 | Smart environments and home integrations | Deferred/Proposed |
| B11 | Commercial isolation boundaries | Proposed |
| B12 | Future robotics integration | Deferred/Proposed |

## Stream A qualification checklist template

Every Stream A milestone report must include:

- **Commit:** exact SHA.
- **Criteria:** measurable pass conditions.
- **Commands:** exact commands used.
- **Results:** pass/fail with logs and artifact checksums.
- **Platforms:** VM/container/hardware matrix.
- **Limitations:** explicit known gaps.
- **Decision:** accepted/rejected/deferred with approver identity.

## Stream B qualification checklist template

Every Stream B milestone report must include:

- **Capability boundary:** what is in/out of scope.
- **Governance boundary:** which authorizations are required.
- **Safety/privacy tests:** negative-path evidence.
- **Fallback behavior:** degraded operation when optional services are unavailable.
- **Decision:** proposed/accepted/deferred with evidence links.

## Tagging and historical preservation rules

1. Existing milestone tags are immutable and must not be moved or reused.
2. Historical milestone meanings remain valid and documented.
3. New tags must reference explicit qualification reports and checksums.
