#!/bin/sh
set -eu

rustc --version
mkdir -p /tmp/llvm /tmp/source
tar -xJf /toolchain.tar.xz -C /tmp/llvm --strip-components=1
export PATH="/tmp/llvm/bin:$PATH"
cp /source/Cargo.toml /source/Cargo.lock /source/build.rs /tmp/source/
cp -r /source/src /source/assets /tmp/source/
cd /tmp/source
cargo test --locked
rustup target add aarch64-pc-windows-gnullvm x86_64-pc-windows-gnullvm i686-pc-windows-gnullvm

for entry in aarch64:ARM64:0xAA64 x86_64:x64:0x8664 i686:x86:0x14C; do
    triple="${entry%%:*}-pc-windows-gnullvm"
    rest="${entry#*:}"
    arch="${rest%%:*}"
    machine="${rest#*:}"
    cargo build --release --locked --target "$triple"
    mkdir -p "/out/$arch"
    executable="target/$triple/release/quiet-switch.exe"
    llvm-readobj --file-headers --coff-imports "$executable" > "/out/$arch/pe.txt"
    grep -i "($machine)" "/out/$arch/pe.txt"
    cp "$executable" "/out/$arch/QuietSwitch.exe"
    if ! tests=$(cargo test --locked --target "$triple" --no-run 2>&1); then
        printf '%s\n' "$tests"
        exit 1
    fi
    printf '%s\n' "$tests"
    test_executable=$(printf '%s\n' "$tests" | sed -n 's/.*Executable unittests src\/main\.rs (\([^)]*\.exe\)).*/\1/p')
    test -f "$test_executable"
    cp "$test_executable" "/out/$arch/QuietSwitch-tests.exe"
done
