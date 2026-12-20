use anyhow::{Context, anyhow};

pub trait I2cDeviceable {
    const ADDRESS: Option<u8> = None;
    fn write(&self, reg_addr: u8, bytes: &[u8]) -> anyhow::Result<()> {
        Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("I2C адрес устройства не задан"))?;
        Ok(())
    }
    fn read(&self, reg_addr: u8, buffer: &mut [u8]) -> anyhow::Result<()>;
    fn read_reg(&self, reg_addr: u8) -> anyhow::Result<u8> {
        let mut buffer = [0u8; 1];
        self.read(reg_addr, &mut buffer).context("read_reg")?;
        Ok(buffer[0])
    }
    fn write_reg(&self, reg_addr: u8, byte: u8) -> anyhow::Result<()> {
        self.write(reg_addr, &mut [byte]).context("write_reg")?;
        Ok(())
    }
    fn write_read(&self, bytes: &[u8], buffer: &mut [u8]) -> anyhow::Result<()>;
}
