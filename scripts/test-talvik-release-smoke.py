#!/usr/bin/env python3
"""Exercise the Unix smoke harness with synthetic packages and no native engine."""

import hashlib
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).parent.resolve()
NATIVE_FILES = ("llama", "ggml", "ggml-base", "ggml-cpu", "mtmd", "oid-chat-template")


class ReleaseSmokeTest(unittest.TestCase):
    def setUp(self):
        disposable = tempfile.TemporaryDirectory()
        self.addCleanup(disposable.cleanup)
        self.root = Path(disposable.name)

    def archive(self, revision, *, break_state=False):
        payload = self.root / revision / "talvik"
        (payload / "bin").mkdir(parents=True)
        (payload / "lib").mkdir()
        shutil.copy2(SCRIPTS / "install-model-runner.sh", payload / "install-model-runner.sh")
        for name in NATIVE_FILES:
            (payload / "lib" / f"lib{name}.so").write_text(revision, encoding="utf-8")
        client = payload / "bin" / "talvik"
        client.write_text(
            "#!/bin/sh\n"
            "case \"$*\" in\n"
            f"  --version) echo {revision} ;;\n"
            f"  '--json status') grep -qx {revision} \"$TALVIK_STATE_DIR/.fake-ready\" && "
            f"""printf '%s\\n' '{{' '  "health": "Healthy",' '  "daemon_git_sha": "{revision}"' '}}' ;;\n"""
            "esac\n",
            encoding="utf-8",
        )
        daemon = payload / "bin" / "talvikd"
        daemon.write_text(
            "#!/bin/sh\n"
            "[ \"${1:-}\" = --help ] && exit 0\n"
            + ('printf wrong > "$TALVIK_MODEL_DIR/.qualification-state"\n' if break_state else "")
            + f"echo {revision} > \"$TALVIK_STATE_DIR/.fake-ready\"\n"
            "exec sleep 60\n",
            encoding="utf-8",
        )
        for binary in (client, daemon):
            binary.chmod(0o755)
        archive = self.root / f"{revision}.tar.gz"
        with tarfile.open(archive, "w:gz") as output:
            output.add(payload, arcname="talvik")
        return archive

    def smoke(self, *archives):
        return subprocess.run(
            ["bash", str(SCRIPTS / "smoke-release-install.sh"), *map(str, archives)],
            env={**os.environ, "TMPDIR": str(self.root)},
            capture_output=True, text=True, check=False, timeout=25,
        )

    def test_clean_install_and_upgrade_probe_both_builds(self):
        previous, candidate = self.archive("previous"), self.archive("candidate")
        clean = self.smoke(candidate)
        self.assertEqual(clean.returncode, 0, clean.stderr)
        self.assertIn('"daemon_git_sha": "candidate"', clean.stdout)

        upgrade = self.smoke(candidate, previous)
        self.assertEqual(upgrade.returncode, 0, upgrade.stderr)
        self.assertIn('"daemon_git_sha": "previous"', upgrade.stdout)
        self.assertIn('"daemon_git_sha": "candidate"', upgrade.stdout)

    def test_smoke_fails_if_model_state_changes(self):
        result = self.smoke(self.archive("candidate", break_state=True))
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("smoke: PASS", result.stdout)

    @unittest.skipUnless(shutil.which("shasum"), "package checksum tool unavailable")
    def test_archive_sidecar_is_checked_before_installation(self):
        archive = self.archive("candidate")
        sidecar = archive.with_suffix(archive.suffix + ".sha256")
        sidecar.write_text(f"{'0' * 64}  {archive.name}\n", encoding="utf-8")
        rejected = self.smoke(archive)
        self.assertIn("archive checksum mismatch", rejected.stderr)
        self.assertNotIn('"daemon_git_sha"', rejected.stdout)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        sidecar.write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
        verified = self.smoke(archive)
        self.assertEqual(verified.returncode, 0, verified.stderr)


if __name__ == "__main__":
    unittest.main()
