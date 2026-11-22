use display::display::Display;
use display::mqtt_manager::{MqttClientConnectionStatus, MqttClientManager};
use display::security::LightSubscriptions;
use display::security::{BROKER_URL, PASSWORD, SDDI};
use display::ui::GlobalLightControllGroups;
use display::ui::{GlobalConnectionsStatus, MainWindow};
use display::wifi::Wifi;
use display::{bmp_block, timer_block, to_lcd, to_lcdln, wifi_step, yandex_weather_block};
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

fn init_ch422g_sd_cs(i2c: &mut I2cDriver) -> anyhow::Result<()> {
    // 1. Включаем режим выхода для EXIO0..7 (адрес 0x24, значение 0x01)
    i2c.write(0x24, &[0x01], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G mode write failed: {:?}", e))?;

    // 2. Сначала ставим EXIO4 (SD_CS) = 1 (высокий уровень)
    // EXIO1(TP_RST)=1, EXIO2(BL)=1, EXIO3(LCD_RST)=1, EXIO4(SD_CS)=1 -> 0x1E
    i2c.write(0x38, &[0x1E], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G high CS failed: {:?}", e))?;

    std::thread::sleep(std::time::Duration::from_millis(50));

    // 3. Опускаем EXIO4 (SD_CS) = 0 (выбор карты)
    // EXIO1=1, EXIO2=1, EXIO3=1, EXIO4=0 -> 0x0E
    i2c.write(0x38, &[0x0E], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G low CS failed: {:?}", e))?;

    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(())
}
fn print_all_logs(path: &str) -> anyhow::Result<()> {
    let file = File::open(path)?;
    // Выделяем всего 512 байт под буфер чтения вместо стандартных 8 КБ
    let mut reader = BufReader::with_capacity(512, file);
    let mut line = String::new();

    loop {
        line.clear(); // Очищаем строку, но сохраняем уже выделенную память!
        let bytes_read = reader.read_line(&mut line)?;
        if bytes_read == 0 {
            break; // Конец файла
        }
        print!("{line}");
    }
    Ok(())
}
fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    EspLogger::initialize_default();
    log::set_max_level(log::LevelFilter::Info);
    //------------------------------------------------------------------------//
    //DisplayWindowInit
    let p = Peripherals::take().expect("Владение перифирией было захвачено где-то ранее.");
    Rc::new(RefCell::new(&p));
    let mut i2c_driver = I2cDriver::new(
        p.i2c0,
        p.pins.gpio8, // SDA
        p.pins.gpio9, // SCL
        &I2cConfig::new().baudrate(100_000.into()),
    )?;
    // 2. Настраиваем SPI2 на пинах Waveshare 7" (SCK=12, MOSI=11, MISO=13)
    let spi_driver = SpiDriver::new(
        p.spi2,
        p.pins.gpio12,       // SCK
        p.pins.gpio11,       // MOSI
        Some(p.pins.gpio13), // MISO
        &DriverConfig::new().dma(Dma::Auto(4096)),
    )?;

    // Передаём AnyIOPin::none(), так как CS уже зажат в LOW через CH422G
    let sd_spi_host = SdSpiHostDriver::new(
        spi_driver,
        AnyIOPin::none(),
        AnyIOPin::none(),
        AnyIOPin::none(),
        AnyIOPin::none(),
        None,
    )?;
    // 3. Монтируем карту памяти
    let mut sd_config = SdCardConfiguration::new();
    sd_config.speed_khz = 10_000;
    init_ch422g_sd_cs(&mut i2c_driver)?;
    let sd_card = match SdCardDriver::new_spi(sd_spi_host, &sd_config) {
        Ok(card) => {
            println!("SD card hardware init OK!");
            card
        }
        Err(e) => {
            println!(
                "FAIL on SdCardDriver::new_spi: {:?} (code: {})",
                e,
                e.code()
            );
            return Err(e.into());
        }
    };
    let _mounted_fatfs = MountedFatfs::mount(Fatfs::new_sdcard(0, sd_card)?, "/sdcard", 2)?;

    // 4. Пишем лог на карту
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("/sdcard/log.txt")?;
    writeln!(file, "Waveshare ESP32-S3 7\" SD log OK!")?;
    file.flush()?;
    file.sync_all()?;
    match print_all_logs("/sdcard/log.txt") {
        Ok(()) => println!("--- Конец логов ---"),
        Err(e) => println!("❌ Ошибка чтения логов: {e:?}"),
    };
    //------------------------------------------------------------------------//
    let i2c_driver = Rc::new(RefCell::new(i2c_driver));
    let mut display = Display::default(i2c_driver.clone());
    //------------------------------------------------------------------------//
    //SlintMainWindow
    let ui = MainWindow::new().unwrap();
    ui.set_is_loading(true);
    //-------------------------------------------------//
    //---------------------_WIFI_----------------------//
    to_lcdln!("Инициализация Wi-Fi...", display, ui);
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
                    to_lcdln!(format!("Ip: {:?}", ip_info.ip).as_str(), display, ui);
                    unsafe {
                        esp_idf_sys::esp_wifi_set_ps(esp_idf_sys::wifi_ps_type_t_WIFI_PS_NONE);
                        info!("Режим энергосбережения Wi-Fi успешно ОТКЛЮЧЕН.");
                    }
                    to_lcdln!("Wi-Fi успешно подключен!", display, ui);
                    ui.global::<GlobalConnectionsStatus>()
                        .set_wifi_status("online".into());
                    //--------------------_LocalData_------------------//
                    to_lcdln!("Инициализация времени...", display, ui);
                    sntp!("MSK-3", 10, display, ui);
                }
            };
        }
    });
    ui.set_is_loading(false);
    //-------------------------------------------------//
    display.update();
    let _timer = timer_block(ui.as_weak());
    let _ui_timer_bmp = bmp_block(ui.as_weak(), i2c_driver.clone());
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
