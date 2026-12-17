use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap();
    if !target.ends_with("windows-gnullvm") {
        return;
    }
    let directory = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let resource = directory.join("quiet-switch.res");
    let status = Command::new("llvm-rc")
        .arg("/FO")
        .arg(&resource)
        .arg("assets/QuietSwitch.rc")
        .status()
        .expect("LLVM-MinGW's llvm-rc must be on PATH");
    assert!(status.success(), "Could not compile Windows resources");
    println!("cargo:rustc-link-arg={}", resource.display());
    println!("cargo:rerun-if-changed=assets/QuietSwitch.rc");
    println!("cargo:rerun-if-changed=assets/QuietSwitch.ico");
}
