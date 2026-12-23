use std::sync::{Arc, Mutex};

use crate::traits::i2c_deviceable::I2cDeviceable;
use anyhow::{Result, anyhow};
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio10, Input, PinDriver, Pull},
    i2c::{I2cConfig, I2cDriver},
};

use crate::traits::batteryable::Batteryable;
#[repr(u8)]
pub enum Axp2101Reg {
    PmuStatus1 = 0x00,
    PmuStatus2 = 0x01,
    CommonConfig = 0x10,
    ChargeCtrl = 0x18,
    IrqStatus1 = 0x49,
    IrqEn1 = 0x41,
    ChargeCurrent = 0x62,
    LdoEnable0 = 0x90,
    Aldo1Voltage = 0x92,
    Aldo2Voltage = 0x93,
    Aldo3Voltage = 0x94,
    Aldo4Voltage = 0x95,
    Bldo1Voltage = 0x96,
    BatterySoc = 0xA4,
}
#[repr(u8)]
pub enum ChargeCurrent {
    Max200mA = 0x08,
    Max300mA = 0x0A,
    Max400mA = 0x0C,
    Max500mA = 0x10,
}
pub struct BatteryDriverAXP1201 {
    i2c: Arc<Mutex<I2cDriver<'static>>>,
    power_pin: Option<PinDriver<'static, Input>>,
}
impl Batteryable for BatteryDriverAXP1201 {
    fn power_pin<'a>(&self) -> &Option<PinDriver<'a, Input>> {
        &self.power_pin
    }
    fn is_enable_poll_power_button_short(&self) -> Result<bool> {
        let res = self.read_reg(Axp2101Reg::IrqEn1 as u8)?;
        Ok((res & 0x08) != 0)
    }
    fn set_enable_poll_power_button_short(&self) -> Result<()> {
        let irq1 = self.read_reg(Axp2101Reg::IrqEn1 as u8)?;
        self.write_reg(Axp2101Reg::IrqEn1 as u8, irq1 | 0x08)?;
        self.write_reg(Axp2101Reg::IrqStatus1 as u8, 0xFF)?;
        Ok(())
    }
    fn default(
        power_pin: Option<Gpio10<'static>>,
        i2c: Arc<Mutex<I2cDriver<'static>>>,
    ) -> Result<Self> {
        let power_pin = power_pin
            .map(|pin| PinDriver::input(pin, Pull::Up))
            .transpose()?;
        let driver = Self { i2c, power_pin };
        driver.write_reg(Axp2101Reg::LdoEnable0 as u8, 0x1F)?;
        driver.write_reg(Axp2101Reg::Aldo1Voltage as u8, 0x1C)?; // 3.3V
        driver.write_reg(Axp2101Reg::Aldo2Voltage as u8, 0x1C)?; // 3.3V
        driver.write_reg(
            Axp2101Reg::ChargeCurrent as u8,
            ChargeCurrent::Max200mA as u8,
        )?;
        driver.set_enable_poll_power_button_short()?;
        FreeRtos::delay_ms(50);
        Ok(driver)
    }
    /// Возвращает процент заряда батареи (0..=100%)
    fn percent(&self) -> Result<u8> {
        let soc = self.read_reg(Axp2101Reg::BatterySoc as u8)?;
        Ok(soc.min(100))
    }
    /// Проверяет, подключен ли кабель зарядки (VBUS)
    fn is_charging(&self) -> Result<bool> {
        let status = self.read_reg(Axp2101Reg::PmuStatus1 as u8)?;
        Ok((status & 0x20) != 0)
    }
    /// Проверяет короткое нажатие физической кнопки питания и сбрасывает флаг
    fn poll_power_button_short(&self) -> Result<bool> {
        let irq = self.read_reg(Axp2101Reg::IrqStatus1 as u8)?;
        if (irq & 0x08) != 0 {
            self.write_reg(Axp2101Reg::IrqStatus1 as u8, 0x08)?; // Сброс флага
            return Ok(true);
        }
        Ok(false)
    }
    /// Полностью выключает питание платы
    fn power_off(&self) -> Result<()> {
        self.write_reg(Axp2101Reg::CommonConfig as u8, 0x01)
    }
}
impl I2cDeviceable for BatteryDriverAXP1201 {
    const ADDRESS: Option<u8> = Some(0x34);
    fn write_reg(&self, reg: u8, val: u8) -> Result<()> {
        let addr = Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("Не указан адрес драйвера"))?;
        Ok(self
            .i2c
            .lock()
            .map_err(|_| anyhow::anyhow!("Ошибка захвата мьютекса I2C"))?
            .write(addr, &[reg, val], 100)?)
    }
    fn read_reg(&self, reg: u8) -> Result<u8> {
        let addr = Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("Не указан адрес драйвера"))?;
        let mut buf = [0u8; 1];
        self.i2c
            .lock()
            .map_err(|_| anyhow::anyhow!("Ошибка захвата мьютекса I2C"))?
            .write_read(addr, &[reg], &mut buf, 100)?;
        Ok(buf[0])
    }
    fn read(&self, reg_addr: u8, buffer: &mut [u8]) -> anyhow::Result<()> {
        let address =
            Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("I2C адрес устройства не задан"))?;
        let mut v = Vec::with_capacity(buffer.len() + 1);
        v.push(reg_addr);
        v.extend_from_slice(buffer);
        let mut i2c_unlocked = self
            .i2c
            .lock()
            .map_err(|_| anyhow!("Ошибка блокировки I2C Mutex"))?;
        i2c_unlocked.write_read(address, &[reg_addr], buffer, 100)?;
        Ok(())
    }
    fn write(&self, reg_addr: u8, bytes: &[u8]) -> anyhow::Result<()> {
        let address =
            Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("I2C адрес устройства не задан"))?;
        let mut buf = Vec::with_capacity(bytes.len() + 1);
        buf.push(reg_addr);
        buf.extend_from_slice(bytes);
        let mut i2c_unlocked = self
            .i2c
            .lock()
            .map_err(|_| anyhow!("Ошибка блокировки I2C Mutex"))?;
        i2c_unlocked.write(address, &buf, 100)?;
        Ok(())
    }
    fn write_read(&self, bytes: &[u8], buffer: &mut [u8]) -> anyhow::Result<()> {
        let address =
            Self::ADDRESS.ok_or_else(|| anyhow::anyhow!("I2C адрес устройства не задан"))?;
        let mut i2c_unlocked = self
            .i2c
            .lock()
            .map_err(|_| anyhow!("Ошибка блокировки I2C Mutex"))?;
        i2c_unlocked.write_read(address, bytes, buffer, 100)?;
        Ok(())
    }
}
