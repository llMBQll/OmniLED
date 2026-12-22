use std::io::{self, Read};

mod pipe_name;
pub use pipe_name::PIPE_NAME;

#[repr(C)]
pub struct SensorData {
    pub cpu_temperature: f32,
}

impl SensorData {
    pub fn to_le_bytes(self) -> [u8; size_of::<Self>()] {
        self.cpu_temperature.to_le_bytes()
    }

    pub fn read_from(reader: &mut impl Read) -> io::Result<Self> {
        let mut bytes = [0; size_of::<f32>()];
        reader.read_exact(&mut bytes)?;
        Ok(Self {
            cpu_temperature: f32::from_le_bytes(bytes),
        })
    }
}
