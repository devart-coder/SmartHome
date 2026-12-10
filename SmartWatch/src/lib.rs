pub mod ui {
    slint::include_modules!();
}
// pub mod hardware;
use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio38, Input, PinDriver},
    i2c::I2cDriver,
    spi::SpiDriver,
};
use esp_idf_sys::{
    SPI_TRANS_CS_KEEP_ACTIVE, SPI_TRANS_MODE_QIO, spi_device_acquire_bus, spi_device_handle_t,
    spi_device_polling_transmit, spi_device_release_bus, spi_transaction_t,
};
use slint::{
    LogicalPosition,
    platform::software_renderer::{MinimalSoftwareWindow, Rgb565Pixel},
};

const PORT_MAX_DELAY: u32 = u32::MAX;
/// Отправка 1-битной команды CO5300
pub fn send_cmd(lcd_handle: spi_device_handle_t, cmd: u8, params: &[u8]) -> Result<()> {
    let mut packet = Vec::with_capacity(4 + params.len());
    packet.extend_from_slice(&[0x02, 0x00, cmd, 0x00]);
    packet.extend_from_slice(params);

    let mut trans = spi_transaction_t {
        length: packet.len() * 8,
        ..Default::default()
    };
    trans.__bindgen_anon_1.tx_buffer = packet.as_ptr() as *const _;

    esp_idf_svc::sys::esp!(unsafe { spi_device_polling_transmit(lcd_handle, &mut trans) })?;
    Ok(())
}

/// Передача буфера пикселей в CO5300 по 4 линиям (SPI_TRANS_MODE_QIO)
pub fn flush_frame_to_co5300(
    lcd_handle: spi_device_handle_t,
    x0: u16,
    y0: u16,
    x1: u16,
    y1: u16,
    buffer: &[u16],
) -> Result<()> {
    let x0 = x0 + 22;
    let x1 = x1 + 22;
    send_cmd(
        lcd_handle,
        0x2A,
        &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8],
    )?;
    send_cmd(
        lcd_handle,
        0x2B,
        &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8],
    )?;

    let byte_slice: &[u8] =
        unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, buffer.len() * 2) };

    esp_idf_svc::sys::esp!(unsafe { spi_device_acquire_bus(lcd_handle, PORT_MAX_DELAY) })?;

    // Оборачиваем отправку в замыкание, чтобы гарантированно освободить шину (release_bus) при любой ошибке
    let res = (|| -> Result<()> {
        // Фаза 1: заголовок записи в память по 1 линии с удержанием CS
        let header = [0x32u8, 0x00, 0x2C, 0x00];
        let mut trans_hdr = spi_transaction_t {
            flags: SPI_TRANS_CS_KEEP_ACTIVE,
            length: header.len() * 8,
            ..Default::default()
        };
        trans_hdr.__bindgen_anon_1.tx_buffer = header.as_ptr() as *const _;
        esp_idf_svc::sys::esp!(unsafe { spi_device_polling_transmit(lcd_handle, &mut trans_hdr) })?;

        // Фаза 2: нарезаем кадр на чанки по 32760 байт (строго меньше лимита Dma::Auto(32764))
        const MAX_CHUNK: usize = 32760;
        let total_chunks = byte_slice.chunks(MAX_CHUNK).len();

        for (i, chunk) in byte_slice.chunks(MAX_CHUNK).enumerate() {
            let is_last = i == total_chunks - 1;

            // Держим CS зажатым на всех кусках, кроме последнего
            let flags = if is_last {
                SPI_TRANS_MODE_QIO
            } else {
                SPI_TRANS_MODE_QIO | SPI_TRANS_CS_KEEP_ACTIVE
            };

            let mut trans_data = spi_transaction_t {
                flags,
                length: chunk.len() * 8,
                ..Default::default()
            };
            trans_data.__bindgen_anon_1.tx_buffer = chunk.as_ptr() as *const _;

            esp_idf_svc::sys::esp!(unsafe {
                spi_device_polling_transmit(lcd_handle, &mut trans_data)
            })?;
        }

        Ok(())
    })();
    unsafe { spi_device_release_bus(lcd_handle) };
    res
}
pub struct BatteryStatus {
    pub percent: i32,
    pub is_charging: bool,
}

