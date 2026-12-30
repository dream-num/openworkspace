//! Standalone Desktop helper. Pass the UWIR frame straight through to the viewer without
//! materialising a second copy of the workbook. The ABI is univer_exchange_import.h v1.
use std::{
    io::{self, Read, Write},
    process::ExitCode,
    ptr,
};

#[repr(C)]
struct Imported {
    status: i32,
    payload: *mut u8,
    length: usize,
    error: *mut u8,
    error_length: usize,
}

#[link(name = "univer_exchange_import_ffi", kind = "static")]
unsafe extern "C" {
    fn univer_import_abi_version() -> u32;
    fn univer_import_bytes(
        name: *const u8,
        name_len: usize,
        bytes: *const u8,
        len: usize,
        options: *const u8,
        options_len: usize,
    ) -> Imported;
    fn univer_import_free(value: Imported);
}

fn main() -> ExitCode {
    let name = match std::env::args().nth(1).as_deref() {
        Some("xlsx") => "preview.xlsx",
        Some("docx") => "preview.docx",
        Some("pptx") => "preview.pptx",
        _ => return ExitCode::from(1),
    };
    let mut bytes = Vec::new();
    if io::stdin()
        .take((128 << 20) + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > 128 << 20
    {
        return ExitCode::from(3);
    }
    // An encrypted OOXML package is wrapped in an OLE container.
    if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1])
        && bytes
            .windows(32)
            .any(|s| s == b"E\0n\0c\0r\0y\0p\0t\0e\0d\0P\0a\0c\0k\0a\0g\0e\0")
    {
        return ExitCode::from(8);
    }
    if !bytes.starts_with(b"PK\x03\x04") {
        return ExitCode::from(2);
    }
    // SAFETY: the name and input slices live through the synchronous call. The ABI returns
    // an owned byte span, which is borrowed until the write finishes and freed exactly once.
    unsafe {
        if univer_import_abi_version() != 1 {
            return ExitCode::from(1);
        }
        let result = univer_import_bytes(
            name.as_ptr(),
            name.len(),
            bytes.as_ptr(),
            bytes.len(),
            ptr::null(),
            0,
        );
        let code = match result.status {
            3 | 4 => 3,
            0 if result.length > 256 << 20 => 3,
            0 if !result.payload.is_null() && result.length > 0 => {
                let frame = std::slice::from_raw_parts(result.payload, result.length);
                if io::stdout().lock().write_all(frame).is_ok() {
                    0
                } else {
                    2
                }
            }
            _ => 2,
        };
        univer_import_free(result);
        ExitCode::from(code)
    }
}
