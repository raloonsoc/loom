import Testing

@testable import LoomCore

struct ServerAddressTests {
  @Test(arguments: [
    (" 10.0.0.2:4533/ ", "http://10.0.0.2:4533/"),
    ("music.example.com", "http://music.example.com/"),
    ("https://music.example.com/", "https://music.example.com/"),
    ("https://example.com/music/rest", "https://example.com/music/"),
    ("https://example.com/music/rest/", "https://example.com/music/"),
    ("HTTPS://example.com", "https://example.com/"),
    ("http://[::1]:4533", "http://[::1]:4533/"),
  ])
  func readsWhatPeopleType(typed: String, expected: String) {
    #expect(ServerAddress(typed)?.url.absoluteString == expected)
  }

  @Test(arguments: ["", "  ", "/", "http:", "https://", "ftp://example.com", "not a server"])
  func refusesWhatIsNotAServer(typed: String) {
    #expect(ServerAddress(typed) == nil)
  }
}
