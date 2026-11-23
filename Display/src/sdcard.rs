use std::{
    cell::RefCell,
    fs::File,
    io::{BufRead, BufReader},
    rc::Rc,
};

use esp_idf_hal::{
    gpio::AnyIOPin,
    i2c::I2cDriver,
    peripherals::Peripherals,
    sd::{SdCardConfiguration, SdCardDriver, spi::SdSpiHostDriver},
    spi::{Dma, SpiDriver, config::DriverConfig},
};
use esp_idf_svc::{fs::fatfs::Fatfs, io::vfs::MountedFatfs};
use esp_idf_sys::creat;
fn init_ch422g_sd_cs(i2c: Rc<RefCell<I2cDriver<'static>>>) -> anyhow::Result<()> {
    let mut i2c = i2c.borrow_mut();
    i2c.write(0x24, &[0x01], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G mode write failed: {:?}", e))?;

    i2c.write(0x38, &[0x1E], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G high CS failed: {:?}", e))?;

    i2c.write(0x38, &[0x0E], 1000)
        .map_err(|e| anyhow::anyhow!("CH422G low CS failed: {:?}", e))?;
    Ok(())
}
pub fn init(
    mut i2c: Rc<RefCell<I2cDriver<'static>>>,
    spi_driver: &'static SpiDriver<'static>,
) -> anyhow::Result<()> {
    let sd_spi_host = SdSpiHostDriver::new(
        spi_driver,
        AnyIOPin::none(),
        AnyIOPin::none(),
        AnyIOPin::none(),
        AnyIOPin::none(),
        None,
    )?;
    // 3. Монтируем карту памяти
    let mut sd_config = SdCardConfiguration::new();
    sd_config.speed_khz = 10_000;
    init_ch422g_sd_cs(i2c)?;
    let sd_card = match SdCardDriver::new_spi(sd_spi_host, &sd_config) {
        Ok(card) => {
            println!("SD card hardware init OK!");
            card
        }
        Err(e) => {
            println!(
                "FAIL on SdCardDriver::new_spi: {:?} (code: {})",
                e,
                e.code()
            );
            return Err(e.into());
        }
    };
    let _mounted_fatfs = MountedFatfs::mount(Fatfs::new_sdcard(0, sd_card)?, "/sdcard", 2)?;
    Box::leak(Box::new(_mounted_fatfs));
    Ok(())
}
pub fn read_sdcard_lines(path: &str) -> anyhow::Result<()> {
    let file = File::open(path)?;
    // Задаём фиксированный маленький буфер 512 байт вместо стандартных 8 КБ
    let mut reader = BufReader::with_capacity(512, file);
    let mut line = String::new();

    loop {
        line.clear(); // Очищаем текст, но сохраняем выделенный кусок памяти
        let bytes_read = reader.read_line(&mut line)?;
        if bytes_read == 0 {
            break; // Достигнут конец файла
        }
        print!("{line}");
    }

    Ok(())
}
