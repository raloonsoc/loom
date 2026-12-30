/// Many stations give the address of a small list with where they are really heard.
public enum Stations {
  private static let lists = [".pls", ".m3u", ".m3u8"]

  public static func isList(_ url: String) -> Bool {
    let path = url.prefix { $0 != "?" && $0 != "#" }.lowercased()
    return lists.contains { path.hasSuffix($0) }
  }

  /// Of a list in either of the usual forms: `File1=address`, or the address alone.
  public static func firstStream(_ text: String) -> String? {
    text.split(whereSeparator: \.isNewline).lazy
      .map { line in
        let line = String(line).trimmed
        guard line.lowercased().hasPrefix("file"), let equals = line.firstIndex(of: "=") else {
          return line
        }
        return String(line[line.index(after: equals)...]).trimmed
      }
      .first { line in ["http://", "https://"].contains { line.lowercased().hasPrefix($0) } }
  }
}
