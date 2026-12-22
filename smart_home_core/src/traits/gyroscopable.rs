use anyhow::Result;

use crate::hardware::QMI8658::Ctr3ValueBuilder;

pub trait Gyroscopable {
    fn gyroscope_enable<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(Ctr3ValueBuilder) -> Ctr3ValueBuilder;
    fn gyroscope_disable(&mut self) -> Result<()>;
    fn read_gyro(&self) -> Result<(f32, f32, f32)>;
}
