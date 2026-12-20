# ADR-0059: Ubuntu image and installer pipeline

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS release architecture
- Scope: Image build and installer qualification pipeline
- Related: ADR-0050, ADR-0052, ADR-0054, ADR-0056
- Related work packages: WP-0088

## Context and problem statement

MarinaOS needs a reproducible Ubuntu image and installer pipeline with explicit
firmware, partition, and validation rules.

## Architectural drivers

- Independent installability.
- Boot and recovery validation.
- Reproducible build provenance.

## Considered alternatives

- Package-only release with no install media qualification.
- Ad-hoc manual image assembly with no manifest verification.

## Proposed decision

Define an image pipeline with:

- Versioned input manifest.
- UEFI/GPT baseline profile for Ubuntu 24.04 amd64.
- Deterministic rootfs assembly rules.
- Artifact checksums and provenance capture.
- Disposable VM install/boot/reboot qualification gates.

Historical Debian BIOS image artifacts remain retained and labeled historical.

## Rationale

A documented, repeatable pipeline is required for truthful distribution claims.

## Architectural boundaries

- Installer/image tooling does not replace apt/dpkg package ownership.
- Build pipeline success is not equivalent to hardware qualification.

## Security and privacy implications

Requires signed artifacts and provenance tracking to reduce supply-chain risk.

## Operational/resource/migration implications

Adds CI/storage/runtime cost for image build and boot qualification.

## Consequences and trade-offs

- **Positive:** measurable installation quality.
- **Negative:** increased build infrastructure and maintenance burden.

## Failure modes

- Mismatch between declared manifest and produced image.
- Unmount/hash ordering errors yielding unverifiable artifacts.

## Dependencies

WP-0088 and ADR-0052 release qualification policy.

## Testable acceptance criteria

1. Manifest validation fails on unsupported target/layout drift.
2. VM install+boot+login+reboot evidence recorded for each release candidate.

## Required implementation evidence

Builder logs, artifact hashes, VM lifecycle logs, and installer failure-mode logs.

## Supersession relationships

Extends image strategy detail for ADR-0050.

## Open questions

- ISO vs direct-disk installer precedence in early milestones.
