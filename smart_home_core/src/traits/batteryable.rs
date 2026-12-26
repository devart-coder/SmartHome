use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{
    gpio::{Gpio10, Input, PinDriver},
    i2c::I2cDriver,
};

use crate::{hardware::AXP2101::LdoChannel, traits::i2c_deviceable::I2cDeviceable};

pub trait Batteryable: Sized {
    fn default(
        power_pin: Option<Gpio10<'static>>,
        i2c: Arc<Mutex<I2cDriver<'static>>>,
    ) -> Result<Self>;
    fn percent(&self) -> Result<u8>;
    fn is_charging(&self) -> Result<bool>;
    fn poll_power_button_short(&self) -> Result<bool>;
    fn set_enable_poll_power_button_short(&self) -> Result<()>;
    fn is_enable_poll_power_button_short(&self) -> Result<bool>;
    fn power_off(&self) -> Result<()>;
    fn power_pin<'a>(&self) -> &Option<PinDriver<'a, Input>>;
    /// Включает один или несколько каналов LDO, сохраняя состояние остальных
    fn enable_ldo(&self, channel: LdoChannel) -> Result<()>;
    /// Отключает только указанные каналы LDO (например, питание периферии перед сном)
    fn disable_ldo(&self, channel: LdoChannel) -> Result<()>;
}
