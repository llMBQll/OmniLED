#[cfg(target_os = "windows")]
fn main() {
    use std::{env, path::PathBuf, process::Command};

    println!("cargo:rerun-if-changed=managed/CpuTempReader.csproj");
    println!("cargo:rerun-if-changed=managed/Reader.cs");
    println!("cargo:rerun-if-changed=managed/packages.lock.json");

    let profile = env::var("PROFILE").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_dir = out_dir
        .ancestors()
        .find(|path| path.ends_with(&profile))
        .expect("unexpected OUT_DIR layout");

    let config = match profile.as_str() {
        "release" => "Release",
        "debug" => "Debug",
        other => panic!("Unexpected profile '{}'", other),
    };
    let status = Command::new("dotnet")
        .args([
            "publish",
            "managed/CpuTempReader.csproj",
            "-c",
            config,
            "--no-self-contained",
            "-p:RestoreLockedMode=true",
            "-o",
            target_dir.to_str().unwrap(),
        ])
        .status()
        .expect("failed to run dotnet, is the .NET 10 SDK installed?");
    assert!(status.success(), "dotnet publish failed");
}

#[cfg(not(target_os = "windows"))]
fn main() {}
