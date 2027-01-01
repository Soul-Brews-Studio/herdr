import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("sb_calver.py")


class SbCalver(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "scripts").mkdir()
        shutil.copy(SCRIPT, self.root / "scripts")
        self.git("init", "-q")
        self.git("-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false",
                 "commit", "-q", "--allow-empty", "-m", "x")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    def calver(self, *args, now="2027-01-01T09:37"):
        return subprocess.run([sys.executable, "scripts/sb_calver.py", *args], cwd=self.root,
                              env={**os.environ, "SB_CALVER_NOW": now}, capture_output=True, text=True)

    def test_check_writes_nothing(self):
        out = self.calver()
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("target      v27.1.1-alpha.937", out.stdout)
        self.assertFalse((self.root / "SB_VERSION").exists())

    def test_apply_writes_and_same_minute_is_refused(self):
        self.assertEqual(self.calver("--apply").returncode, 0)
        self.assertEqual((self.root / "SB_VERSION").read_text(), "27.1.1-alpha.937\n")
        self.assertNotEqual(self.calver("--apply").returncode, 0)

    def test_bangkok_day_and_stable(self):
        self.assertIn("v27.1.2-alpha.5\n", self.calver(now="2027-01-01T17:05Z").stdout)
        self.assertIn("v27.1.1\n", self.calver("--stable").stdout)

    def test_upstream_tags_do_not_count_ours_do(self):
        self.git("tag", "v0.9.5")
        self.assertIn("newest tag  none", self.calver().stdout)
        self.git("tag", "v27.1.1-alpha.1000")
        out = self.calver("--apply")
        self.assertIn("newest tag  v27.1.1-alpha.1000", out.stdout)
        self.assertNotEqual(out.returncode, 0)
        self.assertFalse((self.root / "SB_VERSION").exists())


if __name__ == "__main__":
    unittest.main()
