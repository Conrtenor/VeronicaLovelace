// Veronica's ears and voice: turns what you say into text with the speech recognition that is part of macOS, and reads out
// what Veronica says. It runs on this Mac only, keeps no sound, and cannot do anything but tell Veronica the words.
//
// It hears every sentence in all languages you turned on, side by side, and passes on what each of them made of it.
// Veronica decides which one is right.
//
// One JSON object per line. In: {"listen": number} to begin afresh, {"listen": 0} to turn the microphone off,
// {"names": [...]} for words that are likely to come, {"languages": [...]} for the ones to listen in, and {"fetch": id} to
// download one, which it never does by itself. {"say": text, "as": number} is read out, and {"say": ""} ends that.
// Out: {"on": number, "filtered"} once it listens, {"turn": number, "ended", "cut", "over", "heard": [...]} for what you say,
// at the end with the "sound" of it, for the model that hears it again,
// {"said": number} once it has read that out, {"languages": [...]} for the ones there are, and {"problem"} if it cannot. It ends when its input closes.
//
// With `--from <file>` it hears the sound files whose names are added to that file, instead of the microphone. For tests.

import AVFoundation
import Carbon
import Foundation
import NaturalLanguage
import Speech

/// You paused for this long, so you have said it.
let pause = 0.7
/// A sentence that does not change any more has ended too, even if it is not quiet: there may be music.
let settled = 1.8
/// Nobody gives orders that are longer.
let longest = 30.0
/// Sound from before it noticed your voice, so that the first letter is not cut off.
let before = 0.4
/// How much louder than the room a voice is, and how loud at least, in decibels.
let louder: Float = 9
let faintest: Float = -52

/// Once the first language is done with a sentence, the others get this much longer.
let grace = 0.6
/// macOS allows an app no more than this many languages.
let mostLanguages = 5

let sound = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!

let writing = NSLock()
func tell(_ what: [String: Any]) {
  guard var line = try? JSONSerialization.data(withJSONObject: what) else { return }
  line.append(0x0A)
  writing.withLock { FileHandle.standardOutput.write(line) }
}

/// What one language makes of a sentence. The words are only certain at the end.
struct Version {
  struct Word {
    var text: String, sure: Double, from: Double, to: Double
    var json: [Any] { [text, sure, from, to] }
  }
  let language: String
  var done: [Word] = [], open = "", written = CMTime.zero

  var text: String {
    let certain = done.map(\.text).joined(separator: " ")
    return open.isEmpty ? certain : (certain + " " + open).trimmingCharacters(in: .whitespaces)
  }
  var json: [String: Any] {
    ["language": language, "text": text, "words": done.map(\.json)]
  }

  /// Returns whether that was anything new.
  mutating func take(_ result: DictationTranscriber.Result) -> Bool {
    // A guess about something that is already certain comes too late.
    if result.range.end <= written { return false }
    let was = text, said = String(result.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
    if result.isFinal {
      (open, written) = ("", result.range.end)
      for run in result.text.runs {
        let text = String(result.text[run.range].characters).trimmingCharacters(in: .whitespacesAndNewlines)
        let time = run.audioTimeRange ?? result.range
        if text.isEmpty { continue }
        done.append(
          Word(text: text, sure: run.transcriptionConfidence ?? 0, from: time.start.seconds, to: time.end.seconds))
      }
    } else {
      open = said
    }
    if text == was { return false }
    return true
  }
}

/// One sentence, from the first sound until you pause. Each gets recognisers of its own, because one that goes on
/// mixes up short sentences.
final class Sentence: @unchecked Sendable {
  private let inputs: [AsyncStream<AnalyzerInput>.Continuation]
  private let lock = NSLock()
  private var versions: [Version], changed = Date(), dropped = false, waiting: Int, told = false
  let turn: Int, began: Date, cut: Bool
  /// Veronica was talking when it began, so it may be its own voice.
  let over: Bool
  /// All of it so far.
  private(set) var sounds: [AVAudioPCMBuffer] = []

