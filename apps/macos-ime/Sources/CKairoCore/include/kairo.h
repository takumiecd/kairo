/*
 * Kairo 変換エンジンの C ABI。
 *
 * このヘッダは crates/kairo-ffi/src/lib.rs の extern "C" 実装と一致させること。
 * 所有権規約:
 *   - kairo_converter_new() が返すハンドルは kairo_converter_free() で解放。
 *   - kairo_convert() が返す文字列は kairo_string_free() で解放。
 */
#ifndef KAIRO_H
#define KAIRO_H

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Converter を生成。失敗時は NULL。kairo_converter_free() で解放する。 */
void *kairo_converter_new(void);

/* ハンドルを解放。NULL は無視。 */
void kairo_converter_free(void *handle);

/*
 * input(UTF-8, NUL 終端)を変換し、新しい NUL 終端文字列を返す。
 * 返り値は kairo_string_free() で解放する。失敗時は NULL。
 */
char *kairo_convert(void *handle, const char *input, const char *left_context);

/*
 * input の変換候補を最大 limit 件、LF 区切り UTF-8 文字列で返す。
 * 返り値は kairo_string_free() で解放する。失敗時は NULL。
 */
char *kairo_convert_candidates(void *handle, const char *input, const char *left_context, bool is_explicit, unsigned long limit);

/* kairo_convert() が返した文字列を解放。NULL は無視。 */
void kairo_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif /* KAIRO_H */
