use crate::model::{Device, State};
use crate::system::wide;
use std::mem::zeroed;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, RECT, SIZE},
    Graphics::Gdi::*,
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};
use windows_sys::w;

#[derive(Clone, Copy, Debug, Default)]
pub struct BoxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl BoxRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn mirror(self, width: i32, rtl: bool) -> Self {
        if rtl {
            Self {
                x: width - self.x - self.w,
                ..self
            }
        } else {
            self
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub hover: u32,
    pub on: u32,
    pub off: u32,
    pub neutral: u32,
    pub thumb: u32,
    pub icon: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let mut high: HIGHCONTRASTW = unsafe { zeroed() };
        high.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        if unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                high.cbSize,
                (&mut high as *mut HIGHCONTRASTW).cast(),
                0,
            )
        } != 0
            && high.dwFlags & HCF_HIGHCONTRASTON != 0
        {
            let color = |index| unsafe { colorref(GetSysColor(index)) };
            return Self {
                surface: color(COLOR_MENU),
                text: color(COLOR_MENUTEXT),
                muted: color(COLOR_MENUTEXT),
                border: color(COLOR_WINDOWFRAME),
                hover: color(COLOR_BTNFACE),
                on: color(COLOR_HIGHLIGHT),
                off: color(COLOR_GRAYTEXT),
                neutral: color(COLOR_GRAYTEXT),
                thumb: color(COLOR_WINDOW),
                icon: color(COLOR_MENUTEXT),
            };
        }
        if dark {
            Self {
                surface: 0x122a2e,
                text: 0xe3f3f1,
                muted: 0xb6cecf,
                border: 0x38575a,
                hover: 0x244249,
                on: 0x78c7ae,
                off: 0xeca29e,
                neutral: 0x748d91,
                thumb: 0x122a2e,
                icon: 0x5589b8,
            }
        } else {
            Self {
                surface: 0xf4faf9,
                text: 0x182a2c,
                muted: 0x486064,
                border: 0xcfdedc,
                hover: 0xe1f0ef,
                on: 0x357d60,
                off: 0xab4b4d,
                neutral: 0x6e8184,
                thumb: 0xffffff,
                icon: 0x3e6e9a,
            }
        }
    }
}

pub fn colorref(color: u32) -> u32 {
    ((color & 0x0000ff) << 16) | (color & 0x00ff00) | ((color & 0xff0000) >> 16)
}

fn mix(a: u32, b: u32, percent: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|n| {
            let left = (a >> n) & 255;
            let right = (b >> n) & 255;
            ((left * (100 - percent) + right * percent) / 100) << n
        })
        .sum()
}

#[derive(Clone, Copy)]
pub enum Font {
    Body,
    About,
    Title,
}

pub struct Canvas {
    dc: HDC,
    dpi: i32,
    pub width: i32,
    pub height: i32,
    pub rtl: bool,
    pub palette: Palette,
    fonts: [HFONT; 3],
}

