use std::{env, error::Error};

use netcorehost::{nethost, pdcstr, pdcstring::PdCString};

/// Hosts the .NET runtime and calls the managed LibreHardwareMonitor reader.
pub struct Reader {
    read: Box<dyn Fn() -> f32 + Send>,
}

impl Reader {
    pub fn load() -> Result<Self, Box<dyn Error>> {
        // A service starts in System32, so locate the managed files next to the exe
        let dir = env::current_exe()?
            .parent()
            .ok_or("executable has no directory")?
            .to_owned();
        let path = |file: &str| PdCString::from_os_str(dir.join(file));
        let assembly = path("CpuTempReader.dll")?;

        let context = nethost::load_hostfxr_with_assembly_path(&assembly)?
            .initialize_for_runtime_config(path("CpuTempReader.runtimeconfig.json")?)?;
        let read = context
            .get_delegate_loader_for_assembly(assembly)?
            .get_function_with_unmanaged_callers_only::<fn() -> f32>(
                pdcstr!("CpuTemp.Reader, CpuTempReader"),
                pdcstr!("Read"),
            )?;

        Ok(Self {
            read: Box::new(move || read()),
        })
    }

    /// Temperature in Celsius, `NaN` when there is no reading.
    pub fn read(&self) -> f32 {
        (self.read)()
    }
}
