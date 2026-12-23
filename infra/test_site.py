import hashlib
import importlib.util
import io
import os
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("receiver", Path(__file__).with_name("receive-site.py"))
receiver = importlib.util.module_from_spec(spec)
spec.loader.exec_module(receiver)


class SiteTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        (self.base / "releases/old").mkdir(parents=True)
        self.current = self.base / "current"
        self.current.symlink_to("releases/old")
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w:gz") as archive:
            for name in receiver.REQUIRED:
                item = tarfile.TarInfo(name)
                content = b'{"fallback":false,"sample":false}'
                item.size = len(content)
                archive.addfile(item, io.BytesIO(content))
        self.archive = data.getvalue()
        self.args = " " + "1" * 40 + " " + hashlib.sha256(self.archive).hexdigest()

    def send(self, command):
        receiver.receive(command, io.BytesIO(self.archive), self.base)

    def test_activation_and_retry(self):
        with patch.object(receiver, "smoke") as smoke:
            self.send("verify" + self.args)
            self.assertEqual(os.readlink(self.current), "releases/old")
            self.send("publish" + self.args)
            self.send("publish" + self.args)
            self.assertEqual(smoke.call_count, 3)
            self.assertTrue((self.current / "install.sh").is_file())

    def test_rollback(self):
        with patch.object(receiver, "smoke", side_effect=ValueError("mismatch")):
            with self.assertRaisesRegex(ValueError, "mismatch"):
                self.send("publish" + self.args)
        self.assertEqual(os.readlink(self.current), "releases/old")

    def test_reject_invalid_request(self):
        with self.assertRaisesRegex(ValueError, "checksum"):
            self.send("publish " + "1" * 40 + " " + "0" * 64)
        with self.assertRaisesRegex(ValueError, "expected website release"):
            self.send("other" + self.args)
        self.assertEqual(os.readlink(self.current), "releases/old")


if __name__ == "__main__":
    unittest.main()
