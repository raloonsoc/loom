import LoomCore

/// A song where it is in a list. The same one may be there twice.
nonisolated struct SongPlace: Identifiable, Sendable {
  /// Goes with the song when it moves.
  let id: String
  let index: Int
  let song: Song
}

nonisolated func songPlaces(_ songs: [Song]) -> [SongPlace] {
  var times: [String: Int] = [:]
  return songs.enumerated().map { index, song in
    let time = times[song.id, default: 0]
    times[song.id] = time + 1
    return SongPlace(id: "\(song.id)/\(time)", index: index, song: song)
  }
}

@concurrent nonisolated func findSongs(
  _ words: String, in all: [SongPlace]
) async -> [SongPlace] {
  songIndex(all) { $0.song }.find(words).map(\.item)
}
