use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use linked_list_allocator::LockedHeap;

use crate::mem::phys::framealloc::RaiiPhysFrameRange;
use crate::println;

static HEAP_CONTAINER: spin::Once<RaiiPhysFrameRange> = spin::Once::new();

pub const HEAP_FRAME_SIZE: usize = 100;

#[global_allocator]
static GLOBAL_ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init() {
    let frames_for_heap = super::framealloc::alloc_frames(HEAP_FRAME_SIZE)
        .expect("failed to allocate frames for heap, aborting.");

    HEAP_CONTAINER.call_once(|| frames_for_heap);

    let frames_for_heap = HEAP_CONTAINER.get().unwrap();

    unsafe {
        GLOBAL_ALLOCATOR.lock().init(
            crate::mem::phys_to_virt(frames_for_heap.start.start_address()).as_mut_ptr(),
            frames_for_heap.size() as usize,
        )
    };

    smoke_test();
}

fn smoke_test() {
    let a = Box::new(67);
    let b = Box::new(78);
    assert_eq!(*a, 67);
    assert_eq!(*b, 78);

    let mut some_vec = Vec::new();
    for i in 0..10 {
        some_vec.push(i);
    }
    assert_eq!(some_vec, alloc::vec![0,1,2,3,4,5,6,7,8,9]);

    let mut some_string = String::from("heap alloc");
    some_string.push_str(" worked!");
    assert_eq!(some_string, "heap alloc worked!");

    // Growth past the initial capacity exercises realloc and freeing the old block.
    {
        let mut grown = Vec::new();
        for i in 0..10_000u32 {
            grown.push(i);
        }
        assert_eq!(grown.iter().sum::<u32>(), (0..10_000u32).sum());
    }

    // Many small allocations alive at once exercise free-list splitting.
    {
        let boxes: Vec<Box<usize>> = (0..128).map(Box::new).collect();
        assert!(boxes.iter().enumerate().all(|(i, b)| **b == i));
    }

    // One large block, touching both ends to prove the whole block is mapped.
    {
        let mut big = alloc::vec![0u8; 64 * 1024];
        let last = big.len() - 1;
        big[0] = 0xA5;
        big[last] = 0x5A;
        assert_eq!((big[0], big[last]), (0xA5, 0x5A));
    }

    // Allocate, free, then allocate the same size again: the freed block must be
    // reusable. Reuse at the same address is not guaranteed, so only data is checked.
    {
        drop(Box::new([0xAAu8; 4096]));
        let second = Box::new([0xBBu8; 4096]);
        assert!(second.iter().all(|&b| b == 0xBB));
    }

    // Formatting goes through the heap and core::fmt.
    {
        let formatted = alloc::format!("{}+{}={}", 1, 2, 3);
        assert_eq!(formatted, "1+2=3");
    }

    // An empty Vec must not allocate or panic.
    {
        let empty: Vec<u8> = Vec::new();
        assert!(empty.is_empty());
    }

    println!("heap smoke test passed");
}