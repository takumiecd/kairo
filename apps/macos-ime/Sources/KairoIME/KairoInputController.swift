import Cocoa
import InputMethodKit
import KairoConverter

/// Kairo の入力コントローラ。
///
/// 状態機械:  Idle → Composing → Converted → Committed
///   - Idle:      入力なし
///   - Composing: ローマ字入力中(marked text として下線表示)
///   - Converted: 自動/手動変換結果を marked text 表示
///   - Committed: Enter で確定し、対象アプリへ挿入
///
/// キー仕様(spec 20章):
///   文字         Composing に追加 / Converted 中は raw に戻して継続
///   Space        Composing に追加(raw の一部として扱う)
///   Up/Down      入力中は候補選択 / 未入力時はアプリに委ねる
///   Left/Right   アプリに委ねる(通常のカーソル移動)
///   Enter        確定(Converted は日本語を、Composing は raw を確定)
///   Esc          Converted → raw へ戻す / Composing → キャンセル
///   Backspace    末尾削除(Converted は raw へ戻してから削除)
@objc(KairoInputController)
final class KairoInputController: IMKInputController {
    private let converter = Converter()
    private let feedback = FeedbackRecorder()
    private let conversionQueue = DispatchQueue(label: "com.kairo.ime.conversion", qos: .userInitiated)
    private var candidateWindow: IMKCandidates?
    private var correctionPanel: CorrectionInputPanel?

    /// 入力中のローマ字(Composing の生バッファ)。
    private var raw = ""
    /// 変換後の日本語。nil なら未変換(Composing)、非nil なら Converted。
    private var converted: String?
    private var candidates: [String] = []
    private var selectedCandidateIndex = 0
    private var areCandidatesExplicit = false
    private var pendingConversion: DispatchWorkItem?
    private var conversionGeneration = 0
    private var committingGeneration: Int?
    private var lastCommitRaw: String?
    private var lastCommitLength: Int?

    private enum AutoConversion {
        static let delay: TimeInterval = 0.25
        static let candidateLimit = 5
    }

    private enum KeyCode {
        static let space = 49
        static let `return` = 36
        static let keypadEnter = 76
        static let escape = 53
        static let delete = 51 // Backspace
        static let upArrow = 126
        static let downArrow = 125
        static let leftArrow = 123
        static let rightArrow = 124
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        if candidateWindow == nil {
            candidateWindow = IMKCandidates(server: server(), panelType: kIMKSingleColumnScrollingCandidatePanel)
        }
    }

    override func candidates(_ sender: Any!) -> [Any]! {
        return candidates
    }

    override func candidateSelectionChanged(_ candidateString: NSAttributedString!) {
        guard let str = candidateString?.string, let index = candidates.firstIndex(of: str) else { return }
        selectedCandidateIndex = index
        converted = str
        if let client = self.client() as? IMKTextInput {
            setMarked(str, client: client)
        }
    }

    override func candidateSelected(_ candidateString: NSAttributedString!) {
        guard let str = candidateString?.string else { return }
        if str == "✏️ 自分で入力する..." {
            if let client = self.client() as? IMKTextInput {
                showCustomInputDialog(client: client)
            }
            return
        }
        guard let index = candidates.firstIndex(of: str) else { return }
        selectedCandidateIndex = index
        converted = str
        if let client = self.client() as? IMKTextInput {
            commit(str, originalRaw: raw, source: "candidate_window", client: client)
        }
    }

    // MARK: - 入力ハンドリング

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown else { return false }
        guard let client = sender as? IMKTextInput else { return false }

        let flags = event.modifierFlags
        let hasCommand = flags.contains(.command)
        let hasControl = flags.contains(.control)

        // command / control 併用のショートカットは、未入力時はアプリに委ねる。
        if (hasCommand || hasControl) && raw.isEmpty {
            return false
        }

