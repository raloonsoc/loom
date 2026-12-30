import CoreTransferable
import LoomCore
import SwiftUI
import UniformTypeIdentifiers

/// The picture to share, with everything in it.
struct RecapPoster: View {
  let recap: Recap
  /// By their id. They have to be here already: a picture cannot wait for them.
  let pictures: [String: UIImage]

  static func covers(of recap: Recap) -> [String] {
    let all = recap.covers
    return all.count < 4 ? [] : Array(all.prefix(all.count >= 8 ? 8 : 4))
  }

  var body: some View {
    let covers = Self.covers(of: recap)
    VStack(alignment: .leading, spacing: 0) {
      Grid(horizontalSpacing: 0, verticalSpacing: 0) {
        ForEach(Array(stride(from: 0, to: covers.count, by: 4)), id: \.self) { row in
          GridRow { ForEach(covers[row..<row + 4], id: \.self) { cover($0) } }
        }
      }
      VStack(alignment: .leading, spacing: 0) {
        Text(String(recap.year)).font(.system(size: 60, weight: .bold)).kerning(-2)
          .foregroundStyle(.white)
        HStack(alignment: .top, spacing: 12) {
          names("Top artists", recap.artists)
          names("Top songs", recap.songs.map(\.song.title))
        }
        .padding(.top, 10)
        HStack {
          Text(count(recap.minutes, "minute"))
          Spacer()
          Text("Loom")
        }
        .font(.body.weight(.semibold))
        .padding(.top, 14)
      }
      .padding(18)
    }
    .foregroundStyle(Color.deep)
    .background(Color.loom)
  }

  private func cover(_ id: String) -> some View {
    Color.deep.opacity(0.2)
      .overlay {
        if let picture = pictures[id] { Image(uiImage: picture).resizable().scaledToFill() }
      }
      .aspectRatio(1, contentMode: .fit)
      .clipped()
  }

  private func names(_ title: String, _ names: [String]) -> some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(title).font(.body.weight(.semibold))
      ForEach(Array(names.enumerated()), id: \.offset) { Text($1).font(.subheadline) }
    }
    .lineLimit(1)
    .frame(maxWidth: .infinity, alignment: .leading)
  }
}

/// The poster as a file. It is only drawn when someone shares it.
struct RecapPicture: Transferable {
  let recap: Recap
  let pictures: [String: UIImage]

  static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .png) { try await $0.png() }
      .suggestedFileName { "loom-\($0.recap.year).png" }
  }

  @MainActor func png() throws -> Data {
    let poster = RecapPoster(recap: recap, pictures: pictures)
      .frame(width: 360).dynamicTypeSize(.large)
    let renderer = ImageRenderer(content: poster)
    renderer.scale = 3
    guard let data = renderer.uiImage?.pngData() else { throw CocoaError(.fileWriteUnknown) }
    return data
  }
}
