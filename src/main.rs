#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]


use spin::Once;
use x86_64::PhysAddr;

use crate::{
    dev::{display::vga, keyboard::Key, tty::Tty},
    task::TaskArgs,
};

extern crate alloc;

mod bootinfo;
mod dev;
mod mem;
mod print;
mod sync;
mod task;
mod traps;

pub static BOOT_INFO_PHYS: Once<PhysAddr> = Once::new();

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[allow(dead_code)]
fn task1(_args: TaskArgs) -> ! {
    loop {
        print!("ThisIsAVeryLongStringSoIAmGoingToPrintItToShowWhatWillHappenIfTheConsoleIsNotLocked...");
        // task::sched::delay(100);
    }
}

#[allow(dead_code)]
fn task2(_args: TaskArgs) -> ! {
    loop {
        print!("⬛");
        // task::sched::delay(100);
    }
}

fn main_task(_args: TaskArgs) -> ! {
    loop {
        task::sched::reclaim_all_exited_tasks();

        let sc = dev::tty::VGA_CONSOLE.get().unwrap().read_byte();
        if let Some(sc) = sc {
            match dev::keyboard::try_decode_scancode(sc) {
                Some(Key::Char(c)) => print!("{}", c),
                Some(Key::Backspace) => print::backspace(),
                Some(Key::Left) => dev::tty::VGA_CONSOLE.get().unwrap().move_cursor(-1, 0),
                Some(Key::Right) => dev::tty::VGA_CONSOLE.get().unwrap().move_cursor(1, 0),
                Some(Key::Up) => dev::tty::VGA_CONSOLE.get().unwrap().move_cursor(0, -1),
                Some(Key::Down) => dev::tty::VGA_CONSOLE.get().unwrap().move_cursor(0, 1),
                None => {}
            }
        } else {
            task::sched::delay(1);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn main(boot_info_phys: u64) {
    BOOT_INFO_PHYS.call_once(|| PhysAddr::new(boot_info_phys));
    vga::init();
    traps::init();
    mem::init();
    dev::timer::init();
    dev::tty::init();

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

    task::spawn(main_task, &[]);
    // task::spawn(task1, &[]);
    // task::spawn(task2, &[]);
    task::idle::init();

    // Interrupts stay off until the first task's popfq: CURRENT_TASK is still
    // null here, so a timer tick would crash in `current_task`.
    task::sched::start_scheduler();
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    // The panicking task may still hold the print lock.
    unsafe { print::PRINT_LOCK.force_unlock() };
    println!("{}", info);

    // Triple fault on panic so QEMU (-no-reboot) exits. Reading a bad address
    // only recurses into the double-fault handler, so invalidate the IDT and
    // raise an interrupt instead: every delivery fails until the CPU resets.
    let null_idt = [0u8; 10];
    unsafe {
        core::arch::asm!("lidt [{}]", "int3", in(reg) &null_idt, options(noreturn));
    }
}
