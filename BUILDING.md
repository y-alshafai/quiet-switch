# Building Quiet Switch

The source is C# and Windows Forms with .NET 10. It uses the Windows radio and notification-area APIs, and the Windows Settings administrator flow for device-wide camera and microphone access. The privacy flow and its read-back registry values are Windows implementation details and may vary by build. The build restores Microsoft targeting and runtime packs automatically.

Use Docker Desktop in Linux container mode:

```powershell
docker buildx build --progress plain --output type=local,dest=release .
```

The Docker build runs the behavior tests and publishes self-contained Windows executables for x86, x64 and ARM64. Use a Windows desktop session to test the native UI and hardware:

```powershell
dotnet run --project tests/WindowsSmoke -c Release
dotnet run --project tests/WindowsSmoke -c Release -- --popup popup.png
dotnet run --project tests/WindowsSmoke -c Release -- --microphone
dotnet run --project tests/WindowsSmoke -c Release -- --wifi
dotnet run --project tests/WindowsSmoke -c Release -- --camera
```

The access tests may show a Windows administrator prompt. The tests restore the original settings. The Wi-Fi test briefly disconnects a Wi-Fi connection.

Build the setup wizard with the `installer` Docker target, which runs the NSIS compiler:

```powershell
docker buildx build --target installer --output type=local,dest=installer-output .
```

The architecture-specific MSI packages can also be built offline on Windows. Use the matching self-contained executable and the .NET runtime license and notices directory. MSI setup uses an English wizard, and the installed app provides all three languages.

```powershell
python installer/build_msi.py --arch ARM64 --exe release/win-arm64/QuietSwitch.exe --notices runtime-notices --work installer-output --output installer-output/Quiet-Switch-0.1.1-Setup-ARM64.msi
```

The MSI builder reads the executable architecture, validates the package with Windows Installer, extracts the embedded cabinet, and compares every stored file to its original.

Released under the [MIT License](LICENSE).