  init(
    _ turn: Int, languages: [String], names: [String], cut: Bool, over: Bool, began: Date = Date()
  ) {
    (self.turn, self.began, self.cut, self.over, waiting) = (turn, began, cut, over, languages.count)
    versions = languages.map { Version(language: $0) }
    let streams = languages.map { _ in AsyncStream.makeStream(of: AnalyzerInput.self) }
    inputs = streams.map(\.continuation)
    for (i, language) in languages.enumerated() {
      let sounds = streams[i].stream
      Task { await self.write(i, language, sounds, names) }
    }
  }

  private func write(_ i: Int, _ language: String, _ sounds: AsyncStream<AnalyzerInput>, _ names: [String]) async {
    let writer = DictationTranscriber(
      locale: Locale(identifier: language), contentHints: [.shortForm], transcriptionOptions: [],
      reportingOptions: [.volatileResults, .frequentFinalization],
      attributeOptions: [.transcriptionConfidence, .audioTimeRange])
    let analyzer = SpeechAnalyzer(
      modules: [writer], options: .init(priority: .userInitiated, modelRetention: .processLifetime))
    let reading = Task {
      for try await result in writer.results { self.took(i, result) }
    }
    do {
      try await analyzer.setContext(context(names))
      // Returns once the last sound was read.
      _ = try await analyzer.analyzeSequence(sounds)
      try await analyzer.finalizeAndFinishThroughEndOfInput()
      try await reading.value
      finished(nil)
    } catch {
      reading.cancel()
      await analyzer.cancelAndFinishNow()
      finished("\(error)")
    }
  }

  private func took(_ i: Int, _ result: DictationTranscriber.Result) {
    let isNew = lock.withLock {
      let isNew = versions[i].take(result) && !dropped && !told
      if isNew { changed = Date() }
      return isNew
    }
    if isNew { say(ended: false) }
  }

  /// One language is done. If one cannot do it, the others may.
  private func finished(_ problem: String?) {
    let (left, isEmpty) = lock.withLock {
      waiting -= 1
      return (waiting, versions.allSatisfy { $0.text.isEmpty })
    }
    if left == 0 {
      if let problem, isEmpty, !lock.withLock({ dropped }) { tell(["problem": problem]) }
      last()
    } else if problem == nil {
      DispatchQueue.global(qos: .userInteractive).asyncAfter(deadline: .now() + grace) { self.last() }
    }
  }
  private func last() {
    let isFirst = lock.withLock {
      defer { told = true }
      return !told && !dropped
    }
    if isFirst { say(ended: true) }
  }

  private func say(ended: Bool) {
    let heard = lock.withLock { versions.filter { !$0.text.isEmpty }.map(\.json) }
    var what: [String: Any] = ["turn": turn, "heard": heard, "ended": ended, "cut": cut, "over": over]
    // The other model may understand what no language here did.
    if ended { what["sound"] = wave(sounds).base64EncodedString() } else if heard.isEmpty { return }
    tell(what)
  }

  func hear(_ sound: AVAudioPCMBuffer) {
    sounds.append(sound)
    inputs.forEach { $0.yield(AnalyzerInput(buffer: sound)) }
  }
  func end() { inputs.forEach { $0.finish() } }
  func drop() {
    lock.withLock { dropped = true }
    end()
  }
  /// It has words, and nothing was added to them for a while.
  var isSettled: Bool {
    lock.withLock { versions.contains { !$0.text.isEmpty } && -changed.timeIntervalSinceNow > settled }
  }
}

func context(_ names: [String]) -> AnalysisContext {
  let context = AnalysisContext()
  context.contextualStrings = [.general: ["Veronica", "Hey Veronica"] + names]
  return context
}

/// Notices when somebody speaks. Only then a recogniser runs, so listening costs next to nothing.
final class Ears: @unchecked Sendable {
  private let work = DispatchQueue(label: "ears", qos: .userInteractive)
  private var turn = 0, cut = false, names: [String] = [], languages: [String] = [], sentence: Sentence?
  private var talks = false
  private var recent: [AVAudioPCMBuffer] = [], room: Float = -50, loudFor = 0, quietFor = 0.0

