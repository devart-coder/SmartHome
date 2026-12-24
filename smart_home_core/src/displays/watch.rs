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
        AXP2101::LdoChannel,
        QMI8658::{Ctr2AccFreq, Ctr2AccFullScale},
    },
    traits::{
        batteryable::{self, Batteryable},
        display_config,
        display_driver::Displayable,
        motionable::Motionable,
        raise_to_wakeable::WakeSensitivity,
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
pub struct WatchDriversConfig<D, T, B, M>
where
    D: Displayable,
    T: Touchable,
    B: Batteryable,
    M: Motionable,
{
    pub display_driver: D,
    pub battery_driver: Option<B>,
    pub touch_driver: Option<T>,
    pub motion_driver: Option<M>,
}

pub struct Watch<'a, D, T, B, M>
where
    D: Displayable,
    T: Touchable,
    B: Batteryable,
    M: Motionable,
{
    display_driver: D,
    touch_driver: Option<Rc<RefCell<T>>>,
    battery_driver: Option<Rc<B>>,
    motion_driver: Option<Rc<RefCell<M>>>,
    window: Rc<MinimalSoftwareWindow>,
    state: ScreenState,
    frame_buffer: Vec<Rgb565Pixel>,
    last_activity: Instant,
    current_brightness_level: u8,
    boot_button: Option<PinDriver<'a, Input>>,
}

impl<'a, D, T, B, M> Watch<'a, D, T, B, M>
where
    D: Displayable,
    T: Touchable,
    B: Batteryable,
    M: Motionable,
{
    const WIDTH: usize = 410;
    const HEIGHT: usize = 502;
    pub fn new(
        boot_pin: Option<Gpio0<'a>>,
        drivers_config: WatchDriversConfig<D, T, B, M>,
        width: usize,
        height: usize,
    ) -> anyhow::Result<Self> {
        Ok(Self::from_config(
            boot_pin,
            // power_pin,
            drivers_config,
            width,
            height,
        )?)
    }
    pub fn new_with_default_size(
        boot_pin: Option<Gpio0<'a>>,
        drivers_config: WatchDriversConfig<D, T, B, M>,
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
        drivers_config: WatchDriversConfig<D, T, B, M>,
        width: usize,
        height: usize,
    ) -> anyhow::Result<Self> {
        let boot_button = boot_pin
            .map(|v| PinDriver::input(v, Pull::Up))
            .transpose()?;
        let watch = Self {
            display_driver: drivers_config.display_driver,
            window: MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer),
            state: ScreenState::Active,
            frame_buffer: vec![Rgb565Pixel(0); width * height],
            last_activity: Instant::now(),
            touch_driver: drivers_config
                .touch_driver
                .map(|driver| Rc::new(RefCell::new(driver))),
            battery_driver: drivers_config.battery_driver.map(Rc::new),
            motion_driver: drivers_config
                .motion_driver
                .map(|driver| Rc::new(RefCell::new(driver))),
            current_brightness_level: 50,
            boot_button,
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
        // let mut line_buf = [slint::platform::software_renderer::Rgb565Pixel(0); Self::WIDTH * 2];
        // self.window.draw_if_needed(|renderer| {
        //     renderer.render_by_line(DisplayLineBuffer {
        //         line_buf: &mut self.frame_buffer,
        //         driver: &mut self.display_driver,
        //         has_even_line: false,
        //     });
        // });

        self.window.draw_if_needed(|renderer| {
            // 1. Slint обновляет в self.frame_buffer ТОЛЬКО изменившиеся пиксели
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
                    .display_driver
                    .flush_frame(x0 as u16, y0 as u16, x1 as u16, y1 as u16, &dirty_buf);
            }
        });
    }
    pub fn battery_show<F>(&self, mut f: F)
    where
        F: FnMut(Option<Rc<B>>, Option<Rc<RefCell<M>>>) + 'static,
        B: 'static,
        M: 'static,
    {
        let driver = self.battery_driver.clone();
        let md = self.motion_driver.clone();
        let timer = Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || f(driver.clone(), md.clone()),
        );
        Box::leak(Box::new(timer));
    }
    pub fn run<F>(&mut self, f: F) -> Result<()>
    where
        F: Fn() -> anyhow::Result<()>,
    {
        let battery = self.battery_driver.clone();
        let touch = self.touch_driver.clone();

        if let Some(t) = &touch {
            let pin = t.borrow_mut().touch_pin().pin();
            unsafe {
                gpio_sleep_sel_en(pin as gpio_num_t);
            }
        }
        if let Some(t) = &self.boot_button {
            let pin = t.pin();
            unsafe {
                gpio_sleep_sel_en(pin as gpio_num_t);
            }
        }
        if let Some(t) = &self.motion_driver {
            let pin = t.borrow_mut().pin().pin();
            unsafe {
                gpio_sleep_sel_en(pin as gpio_num_t);
            }
        }
        loop {
            slint::platform::update_timers_and_animations();
            if let Some(event) = touch.clone().unwrap().borrow_mut().poll() {
                if self.state != ScreenState::Active {
                    self.wake_up()?;
                } else {
                    self.window.dispatch_event(event);
                }
            }
            if self.last_activity.elapsed() > Duration::from_secs(20) {
                if self.state == ScreenState::Dimmed {
                    self.sleep_light()?;
                }
            } else if self.last_activity.elapsed() > Duration::from_secs(10) {
                if self.state == ScreenState::Active {
                    self.display_driver.set_brightness_level_by_per(10)?;
                    self.state = ScreenState::Dimmed;
                }
            }
            if let Ok(button_is_pressed) = battery.as_ref().unwrap().poll_power_button_short() {
                if button_is_pressed == true {
                    self.sleep_light()?;
                }
            }
            self.draw();
        }
    }
    fn wake_up(&mut self) -> Result<()> {
        match self.state {
            ScreenState::Active => return Ok(()),
            ScreenState::Dimmed => {}
            ScreenState::Sleep => {
                self.display_driver.sleep_out()?;
                FreeRtos::delay_ms(120);
                self.display_driver.display_on()?;
                FreeRtos::delay_ms(120);
            }
        }
        self.display_driver
            .set_brightness_level_by_per(self.current_brightness_level)?;
        self.state = ScreenState::Active;
        self.last_activity = Instant::now();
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
                if let Some(t) = &self.touch_driver {
                    let tb = t.borrow_mut();
                    if tb.touch_pin().is_low() {
                        break;
                    }
                }
                if let Some(v) = &self.boot_button {
                    if v.is_low() {
                        break;
                    }
                }
                if let Some(v) = &self.motion_driver {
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
        if let Some(t) = &self.touch_driver {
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
        if let Some(t) = &self.motion_driver {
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
        if let Some(t) = &self.touch_driver {
            let pin = t.borrow_mut().touch_pin().pin();
            unsafe {
                gpio_wakeup_disable(pin as gpio_num_t);
            }
        }
        if let Some(t) = &self.motion_driver {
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
        self.display_driver.display_off()?;
        FreeRtos::delay_ms(120);
        self.display_driver.sleep()?;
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

        // Ждем нечетную строку, чтобы отправить сразу 2 строки (четную высоту!)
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

        // Отправляем строго четные координаты: X от 0 до 409 (ширина 410), Y от start_y (четное) до line (нечетное, высота 2)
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
