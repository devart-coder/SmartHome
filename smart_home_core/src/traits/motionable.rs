use anyhow::Result;
use esp_idf_hal::gpio::{Input, PinDriver};

use crate::traits::{
    accelerometerable::Accelerometerable, gyroscopable::Gyroscopable,
    raise_to_wakeable::RaiseToWakeable, touchable::Touchable,
};
/// Включает режим Low-Power Wake-on-Motion на пине INT1
/// `threshold_mg` — порог срабатывания (рекомендуется 45..60 мг)
/// `blanking_samples` — задержка после старта (0..63 отсчета, например 12)
pub trait Motionable: RaiseToWakeable + Accelerometerable + Gyroscopable {
    fn enable_wom(&mut self, threshold_mg: u8, blanking_samples: u8) -> Result<()>;
    fn disable_wom(&mut self) -> Result<()>;
    fn raise_to_wake(&mut self) -> Result<bool>;
    fn pin(&self) -> &PinDriver<'_, Input>;
}
