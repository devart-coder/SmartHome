
use anyhow::Result;

use crate::traits::{
    DisplayBrightness, DisplayConfig, display_bus::DisplayBus, display_power::DisplayPower,
};

pub trait Displayable: DisplayBus + DisplayBrightness + DisplayConfig + DisplayPower {
    fn flush_frame(&mut self, x0: u16, y0: u16, x1: u16, y1: u16, buffer: &[u16]) -> Result<()>;
    fn display(&self) -> &Self;
}
