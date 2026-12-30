import Foundation

/// A day of the calendar, wherever it is.
public struct LocalDate: Hashable, Comparable, Codable, Sendable {
  public let year: Int
  public let month: Int
  public let day: Int

  private static let secondsPerDay = 86_400

  public init(_ year: Int, _ month: Int, _ day: Int) {
    self.year = year
    self.month = month
    self.day = day
  }

  /// The day it is in `timeZone` at `date`.
  public init(_ date: Date, in timeZone: TimeZone) {
    self.init(sinceEpoch: Self.parts(date, in: timeZone).day)
  }

  /// By how many days have passed since 1 January 1970.
  init(sinceEpoch days: Int) {
    // Counts in eras of 400 years, each starting on 1 March, so that leap days come last.
    let shifted = days + 719_468
    let era = shifted.dividedDown(by: 146_097)
    let dayOfEra = shifted - era * 146_097
    let yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
    let dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
    let shiftedMonth = (5 * dayOfYear + 2) / 153
    let month = shiftedMonth < 10 ? shiftedMonth + 3 : shiftedMonth - 9
    self.init(
      yearOfEra + era * 400 + (month <= 2 ? 1 : 0), month,
      dayOfYear - (153 * shiftedMonth + 2) / 5 + 1)
  }

  /// In days since 1970.
  public var sinceEpoch: Int {
    let year = month <= 2 ? year - 1 : year
    let era = year.dividedDown(by: 400)
    let yearOfEra = year - era * 400
    let dayOfYear = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1
    return era * 146_097 + yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear - 719_468
  }

  /// Sunday is 0.
  var weekday: Int { (sinceEpoch + 4).remainder(dividingBy: 7) }

  public func adding(days: Int) -> LocalDate { LocalDate(sinceEpoch: sinceEpoch + days) }

  public func start(in timeZone: TimeZone) -> Date {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = timeZone
    let parts = DateComponents(year: year, month: month, day: day)
    // Every day exists in this calendar, so there is always a date.
    return calendar.date(from: parts) ?? .distantPast
  }

  /// The day since 1970 and the hour it is in `timeZone` at `date`.
  static func parts(_ date: Date, in timeZone: TimeZone) -> (day: Int, hour: Int) {
    let seconds =
      Int(date.timeIntervalSince1970.rounded(.down)) + timeZone.secondsFromGMT(for: date)
    let day = seconds.dividedDown(by: secondsPerDay)
    return (day, (seconds - day * secondsPerDay) / 3600)
  }

  public static func < (a: LocalDate, b: LocalDate) -> Bool {
    (a.year, a.month, a.day) < (b.year, b.month, b.day)
  }
}

extension Int {
  /// Also below zero, where `/` goes up.
  func dividedDown(by divisor: Int) -> Int {
    (self - remainder(dividingBy: divisor)) / divisor
  }

  /// Never negative, unlike `%`.
  func remainder(dividingBy divisor: Int) -> Int {
    let rest = self % divisor
    return rest < 0 ? rest + divisor : rest
  }
}
