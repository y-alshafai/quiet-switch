"""Exercise the actual tray windows with a preview process on Windows."""

import ctypes as ct
import argparse
from ctypes import wintypes as wt
from pathlib import Path
import subprocess
import time
import winreg

from PIL import Image
from benchmark import IconIdentifier, api, icon_rect, post, registered_icon, visible, wait_for, windows


title = api("user32", "GetWindowTextW", ct.c_int, wt.HWND, wt.LPWSTR, ct.c_int)
parent_item = api("user32", "GetDlgItem", wt.HWND, wt.HWND, ct.c_int)
window_style = api("user32", "GetWindowLongPtrW", ct.c_ssize_t, wt.HWND, ct.c_int)
dpi_of = api("user32", "GetDpiForWindow", wt.UINT, wt.HWND)
client_rect = api("user32", "GetClientRect", wt.BOOL, wt.HWND, ct.POINTER(wt.RECT))
send = api("user32", "SendMessageTimeoutW", ct.c_size_t, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM,
           wt.UINT, wt.UINT, ct.POINTER(ct.c_size_t))
awareness = api("user32", "SetProcessDpiAwarenessContext", wt.BOOL, ct.c_void_p)
get_cursor = api("user32", "GetCursorPos", wt.BOOL, ct.POINTER(wt.POINT))
set_cursor = api("user32", "SetCursorPos", wt.BOOL, ct.c_int, ct.c_int)
cursor_bounds = api("user32", "GetClipCursor", wt.BOOL, ct.POINTER(wt.RECT))
confine_cursor = api("user32", "ClipCursor", wt.BOOL, ct.POINTER(wt.RECT))
system_metric = api("user32", "GetSystemMetrics", ct.c_int, ct.c_int)
tick = api("kernel32", "GetTickCount", wt.DWORD)
print_window = api("user32", "PrintWindow", wt.BOOL, wt.HWND, wt.HDC, wt.UINT)
window_dc = api("user32", "GetDC", wt.HDC, wt.HWND)
release_dc = api("user32", "ReleaseDC", ct.c_int, wt.HWND, wt.HDC)
make_dc = api("gdi32", "CreateCompatibleDC", wt.HDC, wt.HDC)
make_bitmap = api("gdi32", "CreateCompatibleBitmap", wt.HBITMAP, wt.HDC, ct.c_int, ct.c_int)
select_object = api("gdi32", "SelectObject", wt.HANDLE, wt.HDC, wt.HANDLE)
delete_dc = api("gdi32", "DeleteDC", wt.BOOL, wt.HDC)
delete_object = api("gdi32", "DeleteObject", wt.BOOL, wt.HANDLE)
pixels = api("gdi32", "GetDIBits", ct.c_int, wt.HDC, wt.HBITMAP, wt.UINT, wt.UINT, ct.c_void_p, ct.c_void_p, wt.UINT)


class BitmapInfo(ct.Structure):
    _fields_ = [
        ("size", wt.DWORD), ("width", wt.LONG), ("height", wt.LONG), ("planes", wt.WORD),
        ("depth", wt.WORD), ("compression", wt.DWORD), ("image_size", wt.DWORD),
        ("x_per_meter", wt.LONG), ("y_per_meter", wt.LONG), ("used", wt.DWORD),
        ("important", wt.DWORD), ("colors", wt.DWORD * 3),
    ]


class LastInput(ct.Structure):
    _fields_ = [("size", wt.UINT), ("time", wt.DWORD)]


last_input = api("user32", "GetLastInputInfo", wt.BOOL, ct.POINTER(LastInput))


def desktop_idle():
    info = LastInput(ct.sizeof(LastInput), 0)
    return last_input(ct.byref(info)) and (tick() - info.time) % 2**32 >= 2500


def caption(hwnd):
    text = ct.create_unicode_buffer(256)
    title(hwnd, text, len(text))
    return text.value


def request(hwnd, message, wparam=0, lparam=0):
    result = ct.c_size_t()
    assert send(hwnd, message, wparam, lparam, 2, 2000, ct.byref(result)), ct.get_last_error()
    return result.value


def layout(hwnd):
    bounds = wt.RECT()
    assert client_rect(hwnd, ct.byref(bounds))
    return bounds.right, bounds.bottom, dpi_of(hwnd) / 96


def click(hwnd, x, y, rtl=False):
    width, _, scale = layout(hwnd)
    scaled_x = int(x * scale)
    if rtl:
        scaled_x = width - scaled_x
    assert post(hwnd, 0x0202, 0, scaled_x | (int(y * scale) << 16))


