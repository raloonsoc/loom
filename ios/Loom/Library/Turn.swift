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
}