  func listen(_ turn: Int) {
    work.sync {
      cut = cut || sentence != nil || loudFor > 0
      self.turn = turn
      sentence?.drop()
      sentence = nil
      (recent, loudFor, quietFor) = ([], 0, 0)
    }
  }
  /// Whatever begins while Veronica talks may be its own voice.
  func veronica(talks: Bool) {
    work.sync { self.talks = talks }
  }
  /// Are you in the middle of a sentence?
  var hearsYou: Bool { work.sync { sentence != nil } }
  /// For the next sentence.
  func speak(_ languages: [String]) {
    work.sync { self.languages = languages }
  }
  func learn(_ names: [String]) {
    work.sync {
      if self.names == names { return }
      self.names = names
      // It only minds names that it knew before the sentence, so it gets to hear that again. This takes no time.
      if let old = sentence {
        old.drop()
        let new = Sentence(turn, languages: languages, names: names, cut: old.cut, over: old.over, began: old.began)
        old.sounds.forEach(new.hear)
        sentence = new
      }
    }
  }
  /// Any length of sound, already in the format above.
  func hear(_ sound: AVAudioPCMBuffer) {
    work.async { self.take(sound) }
  }

  private func take(_ sound: AVAudioPCMBuffer) {
    guard turn != 0, !languages.isEmpty, sound.frameLength > 0 else { return }
    let time = Double(sound.frameLength) / 16000
    let level = loudness(sound)
    // The room is as loud as its quietest moments. Words have gaps, so a long sentence does not count as the room.
    room = min(level, room + Float(time))
    let isLoud = level > max(room + louder, faintest)
    if let sentence {
      sentence.hear(sound)
      quietFor = isLoud ? 0 : quietFor + time
      if quietFor >= pause || sentence.isSettled || -sentence.began.timeIntervalSinceNow > longest {
        sentence.end()
        self.sentence = nil
        (recent, loudFor) = ([], 0)
      }
      return
    }
    recent.append(sound)
    while recent.dropFirst().reduce(0, { $0 + Double($1.frameLength) / 16000 }) > before { recent.removeFirst() }
    loudFor = isLoud ? loudFor + 1 : 0
    quietFor = isLoud ? 0 : quietFor + time
    if quietFor >= pause { cut = false }
    // Two in a row, so not every click of a key.
    if loudFor >= 2 {
      let new = Sentence(turn, languages: languages, names: names, cut: cut, over: talks)
      recent.forEach(new.hear)
      (sentence, recent, quietFor, cut) = (new, [], 0, false)
    }
  }
}

/// A sound file, only in memory.
func wave(_ sounds: [AVAudioPCMBuffer]) -> Data {
  var samples = Data()
  for sound in sounds {
    if let first = sound.int16ChannelData?[0] { samples.append(Data(bytes: first, count: Int(sound.frameLength) * 2)) }
  }
  var file = Data()
  func add<T: FixedWidthInteger>(_ number: T) { withUnsafeBytes(of: number.littleEndian) { file.append(contentsOf: $0) } }
  file.append(Data("RIFF".utf8))
  add(UInt32(36 + samples.count))
  file.append(Data("WAVEfmt ".utf8))
  // Plain samples, one channel, 16,000 in a second, 2 bytes each.
  add(UInt32(16)); add(UInt16(1)); add(UInt16(1)); add(UInt32(16000)); add(UInt32(32000)); add(UInt16(2)); add(UInt16(16))
  file.append(Data("data".utf8))
  add(UInt32(samples.count))
  file.append(samples)
  return file
}

func loudness(_ sound: AVAudioPCMBuffer) -> Float {
  guard let samples = sound.int16ChannelData?[0] else { return -100 }
  let count = Int(sound.frameLength)
  let sum = (0..<count).reduce(Float(0)) { $0 + (Float(samples[$1]) / 32768) * (Float(samples[$1]) / 32768) }
  return 10 * log10(max(sum / Float(count), 1e-10))
}

/// Turns any sound into the format above.
final class Converter {
  private let from: AVAudioFormat, converter: AVAudioConverter?
  init(_ from: AVAudioFormat) {
    self.from = from
    converter = AVAudioConverter(from: from, to: sound)
    // A microphone that filters has more channels. The first one is what was said.
    if from.channelCount > 1 { converter?.channelMap = [0] }
  }
  func convert(_ buffer: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
    let room = AVAudioFrameCount(Double(buffer.frameLength) * 16000 / from.sampleRate) + 64
    guard let converter, let new = AVAudioPCMBuffer(pcmFormat: sound, frameCapacity: room) else { return nil }
    var given = false
    converter.convert(to: new, error: nil) { _, status in
      status.pointee = given ? .noDataNow : .haveData
      defer { given = true }
      return given ? nil : buffer
    }
    return new
  }
}

final class Microphone {
  private var engine: AVAudioEngine?
  private let ears: Ears
  init(_ ears: Ears) { self.ears = ears }

