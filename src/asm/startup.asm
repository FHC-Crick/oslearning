.section .multiboot, "a"
.align 8
mb2_header:
    /* (1) */
    .long 0xE85250D6               /* magic */
    .long 0                        /* architecture: i386 */
    .long mb2_header_end - mb2_header
    .long -(0xE85250D6 + 0 + (mb2_header_end - mb2_header))

    /* (2) */
    /* end tag */
    .short 0
    .short 0
    .long 8
mb2_header_end:

/* ------------------------------------------------------------------ */
/* 32-bit entry: build page tables, enable PAE + long mode.           */
/* ------------------------------------------------------------------ */
.section .text, "ax"
.code32
.global _start
_start:
    mov dword ptr [0xb8000], 0x0f5c
    mov dword ptr [0xb8002], 0x0f28
    mov dword ptr [0xb8004], 0x0f5e
    mov dword ptr [0xb8006], 0x0f6f
    mov dword ptr [0xb8008], 0x0f5e
    mov dword ptr [0xb800a], 0x0f29
    mov dword ptr [0xb800c], 0x0f2f
    cli
    cld

    /* Multiboot2 i386 entry state: EAX = boot magic, EBX = MBI address.
     * Save them before the page-table setup clobbers these registers. */
    mov dword ptr [saved_magic], eax
    mov dword ptr [saved_mbi], ebx

    lea esp, [stack_top]
    
    /* [...] */
    
    /* Zero PML4, the PDPT, the 2MiB PD, and the 4KiB PT. */
    lea edi, [pml4]
    xor eax, eax
    mov ecx, 4 * 4096 / 4
    rep stosd

    /* PML4[0] = PDPT for the identity map. */
    lea eax, [pdpt_low]
    or eax, 0x3                    /* present | writable */
    mov dword ptr [pml4], eax

    /* Low PDPT: 0..1GiB goes through the 2MiB PD below, and 1..4GiB
     * stays as 1GiB pages. */
    lea eax, [pd_low]
    or eax, 0x3
    mov dword ptr [pdpt_low], eax

    mov ecx, 1
.Lmap_low_1g:
    mov eax, ecx
    shl eax, 30
    or eax, 0x83                   /* present | writable | page size */
    mov dword ptr [pdpt_low + ecx * 8], eax
    inc ecx
    cmp ecx, 4
    jb .Lmap_low_1g

    /* The first 2MiB uses 4KiB pages so the page under the stack can be
     * left unmapped. */
    lea eax, [pt_low]
    or eax, 0x3
    mov dword ptr [pd_low], eax

    xor ecx, ecx
.Lmap_4k:
    mov eax, ecx
    shl eax, 12
    or eax, 0x3
    mov dword ptr [pt_low + ecx * 8], eax
    inc ecx
    cmp ecx, 512
    jb .Lmap_4k

    /* Clear the PTE of the guard page just below the stack. */
    lea eax, [stack_guard]
    shr eax, 12
    mov dword ptr [pt_low + eax * 8], 0

    /* PD_low[1..511]: 2MiB pages for the rest of the first 1GiB. */
    mov ecx, 1
.Lmap_2m:
    mov eax, ecx
    shl eax, 21
    or eax, 0x83
    mov dword ptr [pd_low + ecx * 8], eax
    inc ecx
    cmp ecx, 512
    jb .Lmap_2m
    
    lgdt [gdt_ptr]
    
    mov eax, cr4
    or eax, 0x620
    mov cr4, eax

    /* EFER.LME enables long mode; CR0.PG below activates it. */
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr

    /* Point CR3 at the PML4 built above. */
    lea eax, [pml4]
    mov cr3, eax

    /* CR0: clear EM/TS, set MP/NE/WP, then set PG to leave compatibility
     * mode.  PE is already set by the Multiboot2 entry state. */
    mov eax, cr0
    and eax, 0xFFFFFFF3            /* clear EM and TS */
    or eax, 0x80010023             /* PG | WP | NE | MP | PE */
    mov cr0, eax

    /* Far jump into the 64-bit code segment: EA offset32 selector16. */
    .byte 0xEA
    .long long_mode_entry
    .word 0x08

/* ------------------------------------------------------------------ */
/* 64-bit entry                                                       */
/* ------------------------------------------------------------------ */
.code64
long_mode_entry:
    /* Reload the data segment registers from the new GDT. */
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax

    /* Build the TSS descriptor in GDT[3] and load the task register so the
     * double-fault gate can switch to its dedicated IST stack. */
    call tss_init

    /* Print "\(^o^)/" at the start of the second line: the VGA text
     * buffer has 80 columns of 2 bytes each, so line 2 is 160 bytes
     * past 0xB8000.  Each cell is a character byte followed by an
     * attribute byte; 0x0F is white foreground on black background. */
    mov rax, 0x0F6F0F5E0F280F5C    /* '\', '(', '^', 'o' */
    mov qword ptr [0xb80a0], rax
    mov rax, 0x0F200F2F0F290F5E    /* '^', ')', '/', ' ' */
    mov qword ptr [0xb80a8], rax

    call serial_init
    lea rsi, [rip + some_msg]
    call serial_puts

    /* Announce the Rust entry, then call it. */
    lea rsi, [rip + enter_rust_msg]
    call serial_puts

    /* void start_rust_kernel(usize magic, usize mbi_base) */
    mov edi, [saved_magic]
    mov rsi, [saved_mbi]
    call start_rust_kernel

    /* Reaching this point means Rust returned normally. */
    lea rsi, [rip + return_from_rust_msg]
    call serial_puts

halt:
    jmp halt
    
