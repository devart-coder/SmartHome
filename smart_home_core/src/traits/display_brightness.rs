use crate::traits::display_bus::DisplayBus;
use anyhow::{Context, anyhow};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrightnessControl {
    Off = 0x00,            // Управление яркостью выключено
    Manual = 0x20,         // Обычный режим (работает регистр 0x51)
    ManualSmooth = 0x28,   // Обычный режим + плавное затухание (0x20 | 0x08)
    HighBrightness = 0xE0, // Включён HBM (0xC0 | 0x20)
}
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HightBrightnessMode {
    Low = 0x00,
    Medium = 0x80,
    Hight = 0xFF,
}

pub trait DisplayBrightness: DisplayBus {
    const CMD_BRIGHTNESS_CONTROL: Option<u8> = None;
    const CMD_BRIGHTNESS_LEVEL: Option<u8> = None;
    const CMD_HIGHT_BRIGHTNESS_MODE: Option<u8> = None;

    fn set_brightness_control(&mut self, mode: BrightnessControl) -> anyhow::Result<()> {
        match Self::CMD_BRIGHTNESS_CONTROL {
            None => Err(anyhow!("Команда управления яркостью не поддерживается")),
            Some(v) => self
                .send_cmd(v, &[mode as u8])
                .context("set_brightness_control"),
        }
    }
    fn set_brightness_level_by_per(&mut self, level: u8) -> anyhow::Result<()> {
        let level = level.min(100);
        match Self::CMD_BRIGHTNESS_LEVEL {
            None => Err(anyhow!(
                "Команда управления уровнем яркости не поддерживается"
            )),
            Some(v) => self
                .send_cmd(v, &[((level as u16 * 255) / 100) as u8])
                .context("set_brightness_level_by_per"),
        }
    }
    fn set_hight_brightness_mode(&mut self, mode: HightBrightnessMode) -> anyhow::Result<()> {
        match Self::CMD_HIGHT_BRIGHTNESS_MODE {
            None => Err(anyhow!("Команда управления яркостью не поддерживается")),
            Some(v) => self
                .send_cmd(v, &[mode as u8])
                .context("set_hight_brightness_mode"),
        }
    }
}
