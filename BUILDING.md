# Build and test Quiet Switch

Quiet Switch is a native Rust application for Windows 10 version 2004 or later and Windows 11.

## Windows executables

Install Rust 1.100.1 or later and put LLVM-MinGW UCRT on your PATH. Add the Windows targets and build:

```powershell
rustup target add aarch64-pc-windows-gnullvm x86_64-pc-windows-gnullvm i686-pc-windows-gnullvm
cargo test --locked
cargo build --release --locked --target aarch64-pc-windows-gnullvm
```

Use the corresponding target for x64 or x86. The resulting executable is `target/<target>/release/quiet-switch.exe`.

## Docker

On a Linux ARM64 Docker host, use the Rust 1.100.1 Bookworm image and the official LLVM-MinGW UCRT archive for Linux ARM64. Mount the repository at `/source`, the archive at `/toolchain.tar.xz`, and an empty writable output folder at `/out`. Run `sh /source/build-docker.sh` inside the container. The script runs the Rust behavior tests, builds all three Windows targets, and inspects their PE headers.

## Installers and Windows tests

Run `python installer/build_msi.py --help` on Windows. The builder needs the architecture-specific executable and a notices directory containing `ThirdPartyNotices.txt`. It verifies the MSI and checks the embedded cabinet against the inputs.

For desktop smoke tests, install Pillow in your test Python environment. Run `python tests/windows_smoke.py <QuietSwitch.exe>`. Run `python tests/benchmark.py --help` for the process benchmark. Native Windows is needed for system tray and hardware verification.