  var runs: Bool { engine?.isRunning ?? false }

  /// Returns whether the sound that this Mac plays itself is filtered out.
  func start() throws -> Bool {
    if let engine, engine.isRunning { return engine.inputNode.isVoiceProcessingEnabled }
    do { return try start(filtered: true) } catch { return try start(filtered: false) }
  }
  private func start(filtered: Bool) throws -> Bool {
    stop()
    let engine = AVAudioEngine(), input = engine.inputNode
    if filtered {
      try input.setVoiceProcessingEnabled(true)
      // Your music stays as loud as possible.
      input.voiceProcessingOtherAudioDuckingConfiguration = .init(enableAdvancedDucking: false, duckingLevel: .min)
    }
    let format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0, format.channelCount > 0 else { throw CocoaError(.featureUnsupported) }
    let converter = Converter(format), ears = self.ears
    input.installTap(onBus: 0, bufferSize: AVAudioFrameCount(format.sampleRate / 20), format: format) { buffer, _ in
      if let sound = converter.convert(buffer) { ears.hear(sound) }
    }
    engine.prepare()
    try engine.start()
    self.engine = engine
    return filtered
  }
  func stop() {
    engine?.inputNode.removeTap(onBus: 0)
    engine?.stop()
    engine = nil
  }
}

/// Plays the files named in a list to the ears, as fast as they would sound, and silence in between.
func pretend(_ list: String, _ ears: Ears) {
  var known = 0
  let step = AVAudioFrameCount(800)
  let silence = AVAudioPCMBuffer(pcmFormat: sound, frameCapacity: step)!
  silence.frameLength = step
  memset(silence.int16ChannelData![0], 0, Int(step) * 2)
  var next = Date()
  func beat(_ sound: AVAudioPCMBuffer) {
    ears.hear(sound)
    next += 0.05
    Thread.sleep(until: next)
  }
  while true {
    let names = ((try? String(contentsOfFile: list, encoding: .utf8)) ?? "").split(separator: "\n").map(String.init)
    if names.count <= known {
      beat(silence)
      continue
    }
    let file = try? AVAudioFile(forReading: URL(fileURLWithPath: names[known]))
    known += 1
    guard let file else { continue }
    let converter = Converter(file.processingFormat)
    while file.framePosition < file.length {
      let part = AVAudioFrameCount(file.processingFormat.sampleRate / 20)
      let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: part)!
      guard (try? file.read(into: buffer, frameCount: part)) != nil, buffer.frameLength > 0 else { break }
      if let sound = converter.convert(buffer) { beat(sound) }
    }
    tell(["played": names[known - 1]])
  }
}

struct Wish: Decodable {
  var listen: Int?
  var names: [String]?
  var languages: [String]?
  var fetch: String?
  var say: String?
  var `as`: Int?
}

