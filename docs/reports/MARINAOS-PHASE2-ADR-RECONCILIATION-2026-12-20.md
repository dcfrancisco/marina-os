# MarinaOS Phase 2 ADR reconciliation and architecture hardening report

Date: 2026-12-20  
Repository: `dcfrancisco/marina-os`  
Execution mode: documentation only

## Executive assessment

Phase 1 gaps are **substantially reduced**: Guardian independence, execution
authorization contracts, diagram authority flows, learning/evolution boundaries,
status taxonomy separation, and traceability coverage were materially expanded.

Remaining gaps are implementation-evidence gaps (expected): all new/revised
Phase 2 decisions remain **Proposed** pending founder review.

## ADR inventory summary

- **Reviewed:** core ADR set with focus on 0003, 0006, 0009, 0011, 0015, 0020,
  0021, 0025, 0027, 0036-0047, 0051, 0056-0061, 0063-0070.
- **Amended:** ADR-0043, 0057, 0061, 0065, 0066, 0067, 0068, 0069, 0020 (terminology clarification).
- **Added (Proposed):** ADR-0071 through ADR-0078.
- **Accepted ADRs preserved:** no accepted ADR status was silently changed.
- **Withdrawn ADRs preserved:** ADR-0048 and ADR-0049 remain withdrawn.

## Review-finding resolution map

| Finding area | Resolution | Related files | Related ADRs | Remaining limitation | Review status |
| --- | --- | --- | --- | --- | --- |
| Guardian independence and executor validation | Added explicit independent authority and fail-closed rules | `docs/adr/0071-*.md`, `docs/adr/0057-*.md` | 0071, 0057, 0058 | Implementation pending | Addressed (proposed) |
| Diagram authorization clarity | Rewrote consolidated architecture with explicit proposal→policy→contract→executor path and flow semantics | `docs/MARINAOS-CONSOLIDATED-ARCHITECTURE.md` | 0071, 0068, 0069 | Diagram rendering tool unavailable in repo | Addressed (syntax checked by inspection) |
| Learning domain differentiation | Added 14-domain learning split and governance requirements | `docs/MARINAOS-COGNITIVE-ARCHITECTURE-OVERVIEW.md`, `docs/adr/0065-*.md`, `docs/adr/0066-*.md` | 0065, 0066 | Domain metrics unresolved | Addressed (proposed) |
| Personality and reflective identity | Expanded identity continuity/personality boundaries and rollback continuity requirements | `docs/MARINAOS-IDENTITY-CONTINUITY-SPEC.md`, `docs/adr/0063-*.md` | 0063, 0064, 0066 | Behavioral continuity metrics unresolved | Addressed (proposed) |
| Curiosity/reflection/initiative lifecycle | Added explicit lifecycle and budget/scope/suppression controls | `docs/adr/0066-*.md`, `docs/MARINAOS-COGNITIVE-ARCHITECTURE-OVERVIEW.md` | 0066 | Scheduler design deferred | Addressed (proposed) |
| Governed self-evolution hardening | Expanded candidate lifecycle, independent evaluation and anti-manipulation requirements | `docs/adr/0067-*.md` | 0067 | Role model unresolved | Addressed (proposed) |
| Software update governance separation | Tightened update/migration/rollback references and matrix statuses | `docs/adr/0051-*.md`, `docs/adr/0060-*.md`, `docs/MARINAOS-ROADMAP-AND-QUALIFICATION.md` | 0051, 0060, 0067 | Update tooling evidence pending | Addressed (proposed) |
| Intelligent self-healing boundaries | Expanded detection set and recovery lifecycle | `docs/adr/0043-*.md`, `docs/MARINAOS-CONSOLIDATED-ARCHITECTURE.md` | 0043, 0056 | Full implementation not present | Addressed (proposed) |
| Model sovereignty vs distributed nodes | Kept ADR-0068 as parent and split detailed decisions | `docs/adr/0068-*.md`, `docs/adr/0072-*.md`, `docs/adr/0073-*.md` | 0068, 0072, 0073 | Successors not accepted yet | Addressed (proposed) |
| Native companion/voice/ambient split | Kept ADR-0069 parent and split into dedicated ADRs | `docs/adr/0069-*.md`, `docs/adr/0074-*.md`, `docs/adr/0075-*.md`, `docs/adr/0076-*.md` | 0069, 0074, 0075, 0076 | Platform/toolkit qualification pending | Addressed (proposed) |
| Workspace/meeting/smart environment/robotics | Added scoped architecture boundaries and safety controls | `docs/adr/0076-*.md`, `docs/adr/0077-*.md` | 0076, 0077 | Protocol/platform selection deferred | Addressed (proposed/deferred) |
| Lab deployment architecture | Added dedicated candidate lab deployment ADR and diagram | `docs/adr/0078-*.md`, `docs/MARINAOS-CONSOLIDATED-ARCHITECTURE.md` | 0078 | Hardware delivery/qualification unknown | Addressed (proposed) |
| Qualification roadmap restoration | Rebuilt matrix with explicit acceptance/evidence requirements and stream milestones | `docs/MARINAOS-ROADMAP-AND-QUALIFICATION.md` | 0052, 0061 | Historical commit reference unavailable locally | Partially addressed |
| Status taxonomy separation | Enforced ADR vs implementation vs verification vs release separation | `docs/adr/0061-*.md`, `docs/MARINAOS-IMPLEMENTATION-EVIDENCE-MATRIX.md` | 0061 | Full repo-wide status normalization pending | Addressed (proposed) |
| IPC and authorization contract hardening | Added peer-credential trust rules, payload bounds, deadlines, cancellation, replay considerations | `docs/adr/0057-*.md` | 0057, 0071 | Cross-node profile unresolved | Addressed (proposed) |
| Threat coverage expansion | Replaced compact table with expanded threat catalog and control model | `docs/MARINAOS-THREAT-MODEL.md` | 0058, 0065, 0067, 0070, 0071 | Many controls not implemented yet | Addressed (proposed) |
| Historical documentation reconciliation | Updated AGENTS/README/architecture and migration clarifications | `AGENTS.md`, `README.md`, `ARCHITECTURE.md`, `docs/MARINAOS-MIGRATION-PLAN.md` | 0036, 0037, 0062 | Legacy wording still present in historical records by design | Addressed |

