use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Unavailable,
    Off,
    On,
    Mixed,
}

impl State {
    pub fn from_enabled(enabled: bool) -> Self {
        if enabled { Self::On } else { Self::Off }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unavailable => "Unavailable",
            Self::Off => "Off",
            Self::On => "On",
            Self::Mixed => "Mixed",
        }
    }

    pub fn toggle(self) -> Option<bool> {
        match self {
            Self::Off => Some(true),
            Self::On | Self::Mixed => Some(false),
            Self::Unavailable => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Wifi,
    Camera,
    Microphone,
    Startup,
}

impl Device {
    pub const MEDIA: [Self; 3] = [Self::Wifi, Self::Camera, Self::Microphone];
    pub const ALL: [Self; 4] = [Self::Wifi, Self::Camera, Self::Microphone, Self::Startup];

    pub fn label(self) -> &'static str {
        [
            "Wi-Fi",
            "Camera access",
            "Microphone access",
            "Start with Windows",
        ][self as usize]
    }

    pub fn settings(self) -> &'static str {
        [
            "ms-settings:network-wifi",
            "ms-settings:privacy-webcam",
            "ms-settings:privacy-microphone",
            "ms-settings:startupapps",
        ][self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Timer {
    pub end: Instant,
    pub armed: bool,
}

#[derive(Default)]
pub struct Model {
    pub states: [State; 4],
    pub restore: [bool; 3],
    pub timers: [Option<Timer>; 3],
}

impl Model {
    pub fn apply(&mut self, answer: &Answer, now: Instant) {
        self.states = answer.states;
        for &(device, change) in &answer.changes {
            let index = device as usize;
            match change {
                Change::Untimed => {
                    if let Some(timer) = self.timers.get_mut(index) {
                        *timer = None;
                        self.restore[index] = false;
                    }
                }
                Change::RestoreEligible => {
                    self.restore[index] = self.timers[index].is_none();
                    self.timers[index] = None;
                }
                Change::CancelTimer => self.timers[index] = None,
                Change::Timed(minutes) => {
                    self.restore[index] = false;
                    self.timers[index] = Some(Timer {
                        end: now + Duration::from_secs(u64::from(minutes) * 60),
                        armed: true,
                    });
                }
                Change::ExpiryFailed => {
                    if let Some(timer) = &mut self.timers[index] {
                        timer.armed = false;
                    }
                }
            }
        }
    }

    pub fn timed_devices(&self) -> Vec<Device> {
        Device::MEDIA
            .into_iter()
            .filter(|d| self.timers[*d as usize].is_some())
            .collect()
    }
}

#[derive(Debug)]
pub enum Operation {
    Read,
    Toggle(Device),
    Privacy,
    Restore(Vec<Device>),
    Temporary(Device, u16),
    End(Vec<Device>, bool),
}

impl Operation {
    pub fn changing(&self) -> bool {
        !matches!(self, Self::Read)
    }
}

pub trait Devices {
    fn read(&mut self, device: Device) -> State;
    fn set(&mut self, device: Device, enabled: bool) -> Result<(), String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Untimed,
    RestoreEligible,
    CancelTimer,
    Timed(u16),
    ExpiryFailed,
}

#[derive(Debug)]
pub struct Answer {
    pub states: [State; 4],
    pub changes: Vec<(Device, Change)>,
    pub error: Option<(Device, String)>,
    pub notice: Option<&'static str>,
    pub exit: bool,
}

fn set_if_needed(
    devices: &mut impl Devices,
    device: Device,
    enabled: bool,
) -> Result<bool, String> {
    let current = devices.read(device);
    if current == State::from_enabled(enabled) {
        return Ok(false);
    }
    if current == State::Unavailable || (enabled && current == State::Mixed) {
        return Err("Unavailable".into());
    }
    devices.set(device, enabled)?;
    Ok(true)
}

pub fn execute(devices: &mut impl Devices, operation: Operation) -> Answer {
    let mut changes = Vec::new();
    let mut error = None;
    let mut notice = None;
    let mut exit = false;
    let mut record = |device, result: Result<Change, String>, expiry| match result {
        Ok(change) => changes.push((device, change)),
        Err(message) => {
            if expiry {
                changes.push((device, Change::ExpiryFailed));
            }
            if error.is_none() {
                error = Some((device, message));
            }
        }
    };
    match operation {
        Operation::Read => {}
        Operation::Toggle(device) => {
            let result = devices
                .read(device)
                .toggle()
                .ok_or_else(|| "Unavailable".into())
                .and_then(|enabled| devices.set(device, enabled))
                .map(|()| Change::Untimed);
            record(device, result, false);
        }
        Operation::Privacy => {
            for device in [Device::Camera, Device::Microphone] {
                let result = set_if_needed(devices, device, false).map(|changed| {
                    if changed {
                        Change::RestoreEligible
                    } else {
                        Change::CancelTimer
                    }
                });
                record(device, result, false);
            }
            notice = Some("Privacy mode applied");
        }
        Operation::Restore(targets) => {
            for device in targets {
                let result = set_if_needed(devices, device, true).map(|_| Change::Untimed);
                record(device, result, false);
            }
            notice = Some("Privacy mode undone");
        }
        Operation::Temporary(device, minutes) => {
            assert!((1..=1440).contains(&minutes) && device != Device::Startup);
            let result = set_if_needed(devices, device, true).map(|_| Change::Timed(minutes));
            record(device, result, false);
        }
        Operation::End(targets, exit_after) => {
            for device in targets {
                let result = set_if_needed(devices, device, false).map(|_| Change::CancelTimer);
                record(device, result, true);
            }
            exit = exit_after;
        }
    }
    let states = Device::ALL.map(|device| devices.read(device));
    Answer {
        states,
        changes,
        exit: exit && error.is_none(),
        notice,
        error,
    }
}

pub fn combine(values: impl IntoIterator<Item = State>) -> State {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return State::Unavailable;
    };
    values.fold(first, |status, next| match (status, next) {
        (State::Unavailable, _) | (_, State::Unavailable) => State::Unavailable,
        _ if status == next => status,
        _ => State::Mixed,
    })
}

pub fn consent(value: &str) -> State {
    match value {
        "Allow" => State::On,
        "Deny" => State::Off,
        _ => State::Unavailable,
    }
}

pub fn minutes(text: &str) -> Option<u16> {
    let mut value = 0u16;
    for symbol in text.trim().chars() {
        let digit = match symbol {
            '0'..='9' => symbol as u16 - '0' as u16,
            '٠'..='٩' => symbol as u16 - '٠' as u16,
            '۰'..='۹' => symbol as u16 - '۰' as u16,
            _ => return None,
        };
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    (1..=1440).contains(&value).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        values: [State; 4],
        failure: Option<Device>,
    }

    impl Devices for Mock {
        fn read(&mut self, device: Device) -> State {
            self.values[device as usize]
        }
        fn set(&mut self, device: Device, enabled: bool) -> Result<(), String> {
            if self.failure == Some(device) {
                return Err("Simulated failure".into());
            }
            self.values[device as usize] = State::from_enabled(enabled);
            Ok(())
        }
    }

    #[test]
    fn privacy_undo_restores_only_verified_untimed_changes() {
        let mut platform = Mock {
            values: [State::On; 4],
            failure: Some(Device::Microphone),
        };
        let mut model = Model::default();
        let now = Instant::now();
        let answer = execute(&mut platform, Operation::Privacy);
        assert_eq!(answer.error.as_ref().unwrap().0, Device::Microphone);
        assert_eq!(answer.states, [State::On, State::Off, State::On, State::On]);
        model.apply(&answer, now);
        assert_eq!(model.restore, [false, true, false]);
        let answer = execute(&mut platform, Operation::Restore(vec![Device::Camera]));
        model.apply(&answer, now);
        assert_eq!(model.states, [State::On; 4]);
        assert_eq!(model.restore, [false; 3]);
        model.apply(
            &execute(&mut platform, Operation::Temporary(Device::Camera, 5)),
            now,
        );
        model.apply(&execute(&mut platform, Operation::Privacy), now);
        assert!(model.timers[1].is_none());
        assert!(!model.restore[1]);
    }

    #[test]
    fn all_three_timers_can_be_updated_and_ended() {
        let mut platform = Mock {
            values: [State::Off; 4],
            failure: None,
        };
        let mut model = Model::default();
        let now = Instant::now();
        for device in Device::MEDIA {
            model.apply(
                &execute(&mut platform, Operation::Temporary(device, 5)),
                now,
            );
            model.apply(
                &execute(&mut platform, Operation::Temporary(device, 20)),
                now,
            );
            assert_eq!(model.states[device as usize], State::On);
            assert_eq!(
                model.timers[device as usize].unwrap().end - now,
                Duration::from_secs(1200)
            );
        }
        let answer = execute(&mut platform, Operation::End(model.timed_devices(), true));
        assert!(answer.exit);
        model.apply(&answer, now);
        assert!(model.timed_devices().is_empty());
        assert_eq!(model.states, [State::Off; 4]);
    }

    #[test]
    fn failed_expiry_retains_timer_for_manual_retry_and_blocks_exit() {
        let mut platform = Mock {
            values: [State::On; 4],
            failure: None,
        };
        let mut model = Model::default();
        model.apply(
            &execute(&mut platform, Operation::Temporary(Device::Wifi, 1)),
            Instant::now(),
        );
        platform.failure = Some(Device::Wifi);
        let answer = execute(&mut platform, Operation::End(model.timed_devices(), true));
        assert!(!answer.exit);
        model.apply(&answer, Instant::now());
        assert!(!model.timers[0].unwrap().armed);
        assert_eq!(model.timed_devices(), vec![Device::Wifi]);
    }

    #[test]
    fn refresh_toggle_and_settings_mapping() {
        let mut platform = Mock {
            values: [State::Off; 4],
            failure: None,
        };
        assert!(!Operation::Read.changing());
        assert!(Operation::Toggle(Device::Wifi).changing());
        assert_eq!(
            execute(&mut platform, Operation::Read).states,
            [State::Off; 4]
        );
        assert_eq!(
            execute(&mut platform, Operation::Toggle(Device::Startup)).states[3].label(),
            "On"
        );
        assert_eq!(Device::Startup.label(), "Start with Windows");
        assert_eq!(Device::Wifi.settings(), "ms-settings:network-wifi");
        assert_eq!(
            execute(&mut platform, Operation::Privacy).notice,
            Some("Privacy mode applied")
        );
    }

    #[test]
    fn values_validate_and_translate() {
        use crate::strings::Language;
        assert_eq!(minutes("١٤٤٠"), Some(1440));
        assert_eq!(minutes("۵"), Some(5));
        assert_eq!(minutes("1441"), None);
        assert_eq!(minutes(""), None);
        assert_eq!(combine([State::Off, State::On]), State::Mixed);
        assert_eq!(
            combine([State::Off, State::Unavailable]),
            State::Unavailable
        );
        assert_eq!(consent("Deny"), State::Off);
        assert_eq!(Language::French.text("Camera access"), "Accès à la caméra");
        assert!(Language::from_preference("Arabic").rtl());
        assert_eq!(Language::Arabic.preference(), "Arabic");
    }
}
