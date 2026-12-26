# MarinaOS architecture traceability matrix (Phase 2, 2026-12-20)

Source for founder requirements in this matrix: **Phase 2 assignment prompt, 2026-12-20**.

| Requirement | Source | Related ADR(s) | Architecture owner | Approval status | Implementation status | Verification status | Dependencies | Evidence references | Open decisions |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Persistent identity | Founder Phase 2 | 0063, 0064 | Cognitive architecture | Proposed | Designed | Not tested | Guardian, memory governance | Identity spec | Storage and key custody |
| Personality evolution | Founder Phase 2 | 0063, 0066 | Cognitive architecture | Proposed | Designed | Not tested | Identity continuity | Identity spec, cognitive overview | Continuity metrics |
| Memory governance | Founder Phase 2 | 0065 | Cognitive architecture | Proposed | Contract defined | Not tested | Identity, policy | Cognitive overview | Storage/retrieval stack |
| Reflection | Founder Phase 2 | 0066 | Cognitive architecture | Proposed | Designed | Not tested | Memory governance | Cognitive overview | Utility thresholds |
| Curiosity | Founder Phase 2 | 0066 | Cognitive architecture | Proposed | Designed | Not tested | Guardian budgets | Cognitive overview | Scheduling defaults |
| Proactive assistance | Founder Phase 2 | 0045, 0066 | Cognitive architecture | Proposed | Designed | Not tested | Notification policy | Cognitive overview | Suppression defaults |
| Continuous learning domains | Founder Phase 2 | 0065, 0066 | Cognitive architecture | Proposed | Contract defined | Not tested | Improvement governance | Cognitive overview | Domain-specific evaluation policy |
| Self-improvement | Founder Phase 2 | 0067 | Governance architecture | Proposed | Designed | Not tested | Independent evaluation | ADR-0067 | Approver role model |
| Software self-updating | Founder Phase 2 | 0051, 0060, 0067 | Platform architecture | Proposed | Contract defined | Not tested | Package/update flow | ADR-0051/0060/0067 | Signed update process |
| Self-healing | Founder Phase 2 | 0043, 0056 | Sentinel/recovery architecture | Proposed | Contract defined | Not tested | systemd boundaries | ADR-0043/0056 | Automated mutate recovery bounds |
| Training governance | Founder Phase 2 | 0020 | Model lifecycle architecture | Proposed | Contract defined | Not tested | API/authz | ADR-0020 | Training backend qualification |
| Inference routing | Founder Phase 2 | 0011, 0015, 0025 | Runtime architecture | Accepted/Amended | Source present | Integration tested (partial) | Model inventory, policy | ADR-0011/0015/0025 | Full quality/cost governance evidence |
| Talvik hardware adaptation | Talvik product requirement | 0007, 0029 | Talvik runtime | Established product requirement | Partial source implementation | Offline fixtures; target evidence open | Native backend, host probes, admission | WP-RUNTIME-003 and CAP-053–057 | Profile invalidation, runtime optimization and native qualification |
| Model sovereignty | Founder Phase 2 | 0068, 0072 | Model governance | Proposed | Designed | Not tested | Licensing/provenance controls | Sovereignty spec, ADR-0072 | Signature trust roots |
| Distributed nodes | Founder Phase 2 | 0068, 0073 | Distributed architecture | Proposed | Designed | Not tested | Guardian leases | ADR-0073 | Transport and lease profile |
| Specialist agents | Founder Phase 2 | 0040, 0073 | Orchestration architecture | Proposed | Designed | Not tested | Node identity/delegation | ADR-0040/0073 | Role catalog and supervision policy |
| Guardian independence | Founder Phase 2 | 0071, 0058, 0057 | Security architecture | Proposed | Contract defined | Not tested | Executor integration | ADR-0071, ADR-0057/0058 | Execution-contract signing |
| Sentinel responsibility | Founder Phase 2 | 0043, 0056 | Recovery architecture | Proposed | Contract defined | Not tested | Telemetry and verification | ADR-0043/0056 | Diagnostic model-assist bounds |
| Native companion | Founder Phase 2 | 0069, 0074 | Interface architecture | Proposed | Designed | Not tested | User-service lifecycle | ADR-0074 | Toolkit qualification |
| Voice subsystem | Founder Phase 2 | 0069, 0075 | Interface architecture | Proposed | Designed | Not tested | Observation-session controls | ADR-0075 | Wake-word policy |
| Ambient sensing | Founder Phase 2 | 0069, 0076 | Ambient architecture | Proposed | Designed | Not tested | Guardian sensing leases | ADR-0076 | Multi-party consent policy |
| Intelligent laboratory | Founder Phase 2 | 0078 | Deployment architecture | Proposed | Designed | Not tested | Stream A baseline | ADR-0078 | Delivered hardware matrix |
| Intelligent workspace | Founder Phase 2 | 0077 | Integrations architecture | Proposed | Designed | Not tested | Authorization scopes | ADR-0077 | Context boundary policy |
| Meeting companion | Founder Phase 2 | 0076 | Ambient architecture | Proposed | Designed | Not tested | Observation sessions | ADR-0076 | Consent/retention policy |
| Avery compatibility | Founder Phase 2 | 0070, 0069 | Product architecture | Proposed | Designed | Not tested | Versioned interfaces | Product architecture docs | Compatibility test harness |
| Physical companion | Founder Phase 2 | 0069, 0074 | Interface architecture | Deferred/Proposed | Not started | Not tested | Funding/hardware selection | ADR-0069/0074 | Hardware platform decision |
| Smart home integration | Founder Phase 2 | 0077 | Integrations architecture | Deferred/Proposed | Not started | Not tested | Device trust/contracts | ADR-0077 | Protocol selection |
| Robotics integration | Founder Phase 2 | 0077 | Integrations architecture | Deferred/Proposed | Not started | Not tested | Safety interlocks | ADR-0077 | Platform SDK selection |
| Commercial isolation | Founder Phase 2 | 0070 | Commercial architecture | Proposed | Designed | Not tested | Identity and memory domains | ADR-0070 | Deployment topology |