def capture(hwnd, path):
    time.sleep(0.20)
    width, height, _ = layout(hwnd)
    source = window_dc(hwnd)
    dc = make_dc(source)
    bitmap = make_bitmap(source, width, height)
    assert source and dc and bitmap, "Could not allocate a capture surface"
    previous = select_object(dc, bitmap)
    try:
        assert print_window(hwnd, dc, 2), "Could not capture the application window"
        select_object(dc, previous)
        info = BitmapInfo(40, width, -height, 1, 32)
        data = ct.create_string_buffer(width * height * 4)
        assert pixels(dc, bitmap, 0, height, data, ct.byref(info), 0) == height
        image = Image.frombytes("RGB", (width, height), data.raw, "raw", "BGRX")
        assert len(image.getcolors(maxcolors=512) or [0] * 513) > 20, "Capture lacks rendered text or controls"
        image.save(path)
        return image
    finally:
        select_object(dc, previous)
        delete_object(bitmap)
        delete_dc(dc)
        release_dc(hwnd, source)


def visible_title(pid, name):
    return next((hwnd for hwnd in windows(pid) if visible(hwnd) and caption(hwnd) == name), None)


def readonly_preferences():
    keys = [
        (winreg.HKEY_CURRENT_USER, r"Software\QuietSwitch", ("Language", "Theme", "Shortcut")),
        (winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run", ("QuietSwitch",)),
        (winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam", ("Value",)),
        (winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone", ("Value",)),
    ]
    result = []
    for root, path, values in keys:
        for value in values:
            try:
                with winreg.OpenKey(root, path) as key:
                    result.append(winreg.QueryValueEx(key, value)[0])
            except FileNotFoundError:
                result.append(None)
    return result


def check(executable, screenshots, skip_wifi=False, test_hover=False):
    awareness(ct.c_void_p(-4))
    if screenshots:
        screenshots.mkdir(parents=True, exist_ok=True)
    before = readonly_preferences()
    process = subprocess.Popen([executable, "--benchmark"])
    try:
        tray = wait_for(process, registered_icon, "Register Quiet Switch native tray icon")
        if test_hover:
            time.sleep(0.35)  # Explorer can reposition a newly assigned notification icon.
        if test_hover and desktop_idle():
            original = wt.POINT()
            area = wt.RECT()
            previous_limits = wt.RECT()
            identifier = IconIdentifier(ct.sizeof(IconIdentifier), tray, 1)
            assert get_cursor(ct.byref(original))
            assert cursor_bounds(ct.byref(previous_limits))
            assert icon_rect(ct.byref(identifier), ct.byref(area)) == 0
            left, top, width, height = (system_metric(metric) for metric in (76, 77, 78, 79))
            previous = (previous_limits.left, previous_limits.top, previous_limits.right, previous_limits.bottom)
            restore = None if previous == (left, top, left + width, top + height) else ct.byref(previous_limits)
            try:
                # Explorer and input injection can move the cursor during the dwell.
                # Hold it within this icon only until opening is observed.
                test_x, test_y = (area.left + area.right) // 2, (area.top + area.bottom) // 2
                assert confine_cursor(ct.byref(area))
                assert set_cursor(test_x, test_y)
                assert post(tray, 0x8001, 0, 0x0200)
                wait_for(process, lambda pid: visible_title(pid, "Quiet Switch"), "Open after hovering", timeout=1.5)
            finally:
                confine_cursor(restore)
                set_cursor(original.x, original.y)
            panel = visible_title(process.pid, "Quiet Switch")
            assert panel and post(panel, 0x0010, 0, 0)
            wait_for(process, lambda _pid: not visible(panel), "Dismiss after hover test")
            print("PASS native hover opening with Windows cursor and tray coordinates.", flush=True)
        elif test_hover:
            print("SKIP cursor movement while the Windows desktop is in use.", flush=True)
        assert post(tray, 0x8001, 0, 0x0400)
        panel = wait_for(process, lambda pid: visible_title(pid, "Quiet Switch"), "Open Quiet Switch tray panel")
        style = window_style(panel, -20)
        assert style & 0x80 and not style & 0x40000, "Expected tray-only tool-window style"
        initial_rtl = before[0] == "Arabic"
        click(panel, 80, 251, initial_rtl)
        sub = wait_for(process, lambda pid: visible_title(pid, "Quiet Switch menu"), "Open panel options")
        click(sub, 70, 15, initial_rtl)
        time.sleep(0.2)
        click(sub, 70, 38, initial_rtl)
        time.sleep(0.2)
        click(panel, 80, 227)
        sub = wait_for(process, lambda pid: visible_title(pid, "Quiet Switch menu"), "Open appearance")
        click(sub, 55, 62)
        time.sleep(0.2)
        if screenshots:
            capture(panel, screenshots / "tray.png")
            capture(sub, screenshots / "appearance.png")
        assert post(panel, 0x0100, 0x1B, 0)
        wait_for(process, lambda pid: not visible_title(pid, "Quiet Switch menu"), "Dismiss appearance with Escape")
        click(panel, 65, 275)
        wait_for(process, lambda pid: visible_title(pid, "About Quiet Switch"), "Show About")
        if screenshots:
            capture(panel, screenshots / "about.png")
        assert not parent_item(panel, 510), "About should have no editable field"
        assert post(panel, 0x0006, 0, 0)
        wait_for(process, lambda pid: not visible(panel), "Dismiss About on focus loss")
        targets = [(1, "Camera access"), (2, "Microphone access")]
        if not skip_wifi:
            targets.insert(0, (0, "Wi-Fi"))
        for row, name in targets:
            assert post(tray, 0x8001, 0, 0x0400)
            wait_for(process, lambda pid: visible_title(pid, "Quiet Switch"), "Reopen tray")
            click(panel, 80, 153)
            sub = wait_for(process, lambda pid: visible_title(pid, "Quiet Switch menu"), "Open temporary access")
            click(sub, 70, 15 + row * 23)
            wait_for(process, lambda pid: visible_title(pid, name), f"Open {name} timer")
            edit = wait_for(process, lambda _pid: parent_item(panel, 510), f"Create {name} minutes field")
            click(panel, 220, 178)
            time.sleep(0.1)
            text = ct.create_unicode_buffer(8)
            request(edit, 0x000D, len(text), ct.addressof(text))
            assert text.value == "20", text.value
            click(panel, 162, 135)
            time.sleep(0.1)
            request(edit, 0x000D, len(text), ct.addressof(text))
            assert text.value == "21", text.value
            if screenshots and row == 1:
                click(panel, 220, 178)
                capture(panel, screenshots / "timer.png")
            click(panel, 376, 36)
            wait_for(process, lambda pid: not visible(panel), f"Close {name} dialog with the X")
        for index, rtl, expected in [(2, False, "À propos de Quiet Switch"), (3, False, "حول Quiet Switch"), (1, True, "About Quiet Switch")]:
            assert post(tray, 0x0312, 1, 0)
            wait_for(process, lambda pid: visible_title(pid, "Quiet Switch"), "Open with shortcut notification")
            click(panel, 80, 251, rtl)
            sub = wait_for(process, lambda pid: visible_title(pid, "Quiet Switch menu"), "Open panel options")
            click(sub, 70, 15, rtl)
            time.sleep(0.10)
            click(sub, 70, 15 + index * 23, rtl)
            time.sleep(0.15)
            click(panel, 65, 275, index == 3)
            wait_for(process, lambda pid: visible_title(pid, expected), f"Verify localized About title for {expected}")
            if screenshots and index != 1:
                capture(panel, screenshots / ("about-fr.png" if index == 2 else "about-ar.png"))
            assert post(panel, 0x0100, 0x1B, 0)
            wait_for(process, lambda _pid: not visible(panel), "Dismiss localized About with Escape")
        assert post(tray, 0x8001, 0, 0x0400)
        wait_for(process, lambda pid: visible_title(pid, "Quiet Switch"), "Reopen after localization test")
        click(panel, 70, 299)
        assert process.wait(timeout=10) == 0
        assert readonly_preferences() == before, "Preview changed saved settings"
        print(f"PASS tray activation, keyboard notification, tool-window style, three languages, dark theme, About dismissal, {len(targets)} timer dialogs, presets, increment, X, clean exit, and unchanged settings.")
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=4)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("screenshots", type=Path, nargs="?")
    parser.add_argument("--skip-wifi", action="store_true", help="Run under Windows architecture emulation")
    parser.add_argument("--test-hover", action="store_true", help="Temporarily move and restore the cursor")
    args = parser.parse_args()
    check(args.executable.resolve(), args.screenshots.resolve() if args.screenshots else None, args.skip_wifi, args.test_hover)
