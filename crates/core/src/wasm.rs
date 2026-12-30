use std::cell::RefCell;

use crate::json;

#[derive(Default)]
struct Buffers {
    entry: u32,
    input: Vec<u8>,
    output: Vec<u8>,
    pending: Option<String>,
    requested: bool,
}
thread_local! { static BUFFERS:RefCell<Buffers>=RefCell::new(Buffers::default()); }

/// Synchronous ABI. Every request and release invalidates all earlier pointers.
#[unsafe(no_mangle)]
pub extern "C" fn abi_request(entry: u32, len: u32) -> *mut u8 {
    BUFFERS.with_borrow_mut(|buffers| {
        *buffers = Buffers::default();
        buffers.entry = entry;
        let Some(limit) = json::input_limit(entry) else {
            buffers.pending = Some("Unknown JSON entry".into());
            return std::ptr::null_mut();
        };
        if len == 0 || len as usize > limit {
            buffers.pending = Some(format!("Input exceeds {limit} byte limit or is empty"));
            return std::ptr::null_mut();
        }
        buffers.input.resize(len as usize, 0);
        buffers.requested = true;
        buffers.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn abi_execute(entry: u32, ptr: *const u8, len: u32) -> u32 {
    BUFFERS.with_borrow_mut(|buffers| {
        let result = if let Some(error) = buffers.pending.take() {
            json::error(error)
        } else if !buffers.requested
            || entry != buffers.entry
            || ptr != buffers.input.as_ptr()
            || len as usize != buffers.input.len()
        {
            json::error("Invalid or expired request pointer, length or entry")
        } else {
            json::execute_json(entry, &buffers.input)
        };
        buffers.input = Vec::new();
        buffers.requested = false;
        buffers.output = result;
        buffers.output.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn abi_result() -> *const u8 {
    BUFFERS.with_borrow(|buffers| {
        if buffers.output.is_empty() {
            std::ptr::null()
        } else {
            buffers.output.as_ptr()
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn abi_result_len() -> u32 {
    BUFFERS.with_borrow(|buffers| buffers.output.len() as u32)
}
/// Copy output before release. Allocations are freed; linear memory pages remain reusable.
#[unsafe(no_mangle)]
pub extern "C" fn abi_release() {
    BUFFERS.with_borrow_mut(|buffers| *buffers = Buffers::default());
}
#[unsafe(no_mangle)]
pub extern "C" fn abi_buffer_bytes() -> u32 {
    BUFFERS.with_borrow(|buffers| (buffers.input.capacity() + buffers.output.capacity()) as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn abi_input_limit(entry: u32) -> u32 {
    json::input_limit(entry).unwrap_or(0) as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn abi_output_limit(entry: u32) -> u32 {
    json::output_limit(entry).unwrap_or(0) as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn schedule_request(len: u32) -> *mut u8 {
    abi_request(1, len)
}
#[unsafe(no_mangle)]
pub extern "C" fn schedule_execute() -> u32 {
    let (pointer, len) =
        BUFFERS.with_borrow(|buffers| (buffers.input.as_ptr(), buffers.input.len() as u32));
    abi_execute(1, pointer, len)
}
#[unsafe(no_mangle)]
pub extern "C" fn schedule_result() -> *const u8 {
    abi_result()
}
