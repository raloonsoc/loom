import Foundation

public enum Crossfade {
  /// Short songs get a shorter overlap, so no more than a third of a song is spent fading.
  public static func length(
    chosen: TimeInterval, current: TimeInterval?, next: TimeInterval?
  ) -> TimeInterval {
    let known = [current, next].compactMap(\.self).filter { $0.isFinite && $0 > 0 }
    guard let shortest = known.min() else { return chosen }
    return min(chosen, shortest / 3)
  }

  /// The squares add up to one, so the music does not get quieter halfway.
  public static func volumes(at progress: Double) -> (leaving: Float, entering: Float) {
    let angle = Float(min(max(progress, 0), 1)) * .pi / 2
    return (cos(angle), sin(angle))
  }
}
