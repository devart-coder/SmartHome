pub mod display;
pub mod macros;
pub mod mqtt_manager;
pub mod sdcard;
pub mod sdlog;
pub mod wifi;
pub mod yandex_weather;
pub mod security {
    include!(concat!(env!("OUT_DIR"), "/security.rs"));
}
use bmp180_driver::BMP180;
use chrono::Local;
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::i2c::I2cDriver;
use log::error;
use slint::{ComponentHandle, Timer};
use slint::{ToSharedString, Weak};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
pub mod ui {
    slint::include_modules!();
}
use crate::yandex_weather::YandexWeatherFact;
use ui::GlobalBMP180;
use ui::GlobalMainTab;
use ui::MainWindow;

pub fn timer_block(ui: Weak<MainWindow>) {
    let timer_fn = move || {
        let time = Local::now();
        let weak = YandexWeatherFact::get_rus_weekday(&time).to_shared_string();
        let time = time.format("%H:%M %d.%m.%Y").to_shared_string();
        match ui.upgrade() {
            Some(ui) => {
                ui.global::<GlobalMainTab>()
                    .set_time(format!("{}, {}", weak, time).into());
            }
            None => error!("[Error]: time_block"),
        }
    };
    let timer = Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), timer_fn);
    Box::leak(Box::new(timer));
}
pub fn bmp_block(ui: Weak<MainWindow>, i2c_driver: Rc<RefCell<I2cDriver<'static>>>) {
    let timer_bmp = Timer::default();
    let mut bmp_holder = None;

    let mut timer_bmp_action = move || {
        let mut i2c_ref = i2c_driver.borrow_mut();
        if bmp_holder.is_none() {
            unsafe {
                let static_i2c: &mut I2cDriver<'static> = std::mem::transmute(&mut *i2c_ref);
                let bmp_init = BMP180::new(static_i2c, FreeRtos);
                if let Ok(bmp_ready) = bmp_init.initialize() {
                    bmp_holder = Some(bmp_ready);
                }
            }
        }
        if let Some(ref mut bmp180) = bmp_holder {
            let (t, p, a) = bmp180
                .read_all(bmp180_driver::Resolution::Standard)
                .unwrap();
            if let Some(ui) = ui.upgrade() {
                let bmp_ui = ui.global::<GlobalBMP180>();
                bmp_ui.set_temperature(format!("{:.1}", t).into());
                let pressure_mm_hg = p as f64 / 133.3224;
                let press_str = format!("{:.0} ", pressure_mm_hg);
                bmp_ui.set_pressure(press_str.into());
                bmp_ui.set_altitude(format!("{:.0}", a).into());
            }
        }
    };
    timer_bmp_action();
    timer_bmp.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(10),
        timer_bmp_action,
    );
    Box::leak(Box::new(timer_bmp));
}
