import Foundation

/// Servers send nulls where the spec promises lists or numbers, and numbers where it promises text.
extension KeyedDecodingContainer {
  func text(_ key: Key) throws -> String? {
    guard try has(key) else { return nil }
    if let text = try? decode(String.self, forKey: key) { return text }
    if let number = try? decode(Int.self, forKey: key) { return String(number) }
    return String(try decode(Double.self, forKey: key))
  }

  func id(_ key: Key) throws -> String {
    guard let id = try text(key) else {
      throw DecodingError.keyNotFound(
        key, .init(codingPath: codingPath, debugDescription: "It has no id"))
    }
    return id
  }

  func number(_ key: Key) throws -> Int? {
    guard try has(key) else { return nil }
    if let text = try? decode(String.self, forKey: key), let number = Int(text) { return number }
    return try decode(Int.self, forKey: key)
  }

  func flag(_ key: Key) throws -> Bool {
    try decodeIfPresent(Bool.self, forKey: key) ?? false
  }

  func list<Item: Decodable>(_ key: Key) throws -> [Item] {
    try decodeIfPresent([Item].self, forKey: key) ?? []
  }

  private func has(_ key: Key) throws -> Bool { try contains(key) && !decodeNil(forKey: key) }
}
