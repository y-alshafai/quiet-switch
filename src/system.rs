use crate::model::{self, Device, Devices, State};
use crate::strings::Language;
use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, GetLastError, HANDLE, HWND, SYSTEMTIME},
    Globalization::{GetTimeFormatEx, TIME_NOSECONDS},
    System::{
        Registry::*,
        SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW},
        Threading::{GetExitCodeProcess, WaitForSingleObject},
        Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    },
    UI::{Accessibility::*, Shell::*, WindowsAndMessaging::*},
};
use windows_sys::w;

const PREFS: &str = r"Software\QuietSwitch";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const CONSENT: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn os_wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn wow64() -> bool {
    #[cfg(target_pointer_width = "32")]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
        let mut process = 0;
        let mut native = 0;
        // IsWow64Process can report false for x86 on Windows on Arm.
        unsafe {
            IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) != 0 && process != 0
        }
    }
    #[cfg(target_pointer_width = "64")]
    {
        false
    }
}

fn read_value(root: HKEY, path: &str, name: &str, flags: u32) -> Option<String> {
    let mut value = [0u16; 512];
    let mut bytes = size_of::<[u16; 512]>() as u32;
    let result = unsafe {
        RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ | flags,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != 0 {
        return None;
    }
    let end = value
        .iter()
        .position(|code| *code == 0)
        .unwrap_or(value.len());
    String::from_utf16(&value[..end]).ok()
}

fn write_value(path: &str, name: &str, value: &str) -> Result<(), String> {
    let path = wide(path);
    let name = wide(name);
    let value = wide(value);
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(format!("Windows registry error {result}"))
    }
}

pub fn preference(name: &str) -> String {
    read_value(HKEY_CURRENT_USER, PREFS, name, 0).unwrap_or_default()
}

pub fn save_preference(name: &str, value: &str) -> Result<(), String> {
    write_value(PREFS, name, value)
}

/// A yes-or-no value of the Windows colour settings. Windows treats a missing one as yes.
pub fn theme_flag(name: &str) -> bool {
    let mut value = 1u32;
    let mut bytes = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        );
    }
    value != 0
}

pub fn system_dark() -> bool {
    !theme_flag("AppsUseLightTheme")
}

/// Whether Windows allows animation.
pub fn motion() -> bool {
    let mut on = 1i32;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0);
    }
    on != 0
}

pub fn high_contrast() -> bool {
    let mut value: HIGHCONTRASTW = unsafe { zeroed() };
    value.cbSize = size_of::<HIGHCONTRASTW>() as u32;
    let read = unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, value.cbSize, (&mut value as *mut HIGHCONTRASTW).cast(), 0)
    };
    read != 0 && value.dwFlags & HCF_HIGHCONTRASTON != 0
}

fn startup_command() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|error| error.to_string())?;
    let text = path
        .to_str()
        .ok_or("The executable path could not be read.")?;
    Ok(format!("\"{text}\""))
}

fn registered_for_startup(path: &str) -> bool {
    read_value(HKEY_CURRENT_USER, path, "QuietSwitch", 0)
        .zip(startup_command().ok())
        .is_some_and(|(entry, command)| entry.to_lowercase() == command.to_lowercase())
}

fn startup(path: &str, enabled: bool) -> Result<(), String> {
    if enabled {
        let command = startup_command()?;
        if command.encode_utf16().count() > 260 {
            return Err("Move Quiet Switch to a shorter folder path first.".into());
        }
        write_value(path, "QuietSwitch", &command)
    } else if registered_for_startup(path) {
        let result = unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), w!("QuietSwitch"))
        };
        if result == 0 || result == 2 {
            Ok(())
        } else {
            Err(format!("Windows registry error {result}"))
        }
    } else {
        Ok(())
    }
}

fn privacy_name(device: Device) -> &'static str {
    match device {
        Device::Camera => "webcam",
        Device::Microphone => "microphone",
        _ => unreachable!(),
    }
}

