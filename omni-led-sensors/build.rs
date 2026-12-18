#[cfg(all(windows, feature = "service"))]
fn main() {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    #[path = "src/pipe_name.rs"]
    mod omni_led_sensors;

    println!("cargo:rerun-if-changed=src/pipe_name.rs");
    println!("cargo:rerun-if-changed=sensors-service.wxs.in");
    println!("cargo:rerun-if-changed=managed/CpuTempReader.csproj");
    println!("cargo:rerun-if-changed=managed/Reader.cs");
    println!("cargo:rerun-if-changed=managed/packages.lock.json");

    let profile = std::env::var("PROFILE").unwrap();
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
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

    let files = std::fs::read_to_string(target_dir.join("runtime-dependencies.txt")).unwrap();
    let mut payload = String::new();
    for file in files.lines().filter(|file| !file.ends_with(".pdb")) {
        assert!(
            Path::new(file).components().count() == 1,
            "Nested paths are not supported: '{file}'"
        );

        payload.push_str(&format!(r#"<File Source="$(sys.SOURCEFILEDIR)\{file}" />"#));
    }
    let fragment = include_str!("sensors-service.wxs.in")
        .replace("@PIPE_NAME@", omni_led_sensors::PIPE_NAME)
        .replace("@RUNTIME_DEPENDENCIES@", &payload);
    std::fs::write(target_dir.join("sensors-service.wxs"), fragment)
        .expect("failed to write the sensors service WiX fragment");
}

#[cfg(not(all(windows, feature = "service")))]
fn main() {}
