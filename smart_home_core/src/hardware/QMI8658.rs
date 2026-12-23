use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio21, Input, PinDriver, Pull},
    i2c::I2cDriver,
    units::Hertz,
};

use crate::traits::{
    accelerometerable::Accelerometerable,
    gyroscopable::Gyroscopable,
    i2c_deviceable::I2cDeviceable,
    motionable::Motionable,
    raise_to_wakeable::{RaiseToWakeable, WakeSensitivity},
};
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QMI8659Registers {
    ///value:0x00
    ///Идентификатор чипа. Всегда возвращает 0x05.
    WhoAmI = 0x00,
    ///value:0x01
    ///Номер ревизии кристалла
    RevisionId = 0x01,
    ///value:0x60
    ///Запись 0xB0 выполняет полный Soft Reset всех регистров в значения по умолчанию
    Reset = 0x60,
    ///0x02
    ///Управление интерфейсом и пинами прерываний:
    /// • Бит 7 (SIM): 0 = 4-проводной SPI, 1 = 3-проводной SPI.
    /// • Бит 6 (ADDR_AI): 1 = автоинкремент адреса при пакетном чтении по I2C/SPI (рекомендуется 1).
    /// • Бит 5 (BE): 0 = Little-Endian, 1 = Big-Endian.
    /// • Бит 4 (INT2_EN): 1 = разрешить выход прерывания INT2.
    /// • Бит 3 (INT1_EN): 1 = разрешить выход прерывания INT1.
    /// • Бит 0 (SENSOR_DISABLE): 1 = отключить внутренний тактовый генератор.
    Ctr1 = 0x02,
    ///value:0x03
    ///Настройка акселерометра:
    ///• Бит 7 (aST): 1 = запуск самотестирования (Self-Test).
    ///• Биты [6:4] (aFS — предел измерений): 000 = ±2g, 001 = ±4g, 010 = ±8g, 011 = ±16g.
    ///• Биты [3:0] (aODR — частота опроса): 0011 = 1000 Гц, 0100 = 500 Гц, 0101 = 250 Гц, 0110 = 125 Гц, 0111 = 62.5 Гц, 1000 = 31.25 Гц, 1100..1111 = режимы Low Power (128 / 21 / 11 / 3 Гц).
    Ctr2 = 0x03,
    ///value:0x04
    ///Настройка гироскопа:
    ///• Бит 7 (gST): 1 = самотестирование гироскопа.
    ///• Биты [6:4] (gFS — предел измерений): 000 = ±16 dps, 001 = ±32 dps, 010 = ±64 dps, 011 = ±128 dps, 100 = ±256 dps, 101 = ±512 dps, 110 = ±1024 dps, 111 = ±2048 dps.
    ///• Биты [3:0] (gODR — частота опроса): 0011 = 1000 Гц, 0100 = 500 Гц, 0101 = 250 Гц, 0110 = 125 Гц, 0111 = 62.5 Гц, 1000 = 31.25 Гц.
    Ctr3 = 0x04,
    ///value:0x06
    ///Цифровые фильтры нижних частот (LPF):
    ///• Биты [6:5] (gLPF_MODE): полоса пропускания фильтра гироскопа (00..11).
    ///• Бит 4 (gLPF_EN): 1 = включить LPF гироскопа.
    ///• Биты [2:1] (aLPF_MODE): полоса пропускания фильтра акселерометра (00..11).
    ///• Бит 0 (aLPF_EN): 1 = включить LPF акселерометра.
    Ctr5 = 0x06,
    ///vlaue:0x07
    ///Настройка встроенного движка ориентации (AttitudeEngine):
    ///• Бит 7 (sMoD): 1 = включить режим AttitudeEngine (6D/9D fusion).
    ///• Биты [2:0] (sODR): частота выдачи кватернионов/углов (000 = 1 Гц .. 111 = 64 Гц).
    Ctr6 = 0x07,
    ///value:0x08
    ///Включение/отключение датчиков:
    ///• Бит 7 (syncSmpl): 1 = режим синхронной выборки (SyncSample).
    ///• Бит 6 (sys_hs): 1 = высокоскоростной режим тактирования.
    ///• Бит 4 (gSN): 1 = перевод гироскопа в режим Snooze (пониженное потребление).
    ///• Бит 3 (sEN): 1 = включить AttitudeEngine.
    ///• Бит 1 (gEN): 1 = включить гироскоп (0 = выключен).
    ///• Бит 0 (aEN): 1 = включить акселерометр (0 = выключен).
    Ctr7 = 0x08,
    ///value:0x09
    ///Детектирование движения и событий (Motion Engine):
    ///• Бит 7 (CTRL9_HANDSHAKE): 0 = подтверждение CTRL9 через бит CmdDone в STATUSINT (0x2D), 1 = прерывание по завершению CTRL9 на INT1.
    ///• Бит 6 (PEDO_INT_EN): 1 = генерировать прерывание при обнаружении шага.
    ///• Бит 5 (SIG_MOTION_INT_EN): 1 = прерывание при значимом движении.
    ///• Бит 4 (PEDO_EN): 1 = включить аппаратный шагомер.
    ///• Бит 3 (NO_MOTION_INT_EN): 1 = прерывание при отсутствии движения.
    ///• Бит 2 (WOM_EN / ANY_MOTION): 1 = включить Wake on Motion / Any Motion.
    ///• Бит 1 (TAP_EN): 1 = включить детектор постукиваний (Tap).
    Ctr8 = 0x09,
    ///value:0x0A
    ///• 0x00 = CTRL_CMD_ACK (подтверждение завершения команды).
    ///• 0x05 = CTRL_CMD_REQ_FIFO (запрос чтения буфера FIFO).
    ///• 0x08 = CTRL_CMD_WRITE_WOM_SETTING (применить настройки WoM из 0x0B..0x0C).
    ///• 0x0C = CTRL_CMD_TAP_SETTING (применить настройки Tap).
    ///• 0x0D = CTRL_CMD_PEDO_SETTING (применить настройки шагомера из 0x0B..0x12).
    ///• 0x0E = CTRL_CMD_MOTION_DETECT (настройки Any/No Motion).
    ///• 0x0F = CTRL_CMD_RESET_PEDO (сбросить счётчик шагов в 0).
    Ctr9 = 0x0A,
    ///value:0x0B
    ///Порог срабатывания WoM в единицах 1 мг (0..255)
    Cal1L = 0x0B,
    ///value:0x0C
    ///[7:6]: выбор пина и начального уровня (00 = INT1 low, 10 = INT1 high, 01 = INT2 low, 11 = INT2 high);
    ///[5:0]: время игнорирования (blanking time в отсчётах).
    Cal1H = 0x0C,
    Cal2L = 0x0D,
    Cal2H = 0x0E,
    Cal3L = 0x0F,
    Cal3H = 0x10,
    Cal4L = 0x11,
    Cal4H = 0x12,

    ///value:0x2D
    ///бит 7 = 1 означает, что команда CTRL9 выполнена; бит 0 (AVAIL) = новые данные готовы.
    StatusInt = 0x2D,
    ///value:0x2E
    ///0 (aDA) = готовы данные акселерометра
    ///1 (gDA) = готовы данные гироскопа
    ///2 (sDA) = готовы данные AttitudeEngine.
    Status0 = 0x2E,
    ///value:0x2F
    ///Motion Engine:
    /// • Бит 7 (SIGNIFICANT_MOTION)
    /// • Бит 6 (NO_MOTION)
    /// • Бит 5 (ANY_MOTION)
    /// • Бит 4 (PEDOMETER — зафиксирован шаг)
    /// • Бит 2 (WOM — сработал Wake on Motion)
    /// • Бит 1 (TAP — зафиксировано постукивание).
    Status1 = 0x2F,

    TimeStampLow = 0x30,
    TimeStampMid = 0x31,
    TimeStampHigh = 0x32,
    TempL = 0x33,
    TempH = 0x34,
    ///value:0x35
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    AxL = 0x35,
    AxH = 0x36,
    ///value:0x37
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    AyL = 0x37,
    AyH = 0x38,
    ///value:0x39
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    AzL = 0x39,
    AzH = 0x3A,
    ///value:0x3B
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    GxL = 0x3B,
    GxH = 0x3C,
    ///value:0x3D
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    GyL = 0x3D,
    GyH = 0x3E,
    ///value:0x3F
    ///±2g = 16384, ±4g = 8192, ±8g = 4096, ±16g = 2048 LSB/g
    GzL = 0x3F,
    GzH = 0x40,
    StepCntLow = 0x5A,
    StepCntMid = 0x5B,
    StepCntHigh = 0x5C,
    FifoWtmTh = 0x13,
    ///Режим работы буфера (00 = Bypass/выключен, 01 = FIFO, 10 = Stream)
    FifoCtrl = 0x14,
    FifoSmplCnt = 0x15,
    FifoStatus = 0x16,
    FifoData = 0x17,
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctrl9Commands {
    ///0x00
    Ack = 0x00,
    ///0x05
    ReqFifo = 0x05,
    ///0x08
    WriteWomSetting = 0x08,
    ///0x0C
    TapSetting = 0x0C,
    ///0x0D
    PedoSetting = 0x0D,
    ///0x0E
    MotionDetect = 0x0E,
}
pub struct DriverQMI8658<'a> {
    pin_interrupt: PinDriver<'a, Input>,
    i2c: Arc<Mutex<I2cDriver<'a>>>,
}
impl<'a> DriverQMI8658<'a> {
    pub fn new(pin_interrupt: Gpio21<'a>, i2c: Arc<Mutex<I2cDriver<'a>>>) -> Result<Self> {
        let driver = Self {
            i2c,
            pin_interrupt: PinDriver::input(pin_interrupt, Pull::Down)?,
        };
        driver.write_reg(QMI8659Registers::Reset as u8, 0xB0)?;
        FreeRtos::delay_ms(30);
        driver.write_reg(QMI8659Registers::Ctr9 as u8, Ctrl9Commands::Ack as u8)?;
        driver.write_reg(0x06, 0x00)?; // CTRL5 = 0 (отключаем LPF/фильтры с ошибками)
        driver.write_reg(0x07, 0x00)?; // CTRL6 = 0 (отключаем AttitudeEngine!)
        driver.write_reg(0x08, 0x00)?; // CTRL7 = 0 (полная остановка сенсоров)
        driver.write_reg(
            QMI8659Registers::Ctr1 as u8,
            Ctr1ValueBuilder::builder(0)
                .addr_auto_inc_enable()
                // .int1_enable()
                .sensor_enable()
                .build(),
        )?;
        let value = Ctr2ValueBuilder::builder(0)
            .set_freq(Ctr2AccFreq::Hz62p5)
            .set_fs(Ctr2AccFullScale::Fs4g)
            .build();
        driver.write_reg(QMI8659Registers::Ctr2 as u8, value)?;
        driver.write_reg(
            QMI8659Registers::Ctr7 as u8,
            Ctr7ValueBuilder::builder(0).acc_enable().build(),
        )?;
        FreeRtos::delay_ms(30);
        Ok(driver)
    }
    fn send_ctr9_cmd(&mut self, cmd: u8) -> anyhow::Result<()> {
        self.write_reg(QMI8659Registers::Ctr9 as u8, cmd)?;

        // Ждём установки бита CmdDone (Bit 7 = 0x80) в регистре STATUSINT (0x2D)
        for _ in 0..50 {
            if (self.read_reg(QMI8659Registers::StatusInt as u8)? & 0x80) != 0 {
                self.write_reg(QMI8659Registers::Ctr9 as u8, 0x00)?;
                FreeRtos::delay_ms(2);
                return Ok(());
            }
            FreeRtos::delay_ms(5);
        }

        anyhow::bail!("Таймаут ожидания команды Ctr9: 0x{:02X}", cmd);
    }
}
impl<'a> I2cDeviceable for DriverQMI8658<'a> {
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
impl<'a> RaiseToWakeable for DriverQMI8658<'a> {
    fn disable_raise_to_wake(&mut self) -> Result<()> {
        let ctr8 = self.read_reg(QMI8659Registers::Ctr9 as u8)?;
        self.write_reg(
            QMI8659Registers::Ctr8 as u8,
            Ctr8ValueBuilder::builder(ctr8)
                .wake_on_motion_disable()
                .build(),
        )?;
        Ok(())
    }
    fn enable_raise_to_wake(&mut self, ws: WakeSensitivity) -> Result<()> {
        self.write_reg(QMI8659Registers::Cal1L as u8, ws as u8)?;
        self.write_reg(QMI8659Registers::Cal1H as u8, 0x02)?;
        self.send_ctr9_cmd(0x08)?; // Команда применения настроек WoM
        let ctr8 = self.read_reg(QMI8659Registers::Ctr8 as u8)?;
        self.write_reg(QMI8659Registers::Ctr9 as u8, ctr8 | 0x04)?;
        Ok(())
    }
    fn should_wake(&self) -> Result<bool> {
        let (a_x, a_y, a_z) = self.read_accel()?;
        println!("Acc {a_x:.2} {a_y:.2} {a_z:.2}");
        let facing_user = a_z < -0.50 && a_x.abs() < 0.45 && a_y.abs() < 0.55;
        Ok(facing_user)
    }
}
impl<'a> Motionable for DriverQMI8658<'a> {
    fn enable_wom(&mut self, threshold_mg: u8, blanking_samples: u8) -> Result<()> {
        self.write_reg(
            QMI8659Registers::Ctr7 as u8,
            Ctr7ValueBuilder::builder(0).build(),
        )?;
        self.write_reg(
            QMI8659Registers::Ctr1 as u8,
            Ctr1ValueBuilder::builder(0)
                .int1_enable()
                .addr_auto_inc_enable()
                .sensor_enable()
                .build(),
        )?;
        self.write_reg(
            QMI8659Registers::Ctr2 as u8,
            Ctr2ValueBuilder::builder(0)
                .set_freq(Ctr2AccFreq::LowPower4G21Hz)
                .set_fs(Ctr2AccFullScale::Fs4g)
                .build(),
        )?;
        self.write_reg(QMI8659Registers::Cal1L as u8, threshold_mg)?;
        self.write_reg(QMI8659Registers::Cal1H as u8, blanking_samples & 0x3F)?;
        self.send_ctr9_cmd(Ctrl9Commands::WriteWomSetting as u8)?;
        let _ = self.read_reg(QMI8659Registers::Status1 as u8)?;
        self.write_reg(
            QMI8659Registers::Ctr7 as u8,
            Ctr7ValueBuilder::builder(0).acc_enable().build(),
        )?;
        Ok(())
    }
    fn disable_wom(&mut self) -> Result<()> {
        // 1. Полный программный сброс чипа (снимает зависший режим WoM без CTRL9)
        self.write_reg(QMI8659Registers::Reset as u8, 0xB0)?;
        FreeRtos::delay_ms(25);

        // 2. Включаем автоинкремент и генератор (INT1 выключен)
        self.write_reg(
            QMI8659Registers::Ctr1 as u8,
            Ctr1ValueBuilder::builder(0)
                .int1_disable()
                .addr_auto_inc_enable()
                .sensor_enable()
                .build(),
        )?;

        self.write_reg(
            QMI8659Registers::Ctr2 as u8,
            Ctr2ValueBuilder::builder(0)
                .set_freq(Ctr2AccFreq::Hz62p5)
                .set_fs(Ctr2AccFullScale::Fs4g)
                .build(),
        )?;

        self.write_reg(
            QMI8659Registers::Ctr7 as u8,
            Ctr7ValueBuilder::builder(0).build(),
        )?;

        // 5. Ждём первый живой замер
        FreeRtos::delay_ms(35);
        Ok(())
    }
    fn raise_to_wake(&mut self) -> Result<bool> {
        let mut wrist_turned = false;
        for _ in 0..=10 {
            FreeRtos::delay_ms(20);
            let (ax, ay, az) = self.read_accel()?;
            let (_, gy, _) = self.read_gyro()?;
            if gy > 125.0 {
                wrist_turned = true;
            }
            let facing_user = az <= -0.55 && ax.abs() < 0.80 && ay.abs() < 0.75;
            if wrist_turned && facing_user {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn pin(&self) -> &PinDriver<'a, Input> {
        &self.pin_interrupt
    }
}
impl<'a> Accelerometerable for DriverQMI8658<'a> {
    fn read_accel(&self) -> anyhow::Result<(f32, f32, f32)> {
        let mut buf = [0u8; 6];

        self.read(QMI8659Registers::AxL as u8, &mut buf)?;
        let ax = i16::from_le_bytes([buf[0], buf[1]]);
        let ay = i16::from_le_bytes([buf[2], buf[3]]);
        let az = i16::from_le_bytes([buf[4], buf[5]]);

        // Для диапазона ±4g делитель равен 8192.0 (если стоит ±2g — 16384.0)
        const SCALE: f32 = 8192.0;
        let v = (ax as f32 / SCALE, ay as f32 / SCALE, az as f32 / SCALE);
        Ok(v)
    }
    fn accel_enable<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(Ctr2ValueBuilder) -> Ctr2ValueBuilder,
    {
        let value = f(Ctr2ValueBuilder::builder(0)).build();
        self.write_reg(QMI8659Registers::Ctr2 as u8, value)?;

        let ctr7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        let ctr7 = Ctr7ValueBuilder::builder(ctr7).acc_enable().build();

        self.write_reg(QMI8659Registers::Ctr7 as u8, ctr7)?;
        FreeRtos::delay_ms(10);
        Ok(())
    }
    fn accel_disable(&mut self) -> Result<()> {
        let mut ctr7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        ctr7 = Ctr7ValueBuilder::builder(ctr7).acc_disable().build();
        self.write_reg(QMI8659Registers::Ctr7 as u8, ctr7)?;
        FreeRtos::delay_ms(10);
        Ok(())
    }
    fn set_low_power(&mut self) -> Result<()> {
        self.accel_disable()?;
        Ok(self.accel_enable(|mut f| f.set_freq(Ctr2AccFreq::LowPower4G21Hz))?)
    }
}
impl<'a> Gyroscopable for DriverQMI8658<'a> {
    fn gyroscope_enable<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(Ctr3ValueBuilder) -> Ctr3ValueBuilder,
    {
        let mut ctr7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        let v = f(Ctr3ValueBuilder::builder(0)).build();
        self.write_reg(QMI8659Registers::Ctr3 as u8, v)?; // CTRL3: диапазон угловой скорости и частота
        ctr7 = Ctr7ValueBuilder::builder(ctr7).gyr_enable().build();
        self.write_reg(QMI8659Registers::Ctr7 as u8, ctr7)?;
        esp_idf_hal::delay::FreeRtos::delay_ms(40);
        Ok(())
    }
    fn gyroscope_disable(&mut self) -> Result<()> {
        let mut ctr7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        ctr7 = Ctr7ValueBuilder::builder(ctr7).gyr_disable().build();
        self.write_reg(QMI8659Registers::Ctr7 as u8, ctr7)?;
        esp_idf_hal::delay::FreeRtos::delay_ms(40);

        Ok(())
    }
    fn read_gyro(&self) -> Result<(f32, f32, f32)> {
        let mut buf = [0u8; 6];
        self.read(QMI8659Registers::GxL as u8, &mut buf)?;

        let x = i16::from_le_bytes([buf[0], buf[1]]) as f32 / 64.0;
        let y = i16::from_le_bytes([buf[2], buf[3]]) as f32 / 64.0;
        let z = i16::from_le_bytes([buf[4], buf[5]]) as f32 / 64.0;
        Ok((x, y, z))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr1ValueBuilder(u8);
impl Ctr1ValueBuilder {
    pub fn builder(v: u8) -> Self {
        Self(v)
    }
    pub fn sim_enable(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn sim_disable(&mut self) -> Self {
        self.0 &= !0b1000_0000;
        *self
    }
    pub fn addr_auto_inc_enable(&mut self) -> Self {
        self.0 |= 0b0100_0000;
        *self
    }
    pub fn addr_auto_inc_disable(&mut self) -> Self {
        self.0 &= !0b0100_0000;
        *self
    }
    pub fn be_enable(&mut self) -> Self {
        self.0 |= 0b0010_0000;
        *self
    }
    pub fn le_enable(&mut self) -> Self {
        self.0 &= !0b0010_0000;
        *self
    }
    pub fn int2_enable(&mut self) -> Self {
        self.0 |= 0b0001_0000;
        *self
    }
    pub fn int2_disable(&mut self) -> Self {
        self.0 &= !0b0001_0000;
        *self
    }
    pub fn int1_enable(&mut self) -> Self {
        self.0 |= 0b0000_1000;
        *self
    }
    pub fn int1_disable(&mut self) -> Self {
        self.0 &= !0b0000_1000;
        *self
    }
    pub fn sensor_enable(&mut self) -> Self {
        self.0 &= !0b0000_0001;
        *self
    }
    pub fn sensor_disable(&mut self) -> Self {
        self.0 |= 0b0000_0001;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr2AccFreq {
    Hz1000,
    Hz500,
    Hz250,
    Hz125,
    Hz62p5,
    Hz31p25,
    // Low-Power режимы (работают только при выключенном гироскопе)
    LowPower4G128Hz,
    LowPower4G21Hz,
    LowPower4G11Hz,
    LowPower4G3Hz,
    LowPower2G128Hz,
    LowPower2G21Hz,
    LowPower2G11Hz,
    LowPower2GH3HZ,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr2AccFullScale {
    Fs2g,
    Fs4g,
    Fs8g,
    Fs16g,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr2ValueBuilder(u8);
impl Ctr2ValueBuilder {
    pub fn builder(v: u8) -> Self {
        Self(v)
    }
    pub fn self_test_enable(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn set_fs(&mut self, fs: Ctr2AccFullScale) -> Self {
        let tranformed: u8 = match fs {
            Ctr2AccFullScale::Fs2g => 0b0_000_0000,
            Ctr2AccFullScale::Fs4g => 0b0_001_0000,
            Ctr2AccFullScale::Fs8g => 0b0_010_0000,
            Ctr2AccFullScale::Fs16g => 0b0_011_0000,
        };
        self.0 &= 0b1_000_1111;
        self.0 |= tranformed;
        *self
    }
    pub fn set_freq(&mut self, freq: Ctr2AccFreq) -> Self {
        let tranformed: u8 = match freq {
            Ctr2AccFreq::Hz1000 => 0b11,
            Ctr2AccFreq::Hz500 => 0b100,
            Ctr2AccFreq::Hz250 => 0b101,
            Ctr2AccFreq::Hz125 => 0b110,
            Ctr2AccFreq::Hz62p5 => 0b111,
            Ctr2AccFreq::Hz31p25 => 0b1000,
            Ctr2AccFreq::LowPower2G128Hz => 0x0C,
            Ctr2AccFreq::LowPower2G21Hz => 0x0D,
            Ctr2AccFreq::LowPower2G11Hz => 0x0E,
            Ctr2AccFreq::LowPower2GH3HZ => 0x0F,
            Ctr2AccFreq::LowPower4G128Hz => 0x1C,
            Ctr2AccFreq::LowPower4G21Hz => 0x1D,
            Ctr2AccFreq::LowPower4G11Hz => 0x1E,
            Ctr2AccFreq::LowPower4G3Hz => 0x1F,
        };
        self.0 &= 0b1111_0000;
        self.0 |= tranformed;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr3GyrFreq {
    Hz1000,
    Hz500,
    Hz250,
    Hz125,
    Hz62p5,
    Hz31p25,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr3GyrFullScale {
    Fs16g,
    Fs32g,
    Fs64g,
    Fs128g,
    Fs256g,
    Fs512g,
    Fs1024g,
    Fs2048g,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr3ValueBuilder(u8);
impl Ctr3ValueBuilder {
    pub fn builder(v: u8) -> Self {
        Self(v)
    }
    pub fn self_test_enable(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn set_fs(&mut self, fs: Ctr3GyrFullScale) -> Self {
        let tranformed: u8 = match fs {
            Ctr3GyrFullScale::Fs16g => 0,
            Ctr3GyrFullScale::Fs32g => 0b0_001_0000,
            Ctr3GyrFullScale::Fs64g => 0b0_010_0000,
            Ctr3GyrFullScale::Fs128g => 0b0_011_0000,
            Ctr3GyrFullScale::Fs256g => 0b0_100_0000,
            Ctr3GyrFullScale::Fs512g => 0b0_101_0000,
            Ctr3GyrFullScale::Fs1024g => 0b0_110_0000,
            Ctr3GyrFullScale::Fs2048g => 0b0_111_0000,
        };
        self.0 &= 0b1_000_1111;
        self.0 |= tranformed;
        *self
    }
    pub fn set_freq(&mut self, freq: Ctr3GyrFreq) -> Self {
        let tranformed: u8 = match freq {
            Ctr3GyrFreq::Hz1000 => 0b11,
            Ctr3GyrFreq::Hz500 => 0b100,
            Ctr3GyrFreq::Hz250 => 0b101,
            Ctr3GyrFreq::Hz125 => 0b110,
            Ctr3GyrFreq::Hz62p5 => 0b111,
            Ctr3GyrFreq::Hz31p25 => 0b1000,
        };
        self.0 &= 0b1111_0000;
        self.0 |= tranformed;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr7ValueBuilder(u8);
impl Ctr7ValueBuilder {
    pub fn builder(v: u8) -> Self {
        Self(v)
    }
    pub fn sync_sample_enable(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn sync_sample_disable(&mut self) -> Self {
        self.0 &= !0b1000_0000;
        *self
    }
    pub fn syn_hs_enable(&mut self) -> Self {
        self.0 |= 0b0100_0000;
        *self
    }
    pub fn syn_hs_disable(&mut self) -> Self {
        self.0 &= !0b0100_0000;
        *self
    }
    pub fn gyr_with_snooze_enable(&mut self) -> Self {
        self.0 |= 0b0001_0000;
        *self
    }
    pub fn gyr_with_snooze_disable(&mut self) -> Self {
        self.0 &= !0b0001_0000;
        *self
    }
    pub fn attitude_engine_enable(&mut self) -> Self {
        self.0 |= 0b0000_1000;
        *self
    }
    pub fn attitude_engine_disable(&mut self) -> Self {
        self.0 &= !0b0000_1000;
        *self
    }
    pub fn gyr_enable(&mut self) -> Self {
        self.0 |= 0b0000_0010;
        *self
    }
    pub fn gyr_disable(&mut self) -> Self {
        self.0 &= !0b0000_0010;
        *self
    }
    pub fn acc_enable(&mut self) -> Self {
        self.0 |= 0b0000_0001;
        *self
    }
    pub fn acc_disable(&mut self) -> Self {
        self.0 &= !0b0000_0001;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr8ValueBuilder(u8);
impl Ctr8ValueBuilder {
    pub fn builder(v: u8) -> Self {
        Self(v)
    }
    pub fn set_ctr9_with_bit(&mut self) -> Self {
        self.0 &= !0b1000_0000;
        *self
    }
    pub fn set_ctr9_with_interrupt(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn pedo_interrupt_enable(&mut self) -> Self {
        self.0 |= 0b0100_0000;
        *self
    }
    pub fn pedo_interrupt_disable(&mut self) -> Self {
        self.0 &= !0b0100_0000;
        *self
    }
    pub fn motion_interrupt_enable(&mut self) -> Self {
        self.0 |= 0b0010_0000;
        *self
    }
    pub fn motion_interrupt_disable(&mut self) -> Self {
        self.0 &= !0b0010_0000;
        *self
    }
    pub fn pedo_enable(&mut self) -> Self {
        self.0 |= 0b0001_0000;
        *self
    }
    pub fn pedo_disable(&mut self) -> Self {
        self.0 &= !0b0001_0000;
        *self
    }
    pub fn no_motion_intrerrupt_enable(&mut self) -> Self {
        self.0 |= 0b0000_1000;
        *self
    }
    pub fn no_motion_intrerrupt_disable(&mut self) -> Self {
        self.0 &= !0b0000_1000;
        *self
    }
    pub fn wake_on_motion_enable(&mut self) -> Self {
        self.0 |= 0b0000_0100;
        *self
    }
    pub fn wake_on_motion_disable(&mut self) -> Self {
        self.0 &= !0b0000_0100;
        *self
    }
    pub fn tap_detector_enable(&mut self) -> Self {
        self.0 |= 0b0000_0001;
        *self
    }
    pub fn tap_detector_disable(&mut self) -> Self {
        self.0 &= !0b0000_0001;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}
