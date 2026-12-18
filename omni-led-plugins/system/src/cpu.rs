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

pub fn read_data(
    smi: &AllSmi,
    temperature_unit: TemperatureUnit,
    sensor_temperature: Option<f64>,
) -> Vec<Data> {
    smi.get_cpu_info()
        .into_iter()
        .map(|data| Data {
            name: data.cpu_model,
            utilization: data.utilization,
            temperature: select_temperature(sensor_temperature, data.temperature, temperature_unit),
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

fn select_temperature(
    mut sensor: Option<f64>,
    smi: Option<u32>,
    unit: TemperatureUnit,
) -> Option<f64> {
    sensor
        .take()
        .or_else(|| smi.map(f64::from))
        .map(|value| convert(value, unit))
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
pub use cpu_windows::*;

#[cfg(target_os = "windows")]
pub mod cpu_windows {
    use omni_led_sensors::{PIPE_NAME, SensorData};
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::IO::CancelSynchronousIo;

    pub struct Reader {
        stop_tx: mpsc::Sender<()>,
        worker: Option<thread::JoinHandle<()>>,
    }

    impl Reader {
        pub fn start(value: Arc<Mutex<Option<(Instant, f64)>>>) -> Self {
            let (stop_tx, stop_rx) = mpsc::channel();
            let worker = thread::spawn(move || Self::read_values(value, stop_rx));
            Self {
                stop_tx,
                worker: Some(worker),
            }
        }

        fn read_values(value: Arc<Mutex<Option<(Instant, f64)>>>, stop_rx: mpsc::Receiver<()>) {
            const RETRY_DELAY: Duration = Duration::from_millis(500);

            let path = format!(r"\\.\pipe\{PIPE_NAME}");
            let stop_requested =
                |timeout| stop_rx.recv_timeout(timeout) != Err(mpsc::RecvTimeoutError::Timeout);

            while !stop_requested(RETRY_DELAY) {
                if let Ok(mut pipe) = File::open(&path) {
                    loop {
                        if stop_requested(Duration::ZERO) {
                            return;
                        }

                        let Ok(data) = SensorData::read_from(&mut pipe) else {
                            break;
                        };

                        let temperature = data.cpu_temperature;
                        *value.lock().unwrap() = temperature
                            .is_finite()
                            .then_some((Instant::now(), temperature as f64));
                    }
                    *value.lock().unwrap() = None;
                }
            }
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            let _ = self.stop_tx.send(());
            let worker = self.worker.take().unwrap();
            while !worker.is_finished() {
                unsafe {
                    let _ = CancelSynchronousIo(HANDLE(worker.as_raw_handle()));
                }
                thread::sleep(Duration::from_millis(1));
            }
            let _ = worker.join();
        }
    }
}
