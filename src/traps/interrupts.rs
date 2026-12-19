// src/traps/interrupts.rs
use x86_64::structures::idt::InterruptStackFrame;

use crate::traps::{IrqNums, pic::PICS};

pub extern "x86-interrupt" fn on_timer_interrupt(_frame: InterruptStackFrame) {
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(IrqNums::Timer.as_u8())
    };

    // Wake expired delays, then round-robin from the interrupt context. The
    // IRQ gate leaves IF clear, and `yield_now` keeps it clear while touching
    // the ready queue, so this handler cannot nest on itself mid-switch.
    crate::task::sched::on_timer_tick();
    crate::task::sched::yield_now();
}

pub extern "x86-interrupt" fn on_keyboard_interrupt(_frame: InterruptStackFrame) {
    let scancode = unsafe { crate::dev::inb(0x60) };
    if let Some(vga) = crate::dev::tty::VGA_CONSOLE.get() {
        vga.push_scancode(scancode);
    }

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(IrqNums::Keyboard.as_u8())
    };
}
