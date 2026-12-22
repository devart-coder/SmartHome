use anyhow::Result;

use crate::hardware::QMI8658::Ctr2ValueBuilder;

pub trait Accelerometerable {
    fn accel_enable<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(Ctr2ValueBuilder) -> Ctr2ValueBuilder;
    fn accel_disable(&mut self) -> Result<()>;
    fn read_accel(&self) -> Result<(f32, f32, f32)>;
    fn set_low_power(&mut self) -> Result<()>;
}
