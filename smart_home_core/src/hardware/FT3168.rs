use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
};

use anyhow::Result;
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio9, Gpio38, Input, Output, PinDriver},
    i2c::I2cDriver,
};
use slint::{
    LogicalPosition,
    platform::{PointerEventButton, WindowEvent},
};

use crate::traits::touchable::Touchable;

pub struct TouchScreenDriverFT3168<'a> {
    i2c: Arc<Mutex<I2cDriver<'a>>>,
    touch_pin: PinDriver<'a, Input>,
    last_touch: LogicalPosition,
    was_touched: bool,
    rst_pin: PinDriver<'a, Output>,
}
impl<'a> TouchScreenDriverFT3168<'a> {
    pub fn new(
        i2c: Arc<Mutex<I2cDriver<'a>>>,
        touch_pin: Gpio38<'a>,
        rst_pin: Gpio9<'a>,
    ) -> Result<Self> {
        let mut rst_pin = PinDriver::output(rst_pin)?;
        rst_pin.set_low()?;
        FreeRtos::delay_ms(10);
        rst_pin.set_high()?;
        Ok(Self {
            i2c,
            touch_pin: PinDriver::input(touch_pin, esp_idf_hal::gpio::Pull::Up)?,
            last_touch: LogicalPosition::new(0.0, 0.0),
            was_touched: false,
            rst_pin,
        })
    }
}

impl<'a> Touchable for TouchScreenDriverFT3168<'a> {
    fn poll(&mut self) -> Option<WindowEvent> {
        if self.touch_pin.is_low() {
            let mut buf = [0u8; 6];
            if self
                .i2c
                .lock()
                .unwrap()
                .write_read(0x38, &[0x01], &mut buf, 20)
                .is_ok()
            {
                let points = buf[1] & 0x0F;
                if points > 0 {
                    let x = (((buf[2] & 0x0F) as u16) << 8 | (buf[3] as u16)) as f32;
                    let y = (((buf[4] & 0x0F) as u16) << 8 | (buf[5] as u16)) as f32;
                    self.last_touch = LogicalPosition::new(x, y);
                    return if !self.was_touched {
                        self.was_touched = true;
                        Some(WindowEvent::PointerPressed {
                            position: self.last_touch,
                            button: PointerEventButton::Left,
                        })
                    } else {
                        Some(WindowEvent::PointerMoved {
                            position: self.last_touch,
                        })
                    };
                }
            }
        }
        if self.was_touched {
            self.was_touched = false;
            return Some(WindowEvent::PointerReleased {
                position: self.last_touch,
                button: PointerEventButton::Left,
            });
        }
        None
    }
    fn was_touched(&self) -> bool {
        self.was_touched
    }
}
