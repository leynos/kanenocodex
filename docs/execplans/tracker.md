# Play an adaptive tracker score

## Outcome and scope

Embed an original four-channel ProTracker module in the existing arcade
cabinet. Preserve the CPAL output path in the developer guide. Support only the
shipped score, with no external files, second device, or worker thread.

## Steps and acceptance

- [x] Write tests for real PCM, looping, pitch independence, and pause.
  Parse the module before playback and advance four one-shot voices from the
  audio clock. Check the asset independently with
  `ffprobe assets/merge-rush.mod`.
- [x] Drive tempo from wave and queue depth. Keep cue playback independent
  of music and test mute, pause, and restart through the mixer.
- [x] Document controls and limits. Run `make fmt check-fmt lint test`,
  `make test-ui test-workflow-contracts markdownlint nixie spelling`, and
  `cargo test desktop_playback -- --ignored` with a working desktop device.

## Decisions and progress

The baseline library tests passed. The existing mixer has one cue voice. A
separate row clock allows tempo changes without resampling the song.

## Outcome

The 32-bar module decodes independently with FFmpeg and loops in the cabinet.
The release window showed all three audio settings. The desktop test observed
non-zero callback output separately for music and cues. The automated checks do
not assess speaker volume or musical balance.
