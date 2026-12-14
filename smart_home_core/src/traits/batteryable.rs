use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::i2c::I2cDriver;

use crate::traits::i2c_deviceable::I2cDeviceable;

pub trait Batteryable: Sized {
    fn default(i2c: Arc<Mutex<I2cDriver<'static>>>) -> Result<Self>;
    fn percent(&self) -> Result<u8>;
    fn is_charging(&self) -> Result<bool>;
    fn poll_power_button_short(&self) -> Result<bool>;
    fn set_enable_poll_power_button_short(&self) -> Result<()>;
    fn is_enable_poll_power_button_short(&self) -> Result<bool>;
    fn power_off(&self) -> Result<()>;
}
