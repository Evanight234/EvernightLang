"""Verify public downloads against the committed ZIP without extracting or running it."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import re
from zipfile import ZipFile


def verify(root, version):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Unexpected release number")
    package = root / "paket"
    name = f"evernight-{version}-windows-x64"
    zip_name = name + ".zip"
    extension = f"evernight-language-{version}.vsix"
    manifest = {}
    for line in (package / "SHA256SUMS.txt").read_text(encoding="utf-8-sig").splitlines():
        if line.strip():
            digest, file = line.split(maxsplit=1)
            if file in manifest:
                raise ValueError(f"Duplicate checksum: {file}")
            manifest[file] = digest.lower()
    files = {
        f"{name}/bin/evernight.exe": root / "version/evernight.exe",
        f"{name}/setup/Setup.exe": package / name / "setup/Setup.exe",
        f"{name}/extensions/{extension}": root / "version" / extension,
        zip_name: package / zip_name,
    }
    for key, path in files.items():
        with path.open("rb") as stream:
            digest = sha256()
            for chunk in iter(lambda: stream.read(262144), b""):
                digest.update(chunk)
        if manifest.get(key) != digest.hexdigest():
            raise ValueError(f"Missing or inconsistent checksum: {key}")
    with ZipFile(files[zip_name]) as archive:
        if len(archive.namelist()) != len(set(archive.namelist())):
            raise ValueError("Duplicate ZIP member")
        for key, path in files.items():
            if key != zip_name:
                if archive.getinfo(key).file_size != path.stat().st_size:
                    raise ValueError(f"Size mismatch: {key}")
                if sha256(archive.read(key)).hexdigest() != manifest[key]:
                    raise ValueError(f"ZIP mismatch: {key}")
        if archive.read(f"{name}/versi.txt").decode("utf-8-sig").strip() != version:
            raise ValueError("ZIP version mismatch")
    with ZipFile(root / "version" / extension) as archive:
        if json.loads(archive.read("extension/package.json"))["version"] != version:
            raise ValueError("VSIX version mismatch")
    return list(files)


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--expected")
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[2]
    actual = (base / "version/version").read_text().strip()
    if args.expected and actual != args.expected:
        raise SystemExit(f"Expected {args.expected}, found {actual}")
    for item in verify(base, actual):
        print("OK", item)