        switch Int(event.keyCode) {
        case KeyCode.space:
            return handleSpace(client: client)
        case KeyCode.upArrow, KeyCode.downArrow:
            if let cw = candidateWindow, cw.isVisible() {
                cw.interpretKeyEvents([event])
                return true
            }
            let direction = event.keyCode == KeyCode.downArrow ? 1 : -1
            return handleCandidateSelection(direction: direction, client: client)
        case KeyCode.leftArrow, KeyCode.rightArrow:
            return handleHorizontalArrow()
        case KeyCode.return, KeyCode.keypadEnter:
            if flags.contains(.shift) {
                return handleReconversion(client: client)
            }
            return handleReturn(client: client)
        case KeyCode.escape:
            return handleEscape(client: client)
        case KeyCode.delete:
            return handleBackspace(client: client)
        default:
            return handleCharacter(event, client: client)
        }
    }

    private func handleSpace(client: IMKTextInput) -> Bool {
        if raw.isEmpty && converted == nil { return false } // 通常のスペース
        converted = nil
        clearCandidates()
        raw += " "
        setMarked(raw, client: client)
        scheduleAutoConversion(client: client)
        return true
    }

    private func handleHorizontalArrow() -> Bool {
        // Keep arrow keys out of the raw buffer and let the host app perform
        // normal cursor movement.
        false
    }

    private func handleCandidateSelection(direction: Int, client: IMKTextInput) -> Bool {
        guard !raw.isEmpty else { return false }

        triggerExplicitConversion(client: client, initialSelectionOffset: direction)
        return true
    }

    private func triggerExplicitConversion(client: IMKTextInput, initialSelectionOffset: Int = 0) {
        cancelPendingConversion()
        let request = raw
        let clientObject = client as AnyObject
        let context = getLeftContext(client: client)
        conversionQueue.async { [weak self, clientObject] in
            guard let self else { return }
            let results = self.converter.candidates(request, leftContext: context, isExplicit: true, limit: AutoConversion.candidateLimit)
            DispatchQueue.main.async { [weak self, clientObject] in
                guard let self, let client = clientObject as? IMKTextInput else { return }
                guard self.raw == request else { return }
                self.setCandidates(results, showWindow: true, isExplicit: true)
                
                if initialSelectionOffset != 0 && self.candidates.count > 1 {
                    self.selectedCandidateIndex = self.wrappedCandidateIndex(initialSelectionOffset)
                    self.converted = self.candidates[self.selectedCandidateIndex]
                    if let c = self.candidateWindow {
                        let id = c.candidateIdentifier(atLineNumber: self.selectedCandidateIndex)
                        _ = c.selectCandidate(withIdentifier: id)
                    }
                }
                
                if let selected = self.converted {
                    self.setMarked(selected, client: client)
                }
                if let c = self.candidateWindow {
                    let id = c.candidateIdentifier(atLineNumber: self.selectedCandidateIndex)
                    _ = c.selectCandidate(withIdentifier: id)
                }
            }
        }
    }

    private func handleReturn(client: IMKTextInput) -> Bool {
        if let converted {
            if converted == "✏️ 自分で入力する..." {
                showCustomInputDialog(client: client)
                return true
            }
            let source = areCandidatesExplicit ? "candidate_window" : "enter_displayed"
            commit(converted, originalRaw: raw, source: source, client: client)
            return true
        }
        if !raw.isEmpty {
            commitCurrentRawAfterConversion(client: client)
            return true
        }
        return false
    }

    private func handleReconversion(client: IMKTextInput) -> Bool {
        guard raw.isEmpty, let lastRaw = lastCommitRaw, let lastLen = lastCommitLength, lastLen > 0 else {
            return false
        }
        
        let selection = client.selectedRange()
        if selection.location != NSNotFound && selection.location >= lastLen {
            let deleteRange = NSRange(location: selection.location - lastLen, length: lastLen)
            
            raw = lastRaw
            let attributed = NSAttributedString(
                string: lastRaw,
                attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
            )
            client.setMarkedText(
                attributed,
                selectionRange: NSRange(location: lastRaw.utf16.count, length: 0),
                replacementRange: deleteRange
            )
            
            triggerExplicitConversion(client: client)
            return true
        }
        return false
    }

    private func handleEscape(client: IMKTextInput) -> Bool {
        if converted != nil {
            converted = nil // 変換前(raw)へ戻す
            clearCandidates()
            setMarked(raw, client: client)
            scheduleAutoConversion(client: client)
            return true
        }
        if !raw.isEmpty {
            reset(client: client) // Composing をキャンセル
            return true
        }
        return false
    }

    private func handleBackspace(client: IMKTextInput) -> Bool {
        if converted != nil {
            converted = nil // まず raw へ戻し、
            clearCandidates()
        }
        guard !raw.isEmpty else { return false }
        raw.removeLast()
        if raw.isEmpty {
            reset(client: client)
        } else {
            setMarked(raw, client: client)
            scheduleAutoConversion(client: client)
        }
        return true
    }

    private func handleCharacter(_ event: NSEvent, client: IMKTextInput) -> Bool {
        guard let chars = event.characters, isInsertable(chars) else { return false }
        converted = nil
        clearCandidates()
        raw += chars
        setMarked(raw, client: client)
        scheduleAutoConversion(client: client)
        return true
    }

    private func isInsertable(_ chars: String) -> Bool {
        guard chars.unicodeScalars.count == 1 else { return false }
        guard let scalar = chars.unicodeScalars.first else { return false }
        // 制御文字・削除文字は受けない(印字可能な文字のみ)。
        return !CharacterSet.controlCharacters.contains(scalar)
            && !isPrivateUse(scalar)
    }

    private func isPrivateUse(_ scalar: Unicode.Scalar) -> Bool {
        (0xE000...0xF8FF).contains(Int(scalar.value))
            || (0xF0000...0xFFFFD).contains(Int(scalar.value))
            || (0x100000...0x10FFFD).contains(Int(scalar.value))
    }

    // MARK: - クライアント連携

    private func setMarked(_ text: String, client: IMKTextInput) {
        let attributed = NSAttributedString(
            string: text,
            attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
        )
        client.setMarkedText(
            attributed,
            selectionRange: NSRange(location: text.utf16.count, length: 0),
            replacementRange: NSRange(location: NSNotFound, length: 0)
        )
    }

    private func commit(_ text: String, client: IMKTextInput) {
        commit(text, originalRaw: nil, source: "direct", client: client)
    }

    private func commit(
        _ text: String,
        originalRaw: String?,
        source: String,
        client: IMKTextInput
    ) {
        cancelPendingConversion()
        if let originalRaw, shouldRecordFeedback(raw: originalRaw, output: text, source: source) {
            let context = getLeftContext(client: client)
            feedback.record(
                raw: originalRaw,
                output: text,
                source: source,
                context: context,
                rank: selectedCandidateIndex
            )
        }
        client.insertText(text, replacementRange: NSRange(location: NSNotFound, length: 0))
        lastCommitRaw = originalRaw ?? raw
        lastCommitLength = text.utf16.count
        
        raw = ""
        converted = nil
        clearCandidates()
        committingGeneration = nil
    }

    private func shouldRecordFeedback(raw: String, output: String, source: String) -> Bool {
        let raw = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let output = output.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty, !output.isEmpty, raw != output else { return false }

        switch source {
        case "candidate_window", "manual_input", "enter_displayed", "enter_immediate":
            return true
        default:
            return false
        }
    }

    private func reset(client: IMKTextInput) {
        cancelPendingConversion()
        raw = ""
        converted = nil
        clearCandidates()
        committingGeneration = nil
        client.setMarkedText(
            NSAttributedString(string: ""),
            selectionRange: NSRange(location: 0, length: 0),
            replacementRange: NSRange(location: NSNotFound, length: 0)
        )
    }

    private func scheduleAutoConversion(client: IMKTextInput) {
        cancelPendingConversion()
        guard !raw.isEmpty else { return }

        conversionGeneration += 1
        let generation = conversionGeneration
        let request = raw
        let clientObject = client as AnyObject
        let context = getLeftContext(client: client)
        let work = DispatchWorkItem { [weak self, clientObject] in
            guard let self else { return }
            let results = self.converter.candidates(request, leftContext: context, isExplicit: false, limit: AutoConversion.candidateLimit)
            DispatchQueue.main.async { [weak self, clientObject] in
                guard let self, let client = clientObject as? IMKTextInput else { return }
                guard self.conversionGeneration == generation, self.raw == request else { return }
                self.setCandidates(results)
                if let selected = self.converted {
                    self.setMarked(selected, client: client)
                }
            }
        }

        pendingConversion = work
        conversionQueue.asyncAfter(deadline: .now() + AutoConversion.delay, execute: work)
    }

    private func cancelPendingConversion() {
        pendingConversion?.cancel()
        pendingConversion = nil
        conversionGeneration += 1
    }

    private func setCandidates(_ newCandidates: [String], showWindow: Bool = false, isExplicit: Bool = false) {
        var finalCandidates = Array(newCandidates.filter { !$0.isEmpty }.prefix(10))
        if isExplicit {
            finalCandidates.append("✏️ 自分で入力する...")
        }
        candidates = finalCandidates
        selectedCandidateIndex = 0
        converted = candidates.first
        areCandidatesExplicit = isExplicit
        if showWindow {
            candidateWindow?.update()
            candidateWindow?.show()
        }
    }

    private func clearCandidates() {
        candidates.removeAll()
        selectedCandidateIndex = 0
        areCandidatesExplicit = false
        candidateWindow?.hide()
    }

    private func wrappedCandidateIndex(_ index: Int) -> Int {
        guard !candidates.isEmpty else { return 0 }
        return (index % candidates.count + candidates.count) % candidates.count
    }

    private func commitCurrentRawAfterConversion(client: IMKTextInput) {
        cancelPendingConversion()
        conversionGeneration += 1
        let generation = conversionGeneration
        committingGeneration = generation
        let request = raw
        let clientObject = client as AnyObject
        let context = getLeftContext(client: client)

        conversionQueue.async { [weak self, clientObject] in
            guard let self else { return }
            let results = self.converter.candidates(request, leftContext: context, isExplicit: false, limit: AutoConversion.candidateLimit)
            DispatchQueue.main.async { [weak self, clientObject] in
                guard let self, let client = clientObject as? IMKTextInput else { return }
                guard self.committingGeneration == generation, self.raw == request else { return }
                self.setCandidates(results)
                let output = self.converted ?? request
                self.commit(output, originalRaw: request, source: "enter_immediate", client: client)
            }
        }
    }

    /// フォーカス喪失などで未確定の入力があれば確定する。
    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        if let converted {
            commit(converted, originalRaw: raw, source: "commit_composition_displayed", client: client)
        } else if !raw.isEmpty {
            commit(raw, client: client)
        }
    }

    private func getLeftContext(client: IMKTextInput) -> String {
        let maxContext = 20
        let selection = client.selectedRange()
        if selection.location != NSNotFound && selection.location > 0 {
            let start = max(0, selection.location - maxContext)
            let len = selection.location - start
            // Attempt to retrieve attributed substring
            if let attrStr = client.attributedSubstring(from: NSRange(location: start, length: len)) {
                return attrStr.string
            }
        }
        return ""
    }

    private func showCustomInputDialog(client: IMKTextInput) {
        let rawSnapshot = raw
        let clientObject = client as AnyObject
        candidateWindow?.hide()

        correctionPanel?.close()
        let panel = CorrectionInputPanel(
            raw: rawSnapshot,
            onCommit: { [weak self, clientObject] customText in
                guard let self else { return }
                self.correctionPanel = nil
                guard let client = clientObject as? IMKTextInput else { return }
                self.commit(customText, originalRaw: rawSnapshot, source: "manual_input", client: client)
            },
            onCancel: { [weak self] in
                guard let self else { return }
                self.correctionPanel = nil
                self.candidateWindow?.show()
            }
        )
        correctionPanel = panel
        panel.show()
    }
}

