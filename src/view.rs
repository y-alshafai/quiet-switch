use crate::model::{Device, Model, State, minutes};
use crate::paint::{BoxRect, Canvas, Font};
use crate::strings::Language;
use crate::system::local_time;
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::{DT_END_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn from_preference(value: &str) -> Self {
        match value {
            "Light" => Self::Light,
            "Dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn preference(self) -> &'static str {
        ["System", "Light", "Dark"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shortcut {
    #[default]
    Off,
    CtrlAltQ,
    CtrlShiftQ,
}

impl Shortcut {
    pub fn from_preference(value: &str) -> Self {
        match value {
            "CtrlAltQ" => Self::CtrlAltQ,
            "CtrlShiftQ" => Self::CtrlShiftQ,
            _ => Self::Off,
        }
    }

    pub fn preference(self) -> &'static str {
        ["Off", "CtrlAltQ", "CtrlShiftQ"][self as usize]
    }
    pub fn label(self) -> &'static str {
        ["Off", "Ctrl + Alt + Q", "Ctrl + Shift + Q"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Temporary,
    Appearance,
    Panel,
    Language,
    Shortcut,
    Settings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Tray,
    About,
    Duration(Device),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Toggle(Device),
    Privacy,
    Restore,
    Open(Menu),
    Back,
    About,
    Exit,
    Close,
    Github,
    Timer(Device),
    Preset(u16),
    Adjust(i16),
    Start,
    End,
    Pin,
    Settings(Device),
    Theme(Theme),
    Language(Language),
    Shortcut(Shortcut),
    Edit,
}

#[derive(Clone)]
pub struct Item {
    pub area: BoxRect,
    pub text: String,
    pub action: Option<Action>,
    pub enabled: bool,
    checked: bool,
    state: Option<State>,
}

impl Item {
    fn new(area: BoxRect, text: impl Into<String>, action: Action) -> Self {
        Self {
            area,
            text: text.into(),
            action: Some(action),
            enabled: true,
            checked: false,
            state: None,
        }
    }

    fn divider(y: i32, width: i32) -> Self {
        Self {
            area: BoxRect::new(15, y, width - 30, 1),
            text: String::new(),
            action: None,
            enabled: false,
            checked: false,
            state: None,
        }
    }
}

pub struct View<'a> {
    pub language: Language,
    pub theme: Theme,
    pub shortcut: Shortcut,
    pub pinned: bool,
    pub model: &'a Model,
    pub changing: bool,
    pub shown_states: bool,
    pub notice: Option<(&'a str, Option<Device>)>,
    pub duration_text: &'a str,
    pub scroll: i32,
}

impl View<'_> {
    fn t(&self, label: &'static str) -> &'static str {
        self.language.text(label)
    }

    fn tray_width(&self) -> i32 {
        if self.language == Language::French {
            299
        } else {
            269
        }
    }

    pub fn tray(&self) -> (i32, i32, Vec<Item>) {
        let width = self.tray_width();
        let mut list = Vec::new();
        let mut y = 7;
        if let Some((notice, target)) = self.notice {
            let mut item = Item::new(
                BoxRect::new(9, y, width - 18, 30),
                notice,
                Action::Settings(Device::Wifi),
            );
            item.action = target.map(Action::Settings);
            item.enabled = target.is_some();
            list.push(item);
            y += 33;
        }
        let toggle = |device, y| {
            let state = self.model.states[device as usize];
            let mut item = Item::new(
                BoxRect::new(9, y, width - 18, 35),
                self.t(Device::label(device)),
                Action::Toggle(device),
            );
            item.enabled = state.toggle().is_some() && !self.changing;
            item.state = Some(state);
            item
        };
        for device in Device::MEDIA {
            list.push(toggle(device, y));
            y += 35;
        }
        list.push(Item::divider(y + 3, width));
        y += 7;
        let line = |text, y, action, enabled| {
            let mut item = Item::new(BoxRect::new(10, y, width - 20, 24), self.t(text), action);
            item.enabled = enabled;
            item
        };
        list.push(line("Privacy mode", y, Action::Privacy, !self.changing));
        y += 24;
        if self.model.restore.iter().any(|value| *value) {
            list.push(line(
                "Undo privacy mode",
                y,
                Action::Restore,
                !self.changing,
            ));
            y += 24;
        }
        list.push(line(
            "Temporary access",
            y,
            Action::Open(Menu::Temporary),
            !self.changing,
        ));
        y += 24;
        list.push(Item::divider(y + 3, width));
        y += 7;
        list.push(toggle(Device::Startup, y));
        y += 35;
        list.push(Item::divider(y + 3, width));
        y += 7;
        for (text, action, enabled) in [
            ("Appearance", Action::Open(Menu::Appearance), true),
            ("Panel options", Action::Open(Menu::Panel), true),
            ("About", Action::About, true),
            ("Exit Quiet Switch", Action::Exit, !self.changing),
        ] {
            list.push(line(text, y, action, enabled));
            y += 24;
        }
        (width, y + 9, list)
    }

    pub fn submenu(&self, menu: Menu) -> (i32, i32, Vec<Item>) {
        let mut items: Vec<(String, Action, bool, bool)> = Vec::new();
        let mut add = |title: &'static str, action, checked| {
            items.push((self.t(title).into(), action, checked, true));
        };
        let width = match menu {
            Menu::Appearance => {
                for theme in [Theme::System, Theme::Light, Theme::Dark] {
                    add(
                        theme.preference(),
                        Action::Theme(theme),
                        self.theme == theme,
                    );
                }
                113
            }
            Menu::Panel => {
                add("Language", Action::Open(Menu::Language), false);
                add("Keyboard shortcut", Action::Open(Menu::Shortcut), false);
                add(
                    if self.pinned {
                        "Unpin panel"
                    } else {
                        "Pin panel open"
                    },
                    Action::Pin,
                    self.pinned,
                );
                add("Open Windows Settings", Action::Open(Menu::Settings), false);
                if self.language == Language::French {
                    236
                } else {
                    202
                }
            }
            Menu::Language => {
                add("Language", Action::Back, false);
                for (language, name) in [
                    (Language::English, "English"),
                    (Language::French, "Français"),
                    (Language::Arabic, "العربية"),
                ] {
                    add(name, Action::Language(language), self.language == language);
                }
                172
            }
            Menu::Shortcut => {
                add("Keyboard shortcut", Action::Back, false);
                for value in [Shortcut::Off, Shortcut::CtrlAltQ, Shortcut::CtrlShiftQ] {
                    add(
                        value.label(),
                        Action::Shortcut(value),
                        self.shortcut == value,
                    );
                }
                185
            }
            Menu::Settings => {
                add("Open Windows Settings", Action::Back, false);
                for device in Device::MEDIA {
                    add(device.label(), Action::Settings(device), false);
                }
                if self.language == Language::French {
                    236
                } else {
                    202
                }
            }
            Menu::Temporary => {
                for device in Device::MEDIA {
                    let caption = self.t(device.label());
                    let timer = self.model.timers[device as usize];
                    let title = timer.map_or_else(
                        || caption.into(),
                        |timer| {
                            let time = local_time(
                                self.language,
                                timer.end.saturating_duration_since(Instant::now()),
                            );
                            self.t("{0} until {1}")
                                .replace("{0}", caption)
                                .replace("{1}", &time)
                        },
                    );
                    let available =
                        matches!(self.model.states[device as usize], State::On | State::Off);
                    items.push((
                        title,
                        Action::Timer(device),
                        false,
                        !self.changing && (available || timer.is_some()),
                    ));
                }
                if self.language == Language::French {
                    257
                } else {
                    230
                }
            }
        };
        let height = items.len() as i32 * 23 + 8;
        let items = items
            .into_iter()
            .enumerate()
            .map(|(index, (title, action, checked, enabled))| {
                let mut item = Item::new(
                    BoxRect::new(4, 4 + index as i32 * 23, width - 8, 23),
                    title,
                    action,
                );
                item.checked = checked;
                item.enabled = enabled;
                item
            })
            .collect();
        (width, height, items)
    }

    pub fn about_height(&self) -> i32 {
        match self.language {
            Language::English => 344,
            Language::French => 372,
            Language::Arabic => 353,
        }
    }

    fn github_top(&self) -> i32 {
        self.about_height() - 48 - self.scroll
    }

    pub fn page(&self, page: Page) -> (i32, i32, Vec<Item>) {
        match page {
            Page::Tray => self.tray(),
            Page::About => {
                let width = 524;
                let close = Item::new(BoxRect::new(width - 49, 18, 30, 35), "", Action::Close);
                let github = Item::new(
                    BoxRect::new(23, self.github_top(), width - 46, 26),
                    self.t("Quiet Switch on GitHub"),
                    Action::Github,
                );
                (width, self.about_height(), vec![close, github])
            }
            Page::Duration(device) => {
                let active = self.model.timers[device as usize].is_some();
                let width = 412;
                let mut items = vec![
                    Item::new(BoxRect::new(width - 49, 18, 30, 35), "", Action::Close),
                    Item::new(BoxRect::new(24, 121, 31, 29), "−", Action::Adjust(-1)),
                    Item::new(BoxRect::new(65, 120, 72, 30), "", Action::Edit),
                    Item::new(BoxRect::new(147, 121, 33, 29), "+", Action::Adjust(1)),
                ];
                for (index, value) in [5, 10, 20, 30].into_iter().enumerate() {
                    let mut item = Item::new(
                        BoxRect::new(24 + index as i32 * 84, 164, 73, 32),
                        value.to_string(),
                        Action::Preset(value),
                    );
                    item.checked = minutes(self.duration_text) == Some(value);
                    items.push(item);
                }
                if active {
                    items.push(Item::new(
                        BoxRect::new(181, 243, 89, 32),
                        self.t("End now"),
                        Action::End,
                    ));
                }
                let mut start = Item::new(
                    BoxRect::new(279, 243, 109, 32),
                    self.t(if active {
                        "Update timer"
                    } else {
                        "Start timer"
                    }),
                    Action::Start,
                );
                start.enabled = !self.changing && minutes(self.duration_text).is_some();
                items.push(start);
                (width, 299, items)
            }
        }
    }

    pub fn draw_menu(&self, canvas: &Canvas, items: &[Item], selection: Option<usize>, sub: bool) {
        canvas.surface(if sub { 13 } else { 18 });
        for (index, item) in items.iter().enumerate() {
            let p = canvas.palette;
            let bounds = canvas.mirror(item.area);
            if item.area.h == 1 {
                canvas.line(
                    &[(bounds.x, bounds.y), (bounds.x + bounds.w, bounds.y)],
                    p.border,
                    1,
                );
                continue;
            }
            if selection == Some(index) && item.action.is_some() {
                canvas.round(bounds, 9, p.hover, None);
            }
            let Some(action) = item.action else {
                canvas.label(
                    &item.text,
                    BoxRect::new(15, bounds.y, bounds.w - 8, bounds.h),
                    Font::Body,
                    p.muted,
                );
                continue;
            };
            let text_color = if item.enabled { p.text } else { p.muted };
            if let Some(state) = item.state {
                let Action::Toggle(device) = action else {
                    continue;
                };
                canvas.device_icon(BoxRect::new(17, item.area.y + 10, 15, 15), device);
                canvas.label(
                    &item.text,
                    BoxRect::new(40, item.area.y, canvas.width - 163, item.area.h),
                    Font::Body,
                    text_color,
                );
                let status = if self.changing {
                    self.t("Changing…")
                } else if self.shown_states {
                    self.t(state.label())
                } else {
                    "…"
                };
                let status_area = canvas.mirror(BoxRect::new(
                    canvas.width - 120,
                    item.area.y,
                    65,
                    item.area.h,
                ));
                canvas.text(
                    status,
                    status_area,
                    Font::Body,
                    p.muted,
                    DT_VCENTER
                        | DT_SINGLELINE
                        | DT_END_ELLIPSIS
                        | if canvas.rtl { 0 } else { DT_RIGHT },
                );
                canvas.switch(
                    BoxRect::new(canvas.width - 48, item.area.y + 9, 32, 16),
                    state,
                );
                continue;
            }
            let left = if sub { 32 } else { 40 };
            canvas.label(
                &item.text,
                BoxRect::new(left, item.area.y, canvas.width - left - 23, item.area.h),
                Font::Body,
                text_color,
            );
            let mid = item.area.y + item.area.h / 2;
            if matches!(action, Action::Open(_)) {
                let arrow = canvas.mirror(BoxRect::new(canvas.width - 23, mid, 6, 1));
                let tip = if canvas.rtl { arrow.x } else { arrow.x + 5 };
                let start = if canvas.rtl { arrow.x + 5 } else { arrow.x };
                canvas.line(
                    &[(start, mid - 4), (tip, mid), (start, mid + 4)],
                    p.muted,
                    1,
                );
            } else if item.checked || action == Action::Back {
                let check = canvas.mirror(BoxRect::new(9, mid, 11, 1));
                if action == Action::Back {
                    canvas.line(
                        &[
                            (check.x + 6, mid - 4),
                            (check.x + 2, mid),
                            (check.x + 6, mid + 4),
                        ],
                        p.muted,
                        1,
                    );
                } else {
                    canvas.line(
                        &[
                            (check.x, mid),
                            (check.x + 3, mid + 3),
                            (check.x + 9, mid - 4),
                        ],
                        p.muted,
                        1,
                    );
                }
            }
        }
    }

    pub fn draw_dialog(
        &self,
        canvas: &Canvas,
        page: Page,
        items: &[Item],
        selection: Option<usize>,
    ) {
        canvas.surface(20);
        let p = canvas.palette;
        let heading = match page {
            Page::Duration(device) => self.t(device.label()),
            _ => "Quiet Switch",
        };
        canvas.label(
            heading,
            BoxRect::new(24, 18, canvas.width - 83, 37),
            Font::Title,
            p.text,
        );
        if let Some(close) = items.first() {
            let r = canvas.mirror(close.area);
            let (x, y) = (r.x + 10, r.y + 13);
            canvas.line(&[(x, y), (x + 11, y + 11)], p.text, 2);
            canvas.line(&[(x + 11, y), (x, y + 11)], p.text, 2);
        }
        if page == Page::About {
            self.draw_about(canvas, items, selection);
            return;
        }
        canvas.label(
            self.t("Access turns off when the timer ends. Keep Quiet Switch running."),
            BoxRect::new(24, 56, canvas.width - 48, 25),
            Font::Body,
            p.muted,
        );
        canvas.label(
            self.t("Minutes"),
            BoxRect::new(24, 91, canvas.width - 48, 26),
            Font::Body,
            p.text,
        );
        let caption = minutes(self.duration_text).map_or_else(
            || self.t("Enter a duration from 1 to 1440 minutes.").into(),
            |value| {
                let time = local_time(self.language, Duration::from_secs(u64::from(value) * 60));
                self.t("Ends around {0}").replace("{0}", &time)
            },
        );
        canvas.label(
            &caption,
            BoxRect::new(24, 201, canvas.width - 48, 28),
            Font::Body,
            p.muted,
        );
        for (index, item) in items.iter().enumerate().skip(1) {
            let bounds = canvas.mirror(item.area);
            let primary = item.action == Some(Action::Start) && item.enabled || item.checked;
            let base = if primary { p.on } else { p.hover };
            let top = if selection == Some(index) {
                brighten(base, 25)
            } else {
                brighten(base, 12)
            };
            canvas.round(bounds, item.area.h / 2, base, None);
            if item.action != Some(Action::Edit) {
                canvas.gradient(bounds, item.area.h / 2, top, base, item.area.h);
                canvas.centered(
                    &item.text,
                    bounds,
                    if primary {
                        p.thumb
                    } else if item.enabled {
                        p.text
                    } else {
                        p.muted
                    },
                );
            }
        }
    }

    fn draw_about(&self, canvas: &Canvas, items: &[Item], selection: Option<usize>) {
        let p = canvas.palette;
        let width = canvas.width - 46;
        canvas.clip(BoxRect::new(19, 58, canvas.width - 38, canvas.height - 70), || {
            let mut y = 67 - self.scroll;
            canvas.label(self.t("Version 0.1"), BoxRect::new(23, y, width, 18), Font::About, p.muted);
            y += 30;
            for (text, color) in [
                ("Open the tray panel to switch Wi-Fi on or off and change Windows camera or microphone access. Privacy Mode turns off camera and microphone access together.", p.text),
                ("Temporary access turns the selected control off at the end of its timer. Keep Quiet Switch running until then. Windows may ask for administrator approval when camera or microphone access changes.", p.text),
                ("The portable edition includes its runtime. Quiet Switch runs locally in the tray without an account, telemetry, or an installed background service. Start with Windows is optional.", p.text),
                ("Quiet Switch is open source under the MIT License.", p.muted),
            ] {
                y += canvas.paragraph(self.t(text), BoxRect::new(23, y, width, 125), Font::About, color) + 13;
            }
            if let Some(link) = items.get(1) {
                let color = if selection == Some(1) { p.text } else { p.on };
                canvas.label(&link.text, link.area, Font::Body, color);
            }
        });
        let full = self.about_height();
        if full > canvas.height {
            let available = canvas.height - 86;
            let slide = (available * canvas.height / full).max(23);
            let position = (available - slide) * self.scroll / (full - canvas.height);
            let thumb = canvas.mirror(BoxRect::new(canvas.width - 9, 67 + position, 4, slide));
            canvas.round(thumb, 2, p.neutral, None);
        }
    }
}

fn brighten(color: u32, amount: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let channel = color >> shift & 255;
            (channel + (255 - channel) * amount / 100) << shift
        })
        .sum()
}
