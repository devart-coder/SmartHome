use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Result, anyhow};
use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{Gpio38, PinDriver},
};
use slint::{
    LogicalPosition, PhysicalSize, Timer, Weak,
    platform::{
        Platform, set_platform,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
    },
};

use crate::traits::{
    batteryable::{self, Batteryable},
    display_driver::Displayable,
    motionable::Motionable,
    raise_to_wakeable::WakeSensitivity,
    touchable::Touchable,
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

pub struct Watch<D, T, B, M>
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
}

impl<D, T, B, M> Watch<D, T, B, M>
where
    D: Displayable,
    T: Touchable,
    B: Batteryable,
    M: Motionable,
{
    const WIDTH: usize = 410;
    const HEIGHT: usize = 502;
    pub fn new(display_driver: D, width: usize, height: usize) -> anyhow::Result<Self> {
        let drivers_config = WatchDriversConfig {
            display_driver,
            battery_driver: None,
            touch_driver: None,
            motion_driver: None,
        };
        Ok(Self::from_config(drivers_config, width, height)?)
    }
    pub fn new_with_default_size(display_driver: D) -> anyhow::Result<Self> {
        let drivers_config = WatchDriversConfig {
            display_driver,
            battery_driver: None,
            touch_driver: None,
            motion_driver: None,
        };
        Ok(Self::from_config(
            drivers_config,
            Self::WIDTH,
            Self::HEIGHT,
        )?)
    }
    fn from_config(
        drivers_config: WatchDriversConfig<D, T, B, M>,
        width: usize,
        height: usize,
    ) -> anyhow::Result<Self> {
        let watch = Self {
            display_driver: drivers_config.display_driver,
            window: MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer),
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
            current_brightness_level: 20,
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
            renderer.render(&mut self.frame_buffer, Self::WIDTH);
            for px in self.frame_buffer.iter_mut() {
                px.0 = px.0.swap_bytes();
            }
            let u16_slice = unsafe {
                std::slice::from_raw_parts(
                    self.frame_buffer.as_ptr() as *const u16,
                    self.frame_buffer.len(),
                )
            };
            if let Err(e) = self.display_driver.flush_frame(
                0,
                0,
                (Self::WIDTH - 1) as u16,
                (Self::HEIGHT - 1) as u16,
                u16_slice,
            ) {
                println!("ошибка отправки кадра на дисплей: {:?}", e);
            };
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
        let motion = self.motion_driver.clone();
        let touch = self.touch_driver.clone();
        // if let Some(motion) = &self.motion_driver {
        // motion.borrow_mut().enable_pedometer()?;
        // }
        let mut display_toogle_flag: bool = false;
        loop {
            slint::platform::update_timers_and_animations();
            if let Some(motion) = &self.motion_driver {
                if let Ok(steps) = motion.borrow_mut().read_steps() {
                    println!("Steps:{steps}");
                    // Передаём шаги в UI или выводим в лог
                }
            }
            if let Some(event) = touch.clone().unwrap().borrow_mut().poll() {
                self.last_activity = Instant::now();
                if self.state != ScreenState::Active {
                    self.wake_up()?;
                    self.state = ScreenState::Active;
                } else {
                    self.window.dispatch_event(event);
                }
            }

            if self.state != ScreenState::Active {
                if motion
                    .clone()
                    .unwrap()
                    .borrow_mut()
                    .should_wake()
                    .unwrap_or(false)
                {
                    self.state = ScreenState::Active;
                    self.last_activity = Instant::now();
                    self.wake_up()?
                }
            } else {
                if self.last_activity.elapsed() > Duration::from_secs(10) {
                    self.display_driver.set_brightness_level_by_per(10)?;
                }
                if self.last_activity.elapsed() > Duration::from_secs(15) {
                    self.sleep()?;
                    self.state = ScreenState::Sleep;
                }
            }

            if let Ok(button_is_pressed) = battery.as_ref().unwrap().poll_power_button_short() {
                if button_is_pressed == true {
                    if display_toogle_flag == true {
                        self.wake_up()?;
                        self.state = ScreenState::Active;
                    } else {
                        self.sleep()?;
                        self.state = ScreenState::Sleep;
                    }
                    display_toogle_flag = !display_toogle_flag;
                } else {
                }
                self.last_activity = Instant::now();
            };
            self.draw();
            FreeRtos::delay_ms(10);
        }
    }
    fn wake_up(&mut self) -> Result<()> {
        self.display_driver.sleep_out()?;
        FreeRtos::delay_ms(120);
        self.display_driver.display_on()?;
        Ok(self
            .display_driver
            .set_brightness_level_by_per(self.current_brightness_level)?)
    }
    fn sleep(&mut self) -> Result<()> {
        self.display_driver.display_off()?;
        FreeRtos::delay_ms(120);
        Ok(self.display_driver.sleep()?)
    }
}

impl<D, T, B, M> TryFrom<WatchDriversConfig<D, T, B, M>> for Watch<D, T, B, M>
where
    D: Displayable,
    T: Touchable,
    B: Batteryable,
    M: Motionable,
{
    type Error = anyhow::Error;
    fn try_from(drivers_config: WatchDriversConfig<D, T, B, M>) -> Result<Self> {
        Ok(Self::from_config(
            drivers_config,
            Self::WIDTH,
            Self::HEIGHT,
        )?)
    }
}