private final class CorrectionInputPanel: NSObject, NSWindowDelegate, NSTextFieldDelegate {
    private let panel: NSPanel
    private let textField: NSTextField
    private let onCommit: (String) -> Void
    private let onCancel: () -> Void
    private var didFinish = false

    init(raw: String, onCommit: @escaping (String) -> Void, onCancel: @escaping () -> Void) {
        self.onCommit = onCommit
        self.onCancel = onCancel

        let panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 420, height: 190),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        panel.title = "候補にない変換を登録"
        panel.isReleasedWhenClosed = false
        panel.level = .floating
        panel.center()

        let content = NSView(frame: panel.contentView?.bounds ?? NSRect(x: 0, y: 0, width: 420, height: 190))
        content.translatesAutoresizingMaskIntoConstraints = false
        panel.contentView = content

        let titleLabel = NSTextField(labelWithString: "候補にない変換を登録")
        titleLabel.font = .boldSystemFont(ofSize: 17)
        titleLabel.alignment = .center

        let rawLabel = NSTextField(labelWithString: "入力: \(raw)")
        rawLabel.lineBreakMode = .byTruncatingMiddle

        let textField = NSTextField()
        textField.placeholderString = "正しい変換"
        textField.font = .systemFont(ofSize: 18)

        let cancelButton = NSButton(title: "キャンセル", target: nil, action: nil)
        cancelButton.bezelStyle = .rounded
        cancelButton.keyEquivalent = "\u{1b}"

