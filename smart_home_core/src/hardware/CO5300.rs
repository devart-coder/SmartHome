use std::{cell::Cell, ptr::null_mut, rc::Rc, time::Instant, u32};

use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio8, Output, PinDriver},
    peripherals::Peripherals,
    spi::{Dma, SpiDriver, config::DriverConfig},
};
use esp_idf_sys::{
    SPI_DEVICE_HALFDUPLEX, SPI_TRANS_CS_KEEP_ACTIVE, SPI_TRANS_MODE_QIO, spi_bus_add_device,
    spi_device_acquire_bus, spi_device_handle_t, spi_device_interface_config_t,
    spi_device_polling_transmit, spi_device_release_bus, spi_host_device_t_SPI2_HOST,
    spi_transaction_t,
};
use slint::platform::{Platform, software_renderer::MinimalSoftwareWindow};

use crate::traits::{
    BrightnessControl::{self, HighBrightness},
    DisplayBrightness,
    HightBrightnessMode::{self, Hight, Low, Medium},
    PixelFormat, SpiMode, TearingEffectMode,
    display_bus::DisplayBus,
    display_config::DisplayConfig,
    display_driver::Displayable,
    display_power::DisplayPower,
};
pub struct DisplayDriverCO5300<'a> {
    lcd_handle: spi_device_handle_t,
    pin: PinDriver<'a, Output>,
}
impl<'a> DisplayDriverCO5300<'a> {
    const OFFSET: u16 = 22;
    const COLUMN_ADDRESS_SET: u8 = 0x2a;
    const ROW_ADDRESS_SET: u8 = 0x2B;
    pub fn new(pin: Gpio8<'a>) -> anyhow::Result<Self> {
        let pin = Self::reset(pin)?;
        let mut display = Self {
            lcd_handle: null_mut(),
            pin,
        };
        display.spi_init()?;
        display.set_cmd_page()?;
        display.set_spi_mode(SpiMode::Qspi)?;
        display.set_pixel_format_mode(PixelFormat::RGB565)?;
        display.set_tearing_mode(TearingEffectMode::VBlanking)?;

        display.set_brightness_control(BrightnessControl::ManualSmooth)?;
        display.set_brightness_level_by_per(50 / 2)?;
        FreeRtos::delay_ms(10);

        display.sleep_out()?;
        FreeRtos::delay_ms(120);
        display.display_on()?;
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
    fn reset(pin: Gpio8<'a>) -> Result<PinDriver<'a, Output>> {
        let mut pin = PinDriver::output(pin)?;
        pin.set_low()?;
        FreeRtos::delay_ms(20);
        pin.set_high()?;
        FreeRtos::delay_ms(120);
        Ok(pin)
    }
}
impl<'a> DisplayBus for DisplayDriverCO5300<'a> {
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
impl<'a> DisplayBrightness for DisplayDriverCO5300<'a> {
    const CMD_BRIGHTNESS_CONTROL: Option<u8> = Some(0x54);
    const CMD_BRIGHTNESS_LEVEL: Option<u8> = Some(0x51);
    const CMD_HIGHT_BRIGHTNESS_MODE: Option<u8> = Some(0x63);
}
impl<'a> DisplayPower for DisplayDriverCO5300<'a> {
    const CMD_DISPLAY_ON: Option<u8> = Some(0x29);
    const CMD_DISPLAY_OFF: Option<u8> = Some(0x28);
    const CMD_WAKE_UP: Option<u8> = Some(0x11);
    const CMD_SLEEP: Option<u8> = Some(0x10);
    const CMD_COLOR_INVERTION: Option<u8> = Some(0x21);
}
impl<'a> DisplayConfig for DisplayDriverCO5300<'a> {
    const CMD_PAGE: Option<u8> = Some(0xFE);
    const CMD_PIXEL_FORMAT: Option<u8> = Some(0x3a);
    const CMD_SPI_MODE: Option<u8> = Some(0xC4);
    const CMD_TEARING_MODE: Option<u8> = Some(0x35);
}
impl<'a> Displayable for DisplayDriverCO5300<'a> {
    fn flush_frame(&mut self, x0: u16, y0: u16, x1: u16, y1: u16, buffer: &[u16]) -> Result<()> {
        let x0 = x0 + Self::OFFSET;
        let x1 = x1 + Self::OFFSET;
        self.send_cmd(
            Self::COLUMN_ADDRESS_SET,
            &[x0.to_be_bytes(), x1.to_be_bytes()].concat(),
        )?;
        self.send_cmd(
            Self::ROW_ADDRESS_SET,
            &[y0.to_be_bytes(), y1.to_be_bytes()].concat(),
        )?;

        let byte_slice: &[u8] =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, buffer.len() * 2) };

        esp_idf_svc::sys::esp!(unsafe { spi_device_acquire_bus(self.lcd_handle, u32::MAX) })?;

        let res = (|| -> Result<()> {
            let header = [0x32u8, 0x00, 0x2C, 0x00];
            let mut trans_hdr = spi_transaction_t {
                flags: SPI_TRANS_CS_KEEP_ACTIVE,
                length: header.len() * 8,
                ..Default::default()
            };
            trans_hdr.__bindgen_anon_1.tx_buffer = header.as_ptr() as *const _;
            esp_idf_svc::sys::esp!(unsafe {
                spi_device_polling_transmit(self.lcd_handle, &mut trans_hdr)
            })?;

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
                    spi_device_polling_transmit(self.lcd_handle, &mut trans_data)
                })?;
            }

            Ok(())
        })();
        unsafe { spi_device_release_bus(self.lcd_handle) };
        res
    }
    fn display(&self) -> &Self {
        &self
    }
}
