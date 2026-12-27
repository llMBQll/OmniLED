use log::{debug, warn};
use mlua::{FromLua, Function, Lua, UserData, Value};
use omni_led_derive::FromLuaValue;
use rusb::{DeviceHandle, GlobalContext};
use std::time::Duration;

use crate::devices::device::{MemoryLayout, Settings, Size};
use crate::devices::usb_device::usb_device::{UsbDeviceHandle, UsbDeviceInfo};

pub struct RawUsbDeviceHandle {
    name: String,
    settings: RawUsbSettings,
    handle: DeviceHandle<GlobalContext>,
}

impl UsbDeviceHandle for RawUsbDeviceHandle {
    type SettingsType = RawUsbDeviceSettings;
    const TYPE_NAME: &str = "RawUsbDevice";

    fn init(lua: &Lua, settings: Value) -> mlua::Result<(Self, UsbDeviceInfo)> {
        let settings = RawUsbDeviceSettings::from_lua(settings, lua)?;

        let vendor_id = settings.usb_settings.vendor_id;
        let product_id = settings.usb_settings.product_id;

        let device = rusb::devices().unwrap().iter().find(|device| {
            let desc = device.device_descriptor().unwrap();
            desc.vendor_id() == vendor_id && desc.product_id() == product_id
        });

        let device = match device {
            Some(device) => device,
            None => {
                return Err(mlua::Error::runtime(format!(
                    "Failed to match vendor_id {:#06x} and product_id {:#06x}",
                    vendor_id, product_id
                )));
            }
        };

        let handle = match device.open() {
            Ok(handle) => handle,
            Err(err) => return Err(mlua::Error::runtime(format!("{err}"))),
        };

        let interface = settings.usb_settings.interface;
        let alternate_setting = settings.usb_settings.alternate_setting;

        match handle.kernel_driver_active(interface) {
            Ok(true) => handle.detach_kernel_driver(interface).unwrap(),
            _ => {}
        };

        handle.claim_interface(interface).unwrap();
        handle
            .set_alternate_setting(interface, alternate_setting)
            .unwrap();

        let handle = Self {
            name: settings.name.clone(),
            settings: settings.usb_settings,
            handle,
        };

        let info = UsbDeviceInfo {
            name: settings.name,
            size: settings.screen_size,
            transform: settings.transform,
            layout: settings.memory_layout,
        };

        Ok((handle, info))
    }

    fn write_bytes(&self, bytes: &[u8]) -> mlua::Result<()> {
        let written = self
            .handle
            .write_control(
                self.settings.request_type,
                self.settings.request,
                self.settings.value,
                self.settings.index,
                bytes,
                Duration::from_millis(10),
            )
            .map_err(mlua::Error::external)?;

        (written == bytes.len()).ok_or_else(|| {
            mlua::Error::runtime(format!(
                "Written {} bytes to the USB device, expected {}",
                written,
                bytes.len()
            ))
        })
    }
}

impl Drop for RawUsbDeviceHandle {
    fn drop(&mut self) {
        let interface = self.settings.interface;

        match self.handle.release_interface(interface) {
            Ok(_) => {
                debug!("Released interface for {}", self.name);
                match self.handle.kernel_driver_active(self.settings.interface) {
                    Ok(false) => match self.handle.attach_kernel_driver(self.settings.interface) {
                        Ok(_) => debug!("Reattached kernel driver for {}", self.name),
                        Err(err) => warn!(
                            "Failed to reattach kernel driver for {}: {}",
                            self.name, err
                        ),
                    },
                    _ => debug!("Kernel driver was already attached for {}", self.name),
                }
            }
            Err(err) => warn!("Failed to release interface for {}: {}", self.name, err),
        }
    }
}

#[derive(FromLuaValue, Clone)]
pub struct RawUsbDeviceSettings {
    pub name: String,
    pub screen_size: Size,
    pub usb_settings: RawUsbSettings,
    pub transform: Option<Function>,
    pub memory_layout: MemoryLayout,
}

impl Settings for RawUsbDeviceSettings {
    fn name(&self) -> String {
        self.name.clone()
    }
}

impl UserData for RawUsbDeviceSettings {}

#[derive(FromLuaValue, Clone)]
pub struct RawUsbSettings {
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface: u8,
    pub alternate_setting: u8,
    pub request_type: u8,
    pub request: u8,
    pub value: u16,
    pub index: u16,
}

impl UserData for RawUsbSettings {}
