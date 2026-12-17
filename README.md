# Quiet Switch

Quiet Switch is a small, open-source Windows tray app for Wi-Fi, camera, and microphone access. Open the panel to see the current Windows settings, change access, or set a timer.

<p>
  <img src="docs/screenshots/tray.png" height="270" alt="Quiet Switch tray panel with three device controls">
  <img src="docs/screenshots/timer.png" height="270" alt="Quiet Switch temporary access dialog with duration presets">
</p>

## Download

Choose a portable ZIP or MSI installer for ARM64, x64, or x86 from the [latest release](https://github.com/y-alshafai/quiet-switch/releases/latest). Your PC's architecture is under **Settings → System → About → System type**. Quiet Switch supports Windows 11 and Windows 10 version 2004 or later. Open `QuietSwitch.exe` after extracting the portable ZIP.

The Rust edition uses native Windows APIs. It runs locally without an account, telemetry, or an installed background service. Device polling stops while the tray panel is closed. The release includes SHA-256 checksums.

## Use Quiet Switch

- Hover over or select the tray icon by the clock.
- Use **Privacy mode** to turn off camera and microphone access together. Windows may request administrator approval when you change either setting.
- Use **Temporary access** to set an end time for Wi-Fi, camera, or microphone access. Keep the app running for the timer to finish.
- Open **Appearance** to choose a theme or **Panel options** for English, French, Arabic, keyboard shortcuts, or pinning.
- Turn on **Start with Windows** to open this copy at sign-in.

See the [build and test instructions](BUILDING.md) to work on the code. Bug reports, suggestions, and pull requests are welcome. Include the app version, Windows version, architecture, and steps to reproduce when you [open an issue](https://github.com/y-alshafai/quiet-switch/issues).

Quiet Switch is released under the [MIT License](LICENSE).
