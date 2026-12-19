import AVFoundation

/// Read aloud in the simplified view (Android `ReadAloud`, docs/superpowers/specs/2026-12-19-five-features-design.md §1):
/// the system voice for the article's language reads the core's chunks (`reader.speechChunks`).
/// Spoken audio holds the audio session only while it speaks; it stops when the reader closes and
/// pauses when the app leaves the screen, since the app has no background audio (App Review 2.5.4).
@MainActor
final class ReadAloud: NSObject {
    /// 1×, then 1.5×, then 0.75× (Android's order).
    static let speeds: [Float] = [1, 1.5, 0.75]

    static func label(_ speed: Float) -> String {
        speed == 1 ? "1×" : speed == 1.5 ? "1.5×" : "0.75×"
    }

    private let synth = AVSpeechSynthesizer()
    private var chunks: [String] = []
    private var language: String?
    /// The chunk being spoken, and where the next play starts after a pause.
    private var index = 0
    /// `index`, for tests.
    var position: Int { index }
    /// Each queued utterance's chunk, so the next play resumes there.
    private var queued: [ObjectIdentifier: Int] = [:]
    private(set) var speaking = false
    private(set) var speed: Float = 1
    var onChange: (() -> Void)?

    override init() {
        super.init()
        synth.delegate = self
    }

    /// A voice exists on the device.
    var available: Bool { !AVSpeechSynthesisVoice.speechVoices().isEmpty }

    /// The chunks to read, title first.
    var count: Int { chunks.count }

    func load(_ chunks: [String], language: String?) {
        stop()
        self.chunks = chunks
        self.language = language?.isEmpty == false ? language : nil
    }

    func toggle() {
        speaking ? pause() : play()
    }

    func play() {
        guard !chunks.isEmpty, available else { return }
        if index >= chunks.count { index = 0 }
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .spokenAudio)
        try? session.setActive(true)
        synth.stopSpeaking(at: .immediate)
        queued = [:]
        let voice = language.flatMap(AVSpeechSynthesisVoice.init(language:)) ?? AVSpeechSynthesisVoice(language: nil)
        let rate = min(AVSpeechUtteranceMaximumSpeechRate, max(AVSpeechUtteranceMinimumSpeechRate, AVSpeechUtteranceDefaultSpeechRate * speed))
        for i in index..<chunks.count {
            let utterance = AVSpeechUtterance(string: chunks[i])
            utterance.voice = voice
            utterance.rate = rate
            queued[ObjectIdentifier(utterance)] = i
            synth.speak(utterance)
        }
        speaking = true
        onChange?()
    }

    /// Stops where it is; the next play starts again at the chunk that was speaking.
    func pause() {
        guard speaking else { return }
        speaking = false
        queued = [:]
        synth.stopSpeaking(at: .immediate)
        release()
        onChange?()
    }

    /// Back to the start, and the audio session goes back to the page's.
    func stop() {
        let was = speaking
        speaking = false
        index = 0
        queued = [:]
        synth.stopSpeaking(at: .immediate)
        if was { release() }
        if was { onChange?() }
    }

    func nextSpeed() {
        let i = Self.speeds.firstIndex(of: speed) ?? 0
        speed = Self.speeds[(i + 1) % Self.speeds.count]
        if speaking { play() } else { onChange?() }
    }

    /// The page's `.playback` category without the spoken-audio mode (AppDelegate).
    private func release() {
        let session = AVAudioSession.sharedInstance()
        try? session.setActive(false, options: .notifyOthersOnDeactivation)
        try? session.setCategory(.playback, mode: .default)
    }

    fileprivate func started(_ id: ObjectIdentifier) {
        if let i = queued[id] { index = i }
    }

    fileprivate func finished(_ id: ObjectIdentifier) {
        guard let i = queued.removeValue(forKey: id), speaking else { return }
        index = i + 1
        if index >= chunks.count { stop() }
    }
}

extension ReadAloud: AVSpeechSynthesizerDelegate {
    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didStart utterance: AVSpeechUtterance) {
        let id = ObjectIdentifier(utterance)
        Task { @MainActor in self.started(id) }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        let id = ObjectIdentifier(utterance)
        Task { @MainActor in self.finished(id) }
    }
}
