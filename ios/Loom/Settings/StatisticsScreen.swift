import LoomCore
import SwiftUI

/// What was played most.
struct StatisticsScreen: View {
  private enum Period: String, CaseIterable {
    case week = "7 days"
    case month = "30 days"
    case year = "This year"

    var start: Date {
      let today = LocalDate(.now, in: .current)
      let first =
        switch self {
        case .week: today.adding(days: -6)
        case .month: today.adding(days: -29)
        case .year: LocalDate(today.year, 1, 1)
        }
      return first.start(in: .current)
    }
  }

  /// When any of it changes, they are worked out again.
  private struct Asked: Equatable {
    let period: Period
    let changes: Int
  }

  @Environment(Plays.self) private var plays
  @Environment(Library.self) private var library
  @State private var period = Period.week
  @State private var stats: Stats?

  var body: some View {
    let stats = stats
    List {
      Group {
        Picker("Period", selection: $period) {
          ForEach(Period.allCases, id: \.self) { Text($0.rawValue) }
        }
        .pickerStyle(.segmented)
        if let stats {
          if stats.minutes == 0, stats.plays == 0 {
            GapView(gap: .empty("Nothing yet. What you play in Loom will be counted here."))
          } else {
            HStack(spacing: 12) {
              figure(hours(stats.minutes * 60), "listened")
              figure(
                stats.plays.formatted(), stats.plays == 1 ? "song played" : "songs played")
            }
            ranking("Top songs", stats.songs, icon: "music.note")
            ranking("Top artists", stats.artists, icon: "person.fill", corner: 22) {
              .artist(.named($0.title, id: $0.id))
            }
            ranking("Top albums", stats.albums, icon: "square.stack") {
              .album(.named($0.title, id: $0.id))
            }
          }
        }
      }
      .bareRow()
    }
    .bareList()
    .navigationTitle("Statistics")
    .navigationBarTitleDisplayMode(.inline)
    .task(id: Asked(period: period, changes: plays.changes)) {
      let from = Int(period.start.timeIntervalSince1970 * 1000)
      let new = await Self.stats(await plays.since(from), library.index)
      if !Task.isCancelled { self.stats = new }
    }
  }

  @concurrent private static func stats(
    _ plays: [PlayRecord], _ index: CatalogIndex?
  ) async -> Stats {
    Stats(plays) { index?.albumOf($0) ?? $0 }
  }

  private func figure(_ value: String, _ label: String) -> some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(value).font(.title2.bold()).minimumScaleFactor(0.6).lineLimit(1)
      Text(label).font(.subheadline).foregroundStyle(Color.muted)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(16)
    .background(Color.surface, in: .rect(cornerRadius: 16))
    .accessibilityElement(children: .combine)
  }

  @ViewBuilder private func ranking(
    _ title: String, _ all: [Stats.Ranked], icon: String, corner: CGFloat = 6,
    page: ((Stats.Ranked) -> Page)? = nil
  ) -> some View {
    if !all.isEmpty {
      ListTitle(title)
      ForEach(Array(all.enumerated()), id: \.element.id) { place, one in
        let label = row(one, place: place + 1, icon: icon, corner: corner)
        if let page, isInLibrary(one.id) {
          NavigationLink(value: page(one)) { label }.rowLink()
        } else {
          label
        }
      }
    }
  }

  private func row(
    _ one: Stats.Ranked, place: Int, icon: String, corner: CGFloat
  ) -> some View {
    HStack(spacing: 10) {
      Text("\(place)").font(.subheadline.monospacedDigit()).foregroundStyle(Color.muted)
        .frame(minWidth: 22)
      RowLabel(title: one.title, note: one.subtitle, end: count(one.plays, "play")) {
        CoverView(id: one.cover, corner: corner, icon: icon)
      }
    }
    .accessibilityElement(children: .combine)
  }
}
