import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest

check = runpy.run_path(str(Path(__file__).with_name("check-release-sums.py")))["check"]


class ReleaseTest(unittest.TestCase):
    def test_partial_rebuild_and_remote_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = root / "files"
            files.mkdir()
            sums = files / "SHA256SUMS"
            package = files / "app.zip"
            package.write_bytes(b"original")
            line = hashlib.sha256(package.read_bytes()).hexdigest() + "  app.zip\n"
            sums.write_text(line)
            metadata = root / "release.json"
            metadata.write_text(json.dumps({"assets": [
                {"name": p.name, "digest": "sha256:" + hashlib.sha256(p.read_bytes()).hexdigest()}
                for p in files.iterdir()
            ]}))
            self.assertEqual(check(files, metadata), [])
            package.write_bytes(b"rebuilt")
            self.assertEqual(len(check(files, metadata)), 2)
            self.assertEqual(len(check(files)), 1)
            sums.write_text(hashlib.sha256(package.read_bytes()).hexdigest() + "  app.zip\n")
            self.assertEqual(check(files), [])
            self.assertEqual(len(check(files, metadata)), 2)
            sums.write_text(line * 2)
            with self.assertRaises(ValueError):
                check(files)
            sums.write_text(line)
            package.unlink()
            (files / "extra").touch()
            self.assertEqual(len(check(files)), 2)


if __name__ == "__main__":
    unittest.main()
