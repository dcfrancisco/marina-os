#!/usr/bin/env python3
"""Record or compare local Talvik native-library evidence without loading it."""

import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

PIN = "b12060"
UNIX_LIBRARY = re.compile(r"lib(llama(?:-common)?|mtmd|ggml(?:-[\w-]+)?|oid-chat-template)(?:\.so(?:\.[\d.]+)?|(?:\.[\d.]+)?\.dylib)")
WINDOWS_LIBRARY = re.compile(r"(llama(?:-common)?|mtmd|ggml(?:-[\w-]+)?|oid-chat-template)\.dll", re.I)
CORE = {"llama", "ggml", "ggml-base"}


def git(source, *args):
    result = subprocess.run(
        ["git", "--no-optional-locks", "-C", str(source), *args],
        capture_output=True, text=True, check=False,
    )
    if result.returncode:
        raise ValueError(f"local Git evidence unavailable for {' '.join(args)}")
    return result.stdout.strip()


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def collect(source, library_dir):
    source = source.resolve(strict=True)
    library_dir = library_dir.resolve(strict=True)
    if Path(git(source, "rev-parse", "--show-toplevel")).resolve() != source:
        raise ValueError("supply the root of the local llama.cpp checkout")
    revision = git(source, "rev-parse", "--verify", "HEAD^{commit}")
    expected = git(source, "rev-parse", "--verify", f"refs/tags/{PIN}^{{commit}}")
    if revision != expected:
        raise ValueError(f"llama.cpp checkout does not match local {PIN}")
    if git(source, "status", "--porcelain=v1", "--untracked-files=normal"):
        raise ValueError("llama.cpp checkout has changes")

    libraries = {}
    names = set()
    for path in sorted(library_dir.iterdir()):
        match = UNIX_LIBRARY.fullmatch(path.name) or WINDOWS_LIBRARY.fullmatch(path.name)
        if not match:
            continue
        file = path.resolve(strict=True)
        if file.parent != library_dir or not file.is_file():
            raise ValueError(f"native library escapes the staged directory or is not a file: {path.name}")
        libraries[path.name] = sha256(file)
        names.add(match[1].lower())
    if missing := CORE - names:
        raise ValueError(f"missing staged native libraries: {', '.join(sorted(missing))}")
    return {"schema_version": 1, "pin": PIN, "source_revision": revision, "library_sha256": libraries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path, help="local llama.cpp Git checkout")
    parser.add_argument("--libraries", required=True, type=Path, help="staged native library directory")
    parser.add_argument("--expect", type=Path, help="evidence captured on the trusted build host")
    args = parser.parse_args()
    try:
        evidence = collect(args.source, args.libraries)
        if args.expect is not None and evidence != json.loads(args.expect.read_text(encoding="utf-8")):
            raise ValueError("source revision or native library digests differ from build evidence")
    except (OSError, ValueError, RuntimeError) as error:
        parser.exit(1, f"{error}\n")
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