fn privacy_status(device: Device) -> State {
    let view = if wow64() { RRF_SUBKEY_WOW6464KEY } else { 0 };
    read_value(
        HKEY_LOCAL_MACHINE,
        &format!(r"{CONSENT}\{}", privacy_name(device)),
        "Value",
        view,
    )
    .map_or(State::Unavailable, |value| model::consent(&value))
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn privacy_action(device: Device, enabled: bool) -> Result<(), String> {
    let mut buffer = [0u16; 32768];
    let redirected = wow64();
    let length = unsafe {
        if redirected {
            GetWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32)
        } else {
            GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32)
        }
    } as usize;
    if length == 0 || length >= buffer.len() {
        return Err("Windows could not locate its system directory.".into());
    }
    let mut path = PathBuf::from(String::from_utf16_lossy(&buffer[..length]));
    if redirected {
        path.push("Sysnative");
    }
    path.push("SystemSettingsAdminFlows.exe");
    if !path.is_file() {
        return Err("This version of Windows lacks the device-wide privacy action.".into());
    }
    let command = wide(&format!(
        "SetCamSystemGlobal {} {}",
        privacy_name(device),
        u8::from(enabled)
    ));
    let executable = os_wide(path.as_os_str());
    let mut execute: SHELLEXECUTEINFOW = unsafe { zeroed() };
    execute.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    execute.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    execute.lpVerb = w!("runas");
    execute.lpFile = executable.as_ptr();
    execute.lpParameters = command.as_ptr();
    execute.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut execute) } == 0 {
        return match unsafe { GetLastError() } {
            1223 => Err("Administrator approval was canceled.".into()),
            code => Err(format!("Windows privacy settings returned error {code}.")),
        };
    }
    if execute.hProcess.is_null() {
        return Err("Could not start the Windows privacy action.".into());
    }
    let process = Process(execute.hProcess);
    let mut code = 0;
    unsafe {
        if WaitForSingleObject(process.0, u32::MAX) != 0
            || GetExitCodeProcess(process.0, &mut code) == 0
        {
            return Err("Windows did not confirm the requested state.".into());
        }
    }
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "Windows privacy settings returned error 0x{code:08X}."
        ))
    }
}

fn radios() -> windows::core::Result<Vec<Radio>> {
    let radios = Radio::GetRadiosAsync()?.join()?;
    let mut wifi = Vec::new();
    for index in 0..radios.Size()? {
        let radio = radios.GetAt(index)?;
        if radio.Kind()? == RadioKind::WiFi {
            wifi.push(radio);
        }
    }
    Ok(wifi)
}

fn wifi_status() -> State {
    match radios() {
        Ok(radios) => model::combine(radios.iter().map(|radio| match radio.State() {
            Ok(RadioState::On) => State::On,
            Ok(RadioState::Off) => State::Off,
            _ => State::Unavailable,
        })),
        Err(_) => State::Unavailable,
    }
}

fn wifi_action(enabled: bool) -> Result<(), String> {
    let access = Radio::RequestAccessAsync()
        .and_then(|op| op.join())
        .map_err(|e| e.to_string())?;
    if access != RadioAccessStatus::Allowed {
        return Err(format!("Windows denied Wi-Fi control ({access:?})."));
    }
    let radios = radios().map_err(|e| e.to_string())?;
    let states = radios
        .iter()
        .map(Radio::State)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if states.is_empty()
        || states
            .iter()
            .any(|state| !matches!(*state, RadioState::On | RadioState::Off))
    {
        return Err("A controllable Wi-Fi radio is unavailable.".into());
    }
    let target = if enabled {
        RadioState::On
    } else {
        RadioState::Off
    };
    let mut changed = Vec::new();
    for (radio, previous) in radios.iter().zip(states) {
        if previous == target {
            continue;
        }
        if !matches!(
            radio.SetStateAsync(target).and_then(|op| op.join()),
            Ok(RadioAccessStatus::Allowed)
        ) {
            for (changed_radio, old) in changed {
                let _: windows::core::Result<_> =
                    Radio::SetStateAsync(changed_radio, old).and_then(|op| op.join());
            }
            return Err("Windows refused to change one or more Wi-Fi radios.".into());
        }
        changed.push((radio, previous));
    }
    Ok(())
}

pub struct WindowsDevices {
    winrt: bool,
    allow_writes: bool,
}

