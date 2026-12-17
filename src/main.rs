#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use alloc::collections::VecDeque;

use spin::{Mutex, Once};
use x86_64::PhysAddr;

use crate::{
    dev::{display::vga, keyboard::Key},
    sync::semaphore::Semaphore,
    task::{sched, TaskArgs},
};

extern crate alloc;

mod bootinfo;
mod dev;
mod mem;
mod print;
mod traps;
mod task;
mod sync;

pub static BOOT_INFO_PHYS: Once<PhysAddr> = Once::new();

core::arch::global_asm!(include_str!("asm/startup.asm"));

const BUF_CAP: usize = 4;
const PRODUCER_ITEMS: usize = 10;

static BUFFER: Mutex<VecDeque<u8>> = Mutex::new(VecDeque::new());
/// Free slots in BUFFER; producers take, consumers release.
static EMPTY_SLOTS: Semaphore = Semaphore::new(BUF_CAP);
/// Filled slots in BUFFER; consumers take, producers release.
static FULL_SLOTS: Semaphore = Semaphore::new(0);

fn producer(_args: TaskArgs) -> ! {
    for i in 0..PRODUCER_ITEMS as u8 {
        sched::delay(50);
        EMPTY_SLOTS.take();
        let mut buffer_guard = BUFFER.lock();
        buffer_guard.push_back(i);
        println!("producer: put {}, {} slots used", i, buffer_guard.len());
        drop(buffer_guard);
        FULL_SLOTS.release();
    }
    sched::exit(0);
}

fn consumer(_args: TaskArgs) -> ! {
    for _ in 0..PRODUCER_ITEMS {
        sched::delay(100);
        FULL_SLOTS.take();
        let mut buffer_guard = BUFFER.lock();
        let byte = buffer_guard.pop_front().expect("consumer: buffer empty despite FULL_SLOTS");
        println!("consumer: take {}, {} slots used", byte, buffer_guard.len());
        drop(buffer_guard);
        EMPTY_SLOTS.release();
    }
    sched::exit(0);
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

    task::spawn(producer, &[]);
    task::spawn(consumer, &[]);
    task::spawn(main_task, &[]);
    task::idle::init();

    // Interrupts stay off until the first task's popfq: CURRENT_TASK is still
    // null here, so a timer tick would crash in `current_task`.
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
