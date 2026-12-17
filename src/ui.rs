use crate::model::{self, Answer, Device, Model, Operation, minutes};
use crate::paint::{self, BoxRect, Palette};
use crate::strings::Language;
use crate::system::{self, WindowsDevices, wide};
use crate::view::{Action, Item, Menu, Page, Shortcut, Theme, View};
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::EM_SETLIMITTEXT,
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetProcessDpiAwarenessContext,
        },
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use windows_sys::w;

const TRAY: u32 = WM_APP + 1;
const REPLY: u32 = WM_APP + 2;
const SELECT_KEY: u32 = NIN_SELECT | 1;
const REFRESH: usize = 1;
const EXPIRY: usize = 2;
const HOVER: usize = 3;
const SUBMENU: usize = 4;
const HOTKEY: i32 = 1;
const EDIT_ID: usize = 510;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    host: HWND,
    panel: HWND,
    submenu: HWND,
    edit: HWND,
    edit_brush: HBRUSH,
    icon: HICON,
    explorer_restart: u32,
    dpi: i32,
    sub_dpi: i32,
    model: Model,
    language: Language,
    theme: Theme,
    shortcut: Shortcut,
    page: Page,
    menu: Option<Menu>,
    menu_anchor: Option<BoxRect>,
    pinned: bool,
    selection: Option<usize>,
    sub_selection: Option<usize>,
    submenu_hover: Option<(Menu, BoxRect)>,
    hover_started: Option<Instant>,
    left_at: Option<Instant>,
    activated: bool,
    shown_states: bool,
    pending: bool,
    changing: bool,
    deferred: Option<Operation>,
    notice: Option<(String, Option<Device>)>,
    duration_text: String,
    scroll: i32,
    height: i32,
    preview: bool,
    sender: Sender<Answer>,
    answers: Receiver<Answer>,
}

fn with_app(action: impl FnOnce(&mut App)) {
    APP.with(|slot| {
        if let Ok(mut state) = slot.try_borrow_mut()
            && let Some(app) = state.as_mut()
        {
            action(app);
        }
    });
}

pub fn run() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args
        .iter()
        .any(|arg| arg != "--show" && arg != "--benchmark")
    {
        return;
    }
    let preview = args.iter().any(|arg| arg == "--benchmark");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = if preview {
            w!(r"Local\QuietSwitch.Rust.Benchmark")
        } else {
            w!(r"Local\QuietSwitch.Tray")
        };
        let mutex = CreateMutexW(null(), 1, name);
        if mutex.is_null() || GetLastError() == 183 {
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            return;
        }
        let instance = GetModuleHandleW(null());
        for (name, procedure) in [
            (
                w!("QuietSwitchRustTray"),
                Some(host_proc as unsafe extern "system" fn(_, _, _, _) -> _),
            ),
            (
                w!("QuietSwitchRustPanel"),
                Some(panel_proc as unsafe extern "system" fn(_, _, _, _) -> _),
            ),
        ] {
            let class = WNDCLASSW {
                lpfnWndProc: procedure,
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: name,
                ..zeroed()
            };
            if RegisterClassW(&class) == 0 {
                start_error();
                CloseHandle(mutex);
                return;
            }
        }
        let host = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("QuietSwitchRustTray"),
            w!("Quiet Switch"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if host.is_null() {
            start_error();
            CloseHandle(mutex);
            return;
        }
        let mut icon = LoadIconW(instance, 1usize as _);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let app = App::new(host, icon, preview);
        if !app.register_icon() {
            start_error();
            DestroyWindow(host);
            CloseHandle(mutex);
            return;
        }
        APP.with(|slot| slot.replace(Some(app)));
        with_app(|app| {
            if !app.preview && !app.register_shortcut(app.shortcut) {
                app.shortcut = Shortcut::Off;
            }
            if args.iter().any(|arg| arg == "--show") {
                PostMessageW(host, TRAY, 0, NIN_SELECT as isize);
            }
        });
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let mut handled = false;
            if msg.message == WM_KEYDOWN {
                with_app(|app| {
                    if msg.hwnd == app.edit {
                        match msg.wParam as u16 {
                            VK_ESCAPE => {
                                app.close();
                                handled = true;
                            }
                            VK_RETURN => {
                                app.action(Action::Start, BoxRect::default());
                                handled = true;
                            }
                            VK_TAB => {
                                SetFocus(app.panel);
                                app.key(VK_TAB);
                                handled = true;
                            }
                            _ => {}
                        }
                    }
                });
            }
            if !handled {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        APP.with(|slot| slot.replace(None));
        CloseHandle(mutex);
    }
}

