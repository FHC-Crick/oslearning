// src/main.rs
#![no_std]
#![no_main]

use log::info;

use crate::{dev::display::vga, multiboot2::MBI_BASE};

mod dev;
mod print;
mod logger;
mod multiboot2;

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn start_rust_kernel(mbi_magic: u32, mbi_base: u64) {
    vga::init();
    logger::init();

    assert_eq!(mbi_magic, multiboot2::MULTIBOOT2_MAGIC, "bad multiboot2 magic!");
    assert_eq!(mbi_base & 0x7, 0, "mbi_base not 8-byte aligned!");

    MBI_BASE.call_once(|| mbi_base as usize);

    info!("OSLearning v0.1");

    let mut boot_args = None;
    let mut loaded_by = None;
    for tag in multiboot2::Mb2TagIterator::new() {
        if boot_args.is_none() {
            boot_args = multiboot2::Mb2CommandLineTag::try_from_tag(&tag);
        }
        if loaded_by.is_none() {
            loaded_by = multiboot2::Mb2BootLoaderNameTag::try_from_tag(&tag);
        }
    }

    info!("Boot args: {}", boot_args.as_ref().map_or("(none)", |t| t.cmd()));
    info!("Loaded by: {}", loaded_by.as_ref().map_or("(unknown)", |t| t.name()));

    main();
}


pub extern "C" fn main() {
    println!("Hello world is back!");
    info!("Some info");
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
