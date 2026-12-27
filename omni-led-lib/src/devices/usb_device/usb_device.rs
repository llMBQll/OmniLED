use mlua::{Function, Lua, Value};

use crate::devices::device::{Device, MemoryLayout, Settings, Size};
use crate::renderer::buffer::Buffer;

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
    handle: T,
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
        let (handle, info) = T::init(lua, settings)?;

        Ok(Self {
            name: info.name,
            size: info.size,
            transform: info.transform,
            layout: info.layout,
            handle,
        })
    }

    fn size(&mut self, _: &Lua) -> mlua::Result<Size> {
        Ok(self.size)
    }

    fn update(&mut self, _: &Lua, buffer: Buffer) -> mlua::Result<()> {
        match &self.transform {
            Some(transform) => {
                let bytes: Vec<u8> = transform.call(buffer)?;
                self.handle.write_bytes(&bytes)
            }
            None => self.handle.write_bytes(buffer.bytes()),
        }
    }

    fn name(&mut self, _: &Lua) -> mlua::Result<String> {
        Ok(self.name.clone())
    }

    fn memory_layout(&mut self, _lua: &Lua) -> mlua::Result<MemoryLayout> {
        Ok(self.layout)
    }
}