        let commitButton = NSButton(title: "確定", target: nil, action: nil)
        commitButton.bezelStyle = .rounded
        commitButton.keyEquivalent = "\r"

        for view in [titleLabel, rawLabel, textField, cancelButton, commitButton] {
            view.translatesAutoresizingMaskIntoConstraints = false
            content.addSubview(view)
        }

        NSLayoutConstraint.activate([
            titleLabel.topAnchor.constraint(equalTo: content.topAnchor, constant: 20),
            titleLabel.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 24),
            titleLabel.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -24),

            rawLabel.topAnchor.constraint(equalTo: titleLabel.bottomAnchor, constant: 14),
            rawLabel.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 24),
            rawLabel.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -24),

            textField.topAnchor.constraint(equalTo: rawLabel.bottomAnchor, constant: 14),
            textField.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 24),
            textField.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -24),
            textField.heightAnchor.constraint(equalToConstant: 32),

            commitButton.topAnchor.constraint(equalTo: textField.bottomAnchor, constant: 18),
            commitButton.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -24),
            commitButton.widthAnchor.constraint(equalToConstant: 120),

            cancelButton.centerYAnchor.constraint(equalTo: commitButton.centerYAnchor),
            cancelButton.trailingAnchor.constraint(equalTo: commitButton.leadingAnchor, constant: -12),
            cancelButton.widthAnchor.constraint(equalToConstant: 120),
        ])

        self.panel = panel
        self.textField = textField

        super.init()

        panel.delegate = self
        textField.delegate = self
        cancelButton.target = self
        cancelButton.action = #selector(cancel)
        commitButton.target = self
        commitButton.action = #selector(commit)
        panel.defaultButtonCell = commitButton.cell as? NSButtonCell
    }

    func show() {
        NSApp.activate(ignoringOtherApps: true)
        panel.makeKeyAndOrderFront(nil)
        panel.makeFirstResponder(textField)
    }

    func close() {
        panel.close()
    }

    @objc private func commit() {
        let text = textField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            NSSound.beep()
            return
        }
        finish {
            onCommit(text)
        }
    }

    @objc private func cancel() {
        finish {
            onCancel()
        }
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy commandSelector: Selector) -> Bool {
        if commandSelector == #selector(NSResponder.insertNewline(_:)) {
            commit()
            return true
        }
        if commandSelector == #selector(NSResponder.cancelOperation(_:)) {
            cancel()
            return true
        }
        return false
    }

    func windowWillClose(_ notification: Notification) {
        guard !didFinish else { return }
        didFinish = true
        onCancel()
    }

    private func finish(_ action: () -> Void) {
        guard !didFinish else { return }
        didFinish = true
        panel.orderOut(nil)
        action()
    }
}

