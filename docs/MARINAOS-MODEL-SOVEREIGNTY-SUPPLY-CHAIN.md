# MarinaOS model sovereignty and supply-chain specification (proposed, Phase 2)

## Objectives

- Preserve local-first operation under provider outages.
- Govern model artifacts with provenance, integrity, and license controls.
- Maintain provider-neutral routing without mandatory commercial dependency.

## Domain boundary

This specification covers model sovereignty and artifact governance only.
Distributed node delegation is specified separately (ADR-0073).

## Core requirements

1. One authoritative model inventory and lineage history.
2. Provenance metadata (source, version, acquisition path, signer, checksum).
3. Integrity verification before import/load/promotion.
4. License and redistribution-rights tracking.
5. Artifact classification: open-source, open-weight, proprietary, unknown.
6. Secure import/export flows with policy controls.
7. Local retention policy for approved offline artifacts.
8. Provider-withdrawal and model-deprecation workflow.
9. Egress policy gate for optional remote inference.

## Governance constraints

- Downloadable weights do not imply unrestricted redistribution rights.
- No architecture mechanism may be designed to circumvent legal/regulatory controls.
- Promotion requires independent authorization and evaluation evidence.

## Security considerations

- malicious artifact ingestion,
- poisoned evaluation/training data,
- unsafe serialization/import formats,
- compromised dependency chain,
- silent remote fallback under local failure.

## Lifecycle

Acquire → Verify provenance/integrity/license → Register lineage →
Evaluate compatibility/safety → Authorize promotion → Deploy →
Monitor/deprecate/replace.

## Dependencies and related ADRs

- ADR-0068 (parent architecture record),
- ADR-0072 (detailed decision record),
- ADR-0011, ADR-0047, ADR-0071.
