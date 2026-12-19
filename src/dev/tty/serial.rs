use crate::{
    dev::tty::Tty,
    sync::{Locked, mutex::Mutex},
};

pub struct SerialTty {
    com_base: u16,
}

pub type LockedSerialTty = Locked<SerialTty>;

impl SerialTty {
    pub const fn new(com_base: u16) -> Self {
        Self { com_base }
    }
}

impl Tty for SerialTty {
    fn write_byte(&self, byte: u8) {
        unsafe {
            while (crate::dev::inb(self.com_base + 5) & 0x20) == 0 {}
            crate::dev::outb(self.com_base, byte);
        }
    }

    fn read_byte(&self) -> Option<u8> {
        None // output only
    }
}

impl LockedSerialTty {
    pub const fn new(com_base: u16) -> Self {
        Self(Mutex::new(SerialTty { com_base }))
    }
}

impl Tty for LockedSerialTty {
    fn write_byte(&self, byte: u8) {
        let serial = self.0.lock();
        unsafe {
            while (crate::dev::inb(serial.com_base + 5) & 0x20) == 0 {}
            crate::dev::outb(serial.com_base, byte);
        }
    }

    fn read_byte(&self) -> Option<u8> {
        None // output only
    }
}
