"""Regression check with the local Bar Counter fixture. Never edits the input.

python3 tools/test-clip-convert.py PATH_TO_CONVERTER "bar counter.clip"
"""
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def damaged_copy(source, destination):
    # Keep the real model as the second entry and prepend an absent external object.
    data = source.read_bytes()
    start = data.index(b"SQLite format 3")
    size = int.from_bytes(data[start - 8:start], "big")
    assert data[start - 16:start - 8] == b"CHNKSQLi"
    db = sqlite3.connect(":memory:")
    try:
        db.deserialize(data[start:start + size])
        db.execute("PRAGMA trusted_schema = OFF")
        db.execute(
            "INSERT INTO Canvas3DModelLoader(MainId, ModelType, ModelData) VALUES(1,1,?)",
            (b"extrnlid" + b"0" * 32,),
        )
        db.commit()
        modified = db.serialize()
    finally:
        db.close()
    assert len(modified) == size
    destination.write_bytes(data[:start] + modified + data[start + size:])


def check(binary, source):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        broken = root / "broken.clip"
        damaged_copy(source, broken)
        args = [str(binary.resolve()), "--to", "models", "--out", str(root)]
        subprocess.run([*args, str(source.resolve())], check=True)
        result = subprocess.run([*args, str(broken)], check=False)
        assert result.returncode == 1, result.returncode
        for suffix in ("obj", "mtl"):
            name = "model-0001." + suffix
            expected = (root / (source.stem + ".models") / name).read_bytes()
            assert expected and (root / "broken.models" / name).read_bytes() == expected


if __name__ == "__main__":
    check(*map(Path, sys.argv[1:]))
