use chrono::{DateTime, Local};
use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

static LOG_FILE: OnceLock<Mutex<File>> = OnceLock::new();
struct SdLogger;

impl Log for SdLogger {
    fn enabled(&self, _metadata: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        // Время работы с момента старта (в секундах)
        let uptime = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        println!(
            "[{:>5}s][{}] {}: {}",
            uptime,
            record.level(),
            record.target(),
            record.args()
        );

        if let Some(mutex) = LOG_FILE.get() {
            if let Ok(mut file) = mutex.try_lock() {
                let _ = writeln!(
                    file,
                    "[{:>5}s][{}] {}: {}",
                    uptime,
                    record.level(),
                    record.target(),
                    record.args()
                );
                let _ = file.flush();
                // if record.level() <= log::Level::Error {
                let _ = file.sync_all();
                // }
            }
        }
    }

    fn flush(&self) {
        if let Some(mutex) = LOG_FILE.get() {
            if let Ok(mut file) = mutex.try_lock() {
                let _ = file.flush();
                let _ = file.sync_all();
            }
        }
    }
}

static LOGGER: SdLogger = SdLogger;

pub fn init(log_path: &str, max_level: LevelFilter) -> anyhow::Result<()> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;

    LOG_FILE
        .set(Mutex::new(file))
        .map_err(|_| anyhow::anyhow!("Логгер уже инициализирован"))?;

    log::set_logger(&LOGGER).map_err(|e| anyhow::anyhow!("Ошибка регистрации логгера: {e:?}"))?;
    log::set_max_level(max_level);

    // Устанавливаем перехватчик паники (Panic Hook)
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        if let Some(mutex) = LOG_FILE.get() {
            if let Ok(mut file) = mutex.try_lock() {
                let _ = writeln!(file, "\n================ PANIC ================");
                let _ = writeln!(file, "{panic_info}");
                let _ = writeln!(file, "=======================================\n");
                let _ = file.flush();
                let _ = file.sync_all(); // Гарантированно сохраняем на SD перед ребутом
            }
        }
        // Вызываем стандартный обработчик ESP-IDF (выведет backtrace в UART и перезагрузит чип)
        default_hook(panic_info);
    }));

    Ok(())
}
