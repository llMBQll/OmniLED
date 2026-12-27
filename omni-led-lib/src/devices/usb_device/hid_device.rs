use mlua::{FromLua, Function, Lua, UserData, Value};
use omni_led_derive::FromLuaValue;

use crate::devices::device::{MemoryLayout, Settings, Size};
use crate::devices::usb_device::usb_device::{UsbDeviceHandle, UsbDeviceInfo};

pub struct HidDeviceHandle {
    handle: hidapi::HidDevice,
}

impl UsbDeviceHandle for HidDeviceHandle {
    type SettingsType = HidDeviceSettings;
    const TYPE_NAME: &str = "HidDevice";

    fn init(lua: &Lua, settings: Value) -> mlua::Result<(Self, UsbDeviceInfo)> {
        let settings = HidDeviceSettings::from_lua(settings, lua)?;

        let vendor_id = settings.hid_settings.vendor_id;
        let product_id = settings.hid_settings.product_id;
        let interface = settings.hid_settings.interface;

        let api = hidapi::HidApi::new().map_err(mlua::Error::external)?;
        let device = api.device_list().find(|device| {
            device.vendor_id() == vendor_id
                && device.product_id() == product_id
                && device.interface_number() == interface as i32
        });

        let device = match device {
            Some(device) => device,
            None => {
                return Err(mlua::Error::runtime(format!(
                    "Failed to match vendor_id {:#06x} and product_id {:#06x} with interface {:#04x}",
                    vendor_id, product_id, interface,
                )));
            }
        };

        let handle = device.open_device(&api).map_err(mlua::Error::external)?;
        let handle = Self { handle };

        let info = UsbDeviceInfo {
            name: settings.name,
            size: settings.screen_size,
            transform: settings.transform,
            layout: settings.memory_layout,
        };

        Ok((handle, info))
    }

    fn write_bytes(&self, bytes: &[u8]) -> mlua::Result<()> {
        let mut buffer = Vec::with_capacity(bytes.len() + 1);
        buffer.push(0x00);
        buffer.extend_from_slice(bytes);

        self.handle
            .send_feature_report(&buffer)
            .map_err(mlua::Error::external)
    }
}

#[derive(FromLuaValue, Clone)]
pub struct HidDeviceSettings {
    pub name: String,
    pub screen_size: Size,
    pub hid_settings: HidSettings,
    pub transform: Option<Function>,
    pub memory_layout: MemoryLayout,
}

impl Settings for HidDeviceSettings {
    fn name(&self) -> String {
        self.name.clone()
    }
}

impl UserData for HidDeviceSettings {}

#[derive(FromLuaValue, Clone)]
pub struct HidSettings {
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface: u8,
}

impl UserData for HidSettings {}
