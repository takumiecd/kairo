#!/usr/bin/env swift
// 入力メソッドのバンドルを実行時に登録する(TISRegisterInputSource)。
// 旧来の registerIM ツールが無い macOS 向け。ベストエフォート。
//
// 使い方: ./register.swift /path/to/Kairo.app

import Carbon
import Foundation

guard CommandLine.arguments.count >= 2 else {
    FileHandle.standardError.write("usage: register.swift <path-to-.app>\n".data(using: .utf8)!)
    exit(2)
}

let url = URL(fileURLWithPath: CommandLine.arguments[1]) as CFURL
let status = TISRegisterInputSource(url)
print("TISRegisterInputSource status = \(status)") // 0 = noErr
exit(status == noErr ? 0 : 1)
