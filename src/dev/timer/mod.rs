
/// 8253/8254 PIT input clock.
pub const TIMER_FREQ_HZ: usize = 1_193_182;
pub const TIMER_TICK_RATE_HZ: usize = 100;

const PIT_CHANNEL0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;

/// Program channel 0 to fire IRQ0 at `TIMER_TICK_RATE_HZ`.
pub fn init() {
    let divisor = (TIMER_FREQ_HZ / TIMER_TICK_RATE_HZ) as u16;

    unsafe {
        // channel 0, lobyte/hibyte, mode 3 (square wave).
        crate::dev::outb(PIT_COMMAND, 0x36);
        crate::dev::outb(PIT_CHANNEL0, (divisor & 0xff) as u8);
        crate::dev::outb(PIT_CHANNEL0, (divisor >> 8) as u8);
    }
}