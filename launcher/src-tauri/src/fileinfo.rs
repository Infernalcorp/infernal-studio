//! Lectura de la versión de un ejecutable de Windows.
//!
//! Se usa para saber si una app personal está al día sin depender de que su
//! editor exponga un catálogo propio.

#![cfg(target_os = "windows")]

use std::path::Path;

use windows::core::{w, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
};

/// Devuelve `mayor.menor.patch` a partir de los recursos VS_VERSION_INFO.
pub fn file_version(path: &Path) -> Option<String> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(wide.as_ptr()),
            None,
            size,
            data.as_mut_ptr() as *mut core::ffi::c_void,
        )
        .ok()?;

        let mut pointer = std::ptr::null_mut();
        let mut length = 0u32;
        if !VerQueryValueW(
            data.as_ptr() as *const core::ffi::c_void,
            w!("\\"),
            &mut pointer,
            &mut length,
        )
        .as_bool()
        {
            return None;
        }
        let info = &*(pointer as *const VS_FIXEDFILEINFO);
        if info.dwSignature != 0xFEEF_04BD {
            return None;
        }
        let major = info.dwFileVersionMS >> 16;
        let minor = info.dwFileVersionMS & 0xffff;
        let patch = info.dwFileVersionLS >> 16;
        if major == 0 && minor == 0 && patch == 0 {
            return None;
        }
        Some(format!("{major}.{minor}.{patch}"))
    }
}

use std::os::windows::ffi::OsStrExt;