impl WindowsDevices {
    pub fn new(allow_writes: bool) -> Self {
        Self {
            winrt: unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok(),
            allow_writes,
        }
    }
}

impl Drop for WindowsDevices {
    fn drop(&mut self) {
        if self.winrt {
            unsafe {
                RoUninitialize();
            }
        }
    }
}

impl Devices for WindowsDevices {
    fn read(&mut self, device: Device) -> State {
        match device {
            Device::Wifi if self.winrt => wifi_status(),
            Device::Wifi => State::Unavailable,
            Device::Camera | Device::Microphone => privacy_status(device),
            Device::Startup => State::from_enabled(registered_for_startup(RUN)),
        }
    }

    fn set(&mut self, device: Device, enabled: bool) -> Result<(), String> {
        if !self.allow_writes {
            return Err("Preview mode keeps Windows device settings unchanged.".into());
        }
        match device {
            Device::Wifi if self.winrt => wifi_action(enabled)?,
            Device::Wifi => return Err("A controllable Wi-Fi radio is unavailable.".into()),
            Device::Camera | Device::Microphone => privacy_action(device, enabled)?,
            Device::Startup => startup(RUN, enabled)?,
        }
        for attempt in 0..12 {
            if self.read(device) == State::from_enabled(enabled) {
                return Ok(());
            }
            if attempt < 11 {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        Err("Windows did not confirm the requested state.".into())
    }
}

pub fn open_link(window: HWND, link: &str) -> bool {
    let link = wide(link);
    unsafe {
        ShellExecuteW(
            window,
            w!("open"),
            link.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize
            > 32
    }
}

pub fn local_time(language: Language, after: Duration) -> String {
    let clock = SystemTime::now() + after;
    let seconds = clock
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let ticks = (seconds + 11_644_473_600) * 10_000_000;
    let stamp = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc: SYSTEMTIME = unsafe { zeroed() };
    let mut local: SYSTEMTIME = unsafe { zeroed() };
    let locale = match language {
        Language::English => null(),
        Language::French => w!("fr-FR"),
        Language::Arabic => w!("ar"),
    };
    let mut value = [0u16; 64];
    let len = unsafe {
        if FileTimeToSystemTime(&stamp, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) == 0
        {
            return String::new();
        }
        GetTimeFormatEx(
            locale,
            TIME_NOSECONDS,
            &local,
            null(),
            value.as_mut_ptr(),
            value.len() as i32,
        )
    };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&value[..len as usize - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RegistryFixture(String);

    impl Drop for RegistryFixture {
        fn drop(&mut self) {
            unsafe {
                RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr());
            }
        }
    }

    #[test]
    fn startup_registry_respects_the_current_copy() {
        let run_before = read_value(HKEY_CURRENT_USER, RUN, "QuietSwitch", 0);
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let fixture = RegistryFixture(format!(r"Software\QuietSwitchRustVerification-{unique}"));
        let path = &fixture.0;
        assert!(!registered_for_startup(path));
        startup(path, true).unwrap();
        assert!(registered_for_startup(path));
        startup(path, false).unwrap();
        assert!(!registered_for_startup(path));
        let other = "\"C:\\AnotherCopy.exe\"";
        write_value(path, "QuietSwitch", other).unwrap();
        startup(path, false).unwrap();
        assert_eq!(
            read_value(HKEY_CURRENT_USER, path, "QuietSwitch", 0).as_deref(),
            Some(other)
        );
        assert_eq!(
            read_value(HKEY_CURRENT_USER, RUN, "QuietSwitch", 0),
            run_before
        );
    }

    #[test]
    fn read_windows_settings_without_changing_them() {
        let mut platform = WindowsDevices::new(false);
        assert!(platform.winrt, "Could not initialize Windows Runtime");
        let snapshot = Device::MEDIA.map(|device| platform.read(device));
        for (index, device) in Device::MEDIA.into_iter().enumerate() {
            assert!(platform.set(device, false).is_err());
            assert_eq!(platform.read(device), snapshot[index]);
            println!("{}: {}", device.label(), snapshot[index].label());
        }
    }
}
