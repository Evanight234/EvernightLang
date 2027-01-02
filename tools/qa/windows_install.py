"""Exercise the real installer only on a disposable Windows CI runner."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import time
import winreg


def registered():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,
                            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EvernightLanguage") as key:
            return Path(winreg.QueryValueEx(key, "InstallLocation")[0])
    except FileNotFoundError:
        return None


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def test(upgrade=False):
    if os.getenv("EVE_RUNNER_TYPE") != "github-hosted" or os.getenv("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Disposable hosted runner required")
    root = Path(os.environ["LOCALAPPDATA"]) / "Programs/Evernight"
    if root.exists() or registered() is not None:
        raise RuntimeError("Expected a clean Windows image")
    version = Path("version/version").read_text().strip()
    setup = Path(f"installer/dist/EvernightLanguage-{version}-Setup.exe").resolve(strict=True)
    exe = root / "bin/evernight.exe"
    remove = root / "uninstall.exe"
    vsix = root / f"extensions/evernight-language-{version}.vsix"
    project = root / "project.eve"
    guide = root / "docs/PANDUAN.txt"
    if upgrade:
        old = Path("paket/evernight-0.5.2-windows-x64/setup/Setup.exe").resolve(strict=True)
        assert digest(old) == "626881ed9fa6e9f0b310760fcbe2ad54970ea319f0056a39fcdc39c17852c0b8"
        subprocess.run([old, "--silent"], timeout=120, check=True)
        assert registered() == root and digest(exe) != digest(Path("target/release/evernight.exe"))
        project.write_text("cetak(6*7)\n")
        guide.write_text("personal guide")
        original = (digest(project), digest(guide))
    subprocess.run([setup, "--silent"], timeout=120, check=True)
    assert registered() == root
    assert digest(exe) == digest(Path("target/release/evernight.exe"))
    assert digest(vsix) == digest(Path("installer/aset/payload/evernight-language.vsix"))
    assert digest(remove) == digest(setup)
    if upgrade:
        assert (digest(project), digest(guide)) == original
        print("Upgrade from public 0.5.2 preserved project and guide", flush=True)
    else:
        project.write_text("cetak(6*7)\n")
        guide.write_text("personal guide")
        original = (digest(project), digest(guide))
    assert subprocess.check_output([exe, "run", project], timeout=10).strip() == b"42"
    print("CLI returned 42; installed payload and registry verified", flush=True)
    subprocess.run([remove, "--uninstall", "--silent"], timeout=120, check=True)
    for _ in range(30):
        if not remove.exists():
            break
        time.sleep(1)
    assert registered() is None
    for path in (exe, remove, vsix):
        assert not path.exists(), path
    assert (digest(project), digest(guide)) == original
    root.rename(root.with_name("Evernight-upgrade-fixtures" if upgrade else "Evernight-silent-fixtures"))
    print("Uninstalled successfully; project and edited guide preserved")


if __name__ == "__main__":
    test()
    test(upgrade=True)
