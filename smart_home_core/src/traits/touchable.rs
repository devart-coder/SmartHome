
use esp_idf_hal::gpio::{Input, Output, PinDriver};
use slint::platform::WindowEvent;

pub trait Touchable {
    fn reset_pin(&self) -> &PinDriver<'_, Output>;
    fn touch_pin(&self) -> &PinDriver<'_, Input>;
    fn poll(&mut self) -> Option<WindowEvent>;
    fn was_touched(&self) -> bool;
}
