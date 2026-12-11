// src/traps/interrupts.rs
use x86_64::structures::idt::InterruptStackFrame;

use crate::{
    dev::keyboard::KEYBOARD_RX_QUEUE,
    traps::{IrqNums, pic::PICS},
};

pub extern "x86-interrupt" fn on_keyboard_interrupt(_frame: InterruptStackFrame) {
    let scancode = unsafe { crate::dev::inb(0x60) };
    let mut keyboard_rx_queue = KEYBOARD_RX_QUEUE.lock();

    let _ = keyboard_rx_queue.push_back(scancode);

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(IrqNums::Keyboard.as_u8())
    };
}
