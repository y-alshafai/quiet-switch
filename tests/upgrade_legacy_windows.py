"""Verify that the Rust MSI replaces the publicly released legacy MSI."""

import ctypes
from pathlib import Path
import sys
import uuid

from installer_windows import digest, identity, isolate_msi, run_msi


def verify(old_msi, new_msi, new_exe, stage):
    family = "QSRUpgrade" + uuid.uuid4().hex[:8]
    title = f"Quiet Switch Upgrade Verification {family[-8:]}"
    stage.mkdir(exist_ok=True, parents=True)
    old_copy, new_copy = stage / "old.msi", stage / "rust.msi"
    old_key, new_key = family + "Old", family + "New"
    isolate_msi(old_msi, old_copy, old_key, title, family)
    isolate_msi(new_msi, new_copy, new_key, title, family)
    state = ctypes.windll.msi.MsiQueryProductStateW
    state.argtypes = [ctypes.c_wchar_p]
    state.restype = ctypes.c_int
    target = stage / family
    install = target / "QuietSwitch.exe"
    try:
        run_msi("/i", old_copy, stage / "old-install.log", f"INSTALLDIR={target}", "QSDESKTOP=1")
        assert state(identity(old_key + "ProductCode")) == 5
        assert digest(install) != digest(new_exe)
        run_msi("/i", new_copy, stage / "upgrade-rust.log")
        assert state(identity(old_key + "ProductCode")) != 5
        assert state(identity(new_key + "ProductCode")) == 5
        assert digest(install) == digest(new_exe), "Upgrade did not replace the legacy executable in its existing folder"
        print("PASS isolated ARM64 0.1.1 → Rust MSI upgrade preserved the install folder and replaced the legacy executable.", flush=True)
    finally:
        for key, package in [(new_key, new_copy), (old_key, old_copy)]:
            if state(identity(key + "ProductCode")) == 5:
                run_msi("/x", package, stage / f"clean-{package.stem}.log")
        assert not install.exists()


if __name__ == "__main__":
    verify(*(Path(value).resolve() for value in sys.argv[1:]))
