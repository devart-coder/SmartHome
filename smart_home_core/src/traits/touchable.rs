use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{
    gpio::{Input, Output, PinDriver},
    i2c::I2cDriver,
};
use slint::{LogicalPosition, platform::WindowEvent};

pub trait Touchable {
    fn reset_pin(&self) -> &PinDriver<'_, Output>;
    fn touch_pin(&self) -> &PinDriver<'_, Input>;
    fn poll(&mut self) -> Option<WindowEvent>;
    fn was_touched(&self) -> bool;
}
