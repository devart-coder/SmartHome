use std::sync::{Arc, Mutex};

use anyhow::Result;
use esp_idf_hal::{delay::FreeRtos, i2c::I2cDriver, units::Hertz};

use crate::traits::{
    accelerometerable::Accelerometerable,
    gyroscopable::Gyroscopable,
    i2c_deviceable::I2cDeviceable,
    motionable::Motionable,
    pedometerable::Pedometrable,
    raise_to_wakeable::{RaiseToWakeable, WakeSensitivity},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr1ValueBuilder(u8);
impl Ctr1ValueBuilder {
    pub fn builder() -> Self {
        Self(0u8)
    }
    pub fn enable_sim(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }
    pub fn enable_addr_auto_inc(&mut self) -> Self {
        self.0 |= 0b0100_0000;
        *self
    }
    pub fn enable_be(&mut self) -> Self {
        self.0 |= 0b0010_0000;
        *self
    }
    pub fn enable_int2(&mut self) -> Self {
        self.0 |= 0b0001_0000;
        *self
    }
    pub fn enable_int1(&mut self) -> Self {
        self.0 |= 0b0000_1000;
        *self
    }
    pub fn disable_sensor(&mut self) -> Self {
        self.0 &= 0b0000_0001;
        *self
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr2AccFreq {
    hz_1000,
    hz_500,
    hz_250,
    hz_125,
    hz_62p5,
    hz_31p25,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctr2AccFullScale {
    fs_2g,
    fs_4g,
    fs_8g,
    fs_16g,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctr2ValueBuilder(u8);
impl Ctr2ValueBuilder {
    pub fn builder() -> Self {
        Self(0u8)
    }
    pub fn enable_self_test(&mut self) -> Self {
        self.0 |= 0b1000_0000;
        *self
    }

    pub fn set_fs(&mut self, fs: Ctr2AccFullScale) -> Self {
        let tranformed: u8 = match fs {
            Ctr2AccFullScale::fs_2g => 0b1_000_1111,
            Ctr2AccFullScale::fs_4g => 0b0_001_0000,
            Ctr2AccFullScale::fs_8g => 0b0_010_0000,
            Ctr2AccFullScale::fs_16g => 0b0_011_0000,
        };
        self.0 |= tranformed;
        *self
    }
    pub fn set_freq(&mut self, freq: Ctr2AccFreq) -> Self {
        let tranformed: u8 = match freq {
            Ctr2AccFreq::hz_1000 => 0b11,
            Ctr2AccFreq::hz_500 => 0b100,
            Ctr2AccFreq::hz_250 => 0b101,
            Ctr2AccFreq::hz_125 => 0b110,
            Ctr2AccFreq::hz_62p5 => 0b111,
            Ctr2AccFreq::hz_31p25 => 0b1000,
        };
        self.0 |= tranformed;
        *self
    }
    pub fn build(&self) -> u8 {
        self.0
    }
}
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
    ///0x0F
    ResetPedo = 0x0F,
}

pub struct AccelerometrDriverQMI8658<'a> {
    i2c: Arc<Mutex<I2cDriver<'a>>>,
}
impl<'a> AccelerometrDriverQMI8658<'a> {
    pub fn new(i2c: Arc<Mutex<I2cDriver<'a>>>) -> Result<Self> {
        let driver = Self { i2c };
        driver.write_reg(QMI8659Registers::Reset as u8, 0xB0)?;
        FreeRtos::delay_ms(15);
        driver.write_reg(QMI8659Registers::Ctr1 as u8, 0x40)?;
        driver.write_reg(QMI8659Registers::Ctr2 as u8, 0x18)?;
        driver.write_reg(QMI8659Registers::Ctr7 as u8, 0x01)?;
        FreeRtos::delay_ms(10);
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
        let ctr8 = self.read_reg(QMI8659Registers::Ctr9 as u8)?;
        self.write_reg(0x09, ctr8 & !0x04)?;
        Ok(())
    }
    fn enable_raise_to_wake(&mut self, ws: WakeSensitivity) -> Result<()> {
        // 1. Настраиваем порог срабатывания WoM (CAL1_L) и прерывание INT1 (CAL1_H)
        self.write_reg(QMI8659Registers::Cal1L as u8, ws as u8)?;
        self.write_reg(QMI8659Registers::Cal1H as u8, 0x02)?;
        self.send_ctr9_cmd(0x08)?; // Команда применения настроек WoM

        // 2. Включаем бит WoM (Bit 2 = 0x04) в Ctr8, сохраняя остальные флаги (например, шагомер)
        let ctr8 = self.read_reg(QMI8659Registers::Ctr8 as u8)?;
        self.write_reg(QMI8659Registers::Ctr9 as u8, ctr8 | 0x04)?;
        Ok(())
    }
    fn should_wake(&self) -> Result<bool> {
        let (a_x, a_y, a_z) = self.read_accel()?;
        println!("A {a_x:.2} {a_y:.2} {a_z:.2}");
        let facing_user = a_z < -0.50 && a_x.abs() < 0.45 && a_y.abs() < 0.55;
        Ok(facing_user)
    }
}
impl<'a> Motionable for AccelerometrDriverQMI8658<'a> {}
impl<'a> Pedometrable for AccelerometrDriverQMI8658<'a> {
    fn read_steps(&mut self) -> anyhow::Result<u32> {
        let low = self.read_reg(0x5A)? as u32;
        let mid = self.read_reg(0x5B)? as u32;
        let high = self.read_reg(0x5C)? as u32;

        Ok(low | (mid << 8) | (high << 16))
    }
    fn reset_steps(&mut self) -> anyhow::Result<()> {
        self.send_ctr9_cmd(Ctrl9Commands::ResetPedo as u8)?;
        Ok(())
    }
    fn enable_pedometer(&mut self, enable: bool) -> Result<()> {
        if !enable {
            // Просто выключаем движок шагомера в CTRL8 (бит 4 = 0)
            let mut ctrl8 = self.read_reg(QMI8659Registers::Ctr8 as u8)?;
            ctrl8 &= !0x10;
            self.write_reg(QMI8659Registers::Ctr8 as u8, ctrl8)?;
            return Ok(());
        }

        // Запоминаем текущее состояние CTRL7 (включены ли акселерометр/гироскоп)
        let saved_ctrl7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;

        // На время загрузки параметров через CTRL9 ставим датчики на паузу
        self.write_reg(QMI8659Registers::Ctr7 as u8, 0x00)?;

        // Убеждаемся, что акселерометр настроен на 62.5 Гц (±4g = 0x17)
        self.write_reg(QMI8659Registers::Ctr2 as u8, 0x17)?;

        // Пакет 1: пороги ускорения (Cal4H = 0x01)
        self.write_reg(0x0B, 0x32)?; // ped_sample_cnt = 50
        self.write_reg(0x0C, 0x00)?;
        self.write_reg(0x0D, 0xCC)?; // ped_fix_peak2peak = 204
        self.write_reg(0x0E, 0x00)?;
        self.write_reg(0x0F, 0x66)?; // ped_fix_peak = 102
        self.write_reg(0x10, 0x00)?;
        self.write_reg(0x11, 0x00)?;
        self.write_reg(0x12, 0x01)?;
        self.send_ctr9_cmd(0x0D)?;

        // Пакет 2: временные окна и антидребезг (Cal4H = 0x02)
        self.write_reg(0x0B, 0xC8)?; // ped_time_up = 200
        self.write_reg(0x0C, 0x00)?;
        self.write_reg(0x0D, 0x14)?; // ped_time_low = 20
        self.write_reg(0x0E, 0x04)?; // ped_time_cnt_entry = 4
        self.write_reg(0x0F, 0x00)?;
        self.write_reg(0x10, 0x04)?; // ped_sig_count = 4
        self.write_reg(0x11, 0x00)?;
        self.write_reg(0x12, 0x02)?;
        self.send_ctr9_cmd(0x0D)?;

        // Включаем бит шагомера (0x10) в CTRL8, сохраняя остальные флаги
        let mut ctrl8 = self.read_reg(QMI8659Registers::Ctr8 as u8)?;
        ctrl8 |= 0x10;
        self.write_reg(QMI8659Registers::Ctr8 as u8, ctrl8)?;

        // Восстанавливаем CTRL7 и гарантированно включаем акселерометр (бит 0)
        self.write_reg(QMI8659Registers::Ctr7 as u8, saved_ctrl7 | 0x01)?;
        esp_idf_hal::delay::FreeRtos::delay_ms(10);
        Ok(())
    }
}
impl<'a> Accelerometerable for AccelerometrDriverQMI8658<'a> {
    fn read_accel(&self) -> anyhow::Result<(f32, f32, f32)> {
        let mut buf = [0u8; 6];
        self.read(QMI8659Registers::AxL as u8, &mut buf)?;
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
    fn enable_accelerometer<F>(&mut self, enable: bool, f: F) -> Result<()>
    where
        F: FnOnce(Ctr2ValueBuilder) -> Ctr2ValueBuilder,
    {
        let mut ctrl7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        if enable {
            let value = f(Ctr2ValueBuilder::builder()).build();
            self.write_reg(QMI8659Registers::Ctr2 as u8, value)?;
            ctrl7 |= 0x01; // Устанавливаем бит 0 (aEN = 1), не трогая гироскоп
        } else {
            ctrl7 &= !0x01; // Сбрасываем только бит 0 (aEN = 0)
        }

        self.write_reg(QMI8659Registers::Ctr7 as u8, ctrl7)?;
        FreeRtos::delay_ms(10);
        Ok(())
    }
}
impl<'a> Gyroscopable for AccelerometrDriverQMI8658<'a> {
    fn enable_gyroscope(&mut self, enable: bool, range_odr: u8) -> Result<()> {
        let mut ctrl7 = self.read_reg(QMI8659Registers::Ctr7 as u8)?;
        println!("CTRL7 после сна: {:#04x}", ctrl7);
        if enable {
            self.write_reg(QMI8659Registers::Ctr3 as u8, range_odr)?; // CTRL3: диапазон угловой скорости и частота
            ctrl7 |= 0x02; // Устанавливаем бит 1 (gEN = 1), не трогая акселерометр
        } else {
            ctrl7 &= !0x02; // Сбрасываем только бит 1 (gEN = 0)
        }
        self.write_reg(QMI8659Registers::Ctr7 as u8, ctrl7)?;
        esp_idf_hal::delay::FreeRtos::delay_ms(10);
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
