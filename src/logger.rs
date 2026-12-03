// src/logger.rs
pub struct Logger;

static LOGGER: Logger = Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let module = record.module_path().unwrap_or("unknown");
            crate::println!("[{}] {}: {}", record.level(), module, record.args());
        }
    }

    fn flush(&self) {}
}

/// Install the logger and set the default max level to info.
pub fn init() {
    log::set_logger(&LOGGER).expect("logger already set");
    log::set_max_level(log::LevelFilter::Info);
}
