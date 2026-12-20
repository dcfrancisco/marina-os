# ADR-0055: Layered native package composition

- Status: Proposed
- Date: 2026-12-20
- Owner: MarinaOS architecture
- Scope: Package ownership and composition boundaries
- Related: ADR-0012, ADR-0014, ADR-0046, ADR-0052
- Related work packages: WP-0089

## Context and problem statement

Historical packaging overlaps created conflicting ownership for binaries and
systemd units. MarinaOS requires one authoritative owner per artifact path.

## Architectural drivers

- Deterministic upgrades/removals.
- Clear optional vs mandatory package layers.
- State retention and rollback safety.

## Considered alternatives

- Continue with overlapping package ownership.
- Merge OS and inference payloads into one mandatory package.

## Proposed decision

Adopt layered package composition:

1. **Foundation layer:** MarinaOS core daemon/client and diagnostics.
2. **Optional intelligence layer:** Talvik runtime and model services.
3. **Optional interface layer:** companion/desktop/voice packages.

No two packages may own the same binary path or service unit without explicit
transition semantics (Conflicts/Replaces/Breaks and migration evidence).

## Rationale

Layering preserves Linux usability when optional layers are absent and prevents
unsafe package interactions.

## Architectural boundaries

- apt/dpkg remain package truth.
- Talvik package lifecycle remains separate from foundation lifecycle.

## Security and privacy implications

Prevents accidental privilege broadening from package collisions.

## Operational/resource/migration implications

Requires explicit package transitions and data migration planning.

## Consequences and trade-offs

- **Positive:** safer upgrades and removals.
- **Negative:** more packaging metadata and migration testing work.

## Failure modes

- Silent file overwrite across packages.
- Removal scripts deleting shared or unrelated state.

## Dependencies

WP-0089 package conflict and migration validation.

## Testable acceptance criteria

1. Co-install conflicts fail predictably unless approved transition exists.
2. Upgrades preserve intended state directories and service identities.

## Required implementation evidence

Relocated/rootless dpkg tests plus disposable VM package lifecycle tests.

## Supersession relationships

Extends package ownership handling for ADR-0046 and ADR-0052.

## Open questions

- Final package naming and repository-signing ownership.
