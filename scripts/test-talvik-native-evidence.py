#!/usr/bin/env python3
"""Synthetic checkout and package fixtures for the native evidence command."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("talvik-native-evidence.py")


class NativeEvidenceTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.source = self.root / "source"
        self.source.mkdir()
        self.libraries = self.root / "libraries"
        self.libraries.mkdir()
        self.git("init", "--quiet")
        (self.source / "tracked").write_text("fixture", encoding="utf-8")
        self.git("add", "tracked")
        self.git("commit", "--quiet", "-m", "fixture")
        self.git("tag", "b12060")
        for library in ("llama.dll", "ggml.dll", "ggml-base.dll"):
            (self.libraries / library).write_bytes(library.encode())

    def git(self, *args):
        return subprocess.check_output(
            [
                "git", "-C", str(self.source), "-c", "user.name=Fixture", "-c",
                "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false",
                "-c", "core.hooksPath=" + os.devnull, *args,
            ],
            text=True,
        ).strip()

    def evidence(self, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPT), "--source", str(self.source),
             "--libraries", str(self.libraries), *map(str, args)],
            capture_output=True, text=True, check=False,
        )

    def test_capture_and_verify_detects_replaced_bytes(self):
        captured = self.evidence()
        self.assertEqual(captured.returncode, 0, captured.stderr)
        evidence = json.loads(captured.stdout)
        self.assertEqual(evidence["source_revision"], self.git("rev-parse", "HEAD"))
        self.assertEqual(len(evidence["library_sha256"]), 3)
        manifest = self.root / "evidence.json"
        manifest.write_text(captured.stdout, encoding="utf-8")
        self.assertEqual(self.evidence("--expect", manifest).returncode, 0)
        (self.libraries / "llama.dll").write_bytes(b"another library")
        self.assertIn("differ", self.evidence("--expect", manifest).stderr)

    def test_optional_speculative_build_library_is_bound_to_receipt(self):
        library = self.libraries / "libllama-common.so.0"
        library.write_bytes(b"staged speculative library")
        captured = self.evidence()
        self.assertEqual(captured.returncode, 0, captured.stderr)
        self.assertIn(library.name, json.loads(captured.stdout)["library_sha256"])
        manifest = self.root / "common-evidence.json"
        manifest.write_text(captured.stdout, encoding="utf-8")
        library.write_bytes(b"different speculative library")
        self.assertIn("differ", self.evidence("--expect", manifest).stderr)

    def test_rejects_dirty_and_wrong_revision(self):
        (self.source / "tracked").write_text("modified", encoding="utf-8")
        self.assertIn("checkout has changes", self.evidence().stderr)
        self.git("commit", "--quiet", "-am", "next")
        self.assertIn("does not match", self.evidence().stderr)

    def test_rejects_missing_tag_or_library(self):
        (self.libraries / "ggml.dll").unlink()
        self.assertIn("missing staged native libraries", self.evidence().stderr)
        self.git("tag", "-d", "b12060")
        self.assertIn("local Git evidence unavailable", self.evidence().stderr)


if __name__ == "__main__":
    unittest.main()
