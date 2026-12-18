use std::{env, error::Error};

use netcorehost::hostfxr::ManagedFunction;
use netcorehost::{nethost, pdcstr, pdcstring::PdCString};

pub struct Reader {
    read: ManagedFunction<extern "system" fn() -> f32>,
}

impl Reader {
    pub fn load() -> Result<Self, Box<dyn Error>> {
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

        Ok(Self { read })
    }

    pub fn read(&self) -> f32 {
        (self.read)()
    }
}
