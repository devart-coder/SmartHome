use crate::traits::display_bus::DisplayBus;
use anyhow::{Context, anyhow};
use esp_idf_hal::delay::FreeRtos;

pub trait DisplayPower: DisplayBus {
    const CMD_DISPLAY_ON: Option<u8> = None;
    const CMD_DISPLAY_OFF: Option<u8> = None;
    const CMD_WAKE_UP: Option<u8> = None;
    const CMD_SLEEP: Option<u8> = None;
    const CMD_COLOR_INVERTION: Option<u8> = None;

    fn display_on(&mut self) -> anyhow::Result<()> {
        let r = match Self::CMD_DISPLAY_ON {
            None => Err(anyhow!("Команда включения дисплея не поддерживается")),
            Some(v) => self.send_cmd(v, &[]).context("display_on"),
        };
        FreeRtos::delay_ms(50);
        r
    }
    fn display_off(&mut self) -> anyhow::Result<()> {
        match Self::CMD_DISPLAY_OFF {
            None => Err(anyhow!("Команда выключения дисплея не поддерживается")),
            Some(v) => self.send_cmd(v, &[]).context("display_off"),
        }
    }
    fn sleep_out(&mut self) -> anyhow::Result<()> {
        let r = match Self::CMD_WAKE_UP {
            None => Err(anyhow!("Команда пробуждения дисплея не поддерживается")),
            Some(v) => {
                let v = self.send_cmd(v, &[]).context("sleep_out");
                FreeRtos::delay_ms(120);
                v
            }
        };
        FreeRtos::delay_ms(5);
        r
    }
    fn sleep(&mut self) -> anyhow::Result<()> {
        match Self::CMD_SLEEP {
            None => Err(anyhow!("Команда засыпания дисплея не поддерживается")),
            Some(v) => self.send_cmd(v, &[]).context("sleep"),
        }
    }
    fn color_inversion_mode(&mut self) -> anyhow::Result<()> {
        match Self::CMD_COLOR_INVERTION {
            None => Err(anyhow!("Команда инверсии цветов дисплея не поддерживается")),
            Some(v) => self.send_cmd(v, &[]).context("color_inversion_mode"),
        }
    }
}
