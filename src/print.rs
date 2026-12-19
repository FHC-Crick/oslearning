use crate::dev::tty::{self, Tty};
use crate::sync::mutex::Mutex;

pub struct Printer;


/// Serializes whole `print!` calls so tasks never interleave mid-line.
pub static PRINT_LOCK: Mutex<()> = Mutex::new(());

impl Printer {
    fn write_byte(&mut self, byte: u8) {
        // After `tty::init`, both consoles are locked and we mirror output to
        // serial and VGA; before that only early serial is available.
        match (tty::SERIAL_CONSOLE.get(), tty::VGA_CONSOLE.get()) {
            (Some(serial), Some(vga)) => {
                serial.write_byte(byte);
                vga.write_byte(byte);
            }
            _ => tty::EARLY_SERIAL_CONSOLE.write_byte(byte),
        }
    }
}

/// Erase the last console cell on both serial and VGA.
pub fn backspace() {
    let _guard = PRINT_LOCK.lock();
    match (tty::SERIAL_CONSOLE.get(), tty::VGA_CONSOLE.get()) {
        (Some(serial), Some(vga)) => {
            if !vga.backspace() {
                return;
            }
            // A terminal erases the previous glyph on BS, space, BS.
            for byte in [0x08u8, b' ', 0x08] {
                serial.write_byte(byte);
            }
        }
        _ => {
            for byte in [0x08u8, b' ', 0x08] {
                tty::EARLY_SERIAL_CONSOLE.write_byte(byte);
            }
        }
    }
}

impl core::fmt::Write for Printer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let _guard = $crate::print::PRINT_LOCK.lock();
        let _ = $crate::print::Printer.write_fmt(format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\r\n"));
    ($($arg:tt)*) => ($crate::print!("{}\r\n", format_args!($($arg)*)));
}