struct FeedbackRecord: Codable {
    var left_context: String
    var right_context: String
    var input: String
    var outputs: [String: OutputStats]
}

struct OutputStats: Codable {
    var count: Int
}

private final class FeedbackRecorder {
    private let queue = DispatchQueue(label: "com.kairo.ime.feedback", qos: .utility)

    func record(raw: String, output: String, source: String, context: String, rank: Int) {
        let raw = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else { return }

        queue.async {
            let directory = Self.configDirectory()
            let fileURL = directory.appendingPathComponent("feedback_counts.json")
            do {
                try FileManager.default.createDirectory(
                    at: directory,
                    withIntermediateDirectories: true
                )

                var data: [String: FeedbackRecord] = [:]
                if let fileData = try? Data(contentsOf: fileURL),
                   let decoded = try? JSONDecoder().decode([String: FeedbackRecord].self, from: fileData) {
                    data = decoded
                }

                let key = "\(context)|\(raw)"
                if data[key] == nil {
                    data[key] = FeedbackRecord(left_context: context, right_context: "", input: raw, outputs: [:])
                }

                var outputs = data[key]!.outputs
                if outputs[output] == nil {
                    outputs[output] = OutputStats(count: 0)
                }
                outputs[output]!.count += 1
                data[key]!.outputs = outputs

                let encoder = JSONEncoder()
                encoder.outputFormatting = .prettyPrinted
                let newData = try encoder.encode(data)
                try newData.write(to: fileURL)

                // Canonical append-only event log (see kairo-ai docs/FEEDBACK_SCHEMA.md).
                // feedback_counts.json above is a derived aggregate of this stream.
                let clientID = Self.clientID(in: directory)
                let line = Self.jsonLine(
                    clientID: clientID,
                    raw: raw,
                    output: output,
                    source: source,
                    context: context,
                    rank: rank
                )
                if !line.isEmpty {
                    Self.appendLine(line, to: directory.appendingPathComponent("feedback.jsonl"))
                }

                // Promote confidently-confirmed conversions into accepted.tsv, which
                // kairo-core loads as hard overrides on next launch.
                Self.regenerateAcceptedDictionary(from: data, in: directory)
            } catch {
                NSLog("Kairo feedback write failed: \(error)")
            }
        }
    }