.equ COM1_BASE, 0x3f8
/* 64-bit TSS size: 0x68 bytes, so the descriptor limit is 0x67. */
.equ TSS_SIZE, 104
/* Initialize COM1: 115200 baud, 8 data bits, no parity, 1 stop bit. */
serial_init:
    mov dx, COM1_BASE + 1          /* IER */
    xor al, al
    out dx, al                     /* disable all UART interrupts */

    mov dx, COM1_BASE + 3          /* LCR */
    mov al, 0x80
    out dx, al                     /* DLAB = 1 (access divisor latches) */

    mov dx, COM1_BASE              /* DLL */
    mov al, 1
    out dx, al                     /* divisor = 1 -> 115200 baud */

    mov dx, COM1_BASE + 1          /* DLM */
    xor al, al
    out dx, al

    mov dx, COM1_BASE + 3          /* LCR */
    mov al, 0x03
    out dx, al                     /* 8N1, DLAB = 0 */

    mov dx, COM1_BASE + 2          /* FCR */
    mov al, 0xC7
    out dx, al                     /* enable + clear FIFOs, 14-byte trigger */

    mov dx, COM1_BASE + 4          /* MCR */
    mov al, 0x0B
    out dx, al                     /* DTR | RTS | OUT2 */
    ret

    
/* Write the character in AL. */
serial_putc:
    mov ah, al
.Lwait_thr:
    mov dx, COM1_BASE + 5          /* LSR */
    in al, dx
    test al, 0x20                  /* THR empty? */
    jz .Lwait_thr

    mov dx, COM1_BASE              /* THR */
    mov al, ah
    out dx, al
    ret

/* Write the NUL-terminated string at RSI. */
serial_puts:
    push rbx
    mov rbx, rsi
.Lnext:
    mov al, [rbx]
    test al, al
    jz .Ldone
    call serial_putc
    inc rbx
    jmp .Lnext
.Ldone:
    pop rbx
    ret


/* Build the 64-bit TSS descriptor in GDT[3] and load TR = 0x18.
 *
 * The TSS itself lives in .bss; only IST1 is used.  The double-fault gate
 * is configured with IST index 0 in Rust, which maps to IST1 in hardware,
 * so a double fault switches RSP to double_fault_stack_top. */
tss_init:
    /* Zero the TSS. */
    cld
    lea rdi, [rip + tss]
    xor eax, eax
    mov ecx, TSS_SIZE / 8
    rep stosq

    /* IST1 = top of the double-fault stack. */
    lea rax, [rip + double_fault_stack_top]
    mov qword ptr [rip + tss + 0x24], rax

    /* No I/O permission bitmap: iomap_base points just past the TSS. */
    mov word ptr [rip + tss + 0x66], TSS_SIZE

    /* 64-bit available-TSS descriptor: base = &tss, limit = size - 1.
     * Low quadword: limit[15:0] | base[15:0] << 16 | base[23:16] << 32 |
     *               type << 40 | base[31:24] << 56. */
    lea rbx, [rip + tss]

    mov rax, rbx
    shl rax, 16
    and eax, 0xFFFF0000
    or rax, (TSS_SIZE - 1)

    mov rcx, rbx
    shr rcx, 16
    and ecx, 0xFF
    shl rcx, 32
    or rax, rcx

    mov rcx, 0x89                   /* present | 64-bit available TSS */
    shl rcx, 40
    or rax, rcx

    mov rcx, rbx
    shr rcx, 24
    and ecx, 0xFF
    shl rcx, 56
    or rax, rcx

    mov qword ptr [rip + gdt + 0x18], rax

    /* High quadword: base[63:32]. */
    mov rcx, rbx
    shr rcx, 32
    mov qword ptr [rip + gdt + 0x20], rcx

    /* Load the task register with GDT index 3 (selector 0x18, RPL 0). */
    mov ax, 0x18
    ltr ax
    ret


/* ------------------------------------------------------------------ */
/* Data                                                               */
/* ------------------------------------------------------------------ */
.section .rodata
some_msg:
    .asciz "Hello world from serial!\r\n"

enter_rust_msg:
    .asciz "Entering `start_rust_kernel()` ...\r\n"

return_from_rust_msg:
    .asciz "Entering Rust and return successfully, halting.\r\n"

/* The GDT is writable: tss_init fills GDT[3] in at boot. */
.section .data
.align 8
gdt:
    .quad 0
    .quad 0x00AF9A000000FFFF       /* 64-bit code, DPL0 */
    .quad 0x00CF92000000FFFF       /* flat data, DPL0 */
    .quad 0                        /* TSS descriptor, patched by tss_init */
    .quad 0
gdt_end:
gdt_ptr:
    .word gdt_end - gdt - 1
    .long gdt
    
    
/* ------------------------------------------------------------------ */
/* Zero-initialized data                                              */
/* ------------------------------------------------------------------ */

/* The four page-table pages are contiguous so the 32-bit entry can
 * clear them with one rep stosd.  saved_* follows that block. */
.section .bss, "aw", @nobits
.align 4096
pml4:
    .skip 4096
pdpt_low:
    .skip 4096
pd_low:
    .skip 4096
pt_low:
    .skip 4096

.align 8
saved_magic:
    .skip 4
saved_mbi:
    .skip 4

/* 64-bit task state segment.  tss_init zeroes it and fills in IST1 and
 * iomap_base; the size (0x68) must match the descriptor limit in GDT[3]. */
.align 16
tss:
    .skip TSS_SIZE
tss_end:

.section .stack, "aw", @nobits
.align 16
stack_bottom:
    /* Increase kernel stack size to prevent stack overflow
     * during IDT initialization. */
    .skip 1024 * 64
stack_top:

.align 16
double_fault_stack_bottom:
    /* Make an independent stack for `on_double_fault`. */
    .skip 1024 * 16
double_fault_stack_top:

.section .note.GNU-stack, "", @progbits
