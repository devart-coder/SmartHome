use anyhow::Result;

pub trait Gyroscopable {
    fn enable_gyroscope(&mut self, enable: bool, range_odr: u8) -> Result<()>;
    fn read_gyro(&self) -> Result<(f32, f32, f32)>;
}
