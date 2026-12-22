# Build Quiet Switch

You need an ARM64 Windows 11 PC, Rust and LLVM-MinGW:

```powershell
winget install Rustlang.Rustup MartinStorsjo.LLVM-MinGW.UCRT
```

Then, in this folder:

```powershell
.\build.ps1 test
.\build.ps1 build --release
.\build.ps1 package
```

`package` writes the ZIP and its SHA-256 to `dist`. Other build output goes to `%USERPROFILE%\.cargo\target-quiet-switch`, or to `CARGO_TARGET_DIR` if you set it.

`--show` opens the panel at once. `--preview` opens a test panel with pretend devices, which leaves Windows, the tray, the shortcut and the saved preferences alone.

## Code

| File | Job |
|---|---|
| `src/main.rs` | Window, tray icon, hovering, placing |
| `src/ui.rs` | Pages, keyboard, mouse, animation |
| `src/model.rs` | Privacy mode, undo and timers, without Windows |
| `src/system.rs` | Wi-Fi, camera, microphone, startup, preferences |
| `src/gfx.rs`, `src/glass.rs` | Drawing, and the liquid glass effect |
| `src/strings.rs` | French and Arabic |
| `src/access.rs` | Screen reader announcements |

`assets/make.mjs` rebuilds the icon from `assets/icon.svg`.
