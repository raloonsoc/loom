import LoomCore
import SwiftUI

struct DownloadedLists: View {
  @Environment(Downloads.self) private var downloads
  @Environment(Actions.self) private var actions

  var body: some View {
    let lists = downloads.wanted.lists
    List {
      Group {
        if lists.isEmpty {
          GapView(gap: .empty("Albums, playlists and songs you download can be heard offline."))
        } else {
          Text("\(size(downloads.bytes)) on this iPhone").font(.loom(.subheadline))
            .foregroundStyle(Color.muted)
        }
        ForEach(lists, id: \.key) { row($0) }
      }
      .bareRow()
    }
    .bareList(on: .clear)
  }

  private func row(_ list: DownloadList) -> some View {
    let progress = downloads.progress[list.key]
    return NavigationLink(value: list.page) {
      RowLabel(
        title: list.title, note: note(list, progress), isDownloaded: progress?.isComplete ?? false
      ) {
        CoverView(id: list.coverArt, corner: .rowCorner, icon: list.icon)
      }
    }
    .rowLink()
    .swipeActions {
      Button("Remove", image: .delete02, role: .destructive) {
        actions.removeDownload(list.key)
      }
    }
    .contextMenu { RemoveDownloadButton { actions.removeDownload(list.key) } }
  }

  private func note(_ list: DownloadList, _ progress: DownloadProgress?) -> String {
    guard let progress else { return "" }
    if progress.isComplete {
      return [list.name, count(progress.total, "song"), size(progress.bytes)]
        .compactMap(\.self).joined(separator: " · ")
    }
    let missing = Set(list.songs.map(\.id)).intersection(downloads.failed).count
    let how = "\(progress.done) of \(progress.total)"
    return missing == 0 ? how : "\(how) · \(missing) couldn't be downloaded"
  }

  private func size(_ bytes: Int) -> String { bytes.formatted(.byteCount(style: .file)) }
}

struct DownloadedSongsScreen: View {
  @Environment(Downloads.self) private var downloads

  var body: some View {
    let songs = downloads.wanted[.songs]?.songs ?? []
    let title = "Downloaded songs"
    SongsPage(
      title: title, songs: songs, gap: .empty("Songs you download one by one appear here."),
      page: .clear
    ) {
      SongsHead(title: title, facts: [count(songs.count, "song")], songs: songs) {
        CoverView(id: songs.first?.coverArt, size: .large, corner: 26)
      }
    } options: {
    }
    .lit(by: .cover(songs.first?.coverArt))
  }
}

extension DownloadList {
  fileprivate var name: String? {
    switch kind {
    case .album: artist ?? "Album"
    case .playlist: "Playlist"
    case .songs: nil
    }
  }

  fileprivate var icon: ImageResource {
    switch kind {
    case .album: .disc3
    case .songs: .musicNote01
    case .playlist: .playlist01
    }
  }

  fileprivate var page: Page {
    switch kind {
    case .album: .album(.named(title, id: id))
    case .playlist: .playlist(.named(title, id: id))
    case .songs: .downloadedSongs
    }
  }
}
