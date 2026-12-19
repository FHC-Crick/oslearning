use crate::{dev::tty::Tty, sync::{Locked, mutex::Mutex}};

const RX_QUEUE_SIZE: usize = 64;

pub struct VgaTty {
    rx_queue: heapless::Deque<u8, RX_QUEUE_SIZE>,
}

pub type LockedVgaTty = Locked<VgaTty>;

impl LockedVgaTty {
    pub fn new() -> Self {
        Self(Mutex::new(VgaTty { rx_queue: heapless::Deque::new() }))
    }
}

// Everything that touches the VGA mutex runs with interrupts off: the keyboard
// IRQ pushes scancodes under the same lock, and a blocking lock must never
// contend inside an IRQ (the interrupted task already owns it).
impl LockedVgaTty {
    pub fn push_scancode(&self, sc: u8) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let mut vga = self.0.lock();
            let _ = vga.rx_queue.push_back(sc);
        });
    }

    pub fn backspace(&self) -> bool {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let _guard = self.0.lock();
            crate::dev::display::vga::backspace()
        })
    }

    pub fn move_cursor(&self, dx: isize, dy: isize) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let _guard = self.0.lock();
            crate::dev::display::vga::move_cursor(dx, dy);
        })
    }
}

impl Tty for LockedVgaTty {
    fn write_byte(&self, byte: u8) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            let _guard = self.0.lock();
            crate::dev::display::vga::put_char(byte as char);
        })
    }

    fn read_byte(&self) -> Option<u8> {
        x86_64::instructions::interrupts::without_interrupts(|| {
            self.0.lock().rx_queue.pop_front()
        })
    }
}