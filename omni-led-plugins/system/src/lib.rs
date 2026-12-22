use all_smi::AllSmi;
use clap::Parser;
use omni_led_api::cli_types::{
    TEMPERATURE_UNIT_DEFAULT, TEMPERATURE_UNIT_OPTIONS, TemperatureUnit,
};
use omni_led_api::plugin::Plugin;
use omni_led_derive::plugin_entry;
use serde::Serialize;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::sync::{Arc, Mutex};

mod cpu;
mod gpu;
mod mem;
mod util;

#[plugin_entry]
pub fn omni_led_run(plugin: Plugin, args: Vec<&str>) {
    let options = Options::parse_from(args);

    let temperature_unit: TemperatureUnit = options.temperature_unit.into();

    #[cfg(target_os = "windows")]
    let cpu_temp = Arc::new(Mutex::new(Option::<(Instant, f64)>::None));
    #[cfg(target_os = "windows")]
    let _reader = cpu::Reader::start(Arc::clone(&cpu_temp));

    let smi = AllSmi::new().unwrap();
    loop {
        let begin = Instant::now();

        #[cfg(target_os = "windows")]
        let sensor_temperature = cpu_temp
            .lock()
            .unwrap()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(3))
            .map(|(_, temperature)| temperature);

        #[cfg(not(target_os = "windows"))]
        let sensor_temperature = None;

        let data = SystemData {
            cpus: cpu::read_data(&smi, temperature_unit, sensor_temperature),
            gpus: gpu::read_data(&smi, temperature_unit),
            memory: mem::read_data(&smi),
            temperature_unit: temperature_unit.unit(),
        };
        plugin.update(&data).unwrap();

        std::thread::sleep(options.interval.saturating_sub(begin.elapsed()));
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

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct SystemData {
    cpus: Vec<cpu::Data>,
    gpus: Vec<gpu::Data>,
    memory: Option<mem::Data>,
    temperature_unit: char,
}
