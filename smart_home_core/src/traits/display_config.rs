use anyhow::{Context, anyhow};

use crate::traits::display_bus::DisplayBus;
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiMode {
    Default = 0x00,
    Qspi = 0x80,
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    RGB565 = 0x55,
    RGB666 = 0x66,
    RGB888 = 0x77,
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TearingEffectMode {
    VBlanking = 0x00,
    VHBlanking = 0x01,
}
pub trait DisplayConfig: DisplayBus {
    const CMD_PAGE: Option<u8> = None;
    const CMD_SPI_MODE: Option<u8> = None;
    const CMD_PIXEL_FORMAT: Option<u8> = None;
    const CMD_TEARING_MODE: Option<u8> = None;
    fn set_cmd_page(&mut self) -> anyhow::Result<()> {
        match Self::CMD_PAGE {
            None => Err(anyhow!(
                "Команда выбора пользовательских настроек не поддерживается"
            )),
            Some(v) => self.send_cmd(v, &[0u8]).context("set_cmd_page"),
        }
    }
    fn set_spi_mode(&mut self, mode: SpiMode) -> anyhow::Result<()> {
        match Self::CMD_SPI_MODE {
            None => Err(anyhow!("Команда выбора spi настроек не поддерживается")),
            Some(v) => self.send_cmd(v, &[mode as u8]).context("set_spi_mode"),
        }
    }
    fn set_pixel_format_mode(&mut self, mode: PixelFormat) -> anyhow::Result<()> {
        match Self::CMD_PIXEL_FORMAT {
            None => Err(anyhow!(
                "Команда выбора настройки формата пикселя не поддерживается"
            )),
            Some(v) => self
                .send_cmd(v, &[mode as u8])
                .context("set_pixel_format_mode"),
        }
    }
    fn set_tearing_mode(&mut self, mode: TearingEffectMode) -> anyhow::Result<()> {
        match Self::CMD_TEARING_MODE {
            None => Err(anyhow!(
                "Команда выбора настройки синхронизации не поддерживается"
            )),
            Some(v) => self.send_cmd(v, &[mode as u8]).context("set_tearing_mode"),
        }
    }
}
