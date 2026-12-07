# Quiet Switch

Quiet Switch is a small, free Windows tray utility for switching Wi-Fi on or off and managing Windows camera and microphone access. Its design favors simple controls, clear status, and low CPU activity. When you close the tray panel, the app stops polling device state and waits for Windows events.

Quiet Switch runs locally. It includes no telemetry, usage tracking, account requirement, advertising, or installed background service. The source is available under the [MIT License](LICENSE), and the release includes SHA-256 checksums for the downloads.

<p>
  <img src="docs/screenshots/tray.png" height="270" alt="Quiet Switch tray panel with Wi-Fi, camera, and microphone controls">
  <img src="docs/screenshots/timer.png" height="270" alt="Quiet Switch temporary Wi-Fi access dialog with duration presets">
</p>

[About screenshot](docs/screenshots/about.png)

## Download

Get the [Quiet Switch 0.1 release](https://github.com/y-alshafai/quiet-switch/releases/tag/v0.1). Pick the MSI installer or portable ZIP for your Windows system type: **ARM64** for Windows on ARM, **x64** for 64-bit Intel or AMD systems, or **x86** for 32-bit Windows 10. Quiet Switch supports Windows 11 and Windows 10 build 19041 or later, subject to hardware and Windows policy.

For the portable edition, extract the ZIP and open `QuietSwitch.exe`. The runtime is bundled. Hover over the tray icon or click it to open the controls. Camera and microphone changes may require Windows administrator approval.

- **Privacy Mode** turns off Windows camera and microphone access together.
- **Temporary access** sets a timer for Wi-Fi, camera, or microphone access. Keep Quiet Switch running until the timer ends.
- **Appearance** offers light, dark, and system themes. The interface supports English, French, and Arabic.

## Feedback

Have an idea or found a bug? [Open an issue or comment on an existing one](https://github.com/y-alshafai/quiet-switch/issues). Tell us what you'd like to change or how to reproduce a problem. Feedback and pull requests are welcome.

Built by [Yamen Alshafai](https://github.com/y-alshafai). See [build instructions](BUILDING.md) to compile the app yourself.