## Architecture completeness summary

| Coverage state | Notes |
| --- | --- |
| Covered | Guardian independence, authorization flows, traceability rows, status taxonomy separation, model sovereignty split, distributed-node split, threat expansion |
| Partially covered | Qualification restoration where historical commit content could not be re-read locally |
| Deferred with explicit decision | Smart environments, robotics, physical companion platform selection |
| Unresolved | Key custody, transport profile, consent policy variants, continuity scoring |

## Security review summary

- **Model authority:** model outputs remain untrusted data; no direct command authority.
- **Guardian independence:** codified in ADR-0071 with executor-side revalidation.
- **Executor validation:** required in local and distributed contracts (ADR-0057, ADR-0073).
- **Data egress:** explicit policy gate in consolidated architecture and ADR-0072.
- **Ambient sensing:** lease/consent/indicator/revocation model in ADR-0076.
- **Physical safety:** smart-environment/robotics boundaries require independent interlocks (ADR-0077).

## Remaining decisions requiring founder approval

1. Acceptance disposition for ADR-0071 through ADR-0078.
2. Guardian execution-contract cryptographic profile.
3. Identity key custody model.
4. Distributed transport and lease policy defaults.
5. Consent policy model for meetings and multi-party ambient sessions.
6. Smart environment and robotics protocol/platform sequencing.

## Files changed (Phase 2 pass)

- `AGENTS.md`
- `README.md`
- `ARCHITECTURE.md`
- `ROADMAP.md`
- `docs/adr/README.md`
- `docs/adr/0020-marina-model-training-fine-tuning-and-lifecycle-management.md`
- `docs/adr/0043-independent-supervision-and-recovery.md`
- `docs/adr/0057-os-service-ipc-and-capability-interfaces.md`
- `docs/adr/0061-hardware-qualification-and-truthful-claims.md`
- `docs/adr/0065-memory-and-knowledge-lifecycle-governance.md`
- `docs/adr/0066-reflection-curiosity-learning-and-proactive-intelligence.md`
- `docs/adr/0067-governed-self-improvement-and-software-self-updating.md`
- `docs/adr/0068-model-sovereignty-and-distributed-node-architecture.md`
- `docs/adr/0069-ambient-voice-desktop-and-physical-companion-interfaces.md`
- `docs/adr/0071-guardian-independent-authorization-and-execution-enforcement.md`
- `docs/adr/0072-model-sovereignty-and-artifact-supply-chain-governance.md`
- `docs/adr/0073-distributed-node-identity-delegation-and-execution-governance.md`
- `docs/adr/0074-native-companion-architecture-and-state-machine.md`
- `docs/adr/0075-voice-interaction-subsystem-architecture.md`
- `docs/adr/0076-ambient-observation-sessions-and-meeting-companion.md`
- `docs/adr/0077-workspace-smart-environment-and-robotics-boundaries.md`
- `docs/adr/0078-intelligent-laboratory-deployment-architecture.md`
- `docs/MARINAOS-ARCHITECTURE-GLOSSARY.md`
- `docs/MARINAOS-ARCHITECTURE-TRACEABILITY-MATRIX.md`
- `docs/MARINAOS-COGNITIVE-ARCHITECTURE-OVERVIEW.md`
- `docs/MARINAOS-CONSOLIDATED-ARCHITECTURE.md`
- `docs/MARINAOS-IDENTITY-CONTINUITY-SPEC.md`
- `docs/MARINAOS-IMPLEMENTATION-EVIDENCE-MATRIX.md`
- `docs/MARINAOS-MIGRATION-PLAN.md`
- `docs/MARINAOS-MODEL-SOVEREIGNTY-SUPPLY-CHAIN.md`
- `docs/MARINAOS-ROADMAP-AND-QUALIFICATION.md`
- `docs/MARINAOS-THREAT-MODEL.md`
- `docs/MARINAOS-UNRESOLVED-ARCHITECTURE-DECISIONS.md`

## Verification run and limitations

### Commands run

- `git status --short`
- `find docs/adr -maxdepth 1 -type f -name '[0-9][0-9][0-9][0-9]-*.md'`
- ADR/index/reference consistency checks via local Python scripts
- `git diff --name-only`

### Results

- Documentation-only edits in this pass.
- No production source (`crates/`, `runtime/`, `console/`) changes.
- ADR identifiers remain unique and indexed after additions.

### Limitations

- Referenced historical commit `78a33bf57898aa3a353da294d205a65d5f19a2f9` is not present locally.
- No Mermaid renderer was available in-repo; diagram syntax was validated by static review.

## Recommended implementation sequence (not authorized)

1. Accept/reject Phase 2 ADR set (0071-0078) and amended ADRs.
2. Implement Guardian execution-contract validator path for local IPC.
3. Implement read-only distributed node enrollment prototype with lease expiry.
4. Add observation-session core with explicit lease/revocation semantics.
5. Build Stream A qualification evidence to close Linux release gates independently of Stream B.
