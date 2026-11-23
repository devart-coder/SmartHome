use display::display::Display;
use display::mqtt_manager::{MqttClientConnectionStatus, MqttClientManager};
use display::security::LightSubscriptions;
use display::security::{BROKER_URL, PASSWORD, SDDI};
use display::ui::GlobalLightControllGroups;
use display::ui::{GlobalConnectionsStatus, MainWindow};
use display::wifi::Wifi;
use display::{bmp_block, sdcard, sdlog, timer_block, to_lcd, wifi_step, yandex_weather_block};
use display::{owners_group_2, sntp};
use display::{switchers_group_2, ui_global_callback};
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::AnyIOPin;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::peripherals::Peripherals;
use esp_idf_hal::sd::spi::SdSpiHostDriver;
use esp_idf_hal::sd::{SdCardConfiguration, SdCardDriver};
use esp_idf_hal::spi::config::DriverConfig;
use esp_idf_hal::spi::{Dma, SpiDriver};
use esp_idf_svc::fs::fatfs::Fatfs;
use esp_idf_svc::io::vfs::MountedFatfs;
use esp_idf_svc::log::EspLogger;
use esp_idf_svc::mqtt::client::MqttClientConfiguration;
use esp_idf_svc::mqtt::client::QoS;
use esp_idf_svc::sntp::{EspSntp, SyncStatus};
use esp_idf_svc::wifi::AuthMethod;
use log::{error, info};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::rc::Rc;
use std::str::FromStr;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    //------------------------------------------------------------------------//
    //DisplayWindowInit
    let p = Peripherals::take().expect("Владение перифирией было захвачено ранее.");
    Rc::new(RefCell::new(&p));
    let mut i2c_driver = I2cDriver::new(
        p.i2c0,
        p.pins.gpio8, // SDA
        p.pins.gpio9, // SCL
        &I2cConfig::new().baudrate(100_000.into()),
    )?;
    let spi_driver = Box::leak(Box::new(SpiDriver::new(
        p.spi2,
        p.pins.gpio12,       // SCK
        p.pins.gpio11,       // MOSI
        Some(p.pins.gpio13), // MISO
        &DriverConfig::new().dma(Dma::Auto(4096)),
    )?));
    //------------------------------------------------------------------------//
    let i2c = Rc::new(RefCell::new(i2c_driver));
    let mut display = Display::default(i2c.clone());
    sdcard::init(i2c.clone(), spi_driver)?;
    sdlog::init("/sdcard/log.txt", log::LevelFilter::Info)?;
    println!("[READING_FROM_CARD]");
    sdcard::read_sdcard_lines("/sdcard/log.txt")?;
    //------------------------------------------------------------------------//
    //SlintMainWindow
    let ui = MainWindow::new().unwrap();
    ui.set_is_loading(true);
    //-------------------------------------------------//
    //---------------------_WIFI_----------------------//
    info!("Инициализация Wi-Fi...");
    let mut wifi = Wifi::new(p.modem);
    wifi.init_config(|b| {
        b.set_ssid(SDDI)
            .set_password(PASSWORD)
            .set_auth_method(AuthMethod::WPA2Personal)
    });
    wifi.show_connection(|w| {
        let _ = wifi_step!("Подключение к Wi-Fi... ", w.start(), display, ui);
        if wifi_step!("Поиск сети...", w.connect(), display, ui).is_ok() {
            if wifi_step!(
                "Получение IP-адреса (DHCP)...",
                w.wait_netif_up(),
                display,
                ui
            )
            .is_ok()
            {
                if let Ok(ip_info) = w.wifi().sta_netif().get_ip_info() {
                    info!("Ip: {:?}", ip_info.ip);
                    unsafe {
                        esp_idf_sys::esp_wifi_set_ps(esp_idf_sys::wifi_ps_type_t_WIFI_PS_NONE);
                        info!("Режим энергосбережения Wi-Fi успешно ОТКЛЮЧЕН.");
                    }
                    info!("Wi-Fi успешно подключен!");
                    ui.global::<GlobalConnectionsStatus>()
                        .set_wifi_status("online".into());
                    //--------------------_LocalData_------------------//
                    info!("Инициализация времени...");
                    sntp!("MSK-3", 10, display, ui);
                }
            };
        }
    });
    ui.set_is_loading(false);
    //-------------------------------------------------//
    display.update();
    let _timer = timer_block(ui.as_weak());
    let _ui_timer_bmp = bmp_block(ui.as_weak(), i2c.clone());
    // let _weather = yandex_weather_block(ui.as_weak());
    //-------------------------------------------------//
    let client = Arc::new(Mutex::new(MqttClientManager::new(
        BROKER_URL,
        MqttClientConfiguration {
            client_id: Some("Display_7"),
            keep_alive_interval: Some(Duration::from_secs(10)),
            disable_clean_session: false,
            username: None,
            password: None,
            ..Default::default()
        },
    )));
    client.lock().unwrap().run();
    switchers_group_2!(client, ui);
    owners_group_2!(client, ui);

    let uiw = ui.as_weak();
    let client = client.clone();
    ui.global::<GlobalConnectionsStatus>()
        .on_mqtt_button_pressed(move || {
            let current_mqtt_status = uiw
                .unwrap()
                .global::<GlobalConnectionsStatus>()
                .get_mqtt_status();
            if current_mqtt_status == MqttClientConnectionStatus::Disconnected.message() {
                uiw.unwrap()
                    .global::<GlobalConnectionsStatus>()
                    .set_mqtt_status(MqttClientConnectionStatus::Connected.message().into());
                client.lock().unwrap().restart();
            } else if current_mqtt_status == MqttClientConnectionStatus::Connected.message() {
                uiw.unwrap()
                    .global::<GlobalConnectionsStatus>()
                    .set_mqtt_status(MqttClientConnectionStatus::Disconnected.message().into());
            }
        });
    //---------------------------------------------------------//
    loop {
        display.handle_touch_pad();
    }
}
