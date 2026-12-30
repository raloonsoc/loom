import Testing

/// One test at a time: on a slow computer the others would keep the player waiting.
@Suite(.serialized) enum AppTests {}
