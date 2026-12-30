/// One thing at a time, each to its end even if the screen that asked for it is gone.
final class Turn {
  private var last: Task<Void, Never>?

  func callAsFunction(_ work: @escaping () async -> Void) async {
    let before = last
    let task = Task {
      await before?.value
      await work()
    }
    last = task
    await task.value
  }

  /// The same for what can fail. The next one starts anyway.
  func callAsFunction<Answer: Sendable>(
    _ work: @escaping () async throws -> Answer
  ) async throws -> Answer {
    let before = last
    let task = Task {
      await before?.value
      return try await work()
    }
    last = Task { _ = try? await task.value }
    return try await task.value
  }
}
