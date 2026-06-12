//! Kairo 変換エンジンの C ABI。
//!
//! Swift の macOS IME(や他のホスト)から `kairo-core` を呼ぶための薄い境界。
//! 不透明ハンドル `KairoConverter*` を作って `kairo_convert` に渡し、返ってきた
//! 文字列は呼び出し側が `kairo_string_free` で解放する、という単純な所有権規約。
//!
//! ヘッダは `include/kairo.h`(手書き、この実装と一致させること)。

use std::ffi::{c_char, CStr, CString};
use std::os::raw::c_void;
use std::path::PathBuf;

use kairo_core::Converter;

const REMOTE_BACKEND_ENV: &str = "KAIRO_REMOTE_BACKEND_URL";
const REMOTE_BACKEND_FILE: &str = "remote_backend_url";

/// Converter を生成して不透明ポインタを返す。失敗時は null。
/// 返したポインタは [`kairo_converter_free`] で解放すること。
#[no_mangle]
pub extern "C" fn kairo_converter_new() -> *mut c_void {
    // 標準辞書(~/.config/kairo/user.tsv, ./.kairo.tsv)も読み込む。
    // AI backend が設定されていれば localhost HTTP backend を使い、設定不正時は
    // IME 起動失敗を避けるため通常辞書 backend に戻す。
    let converter = match configured_remote_backend_url() {
        Some(url) => Converter::with_standard_dictionaries_and_remote_backend(&url)
            .unwrap_or_else(|_| Converter::with_standard_dictionaries()),
        None => Converter::with_standard_dictionaries(),
    };
    let converter = Box::new(converter);
    Box::into_raw(converter) as *mut c_void
}

fn configured_remote_backend_url() -> Option<String> {
    match std::env::var(REMOTE_BACKEND_ENV) {
        Ok(url) => non_empty(url),
        Err(_) => read_remote_backend_url_file(),
    }
}

fn read_remote_backend_url_file() -> Option<String> {
    let path = kairo_config_dir()?.join(REMOTE_BACKEND_FILE);
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
}

fn kairo_config_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("kairo"))
}

fn non_empty(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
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
    left_context: *const c_char,
) -> *mut c_char {
    if handle.is_null() || input.is_null() {
        return std::ptr::null_mut();
    }
    let converter = &*(handle as *const Converter);
    let Ok(text) = CStr::from_ptr(input).to_str() else {
        return std::ptr::null_mut();
    };
    let ctx = if left_context.is_null() {
        ""
    } else {
        CStr::from_ptr(left_context).to_str().unwrap_or("")
    };
    let output = converter.convert(text, ctx);
    match CString::new(output) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `input` の変換候補を LF 区切りで返す。返り値は [`kairo_string_free`] で解放すること。
///
/// # Safety
/// `handle` は有効な Converter、`input` は有効な NUL 終端 C 文字列であること。
#[no_mangle]
pub unsafe extern "C" fn kairo_convert_candidates(
    handle: *mut c_void,
    input: *const c_char,
    left_context: *const c_char,
    is_explicit: bool,
    limit: usize,
) -> *mut c_char {
    if handle.is_null() || input.is_null() {
        return std::ptr::null_mut();
    }
    let converter = &*(handle as *const Converter);
    let Ok(text) = CStr::from_ptr(input).to_str() else {
        return std::ptr::null_mut();
    };
    let ctx = if left_context.is_null() {
        ""
    } else {
        CStr::from_ptr(left_context).to_str().unwrap_or("")
    };
    let output = converter.convert_candidates(text, ctx, is_explicit, limit).join("\n");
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
        std::env::set_var(REMOTE_BACKEND_ENV, "http://127.0.0.1:0/convert");
        unsafe {
            let handle = kairo_converter_new();
            assert!(!handle.is_null());

            let input = CString::new("kono kansuu wo naosite").unwrap();
            let ctx = CString::new("").unwrap();
            let out_ptr = kairo_convert(handle, input.as_ptr(), ctx.as_ptr());
            assert!(!out_ptr.is_null());

            let out = CStr::from_ptr(out_ptr).to_str().unwrap().to_owned();
            assert_eq!(out, "この関数を直して");

            let candidates_ptr = kairo_convert_candidates(handle, input.as_ptr(), ctx.as_ptr(), false, 5);
            assert!(!candidates_ptr.is_null());
            let candidates = CStr::from_ptr(candidates_ptr).to_str().unwrap().to_owned();
            assert!(candidates.lines().any(|line| line == "この関数を直して"));

            kairo_string_free(candidates_ptr);
            kairo_string_free(out_ptr);
            kairo_converter_free(handle);
        }
    }

    #[test]
    fn null_inputs_are_safe() {
        unsafe {
            assert!(kairo_convert(std::ptr::null_mut(), std::ptr::null(), std::ptr::null()).is_null());
            kairo_converter_free(std::ptr::null_mut()); // no-op
            kairo_string_free(std::ptr::null_mut()); // no-op
        }
    }

    #[test]
    fn trims_empty_remote_backend_env() {
        assert_eq!(non_empty("  ".to_string()), None);
        assert_eq!(
            non_empty(" http://127.0.0.1:8765/convert ".to_string()),
            Some("http://127.0.0.1:8765/convert".to_string())
        );
    }
}
