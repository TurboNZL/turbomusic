//! The core as WebAssembly, for `apps/web/src/core`. Text in, text out: the page writes the question into memory it asked for with `take`, and reads the
//! answer from where `ask` says. No generated glue, so nothing has to be installed to build the web app.
use std::alloc::{alloc, dealloc, Layout};

#[no_mangle]
pub extern "C" fn take(len: usize) -> *mut u8 { unsafe { alloc(Layout::from_size_align_unchecked(len.max(1), 1)) } }
/// # Safety
/// `ptr` and `len` are from `take`, or from an answer of `ask`.
#[no_mangle]
pub unsafe extern "C" fn give(ptr: *mut u8, len: usize) { dealloc(ptr, Layout::from_size_align_unchecked(len.max(1), 1)) }
/// The question is `op`, a newline, then JSON. The answer's place is in the upper 32 bits, its length in the lower.
/// # Safety
/// `ptr` and `len` are a question the page wrote into memory from `take`.
#[no_mangle]
pub unsafe extern "C" fn ask(ptr: *const u8, len: usize) -> u64 {
    let q = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    let (op, input) = q.split_once('\n').unwrap_or((q, "null"));
    let answer = turbomusic_core::call_text(op, input).into_bytes().into_boxed_slice();
    let (at, n) = (answer.as_ptr() as u64, answer.len() as u64);
    std::mem::forget(answer);
    at << 32 | n
}