/// The languages that you use on this Mac, then those that are there already, then all others. English is the first one.
enum Languages {
  static func installed() async -> Set<String> {
    Set(await DictationTranscriber.installedLocales.map { $0.identifier(.bcp47) })
  }
  /// What your keyboards are for. Someone with a Turkish keyboard speaks Turkish.
  private static func keyboards() -> [String] {
    let all = TISCreateInputSourceList(nil, false)?.takeRetainedValue() as? [TISInputSource] ?? []
    return all.compactMap { source in
      guard let kind = TISGetInputSourceProperty(source, kTISPropertyInputSourceCategory),
        Unmanaged<CFString>.fromOpaque(kind).takeUnretainedValue() == kTISCategoryKeyboardInputSource,
        let list = TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages)
      else { return nil }
      return (Unmanaged<CFArray>.fromOpaque(list).takeUnretainedValue() as? [String])?.first
    }
  }
  static func tellAll() async {
    let here = await installed(), yours = Locale.preferredLanguages + keyboards()
    var known: [String] = [], list: [[String: Any]] = []
    let all = await DictationTranscriber.supportedLocales.map { $0.identifier(.bcp47) }
    let english = Locale(identifier: "en")
    let named = { (id: String) in english.localizedString(forIdentifier: id) ?? id }
    let others = here.sorted() + all.sorted { named($0) < named($1) }
    for (id, isYours) in [("en-US", true)] + yours.map({ ($0, true) }) + others.map({ ($0, false) }) {
      guard let locale = await DictationTranscriber.supportedLocale(equivalentTo: Locale(identifier: id)) else {
        continue
      }
      // One of each: British and American English are too close to run side by side.
      let short = locale.language.languageCode?.identifier ?? "", id = locale.identifier(.bcp47)
      if short.isEmpty || known.contains(short) { continue }
      known.append(short)
      let name = english.localizedString(forLanguageCode: short) ?? short
      list.append(["id": id, "name": name, "yours": isYours, "installed": here.contains(id)])
    }
    tell(["languages": list])
  }
  /// Only those that are there. It never downloads one here.
  static func use(_ wanted: [String]) async {
    let here = await installed(), use = Array(wanted.filter(here.contains).prefix(mostLanguages))
    for old in await AssetInventory.reservedLocales where !use.contains(old.identifier(.bcp47)) {
      _ = await AssetInventory.release(reservedLocale: old)
    }
    var ready: [String] = []
    for id in use {
      let locale = Locale(identifier: id)
      _ = try? await AssetInventory.reserve(locale: locale)
      let writer = DictationTranscriber(locale: locale, preset: .progressiveShortDictation)
      if await AssetInventory.status(forModules: [writer]) == .installed { ready.append(id) }
    }
    ears.speak(ready)
    if ready.isEmpty { tell(["problem": "language"]) }
  }
  /// You said yes to this.
  static func fetch(_ id: String) async {
    let writer = DictationTranscriber(locale: Locale(identifier: id), preset: .progressiveShortDictation)
    do {
      try await AssetInventory.assetInstallationRequest(supporting: [writer])?.downloadAndInstall()
      tell(["fetched": id])
    } catch { tell(["not_fetched": id]) }
    await tellAll()
  }
}

/// Reads out what Veronica says, with the voice that you chose in the settings of macOS.
@MainActor final class Voice: NSObject, AVSpeechSynthesizerDelegate {
  /// The loudspeaker and the room are a little behind.
  private static let echo = Duration.milliseconds(350)
  /// It does not talk over you, but it does not wait forever either.
  private static let patience = 60

  private let speaker = AVSpeechSynthesizer(), ears: Ears, isSilent: Bool
  private var number = 0, now: AVSpeechUtterance?, waiting: Task<Void, Never>?

  init(_ ears: Ears, isSilent: Bool) {
    (self.ears, self.isSilent) = (ears, isSilent)
    super.init()
    speaker.delegate = self
  }

