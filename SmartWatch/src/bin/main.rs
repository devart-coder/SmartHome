use anyhow::{Context, Result, anyhow};
use chrono::{Datelike, Local, Timelike, Utc, Weekday};
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Output, PinDriver},
    i2c::{I2cConfig, I2cDriver},
    peripherals::Peripherals,
    spi::{Dma, SpiDriver, config::DriverConfig},
    units::KiloHertz,
};
pub mod ui {
    slint::include_modules!();
}

// use crate::ui::GlobalDateTime;
use crate::ui::{Date, Time};
use esp_idf_svc::{
    sys::{
        SPI_DEVICE_HALFDUPLEX, SPI_TRANS_CS_KEEP_ACTIVE, SPI_TRANS_MODE_QIO, spi_bus_add_device,
        spi_device_acquire_bus, spi_device_handle_t, spi_device_interface_config_t,
        spi_device_polling_transmit, spi_device_release_bus, spi_host_device_t_SPI2_HOST,
        spi_transaction_t,
    },
    wifi::AuthMethod,
};
use log::info;
use slint::{
    ComponentHandle, Global, LogicalPosition, PhysicalSize, Timer,
    platform::{
        Platform, PointerEventButton, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
    },
};
use smart_home_core::{
    displays::watch::{Watch, WatchDriversConfigBuilder, WatchStruct},
    hardware::{
        AXP2101::BatteryDriverAXP1201,
        CO5300::DisplayDriverCO5300,
        FT3168::{self, TouchScreenDriverFT3168},
        QMI8658::DriverQMI8658,
    },
    security::PASSWORD,
    sntp,
    traits::{batteryable::Batteryable, raise_to_wakeable::RaiseToWakeable, touchable::Touchable},
    wifi::Wifi,
    wifi_step,
};
// use smart_watch::ui::WatchWindow;
use std::{
    cell::RefCell,
    ops::DerefMut,
    ptr,
    rc::Rc,
    sync::{Arc, Mutex},
    thread::{Builder, spawn},
    time::{Duration, Instant},
};

use crate::ui::{GlobalDateTime, WatchWindow};

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let peripherals = Peripherals::take()?;
    let free_stack = unsafe { esp_idf_svc::sys::uxTaskGetStackHighWaterMark(std::ptr::null_mut()) };
    log::info!("Свободно стека: {} байт", free_stack);
    //-------------------------------------------------//
    //---------------------_WIFI_----------------------//
    let _ = Builder::new()
        .name("WifiThread".into())
        .stack_size(16 * 1024)
        .spawn(|| {
            info!("Инициализация Wi-Fi...");
            let mut wifi = Wifi::new(peripherals.modem);
            wifi.init_config(|b| {
                b.set_ssid(smart_home_core::security::SDDI)
                    .set_password(PASSWORD)
                    .set_auth_method(AuthMethod::WPA2Personal)
            });
            wifi.show_connection(|w| {
                let _ = wifi_step!("Подключение к Wi-Fi... ", w.start());
                if wifi_step!("Поиск сети...", w.connect()).is_ok() {
                    if wifi_step!("Получение IP-адреса (DHCP)...", w.wait_netif_up()).is_ok()
                    {
                        if let Ok(ip_info) = w.wifi().sta_netif().get_ip_info() {
                            info!("Ip: {:?}", ip_info.ip);
                            unsafe {
                                esp_idf_sys::esp_wifi_set_ps(
                                    esp_idf_sys::wifi_ps_type_t_WIFI_PS_NONE,
                                );
                                info!("Режим энергосбережения Wi-Fi успешно ОТКЛЮЧЕН.");
                            }
                            info!("Wi-Fi успешно подключен!");
                            //--------------------_LocalData_------------------//
                            info!("Инициализация времени...");
                            let _sntp = sntp!("MSK-3", 10);
                        }
                    };
                }
            });
        });
    //-------------------------------------------------//
    // 1. Инициализация I2C (SDA = GPIO15, SCL = GPIO14) и питания AXP2101
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio15,
        peripherals.pins.gpio14,
        &I2cConfig::new().baudrate(KiloHertz(400).into()),
    )
    .context("Ошибка на шаге 1: I2C")?;
    let i2c = Arc::new(Mutex::new(i2c));
    //--------------------------
    // Переменную _spi_driver держим в области видимости до конца main()
    let _spi_driver = SpiDriver::new_quad(
        peripherals.spi2,
        peripherals.pins.gpio11, // SCLK
        peripherals.pins.gpio4,  // SIO0
        peripherals.pins.gpio5,  // SIO1
        peripherals.pins.gpio6,  // SIO2
        peripherals.pins.gpio7,  // SIO3
        &DriverConfig::new().dma(Dma::Auto(32768)),
    )?;
    let mut watch = Watch::<WatchStruct>::new_with_default_size(
        Some(peripherals.pins.gpio0),
        WatchDriversConfigBuilder {
            display_driver: DisplayDriverCO5300::new(peripherals.pins.gpio8)?,
            battery_driver: Some(Rc::new(
                BatteryDriverAXP1201::default(Some(peripherals.pins.gpio10), i2c.clone())
                    .context("Ошибка на драйвере батареи AXP2101")?,
            )),
            touch_driver: Some(Rc::new(RefCell::new(
                TouchScreenDriverFT3168::new(
                    i2c.clone(),
                    peripherals.pins.gpio38,
                    peripherals.pins.gpio9,
                )
                .context("Ошибка на драйвере тачскрина FT3168")?,
            ))),
            motion_driver: Some(Rc::new(RefCell::new(DriverQMI8658::new(
                peripherals.pins.gpio21,
                i2c.clone(),
            )?))),
        },
    )?;
    let ui = WatchWindow::new().unwrap();
    let ui_weak = ui.as_weak();
    watch.battery_show(move |battery, _| {
        let ui_weak = ui_weak.unwrap();
        let dt = ui_weak.global::<GlobalDateTime>();
        let now = Local::now();
        let weekday = match now.weekday() {
            Weekday::Mon => "Пн",
            Weekday::Tue => "Вт",
            Weekday::Wed => "Ср",
            Weekday::Thu => "Чт",
            Weekday::Fri => "Пт",
            Weekday::Sat => "Сб",
            Weekday::Sun => "Вс",
        };
        let month = match now.month() {
            1 => "Янв",
            2 => "Фев",
            3 => "Мар",
            4 => "Апр",
            5 => "Май",
            6 => "Июн",
            7 => "Июл",
            8 => "Авг",
            9 => "Сен",
            10 => "Окт",
            11 => "Ноя",
            12 => "Дек",
            _ => "",
        };
        dt.set_time(Time {
            hours: format!("{:02}", now.hour()).into(),
            minutes: format!("{:02}", now.minute()).into(),
            seconds: format!("{:02}", now.second()).into(),
        });
        dt.set_date(Date {
            week_day: format!("{}", weekday).into(),
            date_text: format!("{} {} {}", now.day(), month, now.year()).into(),
        });
        if let Some(v) = battery.as_ref() {
            if let Ok(p) = v.percent() {
                ui_weak.set_battery_percent(p.into());
            }
            if let Ok(b) = v.is_charging() {
                ui_weak.set_is_charging(b);
            }
        }
    });
    watch.run(move |f| {
        // let drivers = f.borrow_mut();
        Ok(())
    });
    Ok(())
}
