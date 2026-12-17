"""Verify exact MSI extraction and run an isolated setup, repair, and uninstall."""

import ctypes
import os
from pathlib import Path
import shutil
import subprocess
import sys
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "installer"))
from build_msi import Database, UINT, api, check, close, commit, digest, execute, fetch, identity, open_view, verify_package


ORIGINAL_NAME = "Quiet Switch"
get_msi_string = api("MsiRecordGetStringW", UINT, UINT, UINT, ctypes.c_wchar_p, ctypes.POINTER(UINT))


def special_folder(folder):
    buffer = ctypes.create_unicode_buffer(32768)
    if ctypes.windll.shell32.SHGetFolderPathW(None, folder, None, 0, buffer):
        raise RuntimeError(f"Could not locate shell folder {folder}")
    return Path(buffer.value)


def run_msi(operation, package, log, *properties):
    msiexec = Path(os.environ["SystemRoot"]) / "System32" / "msiexec.exe"
    command = [str(msiexec), operation, str(package), "/qn", "/norestart", "/l*v", str(log), *properties]
    outcome = subprocess.run(command, creationflags=subprocess.CREATE_NO_WINDOW, timeout=180)
    if outcome.returncode:
        message = log.read_text(encoding="utf-16", errors="replace") if log.exists() else ""
        diagnostic = [line for line in message.splitlines() if "return value 3" in line.lower() or "MainEngineThread" in line]
        raise RuntimeError(f"Windows Installer returned {outcome.returncode} for {operation}.\n" + "\n".join(diagnostic[-12:]))


def file_snapshot(path):
    return digest(path) if path.is_file() else None


def isolate_msi(original, test_copy, key, title, migration_family=None):
    shutil.copyfile(original, test_copy)
    with Database(test_copy, 1) as db:
        family = migration_family or key
        db.sql("UPDATE `Property` SET `Value` = ? WHERE `Property` = 'ProductCode'", (identity(key + "ProductCode"),))
        db.sql("UPDATE `Property` SET `Value` = ? WHERE `Property` = 'UpgradeCode'", (identity(family + "UpgradeCode"),))
        db.sql("UPDATE `Property` SET `Value` = ? WHERE `Property` = 'ProductName'", (title,))
        db.sql("UPDATE `Directory` SET `DefaultDir` = ? WHERE `Directory` = 'INSTALLDIR'", ("QSRTEST|"+title,))
        db.sql("UPDATE `Shortcut` SET `Name` = ?", ("QSRTEST|"+title,))
        for component in ("App", "StartMenu", "DesktopLink"):
            db.sql("UPDATE `Component` SET `ComponentId` = ? WHERE `Component` = ?", (identity(key+component), component))
        private_registry = rf"Software\{family}\Installer"
        private_uninstall = rf"Software\Microsoft\Windows\CurrentVersion\Uninstall\{family}"
        db.sql("UPDATE `Registry` SET `Key` = ? WHERE `Component_` <> 'App' OR `Registry` = 'AppMarker'", (private_registry,))
        db.sql("UPDATE `Registry` SET `Key` = ? WHERE `Registry` = 'CompatMarker'", (private_uninstall,))
        db.sql("UPDATE `RegLocator` SET `Key` = ? WHERE `Signature_` = 'OldSetupUninstall'", (private_uninstall,))
        db.sql("UPDATE `RegLocator` SET `Key` = ? WHERE `Signature_` = 'PreviousInstallDirectory' OR `Signature_` = 'PreviousDesktopShortcut'", (private_registry,))
        version_max = None
        if migration_family:
            view, record = UINT(), UINT()
            check(open_view(db.handle, "SELECT `VersionMax` FROM `Upgrade`", ctypes.byref(view)), "Read upgrade rule")
            try:
                check(execute(view, 0), "Read upgrade rule")
                check(fetch(view, ctypes.byref(record)), "Get upgrade rule")
                buffer = ctypes.create_unicode_buffer(72)
                length = UINT(len(buffer))
                check(get_msi_string(record, 1, buffer, ctypes.byref(length)), "Get upgrade version")
                version_max = buffer.value
            finally:
                close(record)
                close(view)
        db.sql("DELETE FROM `Upgrade`")
        if migration_family:
            db.sql("INSERT INTO `Upgrade` (`UpgradeCode`,`VersionMax`,`Attributes`,`ActionProperty`) VALUES (?,?,?,?)",
                   (identity(family + "UpgradeCode"), version_max, 512, "RELATEDQUIETSWITCH"))
        db.summary({9: identity(key+"PackageCode")})
        check(commit(db.handle), "Commit isolated MSI")
    check(verify_package(str(test_copy)), "Verify isolated MSI")


def verify(arch, package, executable, try_dir):
    programs = special_folder(2)
    desktop = special_folder(16)
    original_exe = Path(os.environ["LOCALAPPDATA"]) / "Programs" / ORIGINAL_NAME / "QuietSwitch.exe"
    original_paths = (original_exe, programs / f"{ORIGINAL_NAME}.lnk", desktop / f"{ORIGINAL_NAME}.lnk")
    before = [file_snapshot(path) for path in original_paths]
    try_dir.mkdir(parents=True, exist_ok=True)
    admin = try_dir / "admin"
    run_msi("/a", package, try_dir / "exact-admin.log", f"TARGETDIR={admin}")
    (extracted,) = admin.rglob("QuietSwitch.exe")
    assert digest(extracted) == digest(executable)
    print(f"PASS {arch}: original MSI administrative image and executable hash.", flush=True)

    unique = "QSRVerify" + uuid.uuid4().hex[:8]
    title = f"Quiet Switch Rust Verification {unique[-8:]}"
    test_copy = try_dir / f"{unique}.msi"
    start_link = programs / f"{title}.lnk"
    desktop_link = desktop / f"{title}.lnk"
    installed = try_dir / unique
    installed_exe = installed / "QuietSwitch.exe"
    assert not any(path.exists() for path in (installed, start_link, desktop_link))
    isolate_msi(package, test_copy, unique, title)
    try:
        desktop_option = "1" if arch != "x86" else "0"
        run_msi("/i", test_copy, try_dir / "isolated-install.log", f"INSTALLDIR={installed}", f"QSDESKTOP={desktop_option}")
        assert digest(installed_exe) == digest(executable)
        assert (installed / "About.txt").is_file() and start_link.is_file()
        assert desktop_link.is_file() == (desktop_option == "1")
        installed_exe.unlink()
        run_msi("/fa", test_copy, try_dir / "isolated-repair.log")
        assert digest(installed_exe) == digest(executable)
        print(f"PASS {arch}: isolated install, Start and optional desktop shortcuts, and repair.", flush=True)
    finally:
        product = identity(unique + "ProductCode")
        installed_state = ctypes.windll.msi.MsiQueryProductStateW(product)
        if installed_state in (3, 4, 5):
            run_msi("/x", test_copy, try_dir / "isolated-uninstall.log")
        assert not any(path.exists() for path in (installed_exe, start_link, desktop_link))
        assert [file_snapshot(path) for path in original_paths] == before, "Original Quiet Switch changed"
        print(f"PASS {arch}: isolated uninstall and original Quiet Switch files preserved.", flush=True)


if __name__ == "__main__":
    verify(sys.argv[1], *(Path(path).resolve() for path in sys.argv[2:]))
