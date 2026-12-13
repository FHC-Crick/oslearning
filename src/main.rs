#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use spin::Once;
use x86_64::PhysAddr;

use crate::dev::{display::vga, keyboard::Key};

extern crate alloc;

mod bootinfo;
mod dev;
mod mem;
mod print;
mod traps;

pub static BOOT_INFO_PHYS: Once<PhysAddr> = Once::new();

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn main(boot_info_phys: u64) {
    BOOT_INFO_PHYS.call_once(|| PhysAddr::new(boot_info_phys));
    vga::init();
    traps::init();
    mem::init();

    x86_64::instructions::interrupts::enable();

    println!("Hello world is back!");

    // First touch of a reserved vmalloc page faults; the handler maps a fresh
    // zeroed frame, then the retried write succeeds.
    let va = mem::virt::framealloc::alloc_frames(2).expect("vmalloc allocation failed");
    unsafe { core::ptr::write_bytes(va.as_mut_ptr::<u8>(), 0xAA, 2 * 4096) };
    assert_eq!(unsafe { *va.as_ptr::<u8>() }, 0xAA);
    println!("vmalloc lazy mapping ok at {va:?}");

    // Freeing unmaps the faulted-in pages and returns the range to the pool;
    // the next allocation reuses it and lazily maps again.
    mem::virt::framealloc::dealloc_frames(va, 2).expect("vmalloc free failed");
    assert!(mem::virt::framealloc::dealloc_frames(va, 2).is_none());
    assert_eq!(mem::virt::framealloc::alloc_frames(2), Some(va));
    unsafe { core::ptr::write_bytes(va.as_mut_ptr::<u8>(), 0x55, 2 * 4096) };
    assert_eq!(unsafe { *va.as_ptr::<u8>() }, 0x55);
    println!("vmalloc free and reuse ok at {va:?}");

    loop {
        let sc = x86_64::instructions::interrupts::without_interrupts(|| {
            dev::keyboard::KEYBOARD_RX_QUEUE.lock().pop_front()
        });
        if let Some(sc) = sc {
            match dev::keyboard::try_decode_scancode(sc) {
                Some(Key::Char(c)) => print!("{}", c),
                Some(Key::Backspace) => print::backspace(),
                Some(Key::Left) => vga::move_cursor(-1, 0),
                Some(Key::Right) => vga::move_cursor(1, 0),
                Some(Key::Up) => vga::move_cursor(0, -1),
                Some(Key::Down) => vga::move_cursor(0, 1),
                None => {}
            }
        } else {
            x86_64::instructions::hlt();
        }
    }
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);

    // Triple fault on panic so QEMU (-no-reboot) exits. Reading a bad address
    // only recurses into the double-fault handler, so invalidate the IDT and
    // raise an interrupt instead: every delivery fails until the CPU resets.
    let null_idt = [0u8; 10];
    unsafe {
        core::arch::asm!("lidt [{}]", "int3", in(reg) &null_idt, options(noreturn));
    }
}
