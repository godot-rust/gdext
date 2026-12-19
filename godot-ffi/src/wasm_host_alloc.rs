/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

//! Global allocator for `wasm32-unknown-unknown` GDExtension side modules.
//!
//! Rust's default `dlmalloc` on `wasm32-unknown-unknown` expects `__heap_base` / `__heap_end` and assumes
//! exclusive ownership of linear memory, which is incompatible with Emscripten dynamic linking (`--shared`).
//! Godot's Web `dlink` main module owns the shared linear memory and exports `malloc`, `calloc`, `realloc`,
//! `free`, and `posix_memalign` in the `env` import namespace.

use std::alloc::{GlobalAlloc, Layout};
use std::ptr;

// Minimum guaranteed alignment of Emscripten's `malloc`/`calloc`/`realloc` on wasm32.
const HOST_MALLOC_MIN_ALIGN: usize = 8;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn calloc(nmemb: usize, size: usize) -> *mut u8;
    fn realloc(ptr: *mut u8, size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
    fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32;
}

/// Allocator delegating to the Godot Web host's exported C allocator (`malloc`/`free`/`posix_memalign`).
pub struct WasmHostAllocator;

// SAFETY: All allocations delegate to the host Emscripten runtime's allocator, honoring alignment and zero-size contracts.
unsafe impl GlobalAlloc for WasmHostAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == 0 {
            return layout.align() as *mut u8;
        }

        if layout.align() <= HOST_MALLOC_MIN_ALIGN {
            // SAFETY: Host Emscripten `MAIN_MODULE` exports `malloc`.
            unsafe { malloc(layout.size()) }
        } else {
            let mut out = ptr::null_mut();
            let align = layout.align().max(std::mem::size_of::<*mut u8>());
            // SAFETY: `align` is a power of two >= pointer size, `out` is a valid aligned pointer.
            let rc = unsafe { posix_memalign(&mut out, align, layout.size()) };
            if rc == 0 { out } else { ptr::null_mut() }
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.size() == 0 {
            return layout.align() as *mut u8;
        }

        if layout.align() <= HOST_MALLOC_MIN_ALIGN {
            // SAFETY: Host Emscripten `MAIN_MODULE` exports `calloc`.
            unsafe { calloc(1, layout.size()) }
        } else {
            // SAFETY: Delegates to `self.alloc` and zeroes the returned buffer when non-null.
            let ptr = unsafe { self.alloc(layout) };
            if !ptr.is_null() {
                unsafe { ptr::write_bytes(ptr, 0, layout.size()) };
            }
            ptr
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if layout.size() == 0 {
            return;
        }

        // SAFETY: `ptr` was returned by `malloc`/`calloc`/`realloc`/`posix_memalign` from this allocator.
        unsafe { free(ptr) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.size() == 0 {
            let Ok(new_layout) = Layout::from_size_align(new_size, layout.align()) else {
                return ptr::null_mut();
            };
            // SAFETY: Previous allocation was zero-sized (dangling pointer), allocate fresh storage.
            return unsafe { self.alloc(new_layout) };
        }

        if new_size == 0 {
            // SAFETY: Free previous non-zero allocation and return aligned dangling pointer.
            unsafe { self.dealloc(ptr, layout) };
            return layout.align() as *mut u8;
        }

        if layout.align() <= HOST_MALLOC_MIN_ALIGN {
            // SAFETY: Host Emscripten `MAIN_MODULE` exports `realloc`, and `layout.align() <= HOST_MALLOC_MIN_ALIGN`.
            unsafe { realloc(ptr, new_size) }
        } else {
            let Ok(new_layout) = Layout::from_size_align(new_size, layout.align()) else {
                return ptr::null_mut();
            };
            // SAFETY: Fallback alloc + copy + dealloc preserving strict over-alignment.
            let new_ptr = unsafe { self.alloc(new_layout) };
            if !new_ptr.is_null() {
                unsafe {
                    ptr::copy_nonoverlapping(ptr, new_ptr, layout.size().min(new_size));
                    self.dealloc(ptr, layout);
                }
            }
            new_ptr
        }
    }
}
