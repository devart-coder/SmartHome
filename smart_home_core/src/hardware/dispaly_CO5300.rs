use std::{cell::Cell, ptr::null_mut, rc::Rc};

use esp_idf_hal::{
    delay::FreeRtos,
    peripherals::Peripherals,
    spi::{Dma, SpiDriver, config::DriverConfig},
};
use esp_idf_sys::{
    SPI_DEVICE_HALFDUPLEX, spi_bus_add_device, spi_device_handle_t, spi_device_interface_config_t,
    spi_device_polling_transmit, spi_host_device_t_SPI2_HOST, spi_transaction_t,
};

use crate::traits::{
    BrightnessControl::Manual, DisplayBrightness, HightBrightnessMode::Medium,
    display_bus::DisplayBus, display_power::DisplayPower,
};

pub struct DisplayCO5300 {
    lcd_handle: spi_device_handle_t,
}
impl DisplayCO5300 {
    pub fn new() -> anyhow::Result<Self> {
        let mut display = Self {
            lcd_handle: null_mut(),
        };
        display.spi_init()?;
        display.send_cmd(0xFE, &[0x00])?; // Переключение на User Command Set (важно!)
        display.send_cmd(0xC4, &[0x80])?; // Включить режим SPI / QSPI интерфейса!
        display.send_cmd(0x3A, &[0x55])?; // Формат пикселей: 16-bit RGB565
        display.send_cmd(0x35, &[0x00])?; // Tearing Effect ON

        // display.send_cmd(0x53, &[0x20])?; // Включить блок управления яркостью (BCTRL=1)
        // display.send_cmd(0x51, &[0xFF])?; // Яркость 100%
        // display.send_cmd(0x63, &[0xFF])?; // Яркость в режиме HBM (High Brightness Mode)
        display.set_brightness_control(Manual)?;
        display.set_brightness_level_by_per(50)?;
        display.set_hight_brightness_mode(Medium)?;
        FreeRtos::delay_ms(10);

        display.display_on()?;
        // display.send_cmd(0x29, &[])?; // Display On
        FreeRtos::delay_ms(50);
        Ok(display)
    }

    fn spi_init(&mut self) -> anyhow::Result<()> {
        let dev_cfg = spi_device_interface_config_t {
            mode: 0,
            clock_speed_hz: 40_000_000,
            spics_io_num: 12,
            queue_size: 1,
            flags: SPI_DEVICE_HALFDUPLEX,
            ..Default::default()
        };

        esp_idf_svc::sys::esp!(unsafe {
            spi_bus_add_device(spi_host_device_t_SPI2_HOST, &dev_cfg, &mut self.lcd_handle)
        })?;
        Ok(())
    }
    //hardware_trait
    fn cmd_page() {}
    fn spi_mode() {}
    fn pixel_format() {}
    fn sync_effect_mode() {}

    //display_trait
    // fn display_on() {}
    // fn display_off() {}
    // fn wake_up() {}
    // fn sleep() {}
    // fn color_inversion_mode() {}
}
impl DisplayBus for DisplayCO5300 {
    fn send_cmd(&mut self, cmd: u8, params: &[u8]) -> anyhow::Result<()> {
        let mut packet = Vec::with_capacity(4 + params.len());
        packet.extend_from_slice(&[0x02, 0x00, cmd, 0x00]);
        packet.extend_from_slice(params);

        let mut trans = spi_transaction_t {
            length: packet.len() * 8,
            ..Default::default()
        };
        trans.__bindgen_anon_1.tx_buffer = packet.as_ptr() as *const _;

        esp_idf_svc::sys::esp!(unsafe {
            spi_device_polling_transmit(self.lcd_handle, &mut trans)
        })?;
        Ok(())
    }
}
impl DisplayBrightness for DisplayCO5300 {
    const CMD_BRIGHTNESS_CONTROL: Option<u8> = Some(0x54);
    const CMD_BRIGHTNESS_LEVEL: Option<u8> = Some(0x51);
    const CMD_HIGHT_BRIGHTNESS_MODE: Option<u8> = Some(0x63);
}
impl DisplayPower for DisplayCO5300 {
    const CMD_DISPLAY_ON: Option<u8> = Some(0x29);
    const CMD_DISPLAY_OFF: Option<u8> = Some(0x28);
    const CMD_WAKE_UP: Option<u8> = Some(0x11);
    const CMD_SLEEP: Option<u8> = Some(0x10);
    const CMD_COLOR_INVERTION: Option<u8> = Some(0x21);
}
//--------------------------
// Display
//     /// Передача буфера пикселей в CO5300 по 4 линиям (SPI_TRANS_MODE_QIO)
//     pub fn flush_frame_to_co5300(
//         lcd_handle: spi_device_handle_t,
//         x0: u16,
//         y0: u16,
//         x1: u16,
//         y1: u16,
//         buffer: &[u16],
//     ) -> Result<()> {
//         let x0 = x0 + 22;
//         let x1 = x1 + 22;
//         send_cmd(
//             lcd_handle,
//             0x2A,
//             &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8],
//         )?;
//         send_cmd(
//             lcd_handle,
//             0x2B,
//             &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8],
//         )?;
//
//         let byte_slice: &[u8] =
//             unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, buffer.len() * 2) };
//
//         esp_idf_svc::sys::esp!(unsafe { spi_device_acquire_bus(lcd_handle, PORT_MAX_DELAY) })?;
//
//         // Оборачиваем отправку в замыкание, чтобы гарантированно освободить шину (release_bus) при любой ошибке
//         let res = (|| -> Result<()> {
//             // Фаза 1: заголовок записи в память по 1 линии с удержанием CS
//             let header = [0x32u8, 0x00, 0x2C, 0x00];
//             let mut trans_hdr = spi_transaction_t {
//                 flags: SPI_TRANS_CS_KEEP_ACTIVE,
//                 length: header.len() * 8,
//                 ..Default::default()
//             };
//             trans_hdr.__bindgen_anon_1.tx_buffer = header.as_ptr() as *const _;
//             esp_idf_svc::sys::esp!(unsafe { spi_device_polling_transmit(lcd_handle, &mut trans_hdr) })?;
//
//             // Фаза 2: нарезаем кадр на чанки по 32760 байт (строго меньше лимита Dma::Auto(32764))
//             const MAX_CHUNK: usize = 32760;
//             let total_chunks = byte_slice.chunks(MAX_CHUNK).len();
//
//             for (i, chunk) in byte_slice.chunks(MAX_CHUNK).enumerate() {
//                 let is_last = i == total_chunks - 1;
//
//                 // Держим CS зажатым на всех кусках, кроме последнего
//                 let flags = if is_last {
//                     SPI_TRANS_MODE_QIO
//                 } else {
//                     SPI_TRANS_MODE_QIO | SPI_TRANS_CS_KEEP_ACTIVE
//                 };
//
//                 let mut trans_data = spi_transaction_t {
//                     flags,
//                     length: chunk.len() * 8,
//                     ..Default::default()
//                 };
//                 trans_data.__bindgen_anon_1.tx_buffer = chunk.as_ptr() as *const _;
//
//                 esp_idf_svc::sys::esp!(unsafe {
//                     spi_device_polling_transmit(lcd_handle, &mut trans_data)
//                 })?;
//             }
//
//             Ok(())
//         })();
//         unsafe { spi_device_release_bus(lcd_handle) };
//         res
//     }