fn start_error() {
    unsafe {
        MessageBoxW(
            null_mut(),
            w!("Quiet Switch could not start in the notification area."),
            w!("Quiet Switch"),
            MB_ICONERROR,
        );
    }
}

impl App {
    fn new(host: HWND, icon: HICON, preview: bool) -> Self {
        let (sender, answers) = mpsc::channel();
        Self {
            host,
            icon,
            preview,
            sender,
            answers,
            explorer_restart: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            language: Language::from_preference(&system::preference("Language")),
            theme: Theme::from_preference(&system::preference("Theme")),
            shortcut: Shortcut::from_preference(&system::preference("Shortcut")),
            panel: null_mut(),
            submenu: null_mut(),
            edit: null_mut(),
            edit_brush: null_mut(),
            dpi: 96,
            sub_dpi: 96,
            model: Model::default(),
            page: Page::Tray,
            menu: None,
            menu_anchor: None,
            pinned: false,
            selection: None,
            sub_selection: None,
            submenu_hover: None,
            hover_started: None,
            left_at: None,
            activated: false,
            shown_states: false,
            pending: false,
            changing: false,
            deferred: None,
            notice: None,
            duration_text: "10".into(),
            scroll: 0,
            height: 0,
        }
    }

    fn view(&self) -> View<'_> {
        View {
            language: self.language,
            theme: self.theme,
            shortcut: self.shortcut,
            pinned: self.pinned,
            model: &self.model,
            changing: self.changing,
            shown_states: self.shown_states,
            notice: self
                .notice
                .as_ref()
                .map(|(text, target)| (text.as_str(), *target)),
            duration_text: &self.duration_text,
            scroll: self.scroll,
        }
    }

    fn theme_palette(&self) -> Palette {
        let dark = match self.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => system::system_dark(),
        };
        Palette::new(dark)
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.host,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: self.icon,
            szTip: tray_text(if self.preview {
                "Quiet Switch · Benchmark"
            } else {
                "Quiet Switch"
            }),
            ..unsafe { zeroed() }
        }
    }

    fn register_icon(&self) -> bool {
        let mut data = self.icon_data();
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                return false;
            }
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            if Shell_NotifyIconW(NIM_SETVERSION, &data) != 0 {
                return true;
            }
            Shell_NotifyIconW(NIM_DELETE, &data);
            false
        }
    }

    fn warn(&self, title: &str, message: &str) {
        let mut data = self.icon_data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING | NIIF_RESPECT_QUIET_TIME;
        data.szInfoTitle = tray_text(title);
        data.szInfo = tray_text(message);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    fn icon_rect(&self) -> Option<RECT> {
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.host,
            uID: 1,
            ..unsafe { zeroed() }
        };
        let mut area = unsafe { zeroed() };
        (unsafe { Shell_NotifyIconGetRect(&icon, &mut area) } == 0).then_some(area)
    }

    fn register_shortcut(&self, value: Shortcut) -> bool {
        if self.preview {
            return true;
        }
        let flag = match value {
            Shortcut::Off => return true,
            Shortcut::CtrlAltQ => MOD_CONTROL | MOD_ALT,
            Shortcut::CtrlShiftQ => MOD_CONTROL | MOD_SHIFT,
        };
        unsafe { RegisterHotKey(self.host, HOTKEY, flag | MOD_NOREPEAT, u32::from(b'Q')) != 0 }
    }

    fn start_hover(&mut self) {
        if self.visible() || self.hover_started.is_some() {
            return;
        }
        let mut mouse = POINT::default();
        unsafe {
            GetCursorPos(&mut mouse);
        }
        if self.icon_rect().is_some_and(|area| inside(area, mouse)) {
            self.hover_started = Some(Instant::now());
            unsafe {
                SetTimer(self.host, HOVER, 50, None);
            }
        }
    }

    fn track_hover(&mut self) {
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor);
        }
        let over_icon = self.icon_rect().is_some_and(|area| inside(area, cursor));
        if !self.visible() {
            if !over_icon {
                self.hover_started = None;
                unsafe {
                    KillTimer(self.host, HOVER);
                }
            } else if self
                .hover_started
                .is_some_and(|start| start.elapsed().as_millis() >= 350)
            {
                self.show_tray(false);
            }
            return;
        }
        if self.pinned
            || self.page != Page::Tray
            || over_icon
            || window_contains(self.panel, cursor)
            || window_contains(self.submenu, cursor)
        {
            self.left_at = None;
        } else if self
            .left_at
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_millis()
            >= 450
        {
            self.close();
        }
    }

    fn visible(&self) -> bool {
        !self.panel.is_null() && unsafe { IsWindowVisible(self.panel) } != 0
    }

    fn popup(&self, title: &str, sub: bool) -> HWND {
        let title = wide(title);
        unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | if sub { WS_EX_NOACTIVATE } else { 0 },
                w!("QuietSwitchRustPanel"),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                self.host,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        }
    }

    fn show_tray(&mut self, activate: bool) {
        self.activated = activate;
        if self.visible() && self.page == Page::Tray {
            if activate {
                unsafe {
                    SetForegroundWindow(self.panel);
                    SetFocus(self.panel);
                }
            }
            return;
        }
        self.set_page(Page::Tray);
        if activate {
            unsafe {
                SetForegroundWindow(self.panel);
                SetFocus(self.panel);
            }
        } else {
            unsafe {
                SetTimer(self.host, HOVER, 50, None);
            }
        }
        unsafe {
            SetTimer(self.host, REFRESH, 1800, None);
        }
        self.task(Operation::Read);
    }

    fn set_page(&mut self, page: Page) {
        self.close_submenu();
        self.page = page;
        self.scroll = 0;
        self.selection = None;
        if page != Page::Tray {
            unsafe {
                KillTimer(self.host, HOVER);
                KillTimer(self.host, REFRESH);
            }
            self.hover_started = None;
        }
        if self.panel.is_null() {
            self.panel = self.popup("Quiet Switch", false);
        }
        if !self.edit.is_null() && !matches!(page, Page::Duration(_)) {
            unsafe {
                DestroyWindow(self.edit);
            }
            self.edit = null_mut();
        }
        self.place_main();
        if let Page::Duration(_) = page {
            self.show_edit();
        }
        if page != Page::Tray {
            unsafe {
                SetForegroundWindow(self.panel);
                SetFocus(self.panel);
            }
        }
        self.repaint();
    }

    fn place_main(&mut self) {
        if self.panel.is_null() {
            return;
        }
        let (width, height, _) = self.view().page(self.page);
        let anchor = self.icon_rect().unwrap_or_else(|| {
            let mut cursor = POINT::default();
            unsafe {
                GetCursorPos(&mut cursor);
            }
            RECT {
                left: cursor.x,
                right: cursor.x,
                top: cursor.y,
                bottom: cursor.y,
            }
        });
        let work = work_area(POINT {
            x: anchor.left,
            y: anchor.top,
        });
        unsafe {
            if !self.visible() {
                SetWindowPos(
                    self.panel,
                    null_mut(),
                    anchor.left,
                    anchor.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            self.dpi = GetDpiForWindow(self.panel).max(96) as i32;
        }
        let w = px(width, self.dpi).min((work.right - work.left).max(1));
        let h = px(height, self.dpi).min((work.bottom - work.top).max(1));
        self.height = h * 96 / self.dpi;
        let left = match self.page {
            Page::Tray if self.language.rtl() => anchor.left,
            Page::Tray => anchor.right - w,
            _ => work.left + (work.right - work.left - w) / 2,
        };
        let top = match self.page {
            Page::Tray if anchor.top - h < work.top => anchor.bottom,
            Page::Tray => anchor.top - h,
            _ => work.top + (work.bottom - work.top - h) / 2,
        };
        let x = left.clamp(work.left, (work.right - w).max(work.left));
        let y = top.clamp(work.top, (work.bottom - h).max(work.top));
        let title = match self.page {
            Page::Tray => "Quiet Switch",
            Page::About => self.language.text("About Quiet Switch"),
            Page::Duration(device) => self.language.text(device.label()),
        };
        unsafe {
            SetWindowTextW(self.panel, wide(title).as_ptr());
            size_and_show(self.panel, x, y, w, h, px(40, self.dpi));
        }
    }

    fn show_edit(&mut self) {
        if self.edit.is_null() {
            unsafe {
                self.edit = CreateWindowExW(
                    0,
                    w!("EDIT"),
                    wide(&self.duration_text).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_CENTER as u32 | ES_AUTOHSCROLL as u32,
                    0,
                    0,
                    0,
                    0,
                    self.panel,
                    EDIT_ID as HMENU,
                    GetModuleHandleW(null()),
                    null(),
                );
                SendMessageW(self.edit, EM_SETLIMITTEXT, 4, 0);
                SendMessageW(
                    self.edit,
                    WM_SETFONT,
                    GetStockObject(DEFAULT_GUI_FONT) as WPARAM,
                    1,
                );
            }
        }
        let (width, _, _) = self.view().page(self.page);
        let area = BoxRect::new(73, 128, 56, 16).mirror(width, self.language.rtl());
        unsafe {
            MoveWindow(
                self.edit,
                px(area.x, self.dpi),
                px(area.y, self.dpi),
                px(area.w, self.dpi),
                px(area.h, self.dpi),
                1,
            );
        }
    }

    fn update_minutes(&mut self, value: u16) {
        self.duration_text = value.to_string();
        unsafe {
            SetWindowTextW(self.edit, wide(&self.duration_text).as_ptr());
        }
        self.repaint();
    }

    fn repaint(&self) {
        unsafe {
            if !self.panel.is_null() {
                InvalidateRect(self.panel, null(), 0);
            }
            if !self.submenu.is_null() {
                InvalidateRect(self.submenu, null(), 0);
            }
        }
    }

    fn open_menu(&mut self, menu: Menu, area: BoxRect) {
        if self.submenu.is_null() {
            self.submenu = self.popup("Quiet Switch menu", true);
        }
        if self.submenu.is_null() {
            return;
        }
        self.menu = Some(menu);
        self.sub_selection = None;
        self.menu_anchor = Some(area);
        let (width, height, _) = self.view().submenu(menu);
        unsafe {
            let mut main = RECT::default();
            GetWindowRect(self.panel, &mut main);
            let work = work_area(POINT {
                x: main.left,
                y: main.top,
            });
            self.sub_dpi = self.dpi;
            let w = px(width, self.sub_dpi);
            let h = px(height, self.sub_dpi);
            let candidate_left = main.left - w + 2;
            let candidate_right = main.right - 2;
            let x = if candidate_right + w <= work.right
                && (self.language.rtl() || candidate_left < work.left)
            {
                candidate_right
            } else {
                candidate_left
            }
            .clamp(work.left, (work.right - w).max(work.left));
            let y =
                (main.top + px(area.y, self.dpi)).clamp(work.top, (work.bottom - h).max(work.top));
            size_and_show(self.submenu, x, y, w, h, px(26, self.sub_dpi));
        }
        self.repaint();
    }

    fn close_submenu(&mut self) {
        self.menu = None;
        self.menu_anchor = None;
        self.sub_selection = None;
        self.submenu_hover = None;
        unsafe {
            KillTimer(self.host, SUBMENU);
            if !self.submenu.is_null() {
                ShowWindow(self.submenu, SW_HIDE);
            }
        }
    }

    fn close(&mut self) {
        self.close_submenu();
        self.hover_started = None;
        self.left_at = None;
        self.selection = None;
        self.pinned = false;
        self.page = Page::Tray;
        unsafe {
            KillTimer(self.host, REFRESH);
            KillTimer(self.host, HOVER);
            if !self.edit.is_null() {
                DestroyWindow(self.edit);
                self.edit = null_mut();
            }
            if !self.panel.is_null() {
                ShowWindow(self.panel, SW_HIDE);
            }
        }
    }

    fn hit(&self, sub: bool, mouse: POINT) -> Option<(usize, Item)> {
        let (width, _, items) = if sub {
            self.view().submenu(self.menu?)
        } else {
            self.view().page(self.page)
        };
        let dpi = if sub { self.sub_dpi } else { self.dpi };
        items.into_iter().enumerate().find(|(_, item)| {
            let bounds = item.area.mirror(width, self.language.rtl());
            let x = mouse.x * 96 / dpi;
            let y = mouse.y * 96 / dpi;
            bounds.contains(x, y)
                && item.action.is_some()
                && (self.page != Page::About
                    || item.action == Some(Action::Close)
                    || (y >= 58 && y < self.height - 11))
        })
    }

    fn mouse_move(&mut self, sub: bool, mouse: POINT) {
        let hit = self.hit(sub, mouse);
        if sub {
            let next = hit.as_ref().map(|(index, _)| *index);
            if next != self.sub_selection {
                self.sub_selection = next;
                self.repaint();
            }
        } else {
            let next = hit.as_ref().map(|(index, _)| *index);
            if next == self.selection {
                return;
            }
            self.selection = next;
            self.repaint();
            if let Some((_, item)) = hit
                && item.enabled
                && let Some(Action::Open(menu)) = item.action
            {
                if self.menu != Some(menu) {
                    self.submenu_hover = Some((menu, item.area));
                    unsafe {
                        SetTimer(self.host, SUBMENU, 220, None);
                    }
                }
            } else {
                self.submenu_hover = None;
                unsafe {
                    KillTimer(self.host, SUBMENU);
                }
            }
        }
    }

    fn key(&mut self, key: u16) {
        if key == VK_ESCAPE {
            if self.menu.is_some() {
                self.close_submenu();
                self.repaint();
            } else {
                self.close();
            }
            return;
        }
        if self.page == Page::About && matches!(key, VK_PRIOR | VK_NEXT) {
            self.scroll(if key == VK_PRIOR { -90 } else { 90 });
            return;
        }
        let sub = self.menu.is_some();
        let (_, _, items) = self.menu.map_or_else(
            || self.view().page(self.page),
            |menu| self.view().submenu(menu),
        );
        let selection = if sub {
            &mut self.sub_selection
        } else {
            &mut self.selection
        };
        let eligible: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.enabled && item.action.is_some())
            .map(|(index, _)| index)
            .collect();
        if eligible.is_empty() {
            return;
        }
        let position =
            selection.and_then(|selected| eligible.iter().position(|index| *index == selected));
        if matches!(key, VK_TAB | VK_UP | VK_DOWN) {
            let back = key == VK_UP || key == VK_TAB && unsafe { GetKeyState(VK_SHIFT.into()) < 0 };
            let index = match position {
                Some(i) if back => (i + eligible.len() - 1) % eligible.len(),
                Some(i) => (i + 1) % eligible.len(),
                None if back => eligible.len() - 1,
                None => 0,
            };
            *selection = Some(eligible[index]);
            let selected = &items[eligible[index]];
            if selected.action == Some(Action::Edit) {
                unsafe {
                    SetFocus(self.edit);
                }
            } else if selected.action == Some(Action::Github)
                && selected.area.y + 26 > self.height - 10
            {
                self.scroll(self.view().about_height());
            }
            self.repaint();
        } else if matches!(key, VK_RETURN | VK_SPACE | VK_RIGHT) {
            let item = &items[eligible[position.unwrap_or(0)]];
            if let Some(action) = item.action
                && (key != VK_RIGHT || matches!(action, Action::Open(_)))
            {
                self.action(action, item.area);
            }
        } else if key == VK_LEFT && sub {
            self.close_submenu();
            self.repaint();
        }
    }

    fn scroll(&mut self, delta: i32) {
        if self.page == Page::About {
            self.scroll =
                (self.scroll + delta).clamp(0, (self.view().about_height() - self.height).max(0));
            self.repaint();
        }
    }

    fn action(&mut self, action: Action, area: BoxRect) {
        match action {
            Action::Toggle(device) => self.task(Operation::Toggle(device)),
            Action::Privacy => self.task(Operation::Privacy),
            Action::Restore => self.task(Operation::Restore(
                Device::MEDIA
                    .into_iter()
                    .filter(|device| self.model.restore[*device as usize])
                    .collect(),
            )),
            Action::Open(menu) => {
                let anchor = if area.x == 4 {
                    self.menu_anchor.unwrap_or(area)
                } else {
                    area
                };
                self.open_menu(menu, anchor);
            }
            Action::Back => {
                if let Some(anchor) = self.menu_anchor {
                    self.open_menu(Menu::Panel, anchor);
                }
            }
            Action::About => self.set_page(Page::About),
            Action::Exit => self.task(Operation::End(self.model.timed_devices(), true)),
            Action::Close => self.close(),
            Action::Github => {
                if !system::open_link(self.panel, "https://github.com/y-alshafai/quiet-switch") {
                    let message = self.language.text("Could not open GitHub.");
                    self.warn("Quiet Switch", message);
                }
            }
            Action::Timer(device) => {
                self.duration_text = self.model.timers[device as usize]
                    .map_or(10, |timer| {
                        timer
                            .end
                            .saturating_duration_since(Instant::now())
                            .as_secs()
                            .div_ceil(60)
                            .clamp(1, 1440)
                    })
                    .to_string();
                self.set_page(Page::Duration(device));
            }
            Action::Preset(value) => self.update_minutes(value),
            Action::Adjust(delta) => {
                let value = i32::from(minutes(&self.duration_text).unwrap_or(1));
                self.update_minutes((value + i32::from(delta)).clamp(1, 1440) as u16);
            }
            Action::Start => {
                if let Page::Duration(device) = self.page
                    && let Some(value) = minutes(&self.duration_text)
                    && !self.changing
                {
                    self.show_tray(self.activated);
                    self.task(Operation::Temporary(device, value));
                }
            }
            Action::End => {
                if let Page::Duration(device) = self.page
                    && !self.changing
                {
                    self.show_tray(self.activated);
                    self.task(Operation::End(vec![device], false));
                }
            }
            Action::Pin => {
                self.pinned = !self.pinned;
                self.close_submenu();
                self.repaint();
            }
            Action::Settings(device) => {
                self.close();
                if !system::open_link(self.host, device.settings()) {
                    self.warn(
                        "Quiet Switch",
                        self.language
                            .text("Windows could not open this settings page."),
                    );
                }
            }
            Action::Theme(theme) => {
                if self.pref("Theme", theme.preference()) {
                    self.theme = theme;
                    self.repaint();
                }
            }
            Action::Language(language) => {
                if self.pref("Language", language.preference()) {
                    self.language = language;
                    self.close_submenu();
                    self.place_main();
                    self.repaint();
                }
            }
            Action::Shortcut(shortcut) => self.set_shortcut(shortcut),
            Action::Edit => unsafe {
                SetFocus(self.edit);
            },
        }
    }

    fn pref(&mut self, key: &str, value: &str) -> bool {
        if self.preview || system::save_preference(key, value).is_ok() {
            return true;
        }
        self.warn(
            "Quiet Switch",
            self.language.text("Unable to save the preference."),
        );
        false
    }

    fn set_shortcut(&mut self, shortcut: Shortcut) {
        if shortcut == self.shortcut {
            return;
        }
        if !self.preview {
            unsafe {
                UnregisterHotKey(self.host, HOTKEY);
            }
        }
        let mut registered = self.register_shortcut(shortcut);
        if registered && self.pref("Shortcut", shortcut.preference()) {
            self.shortcut = shortcut;
            self.repaint();
            return;
        }
        if registered && !self.preview {
            unsafe {
                UnregisterHotKey(self.host, HOTKEY);
            }
        }
        if !registered {
            self.warn(
                "Quiet Switch",
                self.language.text("Keyboard shortcut is already in use."),
            );
        }
        registered = self.register_shortcut(self.shortcut);
        if !registered {
            self.shortcut = Shortcut::Off;
        }
    }

    fn task(&mut self, operation: Operation) {
        let changing = operation.changing();
        if self.pending {
            if changing && !self.changing {
                self.deferred = Some(operation);
                self.changing = true;
                self.repaint();
            }
            return;
        }
        let sender = self.sender.clone();
        let host = self.host as usize;
        let allow_writes = !self.preview;
        let result = std::thread::Builder::new()
            .name("quiet-switch-device".into())
            .spawn(move || {
                let mut devices = WindowsDevices::new(allow_writes);
                let answer = model::execute(&mut devices, operation);
                if sender.send(answer).is_ok() {
                    unsafe {
                        PostMessageW(host as HWND, REPLY, 0, 0);
                    }
                }
            });
        if result.is_ok() {
            self.pending = true;
            self.changing = changing;
            if changing {
                self.notice = None;
            }
            self.repaint();
        } else {
            self.changing = false;
            self.warn(
                "Quiet Switch",
                self.language.text("Windows reported an error"),
            );
        }
    }

    fn reply(&mut self) {
        let Ok(answer) = self.answers.try_recv() else {
            return;
        };
        self.pending = false;
        self.changing = false;
        self.shown_states = true;
        self.model.apply(&answer, Instant::now());
        if answer.exit {
            unsafe {
                DestroyWindow(self.host);
            }
            return;
        }
        if let Some((device, error)) = &answer.error {
            let title = self
                .language
                .text("Could not change {0}")
                .replace("{0}", self.language.text(device.label()));
            self.warn(&title, error);
            self.notice = Some((title, Some(*device)));
        } else if let Some(notice) = answer.notice {
            self.notice = Some((self.language.text(notice).into(), None));
        } else if let Some((_, model::Change::Timed(value))) = answer.changes.first() {
            let at = system::local_time(self.language, Duration::from_secs(u64::from(*value) * 60));
            self.notice = Some((
                self.language
                    .text("Temporary access scheduled until {0}.")
                    .replace("{0}", &at),
                None,
            ));
        }
        if !answer.changes.is_empty() || answer.error.is_some() {
            self.close_submenu();
            if self.visible() && self.page == Page::Tray {
                self.place_main();
            }
        }
        self.repaint();
        if let Some(next) = self.deferred.take() {
            self.task(next);
        }
        self.schedule_expiry();
    }

    fn schedule_expiry(&self) {
        unsafe {
            KillTimer(self.host, EXPIRY);
        }
        if self.pending {
            return;
        }
        let now = Instant::now();
        let at = self
            .model
            .timers
            .iter()
            .flatten()
            .filter(|timer| timer.armed)
            .map(|timer| timer.end)
            .min();
        if let Some(at) = at {
            let wait = at
                .saturating_duration_since(now)
                .as_millis()
                .clamp(10, u128::from(u32::MAX)) as u32;
            unsafe {
                SetTimer(self.host, EXPIRY, wait, None);
            }
        }
    }

    fn expire(&mut self) {
        unsafe {
            KillTimer(self.host, EXPIRY);
        }
        if self.pending {
            return;
        }
        let now = Instant::now();
        let targets = Device::MEDIA
            .into_iter()
            .filter(|device| {
                self.model.timers[*device as usize]
                    .is_some_and(|timer| timer.armed && timer.end <= now)
            })
            .collect::<Vec<_>>();
        if targets.is_empty() {
            self.schedule_expiry();
        } else {
            self.task(Operation::End(targets, false));
        }
    }

    fn draw(&self, window: HWND, external: Option<HDC>) {
        let sub = window == self.submenu;
        let palette = self.theme_palette();
        let rtl = self.language.rtl();
        let view = self.view();
        if sub {
            if let Some(menu) = self.menu {
                let (_, _, items) = view.submenu(menu);
                paint::render(window, external, self.sub_dpi, rtl, palette, |canvas| {
                    view.draw_menu(canvas, &items, self.sub_selection, true)
                });
            }
        } else {
            let (_, _, items) = view.page(self.page);
            paint::render(window, external, self.dpi, rtl, palette, |canvas| {
                if self.page == Page::Tray {
                    view.draw_menu(canvas, &items, self.selection, false);
                } else {
                    view.draw_dialog(canvas, self.page, &items, self.selection);
                }
            });
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if !self.edit_brush.is_null() {
            unsafe {
                DeleteObject(self.edit_brush);
            }
        }
    }
}

unsafe extern "system" fn host_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = true;
    match msg {
        TRAY => with_app(|app| {
            let event = lparam as u32 & 0xffff;
            if matches!(
                event,
                NIN_SELECT | SELECT_KEY | WM_LBUTTONUP | WM_CONTEXTMENU
            ) || event == NIN_BALLOONUSERCLICK && app.notice.is_some()
            {
                app.show_tray(true);
            } else if matches!(event, WM_MOUSEMOVE | NIN_POPUPOPEN) {
                app.start_hover();
            }
        }),
        REPLY => with_app(App::reply),
        WM_HOTKEY => with_app(|app| app.show_tray(true)),
        WM_TIMECHANGE | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => with_app(|app| app.repaint()),
        WM_TIMER => with_app(|app| match wparam {
            REFRESH => {
                if app.visible() && app.page == Page::Tray {
                    app.task(Operation::Read);
                }
            }
            HOVER => app.track_hover(),
            EXPIRY => app.expire(),
            SUBMENU => {
                unsafe {
                    KillTimer(window, SUBMENU);
                }
                if let Some((menu, area)) = app.submenu_hover.take() {
                    app.open_menu(menu, area);
                }
            }
            _ => {}
        }),
        WM_CLOSE => with_app(|app| {
            if !app.changing {
                app.task(Operation::End(app.model.timed_devices(), true));
            }
        }),
        WM_DESTROY => {
            let icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: 1,
                ..unsafe { zeroed() }
            };
            unsafe {
                UnregisterHotKey(window, HOTKEY);
                Shell_NotifyIconW(NIM_DELETE, &icon);
                PostQuitMessage(0);
            }
        }
        _ => {
            handled = false;
            with_app(|app| {
                if app.explorer_restart != 0 && msg == app.explorer_restart {
                    handled = true;
                    app.register_icon();
                }
            });
        }
    }
    if handled {
        0
    } else {
        unsafe { DefWindowProcW(window, msg, wparam, lparam) }
    }
}

