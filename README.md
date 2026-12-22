# Quiet Switch

Quiet Switch turns Wi-Fi, camera access and microphone access on or off from the notification area. It is written in Rust and made for Windows 11 on ARM: 100% native ARM64, with no emulation.

Everything stays on your PC. There is no account, telemetry or background service.

<p>
  <img src="docs/light.png" width="32%" alt="The panel in the light theme: switches for Wi-Fi, camera, microphone and privacy mode">
  <img src="docs/timer.png" width="32%" alt="Temporary access: a number of minutes, four presets and the time it ends">
  <img src="docs/dark.png" width="32%" alt="The panel in the dark theme">
</p>

## Download

Download the ZIP from [Releases](https://github.com/y-alshafai/quiet-switch/releases/latest), extract it to a folder you will keep and open `QuietSwitch.exe`. It needs Windows 11 on an ARM PC and does not run on Intel or AMD PCs. The program is not signed, so Windows may ask you to confirm before it opens.

## Use

Rest the pointer on the icon by the clock, or click it. The icon may be behind the small arrow.

- **Switches.** Turn Wi-Fi, camera access or microphone access on or off. Camera and microphone access apply to the whole PC, so Windows asks for administrator approval.
- **Privacy mode.** One switch turns off camera and microphone access together. Turning it back restores only what it turned off.
- **Temporary access.** The timer button beside a switch gives access for 1 to 1440 minutes, then turns it off. Keep Quiet Switch running until then. Windows may ask for approval again when the time is over.
- **Pin.** The pin keeps the panel open while you work in another window.
- **Settings.** Start with Windows, light or dark theme, English, French or Arabic, a keyboard shortcut (Ctrl+Alt+Q or Ctrl+Shift+Q), and links to the matching Windows settings.

The panel also works from the keyboard: arrows or Tab to move, Enter to choose, Esc to go back.

Quiet Switch uses about 3 MB of memory after it starts, about 11 MB once its panel has been used and closed, and no measurable CPU time while closed.

## Build and contribute

See [BUILDING.md](BUILDING.md). Report a fault in [Issues](https://github.com/y-alshafai/quiet-switch/issues), without personal information.

## Licence

[MIT License](LICENSE). Components are listed in [ThirdPartyNotices.txt](ThirdPartyNotices.txt).

Built by [Yamen Alshafai](https://github.com/y-alshafai).
