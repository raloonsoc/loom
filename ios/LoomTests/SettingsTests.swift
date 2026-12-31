import Foundation
import Testing

@testable import Loom

/// Forgets everything, so that the tests do not touch what was chosen in the simulator.
nonisolated final class MemoryDefaults: UserDefaults {
  private nonisolated(unsafe) var values: [String: Any] = [:]

  override func object(forKey name: String) -> Any? { values[name] }
  override func set(_ value: Any?, forKey name: String) { values[name] = value }
}

extension AppTests {
  @MainActor
  final class SettingsTests {
    @Test func whatIsChosenIsThereTheNextTime() {
      let defaults = MemoryDefaults()
      let settings = Settings(defaults)
      #expect(settings.crossfade == 0 && settings.wifiQuality == 0 && settings.patience == 15)
      #expect(settings.balancesShuffle && settings.levelsVolume && settings.skipsWhenOffline)
      #expect(settings.updatesDownloads && !settings.downloadsOnMobile)
      #expect(settings.appearance == .system && settings.albumLayout == .grid)
      settings.crossfade = 6
      settings.mobileQuality = 128
      settings.levelsVolume = false
      settings.appearance = .dark
      settings.albumLayout = .list
      let later = Settings(defaults)
      #expect(later.crossfade == 6 && later.mobileQuality == 128 && !later.levelsVolume)
      #expect(later.appearance == .dark && later.balancesShuffle && later.albumLayout == .list)
    }
  }
}
