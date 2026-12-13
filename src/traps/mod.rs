use spin::LazyLock;
use x86_64::{
    VirtAddr,
    instructions::tables::load_tss,
    registers::segmentation::{CS, DS, ES, FS, GS, SS, Segment},
    structures::{
        gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector},
        idt::InterruptDescriptorTable,
        tss::TaskStateSegment,
    },
};

pub mod exceptions;
pub mod interrupts;
pub mod pic;

pub const DOUBLE_FAULT_STACK_IDX: usize = 0;
pub const DOUBLE_FAULT_STACK_SIZE: usize = 1024 * 16;

static mut DOUBLE_FAULT_STACK: [u8; DOUBLE_FAULT_STACK_SIZE] = [0; DOUBLE_FAULT_STACK_SIZE];

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub enum IrqNums {
    Timer = 32,
    Keyboard = 33,
}

impl IrqNums {
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }
}

static IDT: LazyLock<InterruptDescriptorTable> = LazyLock::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(exceptions::on_breakpoint);
    idt.page_fault.set_handler_fn(exceptions::on_page_fault);
    unsafe {
        idt.double_fault
            .set_handler_fn(exceptions::on_double_fault)
            .set_stack_index(DOUBLE_FAULT_STACK_IDX as u16)
    };
    idt[IrqNums::Timer.as_u8()].set_handler_fn(interrupts::on_timer_interrupt);
    idt[IrqNums::Keyboard.as_u8()].set_handler_fn(interrupts::on_keyboard_interrupt);
    idt
});

static TSS: LazyLock<TaskStateSegment> = LazyLock::new(|| {
    let mut tss = TaskStateSegment::new();
    tss.interrupt_stack_table[DOUBLE_FAULT_STACK_IDX] = {
        let start = VirtAddr::from_ptr(&raw const DOUBLE_FAULT_STACK);
        start + DOUBLE_FAULT_STACK_SIZE as u64
    };
    tss
});

static GDT: LazyLock<(GlobalDescriptorTable, [SegmentSelector; 3])> = LazyLock::new(|| {
    let mut gdt = GlobalDescriptorTable::new();
    let code_selector = gdt.append(Descriptor::kernel_code_segment());
    let data_selector = gdt.append(Descriptor::kernel_data_segment());
    let tss_selector = gdt.append(Descriptor::tss_segment(&TSS));
    (gdt, [code_selector, data_selector, tss_selector])
});

pub fn init() {
    IDT.load();

    GDT.0.load();
    unsafe {
        let [code_sel, data_sel, tss_sel] = GDT.1;
        CS::set_reg(code_sel);
        DS::set_reg(data_sel);
        ES::set_reg(data_sel);
        FS::set_reg(data_sel);
        GS::set_reg(data_sel);
        SS::set_reg(data_sel);
        load_tss(tss_sel);
    }

    pic::init();
}