unsafe extern "system" fn panel_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = true;
    let mut result = 0;
    match msg {
        WM_PAINT | WM_PRINTCLIENT => {
            let mut painted = false;
            let external = (msg == WM_PRINTCLIENT).then_some(wparam as HDC);
            with_app(|app| {
                painted = true;
                app.draw(window, external);
            });
            if !painted {
                handled = false;
            }
        }
        WM_MOUSEACTIVATE => with_app(|app| {
            if window == app.submenu {
                result = MA_NOACTIVATE as isize;
            } else {
                handled = false;
            }
        }),
        WM_MOUSEMOVE => {
            with_app(|app| app.mouse_move(window == app.submenu, point(lparam as usize)))
        }
        WM_LBUTTONUP => with_app(|app| {
            if let Some((_, item)) = app.hit(window == app.submenu, point(lparam as usize))
                && item.enabled
                && let Some(action) = item.action
            {
                app.action(action, item.area);
            }
        }),
        WM_MOUSEWHEEL => with_app(|app| app.scroll(-((wparam >> 16) as i16 as i32) / 3)),
        WM_KEYDOWN => with_app(|app| app.key(wparam as u16)),
        WM_ACTIVATE if wparam & 0xffff == WA_INACTIVE as usize => with_app(|app| {
            if window == app.panel
                && (app.submenu.is_null() || lparam as HWND != app.submenu)
                && !(app.pinned && app.page == Page::Tray)
            {
                app.close();
            }
        }),
        WM_DPICHANGED => with_app(|app| {
            if window == app.panel {
                app.dpi = (wparam & 0xffff) as i32;
                app.close_submenu();
                app.place_main();
                if matches!(app.page, Page::Duration(_)) {
                    app.show_edit();
                }
            }
        }),
        WM_CLOSE => with_app(App::close),
        WM_COMMAND if wparam & 0xffff == EDIT_ID && wparam >> 16 == EN_CHANGE as usize => {
            with_app(|app| {
                let mut buffer = [0u16; 16];
                let len =
                    unsafe { GetWindowTextW(app.edit, buffer.as_mut_ptr(), buffer.len() as i32) }
                        .max(0) as usize;
                app.duration_text = String::from_utf16_lossy(&buffer[..len]);
                app.repaint();
            })
        }
        WM_CTLCOLOREDIT => with_app(|app| {
            let palette = app.theme_palette();
            unsafe {
                if !app.edit_brush.is_null() {
                    DeleteObject(app.edit_brush);
                }
                app.edit_brush = CreateSolidBrush(paint::colorref(palette.hover));
                SetBkColor(wparam as HDC, paint::colorref(palette.hover));
                SetTextColor(wparam as HDC, paint::colorref(palette.text));
            }
            result = app.edit_brush as isize;
        }),
        _ => handled = false,
    }
    if handled {
        result
    } else {
        unsafe { DefWindowProcW(window, msg, wparam, lparam) }
    }
}

