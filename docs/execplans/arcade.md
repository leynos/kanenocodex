# Build Kane no Codex

## Goal and scope

Replace the greeting with a local keyboard arcade game. There is no existing
game roadmap. Use the pinned nightly, a desktop GPU or software Vulkan, and
ALSA development headers on Linux. Exclude networking and saved accounts.

## Plan and acceptance

- [x] Write failing Rust cases for contaminated bundles and deadline loss.
  Implement deterministic four-lane review, escalating pressure and replay. Run
  `cargo test --offline`.
- [x] Connect the same rules to Pixels, keyboard events and embedded art.
  Apply Juice it or Lose it after rules pass. Check the window with
  `cargo run`. Enter starts, movement selects a lane, and one verdict consumes
  only its front request. Pause must stop deadlines.
- [x] Update guides and run `make fmt check-fmt lint test test-ui`,
  `make test-workflow-contracts` and `make markdownlint nixie spelling`. Record
  any host limitations. Retry each step after correcting failures.

## Decisions and progress

Use a fixed tick for reproducible deadlines. Keep device failures outside the
rules. The developer guide owns the render and audio boundaries. The template
test and doctest passed before replacement.

## Outcome

The release binary completed a 48-review shift with five hearts and 43,500
points. A local Xvfb check matched displayed sprites against the legend and
sent keyboard events through the window. Software Vulkan provided the display.
ALSA used a null output device, so speaker playback remains unverified. The
test suite covers missed deadlines, verdicts, pause, retry, coffee, sound
samples, and a perfect shift. No compile-time UI targets exist.
