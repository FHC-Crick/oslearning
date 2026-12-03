OUTPUT_FORMAT(elf64-x86-64)
ENTRY(_start)

SECTIONS
{
    /* Conventional load address for multiboot kernels. */
    . = 1M;

    .boot : ALIGN(8)
    {
        KEEP(*(.multiboot))
    }

    .text : ALIGN(16)
    {
        *(.text .text.*)
    }

    .rodata : ALIGN(16)
    {
        *(.rodata .rodata.*)
        *(.data.rel.ro .data.rel.ro.*)
    }

    .data : ALIGN(16)
    {
        *(.data .data.*)
        *(.got .got.*)
    }

    .bss : ALIGN(4096)
    {
        /* Guard page below the kernel stack: the trampoline leaves this
         * page unmapped so a stack overflow faults instead of silently
         * corrupting the data that follows. */
        stack_guard = .;
        . += 4096;
        /* Stack next; it grows down towards the guard page. */
        *(.stack)
        *(COMMON)
        *(.bss .bss.*)
    }

    /DISCARD/ :
    {
        *(.eh_frame)
        *(.comment)
        *(.note*)
    }
}
