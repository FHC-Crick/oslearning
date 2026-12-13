#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use spin::Once;
use x86_64::PhysAddr;

use crate::{dev::{display::vga, keyboard::Key}, task::TaskArgs};

extern crate alloc;

mod bootinfo;
mod dev;
mod mem;
mod print;
mod traps;
mod task;

pub static BOOT_INFO_PHYS: Once<PhysAddr> = Once::new();

core::arch::global_asm!(include_str!("asm/startup.asm"));

fn task1(args: TaskArgs) -> ! {
    let cnt = args[1].as_str().parse::<usize>().unwrap();
    for _ in 0..cnt {
        println!("{}", args[0]);
    }
    task::sched::exit(0);
}

fn task2(args: TaskArgs) -> ! {
    let cnt = args[1].as_str().parse::<usize>().unwrap();
    for _ in 0..cnt {
        println!("{}", args[0]);
    }
    task::sched::exit(67);
}

fn main_task(_args: TaskArgs) -> ! {
    loop {
        task::sched::reclaim_all_exited_tasks();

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

    task::spawn(task1, &["task1", "5"]);
    task::spawn(task2, &["task2", "10"]);
    task::spawn(main_task, &[]);
    task::idle::init();

    // Interrupts stay off until the first task's popfq: the boot context has
    // no TCB for `current_task` to find, so a timer tick here would crash.
    task::sched::start_scheduler();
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
