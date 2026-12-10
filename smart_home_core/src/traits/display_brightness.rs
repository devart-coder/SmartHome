use crate::traits::display_bus::DisplayBus;
use anyhow::anyhow;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrightnessControl {
    Off = 0x00,
    Manual = 0x20,
    ManualWithDimming = 0x28,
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
            Some(v) => self.send_cmd(v, &[mode as u8]),
        }
    }
    fn set_brightness_level_by_per(&mut self, level: u8) -> anyhow::Result<()> {
        match Self::CMD_BRIGHTNESS_LEVEL {
            None => Err(anyhow!(
                "Команда управления уровнем яркости не поддерживается"
            )),
            Some(v) => self.send_cmd(v, &[level as u8]),
        }
    }
    fn set_hight_brightness_mode(&mut self, mode: HightBrightnessMode) -> anyhow::Result<()> {
        match Self::CMD_HIGHT_BRIGHTNESS_MODE {
            None => Err(anyhow!("Команда управления яркостью не поддерживается")),
            Some(v) => self.send_cmd(v, &[mode as u8]),
        }
    }
}
