use all_smi::{AllSmi, device::CoreType};
use omni_led_api::cli_types::TemperatureUnit;
use serde::Serialize;

use crate::util::convert;

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Data {
    name: String,
    utilization: f64,
    temperature: Option<f64>,
    power_consumption: Option<f64>,
    cores: Vec<CoreData>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct CoreData {
    id: u32,
    utilization: f64,
    r#type: &'static str,
}

pub fn read_data(smi: &AllSmi, temperature_unit: TemperatureUnit) -> Vec<Data> {
    smi.get_cpu_info()
        .into_iter()
        .map(|data| Data {
            name: data.cpu_model,
            utilization: data.utilization,
            temperature: data
                .temperature
                .and_then(|temperature| Some(convert(temperature, temperature_unit))),
            power_consumption: data.power_consumption,
            cores: data
                .per_core_utilization
                .into_iter()
                .map(|data| CoreData {
                    id: data.core_id,
                    utilization: data.utilization,
                    r#type: map_core_type(data.core_type),
                })
                .collect(),
        })
        .collect()
}

fn map_core_type(r#type: CoreType) -> &'static str {
    match r#type {
        CoreType::Super => "Super",
        CoreType::Performance => "Performance",
        CoreType::Efficiency => "Efficiency",
        CoreType::Standard => "Standard",
    }
}

#[cfg(target_os = "windows")]
pub mod cpu_temp {
    use std::{fs::OpenOptions, io::Read};

    pub fn read_values() -> std::io::Result<()> {
        let mut pipe = OpenOptions::new()
            .read(true)
            .open(r"\\.\pipe\omni-led-sensors")?;
        let mut buffer = [0u8; 4];

        loop {
            pipe.read_exact(&mut buffer)?;

            let res = f32::from_le_bytes(buffer);
            println!("Received: {res}");
        }
    }
}
