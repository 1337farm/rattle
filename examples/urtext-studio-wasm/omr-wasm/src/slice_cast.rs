// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Canonical licensing hub: https://github.com/1337farm/licensing
//
//! Audited, bounds- and alignment-checked slice reinterpretation helpers for `#![no_std]` arenas.

#[inline]
pub fn bytes_as_i8(bytes: &[u8]) -> &[i8] {
    // SAFETY: `i8` has alignment 1 and every bit pattern is valid.
    unsafe { core::slice::from_raw_parts(bytes.as_ptr() as *const i8, bytes.len()) }
}

#[inline]
pub fn bytes_as_i8_mut(bytes: &mut [u8], len: usize) -> Option<&mut [i8]> {
    if len > bytes.len() {
        return None;
    }
    // SAFETY: `i8` has alignment 1, every bit pattern is valid, and `len <= bytes.len()`.
    Some(unsafe { core::slice::from_raw_parts_mut(bytes.as_mut_ptr() as *mut i8, len) })
}

#[inline]
pub fn bytes_as_i32_mut(bytes: &mut [u8], len: usize) -> Option<&mut [i32]> {
    let needed = len.checked_mul(core::mem::size_of::<i32>())?;
    if needed > bytes.len() || (bytes.as_ptr() as usize) % core::mem::align_of::<i32>() != 0 {
        return None;
    }
    // SAFETY: alignment verified for `i32`, every bit pattern is valid, and `needed <= bytes.len()`.
    Some(unsafe { core::slice::from_raw_parts_mut(bytes.as_mut_ptr() as *mut i32, len) })
}

#[inline]
pub fn bytes_as_u64(bytes: &[u8]) -> Option<&[u64]> {
    if bytes.len() % core::mem::size_of::<u64>() != 0
        || (bytes.as_ptr() as usize) % core::mem::align_of::<u64>() != 0
    {
        return None;
    }
    let len = bytes.len() / core::mem::size_of::<u64>();
    // SAFETY: alignment verified for `u64`, length is exact multiple of 8, every bit pattern is valid.
    Some(unsafe { core::slice::from_raw_parts(bytes.as_ptr() as *const u64, len) })
}