  func say(_ text: String, as number: Int, in languages: [String]) {
    waiting?.cancel()
    (self.number, now) = (number, nil)
    speaker.stopSpeaking(at: .immediate)
    ears.veronica(talks: false)
    if text.isEmpty { return }
    let words = AVSpeechUtterance(string: text)
    words.voice = AVSpeechSynthesisVoice(language: language(of: text, languages))
    if isSilent { words.volume = 0 }
    now = words
    waiting = Task {
      for _ in 0..<Self.patience where ears.hearsYou { try? await Task.sleep(for: .milliseconds(100)) }
      if Task.isCancelled { return }
      ears.veronica(talks: true)
      speaker.speak(words)
    }
  }

  /// Veronica writes English, but what it reads from a page can be in one of your languages.
  private func language(of text: String, _ yours: [String]) -> String {
    let long = 25, sure = 0.9
    let guess = NLLanguageRecognizer()
    guess.processString(text)
    let best = guess.languageHypotheses(withMaximum: 1).first
    let id = yours.first { $0.split(separator: "-").first.map(String.init) == best?.key.rawValue }
    if let id, let best, text.count >= long, best.value >= sure, best.key != .english { return id }
    return yours.first { $0.hasPrefix("en") } ?? "en-US"
  }

  nonisolated func speechSynthesizer(_: AVSpeechSynthesizer, didFinish words: AVSpeechUtterance) {
    isDone(ObjectIdentifier(words))
  }
  /// Something else on this Mac may end it too.
  nonisolated func speechSynthesizer(_: AVSpeechSynthesizer, didCancel words: AVSpeechUtterance) {
    isDone(ObjectIdentifier(words))
  }

  private nonisolated func isDone(_ words: ObjectIdentifier) {
    Task { @MainActor in
      guard let now, ObjectIdentifier(now) == words else { return }
      let done = number
      try? await Task.sleep(for: Self.echo)
      if done != number { return }
      ears.veronica(talks: false)
      tell(["said": done])
    }
  }
}

let ears = Ears()
nonisolated(unsafe) let microphone = Microphone(ears)
let list = CommandLine.arguments.count == 3 && CommandLine.arguments[1] == "--from" ? CommandLine.arguments[2] : nil

await Languages.tellAll()
if let list { Thread.detachNewThread { pretend(list, ears) } }

/// Another microphone, or none. It begins again with whatever there is.
let current = NSLock()
nonisolated(unsafe) var wanted = 0
let hands = DispatchQueue(label: "microphone")
func begin(_ turn: Int) {
  ears.listen(turn)
  guard turn != 0 else { return microphone.stop() }
  if list != nil { return tell(["on": turn, "filtered": true]) }
  do { tell(["on": turn, "filtered": try microphone.start()]) } catch { tell(["problem": "\(error)"]) }
}
NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: nil, queue: nil) { _ in
  hands.async {
    let turn = current.withLock { wanted }
    // It stops by itself if it has to begin again. Beginning can cause this too.
    if turn != 0, !microphone.runs { begin(turn) }
  }
}

/// Reading waits for the next line, and nothing else may wait for that: the voice needs the main thread.
let lines = AsyncStream<String> { lines in
  Thread.detachNewThread {
    while let line = readLine() { lines.yield(line) }
    lines.finish()
  }
}
let voice = Voice(ears, isSilent: list != nil)
var spoken: [String] = []

for await line in lines {
  guard let wish = try? JSONDecoder().decode(Wish.self, from: Data(line.utf8)) else { continue }
  if let names = wish.names { ears.learn(names) }
  if let languages = wish.languages {
    spoken = languages
    await Languages.use(languages)
  }
  // It may take a minute, and you can go on in the meantime.
  if let id = wish.fetch { Task { await Languages.fetch(id) } }
  if let text = wish.say { voice.say(text, as: wish.as ?? 0, in: spoken) }
  guard let turn = wish.listen else { continue }
  current.withLock { wanted = turn }
  if turn != 0, list == nil, await !AVCaptureDevice.requestAccess(for: .audio) {
    tell(["problem": "microphone"])
    continue
  }
  hands.async { begin(turn) }
}
exit(0)
