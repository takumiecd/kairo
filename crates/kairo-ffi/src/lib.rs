//! Kairo 変換エンジンの C ABI。
//!
//! Swift の macOS IME(や他のホスト)から `kairo-core` を呼ぶための薄い境界。
//! 不透明ハンドル `KairoConverter*` を作って `kairo_convert` に渡し、返ってきた
//! 文字列は呼び出し側が `kairo_string_free` で解放する、という単純な所有権規約。
//!
//! ヘッダは `include/kairo.h`(手書き、この実装と一致させること)。

use std::ffi::{c_char, CStr, CString};
use std::os::raw::c_void;

use kairo_core::Converter;

/// Converter を生成して不透明ポインタを返す。失敗時は null。
/// 返したポインタは [`kairo_converter_free`] で解放すること。
#[no_mangle]
pub extern "C" fn kairo_converter_new() -> *mut c_void {
    // 標準辞書(~/.config/kairo/user.tsv, ./.kairo.tsv)も読み込む。
    let converter = Box::new(Converter::with_standard_dictionaries());
    Box::into_raw(converter) as *mut c_void
}

/// [`kairo_converter_new`] が返したハンドルを解放する。null は無視。
///
/// # Safety
/// `handle` は `kairo_converter_new` 由来で、二重解放しないこと。
#[no_mangle]
pub unsafe extern "C" fn kairo_converter_free(handle: *mut c_void) {
    if handle.is_null() {
        return;
    }
    drop(Box::from_raw(handle as *mut Converter));
}

/// `input`(UTF-8, NUL 終端)を変換し、新しい NUL 終端文字列を返す。
/// 返り値は [`kairo_string_free`] で解放すること。失敗時は null。
///
/// # Safety
/// `handle` は有効な Converter、`input` は有効な NUL 終端 C 文字列であること。
#[no_mangle]
pub unsafe extern "C" fn kairo_convert(
    handle: *mut c_void,
    input: *const c_char,
) -> *mut c_char {
    if handle.is_null() || input.is_null() {
        return std::ptr::null_mut();
    }
    let converter = &*(handle as *const Converter);
    let Ok(text) = CStr::from_ptr(input).to_str() else {
        return std::ptr::null_mut();
    };
    let output = converter.convert(text);
    match CString::new(output) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// [`kairo_convert`] が返した文字列を解放する。null は無視。
///
/// # Safety
/// `s` は `kairo_convert` 由来で、二重解放しないこと。
#[no_mangle]
pub unsafe extern "C" fn kairo_string_free(s: *mut c_char) {
    if s.is_null() {
        return;
    }
    drop(CString::from_raw(s));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_through_ffi() {
        unsafe {
            let handle = kairo_converter_new();
            assert!(!handle.is_null());

            let input = CString::new("kono kansuu wo naosite").unwrap();
            let out_ptr = kairo_convert(handle, input.as_ptr());
            assert!(!out_ptr.is_null());

            let out = CStr::from_ptr(out_ptr).to_str().unwrap().to_owned();
            assert_eq!(out, "この関数を直して");

            kairo_string_free(out_ptr);
            kairo_converter_free(handle);
        }
    }

    #[test]
    fn null_inputs_are_safe() {
        unsafe {
            assert!(kairo_convert(std::ptr::null_mut(), std::ptr::null()).is_null());
            kairo_converter_free(std::ptr::null_mut()); // no-op
            kairo_string_free(std::ptr::null_mut()); // no-op
        }
    }
}