pub fn read_battery(i2c: &mut I2cDriver) -> Result<BatteryStatus> {
    // Включаем АЦП батареи (на случай, если ещё не включен)
    i2c.write(0x34, &[0x30, 0x01], 100)?;

    // 1. Процент заряда (0..100%) из регистра 0xA4
    let mut soc = [0u8; 1];
    i2c.write_read(0x34, &[0xA4], &mut soc, 100)?;
    let percent = (soc[0].min(100)) as i32;

    // 2. Статус зарядки из регистра 0x01 (биты 6:5 == 01 -> идет зарядка)
    let mut status = [0u8; 1];
    i2c.write_read(0x34, &[0x01], &mut status, 100)?;
    let is_charging = ((status[0] >> 5) & 0x03) == 1;

    Ok(BatteryStatus {
        percent,
        is_charging,
    })
}

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(PartialEq, Clone, Copy)]
pub enum ScreenState {
    Active,
    Dimmed,
    Sleep,
}
// pub struct WatchBoard<'d> {
//     pub i2c: I2cDriver<'d>,
//     touch_int: PinDriver<'d, Gpio38<'d>>,
//     _spi_driver: SpiDriver<'d>,
//     lcd_handle: spi_device_handle_t,
//     window: Rc<MinimalSoftwareWindow>,
//     frame_buffer: Vec<Rgb565Pixel>,
//     tx_buffer: Vec<u16>,
//     was_touched: bool,
//     last_touch: LogicalPosition,
//     last_activity: Instant,
//     screen_state: ScreenState,
// }
// impl<'d> WatchBoard<'d> {
//     pub fn set_brightness(&self, level: u8) -> anyhow::Result<()> {
//         send_cmd(self.lcd_handle, 0x51, &[level])
//     }
//     fn poll_touch(&mut self) {
//         if self.touch_int.is_low() {
//             // 1. Если экран притух или спит — будим его и глотаем первое нажатие
//             if self.screen_state != ScreenState::Active {
//                 let _ = self.wake_up();
//                 return;
//             }
//             self.last_activity = Instant::now();
//
//             // 2. Читаем 6 байт статуса и координат из FT3168 (адрес 0x38, регистр 0x01)
//             let mut buf = [0u8; 6];
//             if self.i2c.write_read(0x38, &[0x01], &mut buf, 20).is_ok() {
//                 let points = buf[1] & 0x0F;
//                 if points > 0 {
//                     let x = (((buf[2] & 0x0F) as u16) << 8 | (buf[3] as u16)) as f32;
//                     let y = (((buf[4] & 0x0F) as u16) << 8 | (buf[5] as u16)) as f32;
//                     self.last_touch = LogicalPosition::new(x, y);
//
//                     if !self.was_touched {
//                         self.window.dispatch_event(WindowEvent::PointerPressed {
//                             position: self.last_touch,
//                             button: PointerEventButton::Left,
//                         });
//                         self.was_touched = true;
//                     } else {
//                         self.window.dispatch_event(WindowEvent::PointerMoved {
//                             position: self.last_touch,
//                         });
//                     }
//                 }
//             }
//         } else if self.was_touched {
//             // 3. Палец убран с экрана (линия INT вернулась в HIGH)
//             self.window.dispatch_event(WindowEvent::PointerReleased {
//                 position: self.last_touch,
//                 button: PointerEventButton::Left,
//             });
//             self.was_touched = false;
//         }
//     }
//     pub fn wake_up(&mut self) -> anyhow::Result<()> {
//         self.last_activity = Instant::now();
//         if self.screen_state == ScreenState::Sleep {
//             send_cmd(self.lcd_handle, 0x11, &[])?; // Sleep Out
//             FreeRtos::delay_ms(5);
//             send_cmd(self.lcd_handle, 0x29, &[])?; // Display On
//             self.window.request_redraw();
//         }
//         if self.screen_state != ScreenState::Active {
//             self.set_brightness(0xFF)?;
//             self.screen_state = ScreenState::Active;
//         }
//         Ok(())
//     }
//
//     /// Вызывается в tick(): управляет затуханием и сном экрана
//     pub fn manage_power(&mut self) -> ScreenState {
//         let idle = self.last_activity.elapsed();
//
//         if idle > Duration::from_secs(30) && self.screen_state != ScreenState::Sleep {
//             let _ = send_cmd(self.lcd_handle, 0x28, &[]); // Display Off
//             let _ = send_cmd(self.lcd_handle, 0x10, &[]); // Sleep In
//             self.screen_state = ScreenState::Sleep;
//         } else if idle > Duration::from_secs(15) && self.screen_state == ScreenState::Active {
//             let _ = self.set_brightness(0x25); // Тусклый режим (15%)
//             self.screen_state = ScreenState::Dimmed;
//         }
//
//         self.screen_state
//     }
// }

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use std::mem::MaybeUninit;

