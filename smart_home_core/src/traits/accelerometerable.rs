use anyhow::Result;

use crate::hardware::QMI8658::Ctr2ValueBuilder;

pub trait Accelerometerable {
    fn enable_accelerometer<F>(&mut self, enable: bool, f: F) -> Result<()>
    where
        F: FnOnce(Ctr2ValueBuilder) -> Ctr2ValueBuilder;
    fn read_accel(&self) -> Result<(f32, f32, f32)>;
}
