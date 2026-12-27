use log::{error, warn};
use mlua::{Function, Lua, Value};
use std::time::{Duration, Instant};

use crate::devices::device::{Device, MemoryLayout, Settings, Size};
use crate::renderer::buffer::Buffer;

const BACKOFF_TABLE: &[Duration] = &[
    Duration::from_millis(500),
    Duration::from_millis(1000),
    Duration::from_millis(2000),
    Duration::from_millis(4000),
];

pub struct UsbDeviceInfo {
    pub name: String,
    pub size: Size,
    pub transform: Option<Function>,
    pub layout: MemoryLayout,
}

pub trait UsbDeviceHandle: Sized {
    type SettingsType: Settings;
    const TYPE_NAME: &str;

    fn init(lua: &Lua, settings: Value) -> mlua::Result<(Self, UsbDeviceInfo)>;
    fn write_bytes(&self, bytes: &[u8]) -> mlua::Result<()>;
}

pub struct UsbDevice<T: UsbDeviceHandle> {
    name: String,
    size: Size,
    transform: Option<Function>,
    layout: MemoryLayout,
    settings: Value,
    handle: Option<T>,
    error_count: usize,
    last_update: Instant,
}

impl<T: UsbDeviceHandle> UsbDevice<T> {
    fn write_bytes(&mut self, lua: &Lua, bytes: &[u8]) -> mlua::Result<()> {
        let handle = match &mut self.handle {
            Some(handle) => handle,
            None => {
                let (handle, _) = T::init(lua, self.settings.clone())?;
                self.handle.insert(handle)
            }
        };
        handle.write_bytes(bytes)
    }
}

impl<T: UsbDeviceHandle> Device for UsbDevice<T> {
    type SettingsType
        = T::SettingsType
    where
        Self: Sized;

    fn type_name() -> &'static str {
        T::TYPE_NAME
    }

    fn init(lua: &Lua, settings: Value) -> mlua::Result<Self> {
        let (handle, info) = T::init(lua, settings.clone())?;

        Ok(Self {
            name: info.name,
            size: info.size,
            transform: info.transform,
            layout: info.layout,
            settings,
            handle: Some(handle),
            error_count: 0,
            last_update: Instant::now(),
        })
    }

    fn size(&mut self, _: &Lua) -> mlua::Result<Size> {
        Ok(self.size)
    }

    fn update(&mut self, lua: &Lua, buffer: Buffer) -> mlua::Result<()> {
        if self.error_count != 0 && self.last_update.elapsed() < BACKOFF_TABLE[self.error_count - 1]
        {
            return Ok(());
        }

        let result = match &self.transform {
            Some(transform) => {
                let bytes: Vec<u8> = transform.call(buffer)?;
                self.write_bytes(lua, &bytes)
            }
            None => self.write_bytes(lua, buffer.bytes()),
        };
        self.last_update = Instant::now();

        match result {
            Ok(()) => self.error_count = 0,
            Err(err) => {
                self.handle = None;
                let Some(&delay) = BACKOFF_TABLE.get(self.error_count) else {
                    error!(
                        "'{}' retried {} times but was not successful",
                        self.name,
                        BACKOFF_TABLE.len()
                    );
                    return Err(err);
                };
                warn!(
                    "Write failed, skipping writes for '{}' for {:?}: {}",
                    self.name, delay, err
                );
                self.error_count += 1;
            }
        }
        Ok(())
    }

    fn name(&mut self, _: &Lua) -> mlua::Result<String> {
        Ok(self.name.clone())
    }

    fn memory_layout(&mut self, _lua: &Lua) -> mlua::Result<MemoryLayout> {
        Ok(self.layout)
    }
}
