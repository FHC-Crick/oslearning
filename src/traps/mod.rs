use x86_64::structures::idt::InterruptDescriptorTable;

pub mod exceptions;
pub mod interrupts;
pub mod pic;

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub enum IrqNums {
    Keyboard = 33,
}

impl IrqNums {
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }
}

static IDT: spin::LazyLock<InterruptDescriptorTable> = spin::LazyLock::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(exceptions::on_breakpoint);
    unsafe {
        idt.double_fault
            .set_handler_fn(exceptions::on_double_fault)
            .set_stack_index(0)
    };
    idt[IrqNums::Keyboard.as_u8()].set_handler_fn(interrupts::on_keyboard_interrupt);
    idt
});

pub fn init() {
    IDT.load();

    pic::init();
}
