pub trait Pedometrable {
    fn enable_pedometer(&mut self) -> anyhow::Result<()>;
    fn read_steps(&mut self) -> anyhow::Result<u32>;
    fn reset_steps(&mut self) -> anyhow::Result<()>;
}
