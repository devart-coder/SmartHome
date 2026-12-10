use anyhow::Result;
use chrono::{Datelike, Local, Timelike, Weekday};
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
    hardware::dispaly_CO5300::DisplayCO5300, security::PASSWORD, sntp, wifi::Wifi, wifi_step,
};
// use smart_watch::ui::WatchWindow;
use smart_watch::{
    ScreenState, flush_frame_to_co5300, read_battery, send_cmd, sync_system_time_from_rtc,
    ui::{Date, GlobalDateTime, Time, WatchWindow},
};
use std::{
    ops::DerefMut,
    ptr,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
// use ui::MainWindow;

// slint::include_modules!();
const WIDTH: usize = 410;
const HEIGHT: usize = 502;
// Максимальный uint32_t для portMAX_DELAY в FreeRTOS
const PORT_MAX_DELAY: u32 = u32::MAX;

struct EspWatchPlatform {
    window: Rc<MinimalSoftwareWindow>,
    start_time: Instant,
}
impl Platform for EspWatchPlatform {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> core::time::Duration {
        self.start_time.elapsed()
    }
}

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let peripherals = Peripherals::take()?;
    //-------------------------------------------------//
    //---------------------_WIFI_----------------------//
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
                        esp_idf_sys::esp_wifi_set_ps(esp_idf_sys::wifi_ps_type_t_WIFI_PS_NONE);
                        info!("Режим энергосбережения Wi-Fi успешно ОТКЛЮЧЕН.");
                    }
                    info!("Wi-Fi успешно подключен!");
                    // ui.global::<GlobalConnectionsStatus>()
                    // .set_wifi_status("online".into());
                    //--------------------_LocalData_------------------//
                    info!("Инициализация времени...");
                    let _sntp = sntp!("MSK-3", 10);
                }
            };
        }
    });
    //-------------------------------------------------//
    // 1. Инициализация I2C (SDA = GPIO15, SCL = GPIO14) и питания AXP2101
    let mut i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio15,
        peripherals.pins.gpio14,
        &I2cConfig::new().baudrate(KiloHertz(400).into()),
    )?;
    let i2c_ref = Arc::new(Mutex::new(i2c));
    if let Err(e) = sync_system_time_from_rtc(&mut i2c_ref.lock().unwrap(), "MSK-3") {
        log::warn!("RTC: {}", e);
    }
    let mut i2c = i2c_ref.lock().unwrap();
    i2c.write(0x34, &[0x90, 0x1F], 100)?;
    i2c.write(0x34, &[0x92, 0x1C], 100)?;
    i2c.write(0x34, &[0x93, 0x1C], 100)?;
    FreeRtos::delay_ms(50);
    //--------------------------
    // 2. Сброс тачскрина FT3168 (GPIO9) и экрана CO5300 (GPIO8)
    let mut touch_rst = PinDriver::output(peripherals.pins.gpio9)?;
    touch_rst.set_low()?;
    FreeRtos::delay_ms(10);
    touch_rst.set_high()?;

    let mut lcd_rst = PinDriver::output(peripherals.pins.gpio8)?;
    lcd_rst.set_low()?;
    FreeRtos::delay_ms(20);
    lcd_rst.set_high()?;
    FreeRtos::delay_ms(120);

    //--------------------------
    // Display
    // 3. Настройка шины SPI2 (QSPI) с DMA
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
    //
    //     // Регистрируем дисплей CO5300 на шине SPI2 (CS = GPIO12, 80 МГц)
    //     let dev_cfg = spi_device_interface_config_t {
    //         mode: 0,
    //         clock_speed_hz: 40_000_000,
    //         spics_io_num: 12,
    //         queue_size: 1,
    //         flags: SPI_DEVICE_HALFDUPLEX,
    //         ..Default::default()
    //     };
    //
    //     let mut lcd_handle: spi_device_handle_t = ptr::null_mut();
    //     esp_idf_svc::sys::esp!(unsafe {
    //         spi_bus_add_device(spi_host_device_t_SPI2_HOST, &dev_cfg, &mut lcd_handle)
    //     })?;
    //
    //     // 4. Инициализация контроллера дисплея CO5300
    //     send_cmd(lcd_handle, 0x11, &[])?; // Sleep Out
    //     FreeRtos::delay_ms(120);
    //
    //     send_cmd(lcd_handle, 0xFE, &[0x00])?; // Переключение на User Command Set (важно!)
    //     send_cmd(lcd_handle, 0xC4, &[0x80])?; // Включить режим SPI / QSPI интерфейса!
    //     send_cmd(lcd_handle, 0x3A, &[0x55])?; // Формат пикселей: 16-bit RGB565
    //     send_cmd(lcd_handle, 0x35, &[0x00])?; // Tearing Effect ON
    //     send_cmd(lcd_handle, 0x53, &[0x20])?; // Включить блок управления яркостью (BCTRL=1)
    //     send_cmd(lcd_handle, 0x51, &[0xFF])?; // Яркость 100%
    //     send_cmd(lcd_handle, 0x63, &[0xFF])?; // Яркость в режиме HBM (High Brightness Mode)
    //     FreeRtos::delay_ms(10);
    //
    //     send_cmd(lcd_handle, 0x29, &[])?; // Display On
    //     FreeRtos::delay_ms(50);
    DisplayCO5300::new();
    //--------------------------
    // 5. Инициализация Slint и выделение буферов в PSRAM
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    window.set_size(PhysicalSize::new(WIDTH as u32, HEIGHT as u32));

    slint::platform::set_platform(Box::new(EspWatchPlatform {
        window: window.clone(),
        start_time: Instant::now(),
    }))
    .unwrap();

    let ui = WatchWindow::new().unwrap();
    let ui_weak = ui.as_weak();
    let timer = Timer::default();
    //--------------------------
    const QMI8658_ADDR: u8 = 0x6B;

    // Настройка QMI8658
    {
        let mut i2c = i2c_ref.lock().unwrap();
        let _ = i2c.write(QMI8658_ADDR, &[0x02, 0x60], 100); // CTRL1: автоинкремент адреса
        let _ = i2c.write(QMI8658_ADDR, &[0x03, 0x25], 100); // CTRL2: Accel +-8g, 250 Гц (1g ≈ 4096)
        let _ = i2c.write(QMI8658_ADDR, &[0x08, 0x01], 100); // CTRL7: включить только акселерометр (экономит ток)
    }
    let i2c_cloned = i2c_ref.clone();
    //--------------------------
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(1),
        move || {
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
            let mut i2c_ref = i2c_cloned.lock().unwrap();
            let i2c_ref = i2c_ref.deref_mut();
            let res = read_battery(i2c_ref).unwrap();
            ui_weak.set_battery_percent(res.percent);
            ui_weak.set_is_charging(res.is_charging);
        },
    );

    let mut frame_buffer = vec![Rgb565Pixel(0); WIDTH * HEIGHT];
    // Буфер в PSRAM для отправки в Big-Endian порядке байт (требование CO5300)
    let mut tx_buffer = vec![0u16; WIDTH * HEIGHT];

    let mut was_touched = false;
    let mut last_touch = LogicalPosition::new(0.0, 0.0);

    // 6. Главный цикл событий и рендеринга
    let mut last_activity = Instant::now();
    let mut screen_state = ScreenState::Active;

    let touch_int = PinDriver::input(peripherals.pins.gpio38, esp_idf_hal::gpio::Pull::Up)?;
    loop {
        slint::platform::update_timers_and_animations();
        // Опрос тачскрина FT3168 (адрес 0x38)
        if touch_int.is_low() {
            if screen_state != ScreenState::Active {
                let _ = wake_up(lcd_handle, &window, &mut screen_state, &mut last_activity);
                FreeRtos::delay_ms(50);
                continue; // Глотаем первое касание, чтобы не нажать кнопку вслепую
            }
            last_activity = Instant::now();
            let mut buf = [0u8; 6];
            if i2c_ref
                .lock()
                .unwrap()
                .write_read(0x38, &[0x01], &mut buf, 20)
                .is_ok()
            {
                let points = buf[1] & 0x0F;
                if points > 0 {
                    last_activity = Instant::now();
                    let x = (((buf[2] & 0x0F) as u16) << 8 | (buf[3] as u16)) as f32;
                    let y = (((buf[4] & 0x0F) as u16) << 8 | (buf[5] as u16)) as f32;
                    last_touch = LogicalPosition::new(x, y);

                    if !was_touched {
                        window.dispatch_event(WindowEvent::PointerPressed {
                            position: last_touch,
                            button: PointerEventButton::Left,
                        });
                        was_touched = true;
                    } else {
                        window.dispatch_event(WindowEvent::PointerMoved {
                            position: last_touch,
                        });
                    }
                }
            }
        } else if was_touched {
            window.dispatch_event(WindowEvent::PointerReleased {
                position: last_touch,
                button: PointerEventButton::Left,
            });
            was_touched = false;
        }
        if screen_state != ScreenState::Active {
            let mut acc_buf = [0u8; 6];
            // Читаем 6 байт ускорения (AX_L, AX_H, AY_L, AY_H, AZ_L, AZ_H) с регистра 0x35
            let read_ok = i2c_ref
                .lock()
                .unwrap()
                .write_read(QMI8658_ADDR, &[0x35], &mut acc_buf, 20)
                .is_ok();

            if read_ok {
                let ax = i16::from_le_bytes([acc_buf[0], acc_buf[1]]);
                let ay = i16::from_le_bytes([acc_buf[2], acc_buf[3]]);
                let az = i16::from_le_bytes([acc_buf[4], acc_buf[5]]);

                // При диапазоне +-8g: 1g ≈ 4096.
                // Условие: часы повернуты экраном вверх (az > 2800) и почти горизонтальны (|ax| < 2200, |ay| < 2200)
                if az < -2800 && ax.abs() < 2200 && ay.abs() < 2200 {
                    let _ = wake_up(lcd_handle, &window, &mut screen_state, &mut last_activity);
                }
            }
        }
        // 2. Управление затуханием (15с) и сном экрана (30с)
        let idle = last_activity.elapsed();
        if idle > Duration::from_secs(30) && screen_state != ScreenState::Sleep {
            let r1 = send_cmd(lcd_handle, 0x28, &[]); // Display Off
            let r2 = send_cmd(lcd_handle, 0x10, &[]); // Sleep In
            log::info!("Переход в SLEEP: r1={:?}, r2={:?}", r1, r2);
            screen_state = ScreenState::Sleep;
        } else if idle > Duration::from_secs(15) && screen_state == ScreenState::Active {
            let r = send_cmd(lcd_handle, 0x51, &[0x05]); // Яркость минимум
            log::info!("Переход в DIMMED: r={:?}", r);
            screen_state = ScreenState::Dimmed;
        }
        // <--- КОНЕЦ ВСТАВКИ

        if screen_state == ScreenState::Sleep {
            FreeRtos::delay_ms(50);
            continue;
        }

        // Отрисовка и отправка кадра на экран
        window.draw_if_needed(|renderer| {
            renderer.render(&mut frame_buffer, WIDTH);

            // Переводим пиксели из Little-Endian в Big-Endian для дисплея
            for (dst, src) in tx_buffer.iter_mut().zip(frame_buffer.iter()) {
                *dst = src.0.swap_bytes();
            }

            let _ = flush_frame_to_co5300(
                lcd_handle,
                0,
                0,
                (WIDTH - 1) as u16,
                (HEIGHT - 1) as u16,
                &tx_buffer,
            );
        });

        FreeRtos::delay_ms(10);
    }
}
fn wake_up(
    lcd_handle: spi_device_handle_t,
    window: &MinimalSoftwareWindow,
    screen_state: &mut ScreenState,
    last_activity: &mut Instant,
) -> Result<()> {
    *last_activity = Instant::now();
    if *screen_state == ScreenState::Sleep {
        send_cmd(lcd_handle, 0x11, &[])?; // Sleep Out
        FreeRtos::delay_ms(5);
        send_cmd(lcd_handle, 0x29, &[])?; // Display On
        window.request_redraw();
    }
    if *screen_state != ScreenState::Active {
        send_cmd(lcd_handle, 0x51, &[0xFF])?; // Яркость 100%
        *screen_state = ScreenState::Active;
    }
    Ok(())
}
