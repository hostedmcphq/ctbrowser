import AVFoundation
import Speech

/// Something that turns speech into text: the system recognizer, or a fake in tests.
@MainActor
protocol SpeechSource: AnyObject {
    /// A recognizer for the app's language is there, and permission was not refused.
    var isAvailable: Bool { get }
    /// Asks for speech recognition and the microphone; false when either is refused.
    func authorize() async -> Bool
    /// Starts listening; `partial` gets the text so far and whether it is final.
    func start(_ partial: @escaping @MainActor @Sendable (String, Bool) -> Void) throws
    func stop()
}

/// One round of listening (docs/09 §11.5 iOS): a final result, or 2 s without a new word after
/// some text, ends it with that text; Cancel ends it with nothing.
@MainActor
final class VoiceSearch {
    var onResult: ((String) -> Void)?
    var onPartial: ((String) -> Void)?
    /// Ended without text: cancelled, or nothing heard.
    var onEnd: (() -> Void)?
    var silence: Duration = .seconds(2)
    let source: SpeechSource
    private var text = ""
    private var wait: Task<Void, Never>?
    private var ended = false

    init(source: SpeechSource) {
        self.source = source
    }

    func start() throws {
        try source.start { [weak self] text, final in self?.heard(text, final: final) }
    }

    func cancel() {
        guard !ended else { return }
        end()
        onEnd?()
    }

    private func heard(_ words: String, final: Bool) {
        guard !ended else { return }
        text = words
        onPartial?(words)
        wait?.cancel()
        if final { return finish() }
        let delay = silence
        wait = Task { [weak self] in
            try? await Task.sleep(for: delay)
            guard !Task.isCancelled else { return }
            self?.finish()
        }
    }

    private func finish() {
        guard !ended else { return }
        end()
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if said.isEmpty { onEnd?() } else { onResult?(said) }
    }

    private func end() {
        ended = true
        wait?.cancel()
        source.stop()
    }
}

/// `SFSpeechRecognizer` for the app's language with `AVAudioEngine`; on the device when it can.
@MainActor
final class SystemSpeech: SpeechSource {
    private let recognizer: SFSpeechRecognizer?
    private let engine = AVAudioEngine()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?

    init(locale: Locale = Locale(identifier: Bundle.main.preferredLocalizations.first ?? "en")) {
        recognizer = SFSpeechRecognizer(locale: locale)
    }

    var isAvailable: Bool {
        guard let recognizer, recognizer.isAvailable else { return false }
        let speech = SFSpeechRecognizer.authorizationStatus()
        return speech != .denied && speech != .restricted && AVAudioApplication.shared.recordPermission != .denied
    }

    func authorize() async -> Bool {
        let speech = await withCheckedContinuation { (done: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
            SFSpeechRecognizer.requestAuthorization { done.resume(returning: $0) }
        }
        guard speech == .authorized else { return false }
        return await AVAudioApplication.requestRecordPermission()
    }

    func start(_ partial: @escaping @MainActor @Sendable (String, Bool) -> Void) throws {
        stop()
        guard let recognizer else { throw CocoaError(.featureUnsupported) }
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.taskHint = .search
        request.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        let input = engine.inputNode
        input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0), block: Self.feed(request))
        engine.prepare()
        try engine.start()
        self.request = request
        task = recognizer.recognitionTask(with: request, resultHandler: Self.deliver(partial))
    }

    func stop() {
        if engine.isRunning {
            engine.stop()
            engine.inputNode.removeTap(onBus: 0)
        }
        request?.endAudio()
        task?.cancel()
        request = nil
        task = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// Runs on the audio thread, so it is made outside the main actor.
    nonisolated private static func feed(_ request: SFSpeechAudioBufferRecognitionRequest) -> AVAudioNodeTapBlock {
        { buffer, _ in request.append(buffer) }
    }

    /// The recognizer calls back on its own queue; the text goes to the main actor. An error ends
    /// the round with what was heard.
    nonisolated private static func deliver(_ partial: @escaping @MainActor @Sendable (String, Bool) -> Void)
        -> @Sendable (SFSpeechRecognitionResult?, (any Error)?) -> Void {
        { result, error in
            let text = result?.bestTranscription.formattedString ?? ""
            let final = result?.isFinal == true || error != nil
            Task { @MainActor in partial(text, final) }
        }
    }
}