    private static func configDirectory() -> URL {
        if let xdg = ProcessInfo.processInfo.environment["XDG_CONFIG_HOME"], !xdg.isEmpty {
            return URL(fileURLWithPath: xdg).appendingPathComponent("kairo", isDirectory: true)
        }
        let home = FileManager.default.homeDirectoryForCurrentUser
        return home.appendingPathComponent(".config/kairo", isDirectory: true)
    }

    /// One canonical feedback event (kairo-ai docs/FEEDBACK_SCHEMA.md, v1).
    private static func jsonLine(
        clientID: String,
        raw: String,
        output: String,
        source: String,
        context: String,
        rank: Int
    ) -> String {
        let payload: [String: Any] = [
            "v": 1,
            "ts": ISO8601DateFormatter().string(from: Date()),
            "client_id": clientID,
            "input": raw,
            "output": output,
            "left_context": context,
            "right_context": "",
            "source": source,
            "candidate_rank": rank,
            "accepted": true,
        ]
        guard
            let data = try? JSONSerialization.data(withJSONObject: payload, options: [.sortedKeys]),
            let json = String(data: data, encoding: .utf8)
        else {
            return ""
        }
        return json + "\n"
    }

    /// Minimum confirmations before an (input -> output) pair is promoted to
    /// accepted.tsv as a hard override.
    private static let acceptedPromotionThreshold = 3

    /// Rebuild accepted.tsv from the aggregated feedback counts. An entry is
    /// promoted only when its output is the *unique* most-confirmed conversion
    /// for that input and has been confirmed at least `acceptedPromotionThreshold`
    /// times, so ambiguous readings are not frozen. Best-effort; overwrites the file.
    private static func regenerateAcceptedDictionary(
        from data: [String: FeedbackRecord],
        in directory: URL
    ) {
        // Aggregate output counts per input across all left-context keys.
        var perInput: [String: [String: Int]] = [:]
        for record in data.values {
            let input = record.input.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !input.isEmpty, !input.contains("\t"), !input.contains("\n") else { continue }
            for (output, stats) in record.outputs {
                guard !output.contains("\t"), !output.contains("\n") else { continue }
                perInput[input, default: [:]][output, default: 0] += stats.count
            }
        }

        var lines: [String] = []
        for (input, outputs) in perInput {
            let ranked = outputs.sorted { $0.value > $1.value }
            guard let top = ranked.first, top.value >= acceptedPromotionThreshold else { continue }
            // Require a unique winner: the runner-up must be strictly lower.
            if ranked.count > 1, ranked[1].value == top.value { continue }
            lines.append("\(input)\t\(top.key)\tauto\t50")
        }

        let fileURL = directory.appendingPathComponent("accepted.tsv")
        guard !lines.isEmpty else {
            try? FileManager.default.removeItem(at: fileURL)
            return
        }
        let body = lines.sorted().joined(separator: "\n") + "\n"
        try? body.data(using: .utf8)?.write(to: fileURL)
    }

    /// Append a line to a file, creating it if missing. Best-effort.
    private static func appendLine(_ line: String, to url: URL) {
        guard let data = line.data(using: .utf8) else { return }
        if FileManager.default.fileExists(atPath: url.path) {
            guard let handle = try? FileHandle(forWritingTo: url) else { return }
            defer { try? handle.close() }
            handle.seekToEndOfFile()
            handle.write(data)
        } else {
            try? data.write(to: url)
        }
    }

    /// A stable, anonymous per-install id (`anon-<uuid>`), persisted under the
    /// config dir. Generated on first use. Called on the serialized queue.
    private static func clientID(in directory: URL) -> String {
        let url = directory.appendingPathComponent("client_id")
        if let existing = try? String(contentsOf: url, encoding: .utf8) {
            let trimmed = existing.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty { return trimmed }
        }
        let id = "anon-" + UUID().uuidString.lowercased()
        try? id.write(to: url, atomically: true, encoding: .utf8)
        return id
    }
}
