# ADR-0072: Model sovereignty and artifact supply-chain governance

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS model governance architecture
- Scope: Model acquisition, provenance, licensing, integrity, promotion, and deprecation
- Related: ADR-0011, ADR-0020, ADR-0047, ADR-0068, ADR-0071
- Related work packages: Proposed backlog subject

## Context and problem statement

Model sovereignty requirements were previously combined with distributed node
architecture. This ADR isolates model artifact governance and provider
independence lifecycle decisions.

## Constraints

- Local-first operation must remain possible when remote providers are unavailable.
- Downloadable weights do not imply unrestricted redistribution rights.
- Architecture must not attempt to bypass legal/regulatory constraints.
- One authoritative model inventory must be preserved.

## Considered alternatives

1. Single-provider mandatory model architecture.
2. Artifact governance delegated entirely to external provider metadata.
3. Multiple competing local model registries.

## Decision

MarinaOS adopts governed model sovereignty with:

1. Authoritative model inventory and lineage metadata.
2. Cryptographic integrity verification at import/load/promotion boundaries.
3. License and redistribution-rights tracking per artifact.
4. Secure import/export controls with provenance evidence.
5. Explicit deprecation/replacement workflows for provider withdrawal.
6. Local availability and offline retention policy for approved artifacts.
7. Egress policy enforcement for optional remote inference.

## Required model classifications

Each artifact is classified as open-source, open-weight, proprietary, or unknown
license status with explicit allowed-use metadata.

## Rationale

Separating this domain provides explicit legal/security contracts and avoids
coupling model supply-chain controls to node-topology evolution.

## Ownership boundaries

- Talvik executes approved model artifacts.
- Guardian governs promotion, egress, and policy constraints.
- Orchestrator requests routes but does not own model inventory.

## Security implications

- Protects against malicious artifacts and provenance spoofing.
- Reduces unauthorized provider fallback and silent egress risk.
- Supports controlled emergency withdrawal/deprecation.

## Operational implications

Requires artifact store management, integrity tooling, and license policy
metadata maintenance.

## Data lifecycle implications

Provenance records, signatures, checksums, and license metadata are durable
compliance evidence and must be retained with lineage.

## Failure modes

- Unverified artifact loaded due to permissive fallback.
- Promotion without completed integrity/license checks.
- Provider withdrawal leaves no approved replacement path.

## Trade-offs

- Increased governance overhead for stronger independence and compliance posture.

## Migration strategy

1. Formalize canonical model inventory schema.
2. Introduce import verification and license-state tagging.
3. Add promotion/deprecation workflows with explicit authorization.
4. Add egress-gated optional remote routing with auditable route provenance.

## Testable acceptance criteria

1. Artifact load fails when integrity/provenance checks fail.
2. Unknown or prohibited license state blocks promotion.
3. Provider outage does not block approved local model operation.
4. Egress-denied policy prevents remote fallback and records denial.
5. Deprecation workflow preserves lineage and replacement history.

## Required evidence

Integrity-check fixtures, license-policy tests, promotion/deprecation audits,
and outage fallback tests.

## Related ADRs

Parent link: ADR-0068. Distributed-node counterpart: ADR-0073.

## Open questions

- Standard signature/trust-root format for model artifacts.
- Jurisdiction-specific policy overlays for export/retention.
