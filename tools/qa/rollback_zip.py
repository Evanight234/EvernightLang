"""Verify trusted Windows portable ZIPs in a fresh directory. Never run Setup.exe."""
import argparse
import hashlib
import json
from pathlib import Path, PureWindowsPath
import shutil
import subprocess
import tempfile
import time
import zipfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def install(archive, dest):
    checksum = digest(archive)
    manifest = archive.with_name("SHA256SUMS.txt").read_text(encoding="utf-8-sig")
    expected = [line.split(maxsplit=1)[0] for line in manifest.splitlines()
                if len(line.split(maxsplit=1)) == 2 and line.split(maxsplit=1)[1] == archive.name]
    if expected != [checksum]:
        raise ValueError(f"Missing, ambiguous or invalid checksum: {archive.name}")
    dest.mkdir()
    with zipfile.ZipFile(archive) as z:
        if sum(i.file_size for i in z.infolist()) > 512 * 2**20:
            raise ValueError("Archive exceeds extraction budget")
        for i in z.infolist():
            p = PureWindowsPath(i.filename)
            if p.anchor or ".." in p.parts or ":" in i.filename or not p.parts:
                raise ValueError("Unsafe path")
            target = dest.joinpath(*p.parts)
            if i.is_dir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with target.open("xb") as dst, z.open(i) as src:
                    shutil.copyfileobj(src, dst)
    return checksum


def check(root, source):
    exe, = root.rglob("evernight.exe")
    def cli(arg):
        return subprocess.check_output([exe, arg], cwd=root, text=True, timeout=30).strip()
    version = cli("--versi")
    if not version.startswith("EvernightLanguage v") or cli(source) != "42":
        raise RuntimeError("Version or script smoke test failed")
    return {"version": version, "binary": digest(exe)}


def tree(root):
    return {str(f.relative_to(root)): digest(f) for f in root.rglob("*") if f.is_file()}


def move_directory(src, dst):
    """After a CLI exits, Windows can briefly retain a handle to its folder."""
    deadline = time.monotonic() + 3
    while True:
        try:
            return src.rename(dst)
        except PermissionError as exc:
            if (getattr(exc, "winerror", None) not in (5, 32)
                    or dst.exists() or time.monotonic() >= deadline):
                raise
            time.sleep(0.1)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        active, staging, backup = (root / n for n in ("active", "staging", "previous"))
        source = root / "user.eve"
        source.write_text("cetak(6 * 7)\n", encoding="utf8")
        marker = digest(source)
        old_hash = install(args.previous, active)
        original = tree(active)
        old = check(active, source)
        new_hash = install(args.candidate, staging)
        move_directory(active, backup)
        try:
            move_directory(staging, active)
            new = check(active, source)
            if new["binary"] == old["binary"]:
                raise ValueError("Upgrade did not change the CLI binary")
        finally:
            if active.exists():
                move_directory(active, root / "retired")
            move_directory(backup, active)
        if tree(active) != original or check(active, source) != old or digest(source) != marker:
            raise RuntimeError("Rollback did not restore original bytes")
        print(json.dumps({"previous": old, "candidate": new, "archives": [old_hash, new_hash],
                          "restored_files": len(original), "rollback": "OK"}))


if __name__ == "__main__":
    main()
