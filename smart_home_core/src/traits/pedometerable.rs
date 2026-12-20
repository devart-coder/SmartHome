use anyhow::Result;

pub trait Pedometrable {
    fn enable_pedometer(&mut self, enable: bool) -> Result<()>;
    fn read_steps(&mut self) -> anyhow::Result<u32>;
    fn reset_steps(&mut self) -> anyhow::Result<()>;
}
