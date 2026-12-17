"""Compare two ARM64 tray apps using the same notification-area callback."""

import argparse
import ctypes as ct
from ctypes import wintypes as wt
import json
import os
from pathlib import Path
import statistics
import struct
import subprocess
import tempfile
import time


def api(library, name, result, *arguments):
    function = getattr(ct.WinDLL(library, use_last_error=True), name)
    function.restype, function.argtypes = result, arguments
    return function


class IconIdentifier(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("window", wt.HWND), ("icon", wt.UINT), ("guid", ct.c_ubyte * 16)]


class Memory(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("faults", wt.DWORD)] + [
        (name, ct.c_size_t)
        for name in ("peak_ws", "ws", "peak_paged", "paged", "peak_nonpaged", "nonpaged",
                     "committed", "peak_committed", "private")
    ]


enum_callback = ct.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
enum_windows = api("user32", "EnumWindows", wt.BOOL, enum_callback, wt.LPARAM)
get_pid = api("user32", "GetWindowThreadProcessId", wt.DWORD, wt.HWND, ct.POINTER(wt.DWORD))
visible = api("user32", "IsWindowVisible", wt.BOOL, wt.HWND)
post = api("user32", "PostMessageW", wt.BOOL, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
icon_rect = api("shell32", "Shell_NotifyIconGetRect", ct.c_long, ct.POINTER(IconIdentifier), ct.POINTER(wt.RECT))
memory_info = api("psapi", "GetProcessMemoryInfo", wt.BOOL, wt.HANDLE, ct.POINTER(Memory), wt.DWORD)
process_times = api("kernel32", "GetProcessTimes", wt.BOOL, wt.HANDLE, *([ct.POINTER(wt.FILETIME)] * 4))


def windows(pid):
    matches = []

    @enum_callback
    def collect(hwnd, _):
        owner = wt.DWORD()
        get_pid(hwnd, ct.byref(owner))
        if owner.value == pid:
            matches.append(hwnd)
        return True

    enum_windows(collect, 0)
    return matches


def registered_icon(pid):
    for window in windows(pid):
        identifier = IconIdentifier(ct.sizeof(IconIdentifier), window, 1)
        if icon_rect(ct.byref(identifier), ct.byref(wt.RECT())) == 0:
            return window
    return None


def visible_panel(pid):
    return next((window for window in windows(pid) if visible(window)), None)


def wait_for(process, probe, label, timeout=16):
    deadline = time.perf_counter() + timeout
    while time.perf_counter() < deadline:
        if result := probe(process.pid):
            return result
        if process.poll() is not None:
            raise RuntimeError(f"{label}: process exited {process.returncode}")
        time.sleep(0.001)
    raise TimeoutError(f"{label}: windows found {windows(process.pid)}")


def stats(process):
    times = (wt.FILETIME * 4)()
    if not process_times(int(process._handle), *(ct.byref(value) for value in times)):
        raise ct.WinError(ct.get_last_error())
    cpu = sum((value.dwHighDateTime << 32) + value.dwLowDateTime for value in times[2:]) / 10_000
    memory = Memory()
    memory.size = ct.sizeof(memory)
    if not memory_info(int(process._handle), ct.byref(memory), memory.size):
        raise ct.WinError(ct.get_last_error())
    return cpu, memory.ws / 2**20, memory.private / 2**20


def sample(process, seconds):
    start, *_ = stats(process)
    started_at = time.perf_counter()
    time.sleep(seconds)
    end, working, private = stats(process)
    return {"cpu_ms_per_s": (end - start) / (time.perf_counter() - started_at),
            "working_set_mib": working, "private_mib": private}


def run(executable, cache, seconds=0, arguments=()):
    env = dict(os.environ, DOTNET_BUNDLE_EXTRACT_BASE_DIR=str(cache))
    start = time.perf_counter()
    process = subprocess.Popen([executable, *arguments], env=env)
    tray = None
    try:
        tray = wait_for(process, registered_icon, "Tray registration")
        result = {"startup_ms": (time.perf_counter() - start) * 1000}
        if seconds:
            time.sleep(1)
            result["idle"] = sample(process, seconds)
        start = time.perf_counter()
        # Send the real notification-area NIN_SELECT callback to this trial's window only.
        if not post(tray, 0x8001, 0, 0x0400):
            raise ct.WinError(ct.get_last_error())
        wait_for(process, visible_panel, "Tray panel")
        result["open_ms"] = (time.perf_counter() - start) * 1000
        if seconds:
            time.sleep(1)
            result["open"] = sample(process, seconds)
            if not visible_panel(process.pid):
                raise RuntimeError("The tray panel closed during sampling")
        return result
    finally:
        if tray and process.poll() is None:
            post(tray, 0x0010, 0, 0)
            try:
                process.wait(timeout=1)
            except subprocess.TimeoutExpired:
                pass
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=4)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--warm", type=int, default=9)
    parser.add_argument("--fresh", type=int, default=3)
    parser.add_argument("--samples", type=int, default=3)
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--arg", action="append", default=[])
    parser.add_argument("--arch", choices=("ARM64", "x64", "x86"), default="ARM64")
    args = parser.parse_args()
    executable = args.executable.resolve()
    with executable.open("rb") as stream:
        stream.seek(0x3c)
        header, = struct.unpack("<I", stream.read(4))
        stream.seek(header)
        machine = {"ARM64": 0xAA64, "x64": 0x8664, "x86": 0x014C}[args.arch]
        assert stream.read(6) == b"PE\0\0" + struct.pack("<H", machine), f"Expected a {args.arch} executable"
    args.output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=args.output.parent, prefix="cache-") as directory:
        cache = Path(directory)
        data = {"size_bytes": executable.stat().st_size, "fresh": [], "warm": [], "performance": []}
        jobs = [("fresh", args.fresh), ("warm", args.warm), ("performance", args.samples)]
        for phase, count in jobs:
            if phase == "warm":
                run(executable, cache / "warm", arguments=args.arg)
            for n in range(count):
                path = cache / (f"fresh-{n}" if phase == "fresh" else "warm")
                row = run(executable, path, args.seconds if phase == "performance" else 0, args.arg)
                data[phase].append(row)
                print(phase, n + 1, json.dumps(row), flush=True)
                time.sleep(0.25)
        args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        for phase in ("fresh", "warm"):
            if data[phase]:
                print(phase, "startup median", statistics.median(row["startup_ms"] for row in data[phase]))


if __name__ == "__main__":
    main()
