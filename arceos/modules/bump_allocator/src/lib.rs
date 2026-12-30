#![no_std]

use allocator::{AllocError, BaseAllocator, ByteAllocator, PageAllocator};

/// Early memory allocator
/// Use it before formal bytes-allocator and pages-allocator can work!
/// This is a double-end memory range:
/// - Alloc bytes forward
/// - Alloc pages backward
///
/// [ bytes-used | avail-area | pages-used ]
/// |            | -->    <-- |            |
/// start       b_pos        p_pos       end
///
/// For bytes area, 'count' records number of allocations.
/// When it goes down to ZERO, free bytes-used area.
/// For pages area, it will never be freed!
///
pub struct EarlyAllocator<const SIZE: usize> {
    start: usize,
    end: usize,
    low: usize,
    high: usize,
    live: usize,
}

impl<const SIZE: usize> EarlyAllocator<SIZE> {
    pub const fn new() -> Self {
        Self {
            start: 0,
            end: 0,
            low: 0,
            high: 0,
            live: 0,
        }
    }
}

impl<const SIZE: usize> BaseAllocator for EarlyAllocator<SIZE> {
    fn init(&mut self, start: usize, size: usize) {
        assert!(SIZE.is_power_of_two());
        self.start = start;
        self.low = start;
        self.end = start.checked_add(size).expect("memory region overflow") & !(SIZE - 1);
        assert!(self.end >= start);
        self.high = self.end;
        self.live = 0;
    }

    fn add_memory(&mut self, start: usize, size: usize) -> allocator::AllocResult {
        let end = start.checked_add(size).ok_or(AllocError::InvalidParam)?;
        if start == self.end && self.high == self.end && size % SIZE == 0 {
            self.end = end;
            self.high = end;
            Ok(())
        } else if end == self.start && self.live == 0 {
            self.start = start;
            self.low = start;
            Ok(())
        } else if start < self.end && end > self.start {
            Err(AllocError::MemoryOverlap)
        } else {
            Err(AllocError::InvalidParam)
        }
    }
}

impl<const SIZE: usize> ByteAllocator for EarlyAllocator<SIZE> {
    fn alloc(
        &mut self,
        layout: core::alloc::Layout,
    ) -> allocator::AllocResult<core::ptr::NonNull<u8>> {
        let mask = layout.align() - 1;
        let start = self.low.checked_add(mask).ok_or(AllocError::NoMemory)? & !mask;
        let next = start
            .checked_add(layout.size())
            .filter(|&n| n <= self.high)
            .ok_or(AllocError::NoMemory)?;
        let ptr = core::ptr::NonNull::new(start as *mut u8).ok_or(AllocError::InvalidParam)?;
        self.low = next;
        self.live += 1;
        Ok(ptr)
    }

    fn dealloc(&mut self, pos: core::ptr::NonNull<u8>, layout: core::alloc::Layout) {
        debug_assert!(
            self.live > 0
                && pos.as_ptr() as usize >= self.start
                && pos.as_ptr() as usize + layout.size() <= self.low
        );
        self.live -= 1;
        if self.live == 0 {
            self.low = self.start;
        }
    }

    fn total_bytes(&self) -> usize {
        self.high - self.start
    }

    fn used_bytes(&self) -> usize {
        self.low - self.start
    }

    fn available_bytes(&self) -> usize {
        self.high - self.low
    }
}

impl<const SIZE: usize> PageAllocator for EarlyAllocator<SIZE> {
    const PAGE_SIZE: usize = SIZE;

    fn alloc_pages(
        &mut self,
        num_pages: usize,
        align_pow2: usize,
    ) -> allocator::AllocResult<usize> {
        if num_pages == 0 || !align_pow2.is_power_of_two() || align_pow2 < SIZE {
            return Err(AllocError::InvalidParam);
        }
        let size = num_pages.checked_mul(SIZE).ok_or(AllocError::NoMemory)?;
        let base = self.high.checked_sub(size).ok_or(AllocError::NoMemory)? & !(align_pow2 - 1);
        if base < self.low {
            return Err(AllocError::NoMemory);
        }
        self.high = base;
        Ok(base)
    }

    fn dealloc_pages(&mut self, pos: usize, num_pages: usize) {
        // Early page allocations are permanent.
        let _ = (pos, num_pages);
    }

    fn total_pages(&self) -> usize {
        (self.end - self.low) / SIZE
    }

    fn used_pages(&self) -> usize {
        (self.end - self.high) / SIZE
    }

    fn available_pages(&self) -> usize {
        (self.high - self.low) / SIZE
    }
}
