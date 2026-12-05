use x86_64::structures::idt::InterruptDescriptorTable;

pub mod exceptions;

static IDT: spin::LazyLock<InterruptDescriptorTable> = spin::LazyLock::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(exceptions::on_breakpoint);
    unsafe {
        idt.double_fault
            .set_handler_fn(exceptions::on_double_fault)
            .set_stack_index(0)
    };
    idt
});

pub fn init() {
    IDT.load();
}
