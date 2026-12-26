use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Result, anyhow};
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio0, Gpio10, Gpio38, Input, PinDriver, Pull},
};
use esp_idf_sys::{
    esp_light_sleep_start, esp_sleep_disable_wakeup_source, esp_sleep_enable_gpio_wakeup,
    esp_sleep_enable_timer_wakeup, esp_sleep_get_wakeup_cause,
    esp_sleep_source_t_ESP_SLEEP_WAKEUP_GPIO, esp_sleep_source_t_ESP_SLEEP_WAKEUP_TIMER,
    gpio_get_level, gpio_int_type_t_GPIO_INTR_HIGH_LEVEL, gpio_int_type_t_GPIO_INTR_LOW_LEVEL,
    gpio_mode_t_GPIO_MODE_INPUT, gpio_num_t, gpio_pull_mode_t_GPIO_PULLDOWN_ONLY,
    gpio_pull_mode_t_GPIO_PULLUP_ONLY, gpio_pulldown_dis, gpio_pulldown_en, gpio_pullup_dis,
    gpio_pullup_en, gpio_set_direction, gpio_sleep_sel_en, gpio_sleep_set_direction,
    gpio_sleep_set_pull_mode, gpio_wakeup_disable, gpio_wakeup_enable,
};
use slint::{
    LogicalPosition, PhysicalSize, Timer, Weak,
    platform::{
        Platform, set_platform,
        software_renderer::{
            LineBufferProvider, MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel,
        },
    },
};

use crate::{
    hardware::{
        AXP2101::{Axp2101Reg, BatteryDriverAXP1201, LdoChannel},
        CO5300::DisplayDriverCO5300,
        FT3168::TouchScreenDriverFT3168,
        QMI8658::{Ctr2AccFreq, Ctr2AccFullScale, DriverQMI8658},
    },
    traits::{
        DisplayBrightness,
        accelerometerable::Accelerometerable,
        batteryable::{self, Batteryable},
        display_config,
        display_driver::Displayable,
        display_power::DisplayPower,
        gyroscopable::Gyroscopable,
        motionable::Motionable,
        touchable::Touchable,
    },
};
#[derive(PartialEq, Clone, Copy)]
pub enum ScreenState {
    Active,
    Dimmed,
    Sleep,
}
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

#[derive(PartialEq, Eq)]
pub enum BootButtonState {
    ActionsByButtonOnly,
    AnyActions,
}
pub struct WatchDriversConfigBuilder<T>
where
    T: WatchDrivers,
{
    pub display_driver: T::Display,
    pub battery_driver: Option<Rc<T::Battery>>,
    pub touch_driver: Option<Rc<RefCell<T::Touch>>>,
    pub motion_driver: Option<Rc<RefCell<T::Motion>>>,
}

pub struct WatchDriversConfig<T>
where
    T: WatchDrivers,
{
    drivers: WatchDriversConfigBuilder<T>,
}
impl<T> WatchDriversConfig<T>
where
    T: WatchDrivers,
{
    pub fn new(config: WatchDriversConfigBuilder<T>) -> Self {
        Self { drivers: config }
    }
}

pub trait WatchDrivers {
    type Display: Displayable + 'static;
    type Touch: Touchable + 'static;
    type Battery: Batteryable + 'static;
    type Motion: Motionable + 'static;
}
pub struct WatchStruct;
impl WatchDrivers for WatchStruct {
    type Display = DisplayDriverCO5300<'static>;
    type Touch = TouchScreenDriverFT3168<'static>;
    type Battery = BatteryDriverAXP1201;
    type Motion = DriverQMI8658<'static>;
}
pub struct Watch<'a, T>
where
    T: WatchDrivers,
{
    drivers: Rc<RefCell<WatchDriversConfigBuilder<T>>>,
    window: Rc<MinimalSoftwareWindow>,
    state: ScreenState,
    frame_buffer: Vec<Rgb565Pixel>,
    last_activity: Instant,
    current_brightness_level: u8,
    boot_button: Option<PinDriver<'a, Input>>,
}

