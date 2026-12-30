import Foundation
import LoomCore
import OSLog
import SQLite3

/// Each time a song was heard. It is a database because there may be many thousands.
actor PlayStore {
  /// A play, with its number in the database.
  typealias Row = (id: Int, play: PlayRecord)

  private let file: URL
  private var database: Database?
  private var isClosed = false

  init(_ file: URL) { self.file = file }

  /// Nothing is read or written after this.
  func close() {
    isClosed = true
    database = nil
  }

  /// `isKnown` is for those the server already has.
  func add(_ plays: [PlayRecord], isKnown: Bool = false) {
    attempt(()) { database in
      try database.run("BEGIN")
      for play in plays {
        // One that comes back from the server may be here already.
        try database.run(
          """
          INSERT OR IGNORE INTO play(song,title,artist,artistId,album,albumId,cover,started,
          listened,done,length,came,ended,again,sent,saved) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
          """,
          .text(play.song), .text(play.title), .text(play.artist), .text(play.artistId),
          .text(play.album), .text(play.albumId), .text(play.cover), .number(play.started),
          .number(play.listened), .flag(play.done), .number(play.length), .number(play.came),
          .number(play.ended), .number(play.again), .flag(isKnown), .flag(isKnown))
      }
      try database.run("COMMIT")
    }
  }

  /// In the order they were heard. Times are in milliseconds since 1970.
  func between(_ from: Int, _ until: Int) -> [PlayRecord] {
    rows("started>=? AND started<? ORDER BY started", .number(from), .number(until)).map(\.play)
  }

  /// When each song was last heard.
  func lastHeard(since: Int) -> [String: Int] {
    attempt([:]) { database in
      let found = try database.rows(
        "SELECT song, MAX(started) FROM play WHERE done AND started>? GROUP BY song",
        .number(since)
      ) { ($0.text(0) ?? "", $0.number(1)) }
      return Dictionary(found) { $1 }
    }
  }

  /// Those that count and the server has not heard of.
  func untold() -> [Row] { rows("done AND NOT sent ORDER BY n LIMIT ?", .number(Self.some)) }

  func told(_ id: Int) {
    attempt(()) { try $0.run("UPDATE play SET sent=1 WHERE n=?", .number(id)) }
  }

  /// Those missing in the copy of the server.
  func unsaved() -> [Row] { rows("NOT saved ORDER BY n LIMIT ?", .number(Self.some)) }

  /// All up to one, which come in order.
  func saved(upTo id: Int) {
    attempt(()) { try $0.run("UPDATE play SET saved=1 WHERE n<=?", .number(id)) }
  }

  func forgetSaved() { attempt(()) { try $0.run("UPDATE play SET saved=0") } }

  private func rows(_ which: String, _ values: Database.Value...) -> [Row] {
    attempt([]) { database in
      try database.rows(
        """
        SELECT n,song,title,artist,artistId,album,albumId,cover,started,listened,done,length,came,
        ended,again FROM play WHERE \(which)
        """, values
      ) {
        let play = PlayRecord(
          song: $0.text(1) ?? "", title: $0.text(2) ?? "", artist: $0.text(3),
          artistId: $0.text(4), album: $0.text(5), albumId: $0.text(6), cover: $0.text(7),
          started: $0.number(8), listened: $0.number(9), done: $0.number(10) != 0,
          length: $0.number(11), came: $0.number(12), ended: $0.number(13), again: $0.number(14))
        return ($0.number(0), play)
      }
    }
  }

  /// The music goes on even if this fails.
  private func attempt<Answer>(_ otherwise: Answer, _ work: (Database) throws -> Answer) -> Answer {
    do {
      guard let database = try open() else { return otherwise }
      return try work(database)
    } catch {
      Self.log.error("The listening history fails: \(error)")
      // Whatever was half done is undone.
      database = nil
      return otherwise
    }
  }

  private func open() throws -> Database? {
    if isClosed { return nil }
    if let database { return database }
    try AccountFiles.make(file.deletingLastPathComponent())
    let new = try Database(file)
    try new.run(
      """
      CREATE TABLE IF NOT EXISTS play(n INTEGER PRIMARY KEY, song TEXT NOT NULL,
      title TEXT NOT NULL, artist TEXT, artistId TEXT, album TEXT, albumId TEXT, cover TEXT,
      started INTEGER NOT NULL, listened INTEGER NOT NULL, done INTEGER NOT NULL,
      length INTEGER NOT NULL, came INTEGER NOT NULL, ended INTEGER NOT NULL,
      again INTEGER NOT NULL, sent INTEGER NOT NULL, saved INTEGER NOT NULL)
      """)
    try new.run("CREATE UNIQUE INDEX IF NOT EXISTS once ON play(started, title)")
    database = new
    return new
  }

  private static let some = 200
  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "PlayStore")
}

/// The little of SQLite that is needed here.
private nonisolated final class Database {
  enum Value {
    case number(Int)
    case text(String?)

    static func flag(_ on: Bool) -> Value { .number(on ? 1 : 0) }
  }

  struct Failure: Error {
    let code: Int32
  }

  struct Row {
    fileprivate let statement: OpaquePointer

    func number(_ column: Int32) -> Int { Int(sqlite3_column_int64(statement, column)) }

    func text(_ column: Int32) -> String? {
      sqlite3_column_text(statement, column).map { String(cString: $0) }
    }
  }

  private var connection: OpaquePointer?

  init(_ file: URL) throws {
    let code = sqlite3_open(file.path(percentEncoded: false), &connection)
    if code != SQLITE_OK { throw Failure(code: code) }
  }

  // It has to be closed even when it could not be opened.
  deinit { sqlite3_close_v2(connection) }

  func run(_ sql: String, _ values: Value...) throws { _ = try rows(sql, values) { _ in } }

  func rows<Answer>(_ sql: String, _ values: Value..., read: (Row) -> Answer) throws -> [Answer] {
    try rows(sql, values, read: read)
  }

  func rows<Answer>(_ sql: String, _ values: [Value], read: (Row) -> Answer) throws -> [Answer] {
    var prepared: OpaquePointer?
    let code = sqlite3_prepare_v2(connection, sql, -1, &prepared, nil)
    guard code == SQLITE_OK, let statement = prepared else { throw Failure(code: code) }
    defer { sqlite3_finalize(statement) }
    for (place, value) in zip(Int32(1)..., values) {
      let code =
        switch value {
        case .number(let number): sqlite3_bind_int64(statement, place, Int64(number))
        case .text(let text?): sqlite3_bind_text(statement, place, text, -1, Self.copied)
        case .text(nil): sqlite3_bind_null(statement, place)
        }
      if code != SQLITE_OK { throw Failure(code: code) }
    }
    var answers: [Answer] = []
    while true {
      switch sqlite3_step(statement) {
      case SQLITE_ROW: answers.append(read(Row(statement: statement)))
      case SQLITE_DONE: return answers
      case let code: throw Failure(code: code)
      }
    }
  }

  /// SQLite keeps its own copy, as a text only lives during the call.
  private static let copied = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
}
