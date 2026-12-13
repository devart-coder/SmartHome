use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{
    gpio::{Input, PinDriver},
    i2c::I2cDriver,
};

use crate::traits::{
    DisplayBrightness, DisplayConfig, display_bus::DisplayBus, display_power::DisplayPower,
    touchable::Touchable,
};

pub trait Displayable: DisplayBus + DisplayBrightness + DisplayConfig + DisplayPower {
    fn flush_frame(&mut self, x0: u16, y0: u16, x1: u16, y1: u16, buffer: &[u16]) -> Result<()>;
    fn display(&self) -> &Self;
}

// pub trait DisplayFabricTrait: Sized {
//     const WIDTH: usize = 0;
//     const HEIGHT: usize = 0;
//     type DD: DisplayDriver;
//     type TA: Touchable;
//     fn new(driver: Self::DD, width: usize, height: usize) -> anyhow::Result<Self>;
//     fn new_with_default_size(driver: Self::DD) -> anyhow::Result<Self>;
//     fn draw(&mut self);
//     fn set_touch(&mut self, t: Self::TA);
// }
