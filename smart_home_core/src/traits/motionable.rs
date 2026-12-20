use crate::traits::{
    pedometrable::Pedometrable, raise_to_wakeable::RaiseToWakeable, touchable::Touchable,
};

pub trait Motionable: RaiseToWakeable + Pedometrable {}
