// Veronica's reader: answers questions with the language model that is part of macOS. It runs on this Mac only,
// has no hands, and sees nothing but the text it is given.
//
// It also translates into English, with the translator that is part of macOS, if that knows the language already.
//
// One JSON object per line. In: {"id", "rules", "prompt"}, or {"stop": id}. Out: {"ready"} once, and then
// {"id", "lines", "answer"} or {"id", "failed"} for every question. It ends when its input closes.
// In: {"id", "rules", "prompt", "shape": [{"name", "about", "any", "many"}]}. "any" are the only words it may say there,
// and "many" makes it a list with at most that many. Out: {"id", "said"} with a value for each name.
// In: {"id", "translate", "language", "among": [...]}. Without a language it finds out which of those it is.
// Out: {"id", "language", "answer"}, or without an answer if it could not translate that.

import Foundation
import FoundationModels
import NaturalLanguage
import Translation

@Generable struct Said {
  @Guide(
    description: "The numbers of all lines that decide the answer. Empty if the page says nothing about it.",
    .maximumCount(6))
  var lines: [Int]
  @Guide(description: "The answer in one short sentence, or: Not on this page.") var answer: String
}

struct Asked: Decodable {
  var id: Int?
  var rules: String?
  var prompt: String?
  var stop: Int?
  var translate: String?
  var language: String?
  var among: [String]?
  var shape: [Field]?
}

struct Field: Decodable {
  var name: String
  var about: String
  var any: [String]?
  var many: Int?
}

/// An answer that has these fields.
func schema(of shape: [Field]) throws -> GenerationSchema {
  let fields = shape.map { field in
    let one =
      field.any.map { DynamicGenerationSchema(name: "Any" + field.name, anyOf: $0) }
      ?? DynamicGenerationSchema(type: String.self)
    let whole = field.many.map { DynamicGenerationSchema(arrayOf: one, minimumElements: 0, maximumElements: $0) } ?? one
    return DynamicGenerationSchema.Property(name: field.name, description: field.about, schema: whole)
  }
  return try GenerationSchema(root: DynamicGenerationSchema(name: "Next", properties: fields), dependencies: [])
}

let writing = NSLock()
func tell(_ what: [String: Any]) {
  guard var line = try? JSONSerialization.data(withJSONObject: what) else { return }
  line.append(0x0A)
  writing.withLock { FileHandle.standardOutput.write(line) }
}

// It only retells what is on the screen, so the filter for making things up from nothing is not needed.
let model = SystemLanguageModel(guardrails: .permissiveContentTransformations)
// Without it, it can still translate.
let isThere = if case .available = model.availability { true } else { false }
if isThere { LanguageModelSession(model: model).prewarm() }
tell(["ready": isThere])

/// Only if it is quite sure. A few words can look like many languages.
func language(of text: String, among: [String]) -> String? {
  let recognizer = NLLanguageRecognizer()
  recognizer.languageConstraints = among.map { NLLanguage($0) }
  recognizer.processString(text)
  guard !among.isEmpty, let (language, sure) = recognizer.languageHypotheses(withMaximum: 1).first, sure >= 0.8 else {
    return nil
  }
  return language.rawValue
}

actor Translator {
  private var sessions: [String: TranslationSession] = [:]
  /// `nil` if that language is not on this Mac. It never downloads anything.
  func english(_ text: String, from language: String) async -> String? {
    let session =
      sessions[language]
      ?? TranslationSession(
        installedSource: Locale.Language(identifier: language), target: Locale.Language(identifier: "en"))
    sessions[language] = session
    return try? await session.translate(text).targetText
  }
}
let translator = Translator()

func translate(_ id: Int, _ text: String, _ said: String?, _ among: [String]) async {
  guard let from = said ?? language(of: text, among: among), from != "en" else {
    return tell(["id": id, "language": "en"])
  }
  var reply: [String: Any] = ["id": id, "language": from]
  reply["answer"] = await translator.english(text, from: from)
  tell(reply)
}

func answer(_ id: Int, _ rules: String, _ prompt: String, _ shape: [Field]?) async {
  guard isThere else { return tell(["id": id, "failed": "there is no model"]) }
  let session = LanguageModelSession(model: model, instructions: rules)
  let options = GenerationOptions(samplingMode: .greedy, maximumResponseTokens: 250)
  do {
    if let shape {
      let content = try await session.respond(to: Prompt(prompt), schema: schema(of: shape), options: options).content
      return tell(["id": id, "said": try JSONSerialization.jsonObject(with: Data(content.jsonString.utf8))])
    }
    let said = try await session.respond(to: Prompt(prompt), generating: Said.self, options: options).content
    tell(["id": id, "lines": said.lines, "answer": said.answer])
  } catch {
    tell(["id": id, "failed": "\(error)"])
  }
}

// The translator needs the main thread now and then, so this waits on another one.
Thread.detachNewThread {
  var working: [Int: Task<Void, Never>] = [:]
  while let line = readLine() {
    guard let asked = try? JSONDecoder().decode(Asked.self, from: Data(line.utf8)) else { continue }
    if let id = asked.stop { working.removeValue(forKey: id)?.cancel() }
    if let id = asked.id, let text = asked.translate {
      Task { await translate(id, text, asked.language, asked.among ?? []) }
    }
    if let id = asked.id, let rules = asked.rules, let prompt = asked.prompt {
      working.values.forEach { $0.cancel() }
      working = [id: Task { await answer(id, rules, prompt, asked.shape) }]
    }
  }
  exit(0)
}
dispatchMain()
