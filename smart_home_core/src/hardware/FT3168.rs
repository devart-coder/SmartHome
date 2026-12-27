use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio9, Gpio38, Input, Output, PinDriver, Pull},
    i2c::I2cDriver,
};
use slint::{
    LogicalPosition,
    platform::{PointerEventButton, WindowEvent},
};

use crate::traits::{i2c_deviceable::I2cDeviceable, touchable::Touchable};

pub struct TouchScreenDriverFT3168<'a> {
    i2c: Arc<Mutex<I2cDriver<'a>>>,
    last_touch: LogicalPosition,
    was_touched: bool,
    touch_pin: PinDriver<'a, Input>,
    rst_pin: PinDriver<'a, Output>,
}
impl<'a> TouchScreenDriverFT3168<'a> {
    pub fn new(
        i2c: Arc<Mutex<I2cDriver<'a>>>,
        touch_pin: Gpio38<'a>,
        rst_pin: Gpio9<'a>,
    ) -> Result<Self> {
        let mut rst_pin = PinDriver::output(rst_pin)?;
        rst_pin.set_low()?;
        FreeRtos::delay_ms(10);
        rst_pin.set_high()?;
        FreeRtos::delay_ms(100);
        let mut touch_pin = PinDriver::input(touch_pin, Pull::Up)?;
        touch_pin.enable_interrupt()?;
        Ok(Self {
            i2c,
            touch_pin,
            last_touch: LogicalPosition::new(0.0, 0.0),
            was_touched: false,
            rst_pin,
        })
    }
}

impl<'a> Touchable for TouchScreenDriverFT3168<'a> {
    fn touch_pin(&self) -> &PinDriver<'a, Input> {
        &self.touch_pin
    }
    fn reset_pin(&self) -> &PinDriver<'a, Output> {
        &self.rst_pin
    }

    fn poll(&mut self) -> Option<WindowEvent> {
        if self.touch_pin.is_low() || self.was_touched {
            let mut buf = [0u8; 6];
            if self.write_read(&[0x01], &mut buf).is_ok() {
                let points = buf[1] & 0x0F;
                if points > 0 {
                    let x = (((buf[2] & 0x0F) as u16) << 8 | (buf[3] as u16)) as f32;
                    let y = (((buf[4] & 0x0F) as u16) << 8 | (buf[5] as u16)) as f32;
                    self.last_touch = LogicalPosition::new(x, y);
                    return if !self.was_touched {
                        self.was_touched = true;
                        Some(WindowEvent::PointerPressed {
                            position: self.last_touch,
                            button: PointerEventButton::Left,
                        })
                    } else {
                        Some(WindowEvent::PointerMoved {
                            position: self.last_touch,
                        })
                    };
                }
            }
        }
        if self.was_touched {
            self.was_touched = false;
            return Some(WindowEvent::PointerReleased {
                position: self.last_touch,
                button: PointerEventButton::Left,
            });
        }
        None
    }

    fn was_touched(&self) -> bool {
        self.was_touched
    }
}
impl<'a> I2cDeviceable for TouchScreenDriverFT3168<'a> {
    const ADDRESS: Option<u8> = Some(0x38);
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
