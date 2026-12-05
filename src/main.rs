// src/main.rs
#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use x86_64::instructions::interrupts::without_interrupts;

use crate::dev::{display::vga, keyboard::KEYBOARD_RX_QUEUE};

mod dev;
mod print;
mod traps;

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn start_rust_kernel(_mbi_magic: u32, _mbi_base: u64) {
    vga::init();
    main();
}

pub extern "C" fn main() {
    println!("Hello world is back!");

    traps::init();

    // Enable interrupts after all initializations are completed.
    x86_64::instructions::interrupts::enable();

    loop {
        let sc = without_interrupts(|| KEYBOARD_RX_QUEUE.lock().pop_front());
        if let Some(sc) = sc {
            dev::keyboard::try_decode_scancode(sc).and_then(|ch| {
                print!("{}", ch);
                Some(())
            });
        } else {
            x86_64::instructions::hlt();
        }
    }
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