impl<'a, T> Watch<'a, T>
where
    T: WatchDrivers,
{
    const WIDTH: usize = 410;
    const HEIGHT: usize = 502;
    pub fn new(
        boot_pin: Option<Gpio0<'a>>,
        drivers_config: WatchDriversConfigBuilder<T>,
        width: usize,
        height: usize,
    ) -> anyhow::Result<Self> {
        Ok(Self::from_config(boot_pin, drivers_config, width, height)?)
    }
    pub fn new_with_default_size(
        boot_pin: Option<Gpio0<'a>>,
        drivers_config: WatchDriversConfigBuilder<T>,
    ) -> anyhow::Result<Self> {
        Ok(Self::from_config(
            boot_pin,
            drivers_config,
            Self::WIDTH,
            Self::HEIGHT,
        )?)
    }
    fn from_config(
        boot_pin: Option<Gpio0<'a>>,
        drivers_config: WatchDriversConfigBuilder<T>,
        width: usize,
        height: usize,
    ) -> anyhow::Result<Self> {
        let boot_button = boot_pin
            .map(|v| PinDriver::input(v, Pull::Up))
            .transpose()?;

        let watch = Self {
            drivers: Rc::new(RefCell::new(drivers_config)),
            current_brightness_level: 50,
            boot_button,
            window: MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer),
            state: ScreenState::Active,
            frame_buffer: vec![Rgb565Pixel(0); width * height],
            last_activity: Instant::now(),
        };
        watch
            .window
            .set_size(PhysicalSize::new(width as u32, height as u32));
        set_platform(Box::new(EspWatchPlatform {
            window: watch.window.clone(),
            start_time: Instant::now(),
        }))?;
        Ok(watch)
    }
    fn draw(&mut self) {
        self.window.draw_if_needed(|renderer| {
            let region = renderer.render(&mut self.frame_buffer, Self::WIDTH);

            let size = region.bounding_box_size();
            if size.width > 0 && size.height > 0 {
                let origin = region.bounding_box_origin();

                // 2. Выравниваем границы прямоугольника до четных чисел (требование CO5300)
                let x0 = (origin.x as usize) & !1;
                let y0 = (origin.y as usize) & !1;
                let x1 = ((origin.x as usize + size.width as usize + 1) & !1).min(Self::WIDTH) - 1;
                let y1 =
                    ((origin.y as usize + size.height as usize + 1) & !1).min(Self::HEIGHT) - 1;

                let dirty_w = x1 - x0 + 1;
                let dirty_h = y1 - y0 + 1;

                // 3. Собираем только изменившийся прямоугольник и меняем порядок байт
                let mut dirty_buf = Vec::with_capacity(dirty_w * dirty_h);
                for y in y0..=y1 {
                    let row_start = y * Self::WIDTH + x0;
                    for px in &self.frame_buffer[row_start..row_start + dirty_w] {
                        dirty_buf.push(px.0.swap_bytes());
                    }
                }

                // 4. Отправляем по SPI ТОЛЬКО изменившийся кусок
                let _ = self
                    .drivers
                    .borrow_mut()
                    .display_driver
                    .flush_frame(x0 as u16, y0 as u16, x1 as u16, y1 as u16, &dirty_buf);
            }
        });
    }
    pub fn battery_show<F>(&self, mut f: F)
    where
        F: FnMut(Option<Rc<T::Battery>>, Option<Rc<RefCell<T::Motion>>>) + 'static,
    {
        let b = self.drivers.borrow_mut().battery_driver.clone();
        let m = self.drivers.borrow_mut().motion_driver.clone();
        let timer = Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || f(b.clone(), m.clone()),
        );
        Box::leak(Box::new(timer));
    }
    pub fn run<F>(&mut self, f: F) -> Result<()>
    where
        F: Fn(Rc<RefCell<WatchDriversConfigBuilder<T>>>) -> anyhow::Result<()>,
    {
        {
            let drivers = self.drivers.borrow_mut();
            if let Some(t) = &drivers.touch_driver {
                let pin = t.borrow_mut().touch_pin().pin();
                unsafe {
                    gpio_sleep_sel_en(pin as gpio_num_t);
                }
            }

            if let Some(t) = &drivers.motion_driver {
                let pin = t.borrow_mut().pin().pin();
                unsafe {
                    gpio_sleep_sel_en(pin as gpio_num_t);
                }
            }
        }
        if let Some(t) = &self.boot_button {
            let pin = t.pin();
            unsafe {
                gpio_sleep_sel_en(pin as gpio_num_t);
            }
        }

        let mut last_boot_press = Instant::now();
        loop {
            slint::platform::update_timers_and_animations();
            f(self.drivers.clone())?;
            let touch = self.drivers.borrow().touch_driver.clone();
            if let Some(entity) = touch {
                if let Some(event) = entity.borrow_mut().poll() {
                    self.last_activity = Instant::now();
                    if self.state != ScreenState::Active {
                        self.wake_up()?;
                    } else {
                        self.window.dispatch_event(event);
                    }
                }
            }
            if self.last_activity.elapsed() > Duration::from_secs(20) {
                if self.state == ScreenState::Dimmed {
                    self.sleep_light()?;
                }
            } else if self.last_activity.elapsed() > Duration::from_secs(10) {
                if self.state == ScreenState::Active {
                    self.drivers
                        .borrow_mut()
                        .display_driver
                        .set_brightness_level_by_per(10)?;
                    self.state = ScreenState::Dimmed;
                }
            }
            if let Some(button) = &self.boot_button {
                if last_boot_press.elapsed() > Duration::from_millis(350) {
                    last_boot_press = Instant::now();
                    self.last_activity = Instant::now();
                    if button.is_low() {
                        self.sleep_light()?;
                    }
                }
            }
            self.draw();
        }
    }
    fn wake_up(&mut self) -> Result<()> {
        self.last_activity = Instant::now();
        match self.state {
            ScreenState::Active => return Ok(()),
            ScreenState::Dimmed => {}
            ScreenState::Sleep => {
                self.drivers.borrow_mut().display_driver.sleep_out()?;
                FreeRtos::delay_ms(120);
                self.drivers.borrow_mut().display_driver.display_on()?;
                FreeRtos::delay_ms(120);
            }
        }
        self.drivers
            .borrow_mut()
            .display_driver
            .set_brightness_level_by_per(self.current_brightness_level)?;
        self.state = ScreenState::Active;
        Ok(())
    }
    fn sleep_light(&mut self) -> Result<()> {
        if self.state != ScreenState::Sleep {
            self.sleep()?;
            loop {
                self.gpio_wake_up_enable()?;
                unsafe {
                    esp_sleep_enable_gpio_wakeup();
                    esp_light_sleep_start();
                }
                if let Some(v) = &self.boot_button {
                    if v.is_low() {
                        break;
                    }
                }
                if let Some(t) = &self.drivers.borrow_mut().touch_driver {
                    let tb = t.borrow_mut();
                    if tb.touch_pin().is_low() {
                        break;
                    }
                }
                if let Some(v) = &self.drivers.borrow_mut().motion_driver {
                    let mut motion = v.borrow_mut();
                    motion.disable_wom()?;
                    motion.accel_enable(|mut f| {
                        f.set_freq(Ctr2AccFreq::Hz62p5)
                            .set_fs(Ctr2AccFullScale::Fs4g)
                    })?;
                    motion.gyroscope_enable(|mut f| {
                        f.set_freq(crate::hardware::QMI8658::Ctr3GyrFreq::Hz62p5)
                            .set_fs(crate::hardware::QMI8658::Ctr3GyrFullScale::Fs512g)
                    })?;
                    if motion.raise_to_wake().unwrap_or(false) {
                        break;
                    } else {
                        motion.gyroscope_disable()?;
                    }
                }
            }
            FreeRtos::delay_ms(50);
        }
        self.gpio_wake_up_disable()?;
        if self.state == ScreenState::Sleep {
            self.wake_up()?;
        }
        Ok(())
    }
    fn gpio_wake_up_enable(&mut self) -> Result<()> {
        if let Some(t) = &self.drivers.borrow_mut().touch_driver {
            let pin = t.borrow_mut().touch_pin().pin();
            unsafe {
                gpio_wakeup_enable(pin as gpio_num_t, gpio_int_type_t_GPIO_INTR_LOW_LEVEL);
            }
        }
        if let Some(t) = &mut self.boot_button {
            let pin = t.pin();
            unsafe {
                gpio_wakeup_enable(pin as gpio_num_t, gpio_int_type_t_GPIO_INTR_LOW_LEVEL);
            }
        }
        if let Some(t) = &self.drivers.borrow_mut().motion_driver {
            let mut t = t.borrow_mut();
            t.enable_wom(50, 6)?;
            let pin_number = t.pin().pin();
            unsafe {
                gpio_wakeup_enable(
                    pin_number as gpio_num_t,
                    gpio_int_type_t_GPIO_INTR_HIGH_LEVEL,
                );
            }
        }
        Ok(())
    }
    fn gpio_wake_up_disable(&mut self) -> Result<()> {
        if let Some(t) = &self.drivers.borrow_mut().touch_driver {
            let pin = t.borrow_mut().touch_pin().pin();
            unsafe {
                gpio_wakeup_disable(pin as gpio_num_t);
            }
        }
        if let Some(t) = &self.drivers.borrow_mut().motion_driver {
            let pin = t.borrow_mut().pin().pin();
            unsafe {
                gpio_wakeup_disable(pin as gpio_num_t);
            }
        }
        if let Some(t) = &mut self.boot_button {
            let pin = t.pin();
            unsafe {
                gpio_wakeup_disable(pin as gpio_num_t);
            }
        }
        Ok(())
    }
    fn sleep(&mut self) -> Result<()> {
        self.drivers.borrow_mut().display_driver.display_off()?;
        FreeRtos::delay_ms(120);
        self.drivers.borrow_mut().display_driver.sleep()?;
        self.state = ScreenState::Sleep;
        #[cfg(debug_assertions)]
        {
            println!("go_to_sleep");
        }
        Ok(())
    }
}
struct DisplayLineBuffer<'a, D> {
    line_buf: &'a mut [Rgb565Pixel],
    driver: &'a mut D,
    has_even_line: bool,
}

