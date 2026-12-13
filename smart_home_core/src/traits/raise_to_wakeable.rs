use anyhow::Result;
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeSensitivity {
    High = 50,    // Срабатывает от лёгкого движения (50 мг)
    Medium = 100, // Оптимально для поднятия руки (100 мг)
    Low = 160,    // Только от резкого взмаха (160 мг)
}
pub trait RaiseToWakeable {
    /// Включает и настраивает детектор пробуждения (например, порог движения в мг)
    fn enable_raise_to_wake(&mut self, ws: WakeSensitivity) -> Result<()>;
    /// Выключает детектор пробуждения (например, когда экран уже активен)
    fn disable_raise_to_wake(&mut self) -> Result<()> {
        Ok(())
    }
    /// Проверяет, зафиксирован ли жест поднятия/поворота руки к лицу
    fn should_wake(&self) -> Result<bool>;
}