fn point(value: usize) -> POINT {
    POINT {
        x: value as i16 as i32,
        y: (value >> 16) as i16 as i32,
    }
}

fn tray_text<const N: usize>(text: &str) -> [u16; N] {
    let mut buffer = [0; N];
    for (index, unit) in text.encode_utf16().take(N - 1).enumerate() {
        buffer[index] = unit;
    }
    buffer
}

fn inside(rect: RECT, point: POINT) -> bool {
    rect.left <= point.x && point.x < rect.right && rect.top <= point.y && point.y < rect.bottom
}

fn window_contains(window: HWND, cursor: POINT) -> bool {
    if window.is_null() || unsafe { IsWindowVisible(window) } == 0 {
        return false;
    }
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect) != 0 && inside(rect, cursor) }
}

fn work_area(point: POINT) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..unsafe { zeroed() }
    };
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut info.rcWork as *mut RECT).cast(),
                0,
            );
        }
    }
    info.rcWork
}

fn px(value: i32, dpi: i32) -> i32 {
    value * dpi / 96
}

unsafe fn size_and_show(window: HWND, x: i32, y: i32, w: i32, h: i32, corner: i32) {
    unsafe {
        let shape = CreateRoundRectRgn(0, 0, w + 1, h + 1, corner, corner);
        if SetWindowRgn(window, shape, 0) == 0 {
            DeleteObject(shape);
        }
        SetWindowPos(
            window,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
}
