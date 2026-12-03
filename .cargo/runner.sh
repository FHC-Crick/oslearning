#!/bin/sh
# Run the kernel built by Cargo in QEMU.
#
# Cargo invokes the runner as: .cargo/runner.sh <path-to-kernel> [args...]
# Any extra args after `cargo run --` are forwarded to QEMU, e.g.
#   cargo run -- -display curses
#
# The boot medium is a hybrid ISO template with a 17 MiB FAT partition
# (16 MiB usable for the kernel) appended to it. The template in the repo root
# is never modified: each run copies it into target/, updates that copy with
# mtools, and boots the copy. This works on any Unix with QEMU + mtools
# (including macOS) and does not need grub-mkrescue or xorriso at run time.
set -eu

kernel="$1"
shift

root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
case "$kernel" in
    /*) ;;
    *)
        if [ -f "$kernel" ]; then
            kernel="$(pwd)/$kernel"
        else
            kernel="$root/$kernel"
        fi
        ;;
esac

cd "$root"

command -v mcopy >/dev/null 2>&1 || {
    echo "mcopy not found; install mtools" >&2
    exit 1
}

template="$root/grub-x86_64-bios-fat.iso"
[ -f "$template" ] || {
    echo "missing $template; regenerate it with .cargo/make-bios-template.sh" >&2
    exit 1
}

# Work on a copy under target/ so the template stays clean for git.
image="$(dirname "$kernel")/grub-x86_64-bios-fat.iso"
if [ ! -f "$image" ] || [ "$template" -nt "$image" ]; then
    cp "$template" "$image"
fi

# Find the appended FAT partition through its MBR entry (type 0x01/0x04/0x06/
# 0x0b/0x0c/0x0e) and turn its start LBA into a byte offset for mtools.
offset=
i=0
while [ "$i" -lt 4 ]; do
    entry=$((446 + i * 16))
    type=$(od -An -tu1 -j $((entry + 4)) -N 1 "$image" | tr -d ' ')
    case "$type" in
        1|4|6|11|12|14)
            lba=$(od -An -tu4 -j $((entry + 8)) -N 4 "$image" | tr -d ' ')
            offset=$((lba * 512))
            break
            ;;
    esac
    i=$((i + 1))
done
[ -n "$offset" ] || {
    echo "could not find the FAT partition in $image" >&2
    exit 1
}

mcopy -o -i "$image@@$offset" "$kernel" ::oslearning

# QEMU's default firmware is SeaBIOS (BIOS). GRUB's multiboot2 loader then
# switches the VGA to 80x25 text mode, so writes to 0xB8000 are visible.
# The image is a hybrid ISO, so GRUB can see the appended FAT partition even
# when QEMU exposes it as a CD-ROM.
exec qemu-system-x86_64 -m 512 -serial mon:stdio -vga std -cdrom "$image" "$@"
