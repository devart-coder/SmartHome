use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{
    gpio::{Input, PinDriver},
    i2c::I2cDriver,
};
use slint::{LogicalPosition, platform::WindowEvent};

pub trait Touchable {
    fn poll(&mut self) -> Option<WindowEvent>;
    fn was_touched(&self) -> bool;
}
