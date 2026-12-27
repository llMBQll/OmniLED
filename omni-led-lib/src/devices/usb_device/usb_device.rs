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

#[cfg(test)]
mod tests {
    use mlua::{FromLua, Table};

    use super::*;
    use crate::create_table;
    use crate::devices::usb_device::hid_device::HidDeviceSettings;

    const SIZE: Size = Size {
        width: 1,
        height: 1,
    };

    struct TestHandle {
        connected: bool,
    }

    impl UsbDeviceHandle for TestHandle {
        type SettingsType = HidDeviceSettings; // unused but needed to satisfy the trait
        const TYPE_NAME: &str = "TestDevice";

        fn init(lua: &Lua, settings: Value) -> mlua::Result<(Self, UsbDeviceInfo)> {
            let settings = Table::from_lua(settings, lua)?;
            let connected = settings.get("connected")?;
            let info = UsbDeviceInfo {
                name: "Test".into(),
                size: SIZE,
                transform: None,
                layout: MemoryLayout::BitPerPixel,
            };
            Ok((Self { connected }, info))
        }

        fn write_bytes(&self, _: &[u8]) -> mlua::Result<()> {
            self.connected
                .ok_or_else(|| mlua::Error::runtime("disconnected"))
        }
    }

    fn buffer() -> Buffer {
        Buffer::new(SIZE, MemoryLayout::BytePerPixel)
    }

    #[test]
    fn reconnects_after_backoff() {
        let lua = Lua::new();
        let settings = create_table!(lua, { connected = false });
        let mut device =
            UsbDevice::<TestHandle>::init(&lua, Value::Table(settings.clone())).unwrap();
        assert!(device.handle.is_some());

        // Handle dropped
        device.update(&lua, buffer()).unwrap();
        assert!(device.handle.is_none());
        assert_eq!(device.error_count, 1);

        // Backoff delay did not pass yet
        settings.set("connected", true).unwrap();
        device.update(&lua, buffer()).unwrap();
        assert!(device.handle.is_none());
        assert_eq!(device.error_count, 1);

        // Simulate passed time as if we called the function after the backoff delay
        device.last_update = Instant::now() - BACKOFF_TABLE[0];
        device.update(&lua, buffer()).unwrap();
        assert!(device.handle.is_some());
        assert_eq!(device.error_count, 0);
    }

    #[test]
    fn returns_write_error_after_retries() {
        let lua = Lua::new();
        let settings = create_table!(lua, { connected = false });
        let mut device = UsbDevice::<TestHandle>::init(&lua, Value::Table(settings)).unwrap();

        for (i, &delay) in BACKOFF_TABLE.iter().enumerate() {
            device.update(&lua, buffer()).unwrap();
            assert_eq!(device.error_count, i + 1);

            // Simulate passed time as if we called the function after the backoff delay
            device.last_update = Instant::now() - delay;
        }

        let err = device.update(&lua, buffer()).unwrap_err();
        let err = err.to_string();
        assert!(err.contains("disconnected"), "Actual error: {}", err);
    }
}