impl<'a, D> LineBufferProvider for DisplayLineBuffer<'a, D>
where
    D: Displayable, // ваш тип display_driver
{
    type TargetPixel = Rgb565Pixel;

    fn process_line(
        &mut self,
        line: usize,
        range: core::ops::Range<usize>,
        render_fn: impl FnOnce(&mut [Rgb565Pixel]),
    ) {
        let width = self.line_buf.len() / 2;
        let is_odd = line % 2 == 1;
        let offset = if is_odd { width } else { 0 };

        let row = &mut self.line_buf[offset..offset + width];
        render_fn(&mut row[range]);

        if !is_odd {
            self.has_even_line = true;
            return;
        }

        let start_y = if self.has_even_line {
            line - 1
        } else {
            line & !1
        };
        self.has_even_line = false;

        for px in self.line_buf.iter_mut() {
            px.0 = px.0.swap_bytes();
        }

        let u16_slice = unsafe {
            std::slice::from_raw_parts(self.line_buf.as_ptr() as *const u16, self.line_buf.len())
        };

        if let Err(e) = self.driver.flush_frame(
            0,
            start_y as u16,
            (width - 1) as u16,
            line as u16,
            u16_slice,
        ) {
            println!("ошибка flush_frame: {:?}", e);
        }
    }
}
