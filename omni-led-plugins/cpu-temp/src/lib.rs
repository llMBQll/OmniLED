use clap::Parser;
use log::{error, info, warn};
use netcorehost::{nethost, pdcstr, pdcstring::PdCString};
use omni_led_api::cli_types::{
    TEMPERATURE_UNIT_DEFAULT, TEMPERATURE_UNIT_OPTIONS, TemperatureUnit,
};
use omni_led_api::plugin::Plugin;
use omni_led_derive::plugin_entry;
use serde::Serialize;
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize)]
struct Data {
    temperature: Option<f32>,
}

#[plugin_entry]
pub fn omni_led_run(plugin: Plugin, args: Vec<&str>) {
    let options = Options::parse_from(&args);
    let temperature_unit: TemperatureUnit = options.temperature_unit.into();

    let plugin_path = Path::new(args[0]);
    let path = |file: &str| PdCString::from_os_str(plugin_path.with_file_name(file));

    let assembly = path("CpuTempReader.dll").unwrap();
    let config = path("CpuTempReader.runtimeconfig.json").unwrap();

    let hostfxr = nethost::load_hostfxr_with_assembly_path(&assembly).unwrap();
    hostfxr.set_error_writer(Some(Box::new(|msg| {
        let msg = msg.to_string_lossy();
        println!("{msg}");
        error!("{msg}");
    })));

    let context = hostfxr.initialize_for_runtime_config(&config).unwrap();

    let read = context
        .get_delegate_loader_for_assembly(assembly)
        .unwrap()
        .get_function_with_unmanaged_callers_only::<fn() -> f32>(
            pdcstr!("CpuTemp.Reader, CpuTempReader"),
            pdcstr!("Read"),
        )
        .unwrap();

    let mut available = None;
    loop {
        let started = Instant::now();

        let temperature = Some(read())
            .filter(|&value| value > 0.0 && value <= 125.0)
            .and_then(|value| Some(convert(value, temperature_unit)));

        if available != Some(temperature.is_some()) {
            available = Some(temperature.is_some());
            match temperature {
                Some(_) => info!("CPU temperature available"),
                None => {
                    warn!("CPU temperature unavailable via LibreHardwareMonitor")
                }
            }
        }

        plugin.update(&Data { temperature }).unwrap();
        thread::sleep(options.interval.saturating_sub(started.elapsed()));
    }
}

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Options {
    /// Interval between getting new system data
    #[clap(short, long, value_parser = humantime::parse_duration, default_value = "2sec")]
    interval: Duration,

    /// Temperature unit
    #[clap(short, long, value_parser = TEMPERATURE_UNIT_OPTIONS, default_value = TEMPERATURE_UNIT_DEFAULT)]
    temperature_unit: String,
}

pub fn convert(temperature: f32, output_unit: TemperatureUnit) -> f32 {
    match output_unit {
        TemperatureUnit::Celsius => temperature,
        TemperatureUnit::Fahrenheit => temperature * 1.8 + 32.0,
    }
}
