use x86_64::structures::idt::InterruptDescriptorTable;

pub mod exceptions;

static IDT: spin::LazyLock<InterruptDescriptorTable> = spin::LazyLock::new(
    || {
        let mut idt = InterruptDescriptorTable::new();
        idt.breakpoint.set_handler_fn(exceptions::on_breakpoint);
        idt
    }
);


pub fn init() {
    IDT.load();
}