const PCF85063_ADDR: u8 = 0x51;

fn bcd_to_dec(val: u8) -> u8 {
    (val >> 4) * 10 + (val & 0x0F)
}

fn dec_to_bcd(val: u8) -> u8 {
    ((val / 10) << 4) | (val % 10)
}

/// 1. Читает время из RTC PCF85063 и записывает его в системные часы ESP32 (вызывать при старте до Wi-Fi)
pub fn sync_system_time_from_rtc(i2c: &mut I2cDriver, tz: &str) -> Result<()> {
    unsafe {
        std::env::set_var("TZ", tz);
        esp_idf_svc::sys::tzset();
    }

    // Читаем 7 регистров времени начиная с 0x04 (Seconds, Minutes, Hours, Days, Weekdays, Months, Years)
    let mut buf = [0u8; 7];
    i2c.write_read(PCF85063_ADDR, &[0x04], &mut buf, 100)?;

    // Бит 7 регистра секунд (OS - Oscillator Stop): если 1, батарейка разряжалась и время в RTC сброшено
    if (buf[0] & 0x80) != 0 {
        anyhow::bail!("RTC PCF85063 потерял питание (флаг OS=1), требуется синхронизация по Wi-Fi");
    }

    let sec = bcd_to_dec(buf[0] & 0x7F) as u32;
    let min = bcd_to_dec(buf[1] & 0x7F) as u32;
    let hour = bcd_to_dec(buf[2] & 0x3F) as u32;
    let day = bcd_to_dec(buf[3] & 0x3F) as u32;
    let month = bcd_to_dec(buf[5] & 0x1F) as u32;
    let year = 2000 + bcd_to_dec(buf[6]) as i32;

    let naive_date = NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| anyhow::anyhow!("Некорректная дата в RTC"))?;
    let naive_time = NaiveTime::from_hms_opt(hour, min, sec)
        .ok_or_else(|| anyhow::anyhow!("Некорректное время в RTC"))?;
    let naive_dt = NaiveDateTime::new(naive_date, naive_time);

    // Переводим локальное время из RTC в Unix timestamp (с учетом MSK-3)
    if let Some(local_dt) = Local.from_local_datetime(&naive_dt).single() {
        let tv = esp_idf_svc::sys::timeval {
            tv_sec: local_dt.timestamp(),
            tv_usec: 0,
        };
        unsafe {
            esp_idf_svc::sys::settimeofday(&tv, std::ptr::null());
        }
        log::info!(
            "Время восстановлено из RTC: {}",
            local_dt.format("%d.%m.%Y %H:%M:%S")
        );
    }

    Ok(())
}

/// 2. Записывает текущее системное время ESP32 в RTC PCF85063 (вызывать после успешного SNTP)
pub fn save_system_time_to_rtc(i2c: &mut I2cDriver) -> Result<()> {
    let now = Local::now();

    let sec = dec_to_bcd(now.second() as u8); // Бит 7 = 0 сбрасывает флаг остановки осциллятора (OS)
    let min = dec_to_bcd(now.minute() as u8);
    let hour = dec_to_bcd(now.hour() as u8);
    let day = dec_to_bcd(now.day() as u8);
    let weekday = now.weekday().num_days_from_sunday() as u8; // 0 = Вс .. 6 = Сб
    let month = dec_to_bcd(now.month() as u8);
    let year = dec_to_bcd((now.year() - 2000).max(0) as u8);

    // Пакетная запись в регистры 0x04..0x0A
    let payload = [0x04, sec, min, hour, day, weekday, month, year];
    i2c.write(PCF85063_ADDR, &payload, 100)?;

    log::info!("Точное время сохранено в RTC PCF85063");
    Ok(())
}
