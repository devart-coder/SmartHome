use crate::traits::{
    batteryable::Batteryable, display_driver::Displayable, motionable::Motionable,
    touchable::Touchable,
};

pub trait WatchDrivers {
    type Display: Displayable + 'static;
    type Touch: Touchable + 'static;
    type Battery: Batteryable + 'static;
    type Motion: Motionable + 'static;
}
