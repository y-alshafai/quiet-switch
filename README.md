# Quiet Switch

Quiet Switch is a Windows tray utility for Wi-Fi, camera, and microphone controls. Open the tray panel to check device status, change access, or set a timer.

<p>
  <img src="docs/screenshots/tray.png" height="270" alt="Quiet Switch tray panel with three device controls">
  <img src="docs/screenshots/timer.png" height="270" alt="Quiet Switch temporary Wi-Fi access dialog">
</p>

## Download

[Download Quiet Switch](https://github.com/y-alshafai/quiet-switch/releases/latest) for Windows 11 or Windows 10 version 2004 (build 19041) or later. Choose the installer (MSI) or portable ZIP for ARM64, x64, or x86. Find your architecture under **Settings > System > About > System type**. Hardware and Windows policy can limit which controls are available.

For the portable edition, extract the ZIP and open `QuietSwitch.exe`. The runtime is included. The release includes SHA-256 checksums.

## Use Quiet Switch

- Click or hover over the tray icon to open the controls.
- Use **Privacy mode** to turn off camera and microphone access together. Windows may ask for administrator approval.
- Use **Temporary access** to turn a control off when its timer ends. Keep Quiet Switch running until then.
- Use **Appearance** and **Language** to set your theme and choose English, French, or Arabic.

Quiet Switch runs locally without an account, telemetry, or an installed background service.

## Build and contribute

See [build and test instructions](BUILDING.md). To [report a bug or suggest a change](https://github.com/y-alshafai/quiet-switch/issues), include your app version, Windows version, architecture, and steps to reproduce. Remove personal paths and account names from attachments.

Source licensed under the [MIT License](LICENSE).

Built by [Yamen Alshafai](https://github.com/y-alshafai).
