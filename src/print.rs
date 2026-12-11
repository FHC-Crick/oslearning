pub struct Printer;
pub const COM1_BASE: u16 = 0x3f8;

impl Printer {
    fn write_serial(&self, byte: u8) {
        // COM1 is already initialized by startup.asm.  Poll LSR bit 5
        // (transmitter holding register empty) and then write the byte.
        unsafe {
            while (crate::dev::inb(COM1_BASE + 5) & 0x20) == 0 {}
            crate::dev::outb(COM1_BASE, byte);
        }
    }

    fn write_byte(&mut self, byte: u8) {
        self.write_serial(byte);
        crate::dev::display::vga::put_char(byte as char);
    }
}

/// Erase the last console cell on both serial and VGA.
pub fn backspace() {
    if !crate::dev::display::vga::backspace() {
        return;
    }

    // A terminal erases the previous glyph on BS, space, BS.
    let printer = Printer;
    for byte in [0x08, b' ', 0x08] {
        printer.write_serial(byte);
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
        let _ = $crate::print::Printer.write_fmt(format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\r\n"));
    ($($arg:tt)*) => ($crate::print!("{}\r\n", format_args!($($arg)*)));
}
