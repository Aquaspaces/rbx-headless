import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "skills/rbx-headless/scripts"))
import check_updates as updates


class UpdateTests(unittest.TestCase):
    def compare(self, installed="0.4.0", changed=False):
        files = [{"type": "blob", "path": updates.PREFIX + f.relative_to(updates.SKILL).as_posix(),
                  "sha": updates.blob(f)}
                 for f in updates.SKILL.rglob("*") if f.is_file() and "__pycache__" not in f.parts and f.name != ".DS_Store"]
        if changed:
            files[0]["sha"] = "0" * 40
        calls = ["a" * 40, 'version = "0.4.0"', json.dumps({"tree": files}), f"rbx-headless {installed}"]
        with patch.object(updates.shutil, "which", return_value="rbx-headless" if installed else None), \
                patch.object(updates, "read", side_effect=calls) as read:
            result = updates.report()
            for call in read.call_args_list:
                self.assertIn(call.args[:2], [("gh", "api"), ("rbx-headless", "--version")])
            return result["status"]

    def test_approval(self):
        self.assertEqual(self.compare(), "current")
        self.assertEqual(self.compare("0.3.0"), "approval-required")
        self.assertEqual(self.compare(changed=True), "approval-required")
        self.assertEqual(self.compare(None), "approval-required")
        self.assertEqual(self.compare("0.10.0"), "local-newer")

    def test_offline(self):
        with patch.object(updates, "read", side_effect=subprocess.TimeoutExpired("gh", 10)):
            self.assertEqual(updates.report()["status"], "unavailable")
