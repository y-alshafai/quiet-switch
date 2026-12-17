"""Verify the ZIPs, MSI architecture, and live cabinet payloads in Linux Docker."""

import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
from zipfile import ZipFile


FILES = {"QuietSwitch.exe", "README.md", "About.txt", "LICENSE", "Third-Party-Notices.txt"}
PREFIX = "Quiet-Switch-Rust-0.1"


def arch_of(data):
    pe, = struct.unpack_from("<I", data, 0x3C)
    assert data[pe:pe + 4] == b"PE\0\0"
    return struct.unpack_from("<H", data, pe + 4)[0]


for arch, machine, label in [("ARM64", 0xAA64, "Arm64"), ("x64", 0x8664, "x64"), ("x86", 0x014C, "Intel")]:
    portable = Path(f"/release/{PREFIX}-Portable-{arch}.zip")
    installer = Path(f"/release/{PREFIX}-Setup-{arch}.msi")
    summary = subprocess.check_output(["msiinfo", "suminfo", installer], text=True)
    assert f"{label};1033" in summary, summary
    controls = subprocess.check_output(["msiinfo", "export", installer, "Control"], text=True)
    for required in ("Create a desktop shortcut", "Open Quiet Switch", "Read about Quiet Switch", "Artwork"):
        assert required in controls, required
    with tempfile.TemporaryDirectory() as extraction, ZipFile(portable) as archive:
        assert archive.testzip() is None
        assert set(archive.namelist()) == FILES
        subprocess.run(["msiextract", "-C", extraction, installer], check=True, stdout=subprocess.DEVNULL)
        extracted = {path.name: path for path in Path(extraction).rglob("*") if path.is_file()}
        assert set(extracted) == FILES, extracted
        for name in FILES:
            assert extracted[name].read_bytes() == archive.read(name), name
        executable = archive.read("QuietSwitch.exe")
        assert arch_of(executable) == machine
        print(f"PASS {arch}: MSI template, wizard options, ZIP CRC, PE architecture, and all five payload files. SHA-256 {hashlib.sha256(executable).hexdigest()}")
