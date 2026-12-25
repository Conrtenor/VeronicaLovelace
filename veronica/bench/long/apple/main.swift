// a small local server for tests: POST {system,user,kinds:[...],numbers:[...]} -> {think,kind,number,text} from Apple's on-device model
import Foundation
import FoundationModels
struct Q: Decodable { var id: Int; var system: String; var user: String; var props: [P]; var most: Int? }
struct P: Decodable { var name: String; var about: String; var any: [String]?; var many: Int? }
let model = SystemLanguageModel(guardrails: .permissiveContentTransformations)
let lock = NSLock()
func out(_ o: [String: Any]) { var d = try! JSONSerialization.data(withJSONObject: o); d.append(10); lock.withLock { FileHandle.standardOutput.write(d) } }
func one(_ q: Q) async {
  do {
    let props = q.props.map { p -> DynamicGenerationSchema.Property in
      let s = p.any.map { DynamicGenerationSchema(name: "K" + p.name, anyOf: $0) } ?? DynamicGenerationSchema(type: String.self)
      return .init(name: p.name, description: p.about, schema: p.many.map { DynamicGenerationSchema(arrayOf: s, minimumElements: 0, maximumElements: $0) } ?? s)
    }
    let schema = try GenerationSchema(root: DynamicGenerationSchema(name: "Next", properties: props), dependencies: [])
    let s = LanguageModelSession(model: model, instructions: q.system)
    let r = try await s.respond(to: Prompt(q.user), schema: schema, options: GenerationOptions(samplingMode: .greedy, maximumResponseTokens: q.most ?? 250))
    out(["id": q.id, "json": r.content.jsonString])
  } catch { out(["id": q.id, "failed": "\(error)"]) }
}
Thread.detachNewThread { while let l = readLine() { if let q = try? JSONDecoder().decode(Q.self, from: Data(l.utf8)) { Task { await one(q) } } else { out(["id": -1, "failed": "bad input"]) } }; exit(0) }
dispatchMain()
