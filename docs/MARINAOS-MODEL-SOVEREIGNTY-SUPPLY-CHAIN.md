# MarinaOS model sovereignty and supply chain specification (proposed)

## Objectives

- Keep MarinaOS useful when providers or connectivity fail.
- Maintain lawful, integrity-verified model lifecycle controls.
- Avoid mandatory dependency on one provider, model family, or accelerator.

## Requirements

1. Model provenance metadata (source, version, license, checksums).
2. Cryptographic integrity verification before load.
3. Explicit license and redistribution-rights tracking.
4. Local artifact retention policy for offline use.
5. Provider-neutral model gateway contracts.
6. Documented replacement/withdrawal procedures.
7. Egress policy controls for optional remote inference.

## Threats in scope

- Malicious model artifacts.
- Poisoned training/evaluation inputs.
- Compromised dependency chain.
- Unsafe serialization/import formats.
- Provider withdrawal or terms changes.

## Non-goals

- Circumventing legal or licensing controls.
- Mandating one cloud provider for baseline operation.

## Related ADRs

ADR-0011, ADR-0047, ADR-0062, ADR-0068.

