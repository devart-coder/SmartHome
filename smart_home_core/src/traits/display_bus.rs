pub trait DisplayBus {
    fn send_cmd(&mut self, cmd: u8, params: &[u8]) -> anyhow::Result<()>;
}
