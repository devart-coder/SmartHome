use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::i2c::I2cDriver;

pub trait Batteryable: Sized {
    const REG_ADDR: Option<u8> = None;
    fn default(i2c: Arc<Mutex<I2cDriver<'static>>>) -> Result<Self>;
    fn write_reg(&self, reg: u8, val: u8) -> Result<()>;
    fn read_reg(&self, reg: u8) -> Result<u8>;
    fn percent(&self) -> Result<u8>;
    fn is_charging(&self) -> Result<bool>;
    fn poll_power_button_short(&self) -> Result<bool>;
    fn set_enable_poll_power_button_short(&self) -> Result<()>;
    fn is_enable_poll_power_button_short(&self) -> Result<bool>;
    fn power_off(&self) -> Result<()>;
}
