#!/usr/bin/env python3
"""Verify the cumulative Talvik matrix and its generated JSON projection."""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MATRIX = "docs/TALVIK-COMPATIBILITY-CAPABILITY-MATRIX.md"
REGISTER = ROOT / "docs/TALVIK-CAPABILITY-REGISTER.json"
CAPABILITY = re.compile(r"CAP-\d{3}")
SUBCRITERION = re.compile(r"(CAP-\d{3}) · (.+)")
APPROVAL = re.compile(r"<!-- talvik-preservation (CAP-\d{3}) (\{.*?\}) -->")
RANK = {"planned": 0, "partial": 1, "implemented": 2}
QUALIFIED = re.compile(r"^(?:fully )?qualified\b", re.IGNORECASE)


def refs(text, pattern):
    return sorted(set(re.findall(pattern, text)))


def source_level(status, disposition):
    evidence = (status + " " + disposition).lower()
    if re.match(r"^(planned|open;|explicitly out of scope|not implemented|not verified|unsupported)", status.lower()):
        return "planned"
    if any(word in evidence for word in ("partial", "incomplete", "pending", "open", "deferred", "remain")):
        return "partial"
    return "implemented" if any(word in evidence for word in ("implemented", "verified")) else "partial"


def read_matrix(text):
    approvals = {}
    for identifier, raw in APPROVAL.findall(text):
        approval = json.loads(raw)
        if identifier in approvals or approval.get("kind") not in {"deferral", "supersession", "qualification"} or not all(
            isinstance(approval.get(key), str) and approval[key].strip()
            for key in ("reference", "reason")
        ):
            raise ValueError(f"{identifier}: invalid approval evidence")
        approvals[identifier] = approval

    register = {}
    subcriteria = []
    for line in text.splitlines():
        if not line.startswith("| CAP-"):
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        identifier = cells[0]
        subcriterion = SUBCRITERION.fullmatch(identifier)
        if subcriterion:
            if len(cells) != 3 or not cells[2]:
                raise ValueError(f"{identifier}: missing acceptance subcriterion")
            subcriteria.append((*subcriterion.groups(), cells[1], cells[2]))
            continue
        if not CAPABILITY.fullmatch(identifier):
            raise ValueError(f"{identifier}: malformed capability identifier")
        if identifier in register:
            raise ValueError(f"{identifier}: duplicate capability")
        if len(cells) == 12:
            _, requirement, status, _, limitation, _, adr, wp, dependency, acceptance, scope, qualification = cells
        elif len(cells) in {4, 5}:
            _, requirement, status, *tail = cells
            owner, acceptance = (tail if len(tail) == 2 else ("ADR-0007 WP-RUNTIME-003", tail[0]))
            adr = " ".join(refs(owner + " " + status, r"ADR-\d{4}"))
            wp, limitation, dependency, scope = owner, status, "", ""
            qualification = "Open; consult the owning work package for scoped evidence"
        else:
            raise ValueError(f"{identifier}: malformed capability row")
        if not requirement or not acceptance:
            raise ValueError(f"{identifier}: missing requirement or acceptance criteria")
        mentions = refs(status, r"`([^`]+)`")
        register[identifier] = {
            "id": identifier,
            "original_requirement": requirement,
            "related_adrs": refs(adr, r"ADR-\d{4}"),
            "work_packages": refs(wp + " " + status, r"WP-(?:RUNTIME-)?\d+") or [wp],
            "implementation_status": source_level(status, qualification),
            "implementation_evidence": status,
            "source_references": [item for item in mentions if not re.search(r"test|fixture", item, re.I)],
            "acceptance_criteria": acceptance,
            "acceptance_subcriteria": {},
            "test_references": [item for item in mentions if re.search(r"test|fixture", item, re.I)],
            "qualification_status": qualification,
            "supported_platforms": [],  # The matrix records evidence scope, not blanket support.
            "qualification_scope": scope or "See owning work package; platform support is not inferred",
            "outstanding_limitations": limitation,
            "dependencies": [dependency] if dependency else [],
            "approved_change": approvals.pop(identifier, None),
        }
    if not register or approvals:
        raise ValueError("empty register or approval for missing capability")
    for identifier, name, status, criteria in subcriteria:
        if identifier not in register or name in register[identifier]["acceptance_subcriteria"]:
            raise ValueError(f"{identifier}: orphaned or duplicate subcriterion {name}")
        register[identifier]["acceptance_subcriteria"][name] = {
            "status": status,
            "criteria": criteria,
        }
    return register


def check_transition(previous, current):
    for identifier, old in previous.items():
        if identifier not in current:
            raise ValueError(f"{identifier}: capability removed; retain the original record")
        new = current[identifier]
        approval = new["approved_change"]
        approval_kind = approval["kind"] if approval and approval != old["approved_change"] else None
        if new["original_requirement"] != old["original_requirement"]:
            raise ValueError(f"{identifier}: original requirement changed; retain it and track the approved change separately")
        if new["acceptance_criteria"] != old["acceptance_criteria"]:
            raise ValueError(f"{identifier}: original acceptance changed; retain it and append any new gate separately")
        for name, subcriterion in old["acceptance_subcriteria"].items():
            if new["acceptance_subcriteria"].get(name, {}).get("criteria") != subcriterion["criteria"]:
                raise ValueError(f"{identifier}: original acceptance subcriterion changed or removed: {name}")
        if RANK[new["implementation_status"]] < RANK[old["implementation_status"]] and approval_kind not in {
            "deferral", "supersession"
        }:
            raise ValueError(f"{identifier}: unexplained implementation regression")
        if QUALIFIED.match(new["qualification_status"]) and not (
            QUALIFIED.match(old["qualification_status"]) or approval_kind == "qualification"
        ):
            raise ValueError(f"{identifier}: qualification promotion needs recorded authorization and evidence")


def self_test():
    row = "| CAP-001 | Feature | Implemented | WP-0100 | Observe the feature |"
    previous = read_matrix(row)
    for modified in (
        row.replace("CAP-001", "CAP-002"),
        row.replace("Observe the feature", ""),
        row.replace("Observe the feature", "Check source"),
        row.replace("Implemented", "Planned"),
    ):
        try:
            check_transition(previous, read_matrix(modified))
        except ValueError:
            continue
        raise ValueError(f"checker accepted {modified}")
    check_transition(previous, read_matrix(row))
    subcriterion = "\n| CAP-001 · Native run | Pending | Observe native output |"
    try:
        check_transition(read_matrix(row + subcriterion), previous)
    except ValueError:
        pass
    else:
        raise ValueError("checker accepted removal of an acceptance subcriterion")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="refresh the generated register")
    parser.add_argument("--against", default="HEAD", help="local Git revision to preserve (default: HEAD)")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
    matrix = read_matrix((ROOT / MATRIX).read_text(encoding="utf-8"))
    baseline = subprocess.run(
        ["git", "show", f"{args.against}:{MATRIX}"], cwd=ROOT, check=True, text=True, capture_output=True
    ).stdout
    check_transition(read_matrix(baseline), matrix)
    rendered = json.dumps({
        "schema_version": 1,
        "authoritative_matrix": MATRIX,
        "capabilities": [matrix[key] for key in sorted(matrix)],
    }, indent=2, ensure_ascii=False) + "\n"
    if args.write:
        REGISTER.write_text(rendered, encoding="utf-8")
    elif not REGISTER.is_file() or REGISTER.read_text(encoding="utf-8") != rendered:
        raise ValueError("the generated register is stale; run this check with --write")
    print(f"Preserved {len(matrix)} capability records against {args.against}")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
