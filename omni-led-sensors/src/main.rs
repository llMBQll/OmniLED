#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod reader;
#[cfg(windows)]
mod service;

#[cfg(windows)]
fn main() {
    service::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("omni-led-sensors only runs on Windows");
    std::process::exit(1);
}
