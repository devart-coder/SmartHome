use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{delay::FreeRtos, i2c::I2cDriver};

use crate::traits::{
    i2c_deviceable::I2cDeviceable,
    motionable::Motionable,
    pedometrable::Pedometrable,
    raise_to_wakeable::{RaiseToWakeable, WakeSensitivity},
};

pub struct AccelerometrDriverQMI8658<'a> {
    i2c: Arc<Mutex<I2cDriver<'a>>>,
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccelScale {
    G2 = 0x00,  // ±2g  (16384.0 LSB/g)
    G4 = 0x10,  // ±4g  (8192.0 LSB/g)
    G8 = 0x20,  // ±8g  (4096.0 LSB/g)
    G16 = 0x30, // ±16g (2048.0 LSB/g)
}

impl AccelScale {
    pub fn sensitivity(self) -> f32 {
        match self {
            Self::G2 => 16384.0,
            Self::G4 => 8192.0,
            Self::G8 => 4096.0,
            Self::G16 => 2048.0,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GyroScale {
    Dps16 = 0x00,   // ±16 °/с   (2048.0 LSB/dps)
    Dps32 = 0x10,   // ±32 °/с   (1024.0 LSB/dps)
    Dps64 = 0x20,   // ±64 °/с   (512.0 LSB/dps)
    Dps128 = 0x30,  // ±128 °/с  (256.0 LSB/dps)
    Dps256 = 0x40,  // ±256 °/с  (128.0 LSB/dps)
    Dps512 = 0x50,  // ±512 °/с  (64.0 LSB/dps)
    Dps1024 = 0x60, // ±1024 °/с (32.0 LSB/dps)
    Dps2048 = 0x70, // ±2048 °/с (16.0 LSB/dps)
}

impl GyroScale {
    pub fn sensitivity(self) -> f32 {
        match self {
            Self::Dps16 => 2048.0,
            Self::Dps32 => 1024.0,
            Self::Dps64 => 512.0,
            Self::Dps128 => 256.0,
            Self::Dps256 => 128.0,
            Self::Dps512 => 64.0,
            Self::Dps1024 => 32.0,
            Self::Dps2048 => 16.0,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorOdr {
    Hz1000 = 0x03,
    Hz500 = 0x04,
    Hz250 = 0x05,
    Hz125 = 0x06,
    Hz62_5 = 0x07,
    Hz31_25 = 0x08,
    LowPower128Hz = 0x0C, // Только для акселерометра
    LowPower21Hz = 0x0D,  // Только для акселерометра
    LowPower11Hz = 0x0E,  // Только для акселерометра
    LowPower3Hz = 0x0F,   // Только для акселерометра
}

impl<'a> AccelerometrDriverQMI8658<'a> {
    pub fn new(i2c: Arc<Mutex<I2cDriver<'a>>>) -> Result<Self> {
        let mut driver = Self { i2c };
        driver.write_reg(0x60, 0xB0)?; // Soft Reset
        esp_idf_hal::delay::FreeRtos::delay_ms(15);
        // 1. CTRL1: автоинкремент (0x40) + Big-Endian/инт (0x20) + Включаем выходы INT1 и INT2 (0x18)
        driver.write_reg(0x02, 0x40)?;
        // 2. Убеждаемся, что датчики выключены перед настройкой CTRL9
        // driver.write_reg(0x08, 0x00)?;
        // 3. CTRL2: Accel +-8g (0x20), 250 Гц (0x05)
        driver.write_reg(0x03, 0x17)?;
        // 4. Настраиваем WoM (0x0B, 0x0C, CTRL9 = 0x08, CTRL8 |= 0x04) пока CTRL7 == 0x00
        // driver.enable_raise_to_wake(WakeSensitivity::Medium)?;
        // 5. И ТОЛЬКО ТЕПЕРЬ включаем акселерометр в CTRL7!
        // driver.write_reg(0x08, 0x01)?;
        // 4. CTRL8 (0x09): 0x00 = отключаем аппаратный WoM, чтобы регистры осей 0x35..0x3A не блокировались
        driver.write_reg(0x0B, 0x19)?; // ped_sample_cnt = 25 отсчётов (0.4 сек при 62.5 Гц)
        driver.write_reg(0x0C, 0x00)?;

        driver.write_reg(0x0D, 0x96)?; // ped_fix_peak2peak = 150
        driver.write_reg(0x0E, 0x00)?;

        driver.write_reg(0x0F, 0x4B)?; // ped_fix_peak = 75
        driver.write_reg(0x10, 0x00)?;

        driver.write_reg(0x11, 0x64)?; // ped_time_up = 100 отсчётов (1.6 сек при 62.5 Гц)
        driver.write_reg(0x12, 0x0D)?; // ped_time_low = 13 отсчётов (0.2 сек при 62.5 Гц)

        driver.send_ctrl9_cmd(0x0D)?;

        driver.write_reg(0x09, 0x10)?;

        // 5. CTRL7 (0x08): 0x01 = включаем акселерометр в обычный режим измерений
        driver.write_reg(0x08, 0x01)?;
        FreeRtos::delay_ms(10);
        Ok(driver)
    }
    pub fn read_accel(&self) -> anyhow::Result<(f32, f32, f32)> {
        let mut buf = [0u8; 6];
        // Читаем 6 байт подряд начиная с регистра AX_L (0x35)
        self.read(0x35, &mut buf)?;

        let raw_x = i16::from_le_bytes([buf[0], buf[1]]);
        let raw_y = i16::from_le_bytes([buf[2], buf[3]]);
        let raw_z = i16::from_le_bytes([buf[4], buf[5]]);

        // Для диапазона ±4g делитель равен 8192.0 (если стоит ±2g — 16384.0)
        const SCALE: f32 = 8192.0;
        Ok((
            raw_x as f32 / SCALE,
            raw_y as f32 / SCALE,
            raw_z as f32 / SCALE,
        ))
    }
    fn send_ctrl9_cmd(&mut self, cmd: u8) -> anyhow::Result<()> {
        self.write_reg(0x0A, cmd)?;

        // Ждём установки бита CmdDone (Bit 7 = 0x80) в регистре STATUSINT (0x2D)
        for _ in 0..50 {
            if (self.read_reg(0x2D)? & 0x80) != 0 {
                // Подтверждаем завершение командой NOP (0x00)
                self.write_reg(0x0A, 0x00)?;
                return Ok(());
            }
            esp_idf_hal::delay::FreeRtos::delay_ms(2);
        }

        anyhow::bail!("Таймаут ожидания команды CTRL9: 0x{:02X}", cmd);
    }
}
impl<'a> I2cDeviceable for AccelerometrDriverQMI8658<'a> {
    const ADDRESS: Option<u8> = Some(0x6B);
    fn read(&self, reg_addr: u8, buffer: &mut [u8]) -> anyhow::Result<()> {
        let mut i2c = self
            .i2c
            .lock()
            .map_err(|_| anyhow::anyhow!("Ошибка блокировки I2C Mutex"))?;
        i2c.write_read(Self::ADDRESS.unwrap() as u8, &[reg_addr], buffer, 100)?;
        Ok(())
    }

    fn write(&self, reg_addr: u8, bytes: &[u8]) -> anyhow::Result<()> {
        let mut i2c = self
            .i2c
            .lock()
            .map_err(|_| anyhow::anyhow!("Ошибка блокировки I2C Mutex"))?;
        let mut vec = Vec::with_capacity(bytes.len() + 1);
        vec.push(reg_addr);
        vec.extend_from_slice(bytes);
        i2c.write(Self::ADDRESS.unwrap() as u8, &vec, 100)?;
        Ok(())
    }
    fn write_read(&self, bytes: &[u8], buffer: &mut [u8]) -> anyhow::Result<()> {
        let mut i2c = self
            .i2c
            .lock()
            .map_err(|_| anyhow::anyhow!("Ошибка блокировки I2C Mutex"))?;

        i2c.write_read(Self::ADDRESS.unwrap() as u8, bytes, buffer, 100)?;
        Ok(())
    }
}
impl<'a> RaiseToWakeable for AccelerometrDriverQMI8658<'a> {
    fn disable_raise_to_wake(&mut self) -> Result<()> {
        // Сбрасываем бит WoM (Bit 2), не затрагивая шагомер (Bit 0)
        let ctrl8 = self.read_reg(0x09)?;
        self.write_reg(0x09, ctrl8 & !0x04)?;
        Ok(())
    }
    fn enable_raise_to_wake(&mut self, ws: WakeSensitivity) -> Result<()> {
        // 1. Настраиваем порог срабатывания WoM (CAL1_L) и прерывание INT1 (CAL1_H)
        self.write_reg(0x0B, ws as u8)?;
        self.write_reg(0x0C, 0x02)?;
        self.send_ctrl9_cmd(0x08)?; // Команда применения настроек WoM

        // 2. Включаем бит WoM (Bit 2 = 0x04) в CTRL8, сохраняя остальные флаги (например, шагомер)
        let ctrl8 = self.read_reg(0x09)?;
        self.write_reg(0x09, ctrl8 | 0x04)?;
        Ok(())
    }
    fn should_wake(&self) -> Result<bool> {
        let (x, y, z) = self.read_accel()?;
        let facing_user = z < -0.70 && x.abs() < 0.45 && y.abs() < 0.55;
        Ok(facing_user)
    }
}
impl<'a> Motionable for AccelerometrDriverQMI8658<'a> {}
impl<'a> Pedometrable for AccelerometrDriverQMI8658<'a> {
    fn enable_pedometer(&mut self) -> anyhow::Result<()> {
        self.write_reg(0x0B, 0x19)?; // ped_sample_cnt = 25 отсчётов (0.4 сек при 62.5 Гц)
        self.write_reg(0x0C, 0x00)?;

        self.write_reg(0x0D, 0x96)?; // ped_fix_peak2peak = 150
        self.write_reg(0x0E, 0x00)?;

        self.write_reg(0x0F, 0x4B)?; // ped_fix_peak = 75
        self.write_reg(0x10, 0x00)?;

        self.write_reg(0x11, 0x64)?; // ped_time_up = 100 отсчётов (1.6 сек при 62.5 Гц)
        self.write_reg(0x12, 0x0D)?; // ped_time_low = 13 отсчётов (0.2 сек при 62.5 Гц)

        self.send_ctrl9_cmd(0x0D)?;
        Ok(())
    }
    fn read_steps(&mut self) -> anyhow::Result<u32> {
        let low = self.read_reg(0x5A)? as u32;
        let mid = self.read_reg(0x5B)? as u32;
        let high = self.read_reg(0x5C)? as u32;

        Ok(low | (mid << 8) | (high << 16))
    }
    fn reset_steps(&mut self) -> anyhow::Result<()> {
        self.send_ctrl9_cmd(0x0E)?;
        Ok(())
    }
}
