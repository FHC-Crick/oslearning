use crate::dev::tty::{serial::LockedSerialTty, vgatty::LockedVgaTty};

use serial::SerialTty;

pub const COM1_BASE: u16 = 0x3f8;

pub mod serial;
pub mod vgatty;

pub static EARLY_SERIAL_CONSOLE: SerialTty = SerialTty::new(COM1_BASE);
pub static SERIAL_CONSOLE: spin::Once<LockedSerialTty> = spin::Once::new();
pub static VGA_CONSOLE: spin::Once<LockedVgaTty> = spin::Once::new();

pub trait Tty {
    fn write_byte(&self, byte: u8);
    fn read_byte(&self) -> Option<u8>;
}

pub fn init() {
    SERIAL_CONSOLE.call_once(|| LockedSerialTty::new(COM1_BASE));
    VGA_CONSOLE.call_once(|| LockedVgaTty::new());
}