pub fn render(
    window: HWND,
    external: Option<HDC>,
    dpi: i32,
    rtl: bool,
    palette: Palette,
    draw: impl FnOnce(&Canvas),
) {
    unsafe {
        let mut paint: PAINTSTRUCT = zeroed();
        let target = external.unwrap_or_else(|| BeginPaint(window, &mut paint));
        let mut bounds: RECT = zeroed();
        windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(window, &mut bounds);
        let buffer = CreateCompatibleDC(target);
        let bitmap = CreateCompatibleBitmap(target, bounds.right, bounds.bottom);
        if buffer.is_null() || bitmap.is_null() {
            if !buffer.is_null() {
                DeleteDC(buffer);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if external.is_none() {
                EndPaint(window, &paint);
            }
            return;
        }
        let old = SelectObject(buffer, bitmap);
        let font = |size: i32, weight: i32| {
            CreateFontW(
                -(size * dpi / 96),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                CLEARTYPE_QUALITY.into(),
                0,
                w!("Segoe UI"),
            )
        };
        SetBkMode(buffer, TRANSPARENT as i32);
        let canvas = Canvas {
            dc: buffer,
            dpi,
            width: (bounds.right * 96 + dpi / 2) / dpi,
            height: (bounds.bottom * 96 + dpi / 2) / dpi,
            rtl,
            palette,
            fonts: [font(12, 400), font(13, 400), font(20, 700)],
        };
        draw(&canvas);
        let font = GetStockObject(DEFAULT_GUI_FONT);
        SelectObject(buffer, font);
        for handle in canvas.fonts {
            if !handle.is_null() {
                DeleteObject(handle);
            }
        }
        BitBlt(
            target,
            0,
            0,
            bounds.right,
            bounds.bottom,
            buffer,
            0,
            0,
            SRCCOPY,
        );
        SelectObject(buffer, old);
        DeleteObject(bitmap);
        DeleteDC(buffer);
        if external.is_none() {
            EndPaint(window, &paint);
        }
    }
}

impl Canvas {
    fn px(&self, n: i32) -> i32 {
        n * self.dpi / 96
    }

    fn rect(&self, area: BoxRect) -> RECT {
        RECT {
            left: self.px(area.x),
            top: self.px(area.y),
            right: self.px(area.x + area.w),
            bottom: self.px(area.y + area.h),
        }
    }

    pub fn mirror(&self, area: BoxRect) -> BoxRect {
        area.mirror(self.width, self.rtl)
    }

    pub fn surface(&self, radius: i32) {
        let area = BoxRect::new(0, 0, self.width, self.height);
        self.round(
            area,
            radius,
            self.palette.surface,
            Some(self.palette.border),
        );
        self.gradient(
            BoxRect::new(1, 1, self.width - 2, self.height - 2),
            radius,
            mix(self.palette.surface, 0xffffff, 11),
            self.palette.surface,
            56,
        );
    }

    pub fn round(&self, area: BoxRect, radius: i32, color: u32, border: Option<u32>) {
        let r = self.rect(area);
        unsafe {
            let brush = CreateSolidBrush(colorref(color));
            let pen = border.map(|c| CreatePen(PS_SOLID, 1, colorref(c)));
            let old_brush = SelectObject(self.dc, brush);
            let old_pen = SelectObject(self.dc, pen.unwrap_or_else(|| GetStockObject(NULL_PEN)));
            RoundRect(
                self.dc,
                r.left,
                r.top,
                r.right,
                r.bottom,
                self.px(radius * 2),
                self.px(radius * 2),
            );
            SelectObject(self.dc, old_brush);
            SelectObject(self.dc, old_pen);
            DeleteObject(brush);
            if let Some(pen) = pen {
                DeleteObject(pen);
            }
        }
    }

    pub fn gradient(&self, area: BoxRect, radius: i32, top: u32, bottom: u32, height: i32) {
        let r = self.rect(area);
        let vertex = |x, y, color: u32| TRIVERTEX {
            x,
            y,
            Red: ((color >> 16) as u16 & 255) << 8,
            Green: ((color >> 8) as u16 & 255) << 8,
            Blue: (color as u16 & 255) << 8,
            Alpha: 0,
        };
        let nodes = [
            vertex(r.left, r.top, top),
            vertex(r.right, r.top + self.px(height.min(area.h)), bottom),
        ];
        let mesh = GRADIENT_RECT {
            UpperLeft: 0,
            LowerRight: 1,
        };
        unsafe {
            let state = SaveDC(self.dc);
            let clip = CreateRoundRectRgn(
                r.left,
                r.top,
                r.right,
                r.bottom,
                self.px(radius * 2),
                self.px(radius * 2),
            );
            ExtSelectClipRgn(self.dc, clip, RGN_AND);
            GradientFill(
                self.dc,
                nodes.as_ptr(),
                2,
                (&mesh as *const GRADIENT_RECT).cast(),
                1,
                GRADIENT_FILL_RECT_V,
            );
            RestoreDC(self.dc, state);
            DeleteObject(clip);
        }
    }

    pub fn line(&self, points: &[(i32, i32)], color: u32, weight: i32) {
        let Some((&(x, y), tail)) = points.split_first() else {
            return;
        };
        unsafe {
            let pen = CreatePen(PS_SOLID, self.px(weight).max(1), colorref(color));
            let old = SelectObject(self.dc, pen);
            MoveToEx(self.dc, self.px(x), self.px(y), null_mut());
            for &(x, y) in tail {
                LineTo(self.dc, self.px(x), self.px(y));
            }
            SelectObject(self.dc, old);
            DeleteObject(pen);
        }
    }

    pub fn text(&self, content: &str, area: BoxRect, font: Font, color: u32, align: u32) {
        let mut area = self.rect(area);
        let content = wide(content);
        unsafe {
            SelectObject(self.dc, self.fonts[font as usize]);
            SetTextColor(self.dc, colorref(color));
            DrawTextW(
                self.dc,
                content.as_ptr(),
                -1,
                &mut area,
                DT_NOPREFIX | align | if self.rtl { DT_RTLREADING } else { 0 },
            );
        }
    }

    pub fn label(&self, text: &str, area: BoxRect, font: Font, color: u32) {
        self.text(
            text,
            self.mirror(area),
            font,
            color,
            DT_VCENTER
                | DT_SINGLELINE
                | DT_END_ELLIPSIS
                | if self.rtl { DT_RIGHT } else { DT_LEFT },
        );
    }

    pub fn centered(&self, text: &str, area: BoxRect, color: u32) {
        self.text(
            text,
            area,
            Font::Body,
            color,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    pub fn paragraph(&self, text: &str, area: BoxRect, font: Font, color: u32) -> i32 {
        if self.rtl {
            let mut measure = self.rect(area);
            let text_wide = wide(text);
            let height = unsafe {
                SelectObject(self.dc, self.fonts[font as usize]);
                DrawTextW(
                    self.dc,
                    text_wide.as_ptr(),
                    -1,
                    &mut measure,
                    DT_CALCRECT | DT_WORDBREAK | DT_RIGHT | DT_NOPREFIX | DT_RTLREADING,
                )
            };
            self.text(text, area, font, color, DT_WORDBREAK | DT_RIGHT);
            return (height * 96 + self.dpi - 1) / self.dpi;
        }
        unsafe {
            SelectObject(self.dc, self.fonts[font as usize]);
            SetTextColor(self.dc, colorref(color));
        }
        let width = |line: &str| {
            let text = wide(line);
            let mut size: SIZE = unsafe { zeroed() };
            unsafe {
                GetTextExtentPoint32W(self.dc, text.as_ptr(), (text.len() - 1) as i32, &mut size);
            }
            size.cx
        };
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            if line.is_empty() {
                line.push_str(word);
                continue;
            }
            let candidate = format!("{line} {word}");
            if width(&candidate) > self.px(area.w) {
                lines.push(std::mem::take(&mut line));
                line.push_str(word);
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        let line_height = 16;
        for (index, line) in lines.iter().enumerate() {
            let text = wide(line);
            let spaces = line.bytes().filter(|value| *value == b' ').count() as i32;
            let extra = (self.px(area.w) - width(line)).max(0);
            unsafe {
                if index + 1 < lines.len() && spaces > 0 {
                    SetTextJustification(self.dc, extra, spaces);
                }
                TextOutW(
                    self.dc,
                    self.px(area.x),
                    self.px(area.y + index as i32 * line_height),
                    text.as_ptr(),
                    (text.len() - 1) as i32,
                );
                SetTextJustification(self.dc, 0, 0);
            }
        }
        lines.len() as i32 * line_height
    }

    pub fn clip(&self, area: BoxRect, action: impl FnOnce()) {
        let r = self.rect(area);
        unsafe {
            let state = SaveDC(self.dc);
            IntersectClipRect(self.dc, r.left, r.top, r.right, r.bottom);
            action();
            RestoreDC(self.dc, state);
        }
    }

    pub fn switch(&self, area: BoxRect, state: State) {
        let position = self.mirror(area);
        let color = match state {
            State::On => self.palette.on,
            State::Off => self.palette.off,
            _ => self.palette.neutral,
        };
        self.round(position, area.h / 2, color, None);
        let right = (state == State::On) != self.rtl;
        let offset = if state == State::Mixed || state == State::Unavailable {
            12
        } else if right {
            21
        } else {
            4
        };
        self.round(
            BoxRect::new(position.x + offset, position.y + 4, 8, 8),
            4,
            self.palette.thumb,
            None,
        );
    }

    pub fn device_icon(&self, area: BoxRect, device: Device) {
        let r = self.mirror(area);
        let line = |points: &[(i32, i32)]| {
            let points = points
                .iter()
                .map(|&(x, y)| (r.x + x, r.y + y))
                .collect::<Vec<_>>();
            self.line(&points, self.palette.icon, 1);
        };
        match device {
            Device::Wifi => {
                line(&[(1, 5), (4, 3), (9, 3), (13, 5)]);
                line(&[(3, 7), (6, 6), (9, 6), (11, 7)]);
                line(&[(5, 9), (7, 8), (9, 9)]);
                self.round(
                    BoxRect::new(r.x + 6, r.y + 10, 3, 3),
                    1,
                    self.palette.icon,
                    None,
                );
            }
            Device::Camera => {
                line(&[(1, 4), (9, 4), (9, 11), (1, 11), (1, 4)]);
                line(&[(9, 7), (14, 4), (14, 11), (9, 8)]);
            }
            Device::Microphone => {
                self.round(
                    BoxRect::new(r.x + 5, r.y + 1, 5, 9),
                    2,
                    self.palette.surface,
                    Some(self.palette.icon),
                );
                line(&[(3, 6), (3, 9), (6, 12), (9, 12), (12, 9), (12, 6)]);
                line(&[(7, 12), (7, 15), (5, 15), (10, 15)]);
            }
            Device::Startup => {}
        }
    }
}
