import SwiftUI

/// What someone has chosen on this phone, for all the accounts. Whoever depends on something here watches
/// it, so that every change is noticed at once.
@Observable
final class Settings {
  enum Appearance: String, CaseIterable { case system, light, dark }
  enum AlbumLayout: String, CaseIterable { case grid, list }

  /// Seconds that a song overlaps the next one.
  var crossfade: Int { didSet { keep(crossfade, Key.crossfade) } }
  var balancesShuffle: Bool { didSet { keep(balancesShuffle, Key.balancesShuffle) } }
  var levelsVolume: Bool { didSet { keep(levelsVolume, Key.levelsVolume) } }
  /// Seconds before giving up on a lost connection.
  var patience: Int { didSet { keep(patience, Key.patience) } }
  var skipsWhenOffline: Bool { didSet { keep(skipsWhenOffline, Key.skipsWhenOffline) } }
  /// In kbps. Zero for the original file.
  var wifiQuality: Int { didSet { keep(wifiQuality, Key.wifiQuality) } }
  var mobileQuality: Int { didSet { keep(mobileQuality, Key.mobileQuality) } }
  var appearance: Appearance { didSet { keep(appearance.rawValue, Key.appearance) } }
  var albumLayout: AlbumLayout { didSet { keep(albumLayout.rawValue, Key.albumLayout) } }
  /// Off until someone wants it: music is a lot of data.
  var downloadsOnMobile: Bool { didSet { keep(downloadsOnMobile, Key.downloadsOnMobile) } }
  /// The new songs of a downloaded playlist download too.
  var updatesDownloads: Bool { didSet { keep(updatesDownloads, Key.updatesDownloads) } }

  @ObservationIgnored private let defaults: UserDefaults

  private enum Key: String {
    case crossfade, balancesShuffle, levelsVolume, patience, skipsWhenOffline, wifiQuality
    case mobileQuality, appearance, albumLayout, updatesDownloads
    case downloadsOnMobile = "downloadsUseMobileData"
  }

  init(_ defaults: UserDefaults = .standard) {
    self.defaults = defaults
    func kept<Value>(_ key: Key, or usual: Value) -> Value {
      defaults.object(forKey: key.rawValue) as? Value ?? usual
    }
    crossfade = kept(.crossfade, or: 0)
    balancesShuffle = kept(.balancesShuffle, or: true)
    levelsVolume = kept(.levelsVolume, or: true)
    patience = kept(.patience, or: 15)
    skipsWhenOffline = kept(.skipsWhenOffline, or: true)
    wifiQuality = kept(.wifiQuality, or: 0)
    mobileQuality = kept(.mobileQuality, or: 0)
    appearance = Appearance(rawValue: kept(.appearance, or: "")) ?? .system
    albumLayout = AlbumLayout(rawValue: kept(.albumLayout, or: "")) ?? .grid
    downloadsOnMobile = kept(.downloadsOnMobile, or: false)
    updatesDownloads = kept(.updatesDownloads, or: true)
  }

  private func keep(_ value: Any, _ key: Key) { defaults.set(value, forKey: key.rawValue) }
}

extension Settings.Appearance {
  /// Nil to follow the system.
  var scheme: ColorScheme? {
    switch self {
    case .system: nil
    case .light: .light
    case .dark: .dark
    }
  }
}
