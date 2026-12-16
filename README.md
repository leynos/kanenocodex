# Kane no Codex

*Four AI assistants, 48 pull requests, and a strict policy on pelicans.*

You're the senior developer on the late shift. Codex, Gemini, DeepSeek, and
Claude are all shipping at once. You've got five hearts and a mug of coffee to
get the queue down to zero.

______________________________________________________________________

## Why Kane no Codex?

The question behind this GPT-6.3 Astra demo was how far one prompt could take a
1990s arcade game built with Rust and `pixels`. The brief called for sprite and
tile graphics, a thoroughly overworked developer, and the *Juice It or Lose It*
skill (`juice-it-or-lose-it`) to give each verdict a bit of punch.

There was very little refinement after that first prompt. The two main
follow-ups were fixing sound playback on WSLg and adding an original
four-channel tracker soundtrack.

______________________________________________________________________

## Quick start

Install Rust with `rustup` and open a terminal in the repository root. The
project pins its nightly toolchain in
[`rust-toolchain.toml`](rust-toolchain.toml). On Linux, install Clang, `mold`,
`pkg-config`, and the ALSA development headers (`libasound2-dev` on Ubuntu).

```bash
cargo run --release
```

Press **Enter** to clock in. Use **Up** and **Down** to select a lane. Look at
the three tiles in the gold outline. If any one of them matches the strip along
the bottom, press **X** to reject. Otherwise, press **Z** to merge.

![Reject the highlighted Codex PR because it contains a bell](docs/gameplay.png)

______________________________________________________________________

## Features

- **Three waves of reviews.** Watch for bells, goblins, recursive
  self-improvement, shogoths, pelicans, and purple cards.
- **Arcade feedback.** Sparks fly and the pitch climbs as you chain correct
  calls. A mistake jolts the belts and costs a heart.
- **Coffee breaks.** Six correct calls earn three seconds of frozen
  deadlines. Press **Space** and keep reviewing.
- **Adaptive music.** [Merge Rush](assets/merge-rush.mod) speeds up as the
  queue grows. Press **N** for effects only or **M** for silence.

______________________________________________________________________

## Learn more

- [Users' guide](docs/users-guide.md) covers controls, scoring, and audio.
- [Developers' guide](docs/developers-guide.md) explains the game loop,
  renderer, and tracker player.
- [Documentation index](docs/contents.md) links to the implementation plans
  and engineering guides.

______________________________________________________________________

## Licence

Kane no Codex is available under the [ISC licence](LICENSE).

______________________________________________________________________

## Contributing

Contributions are welcome. See [AGENTS.md](AGENTS.md) for the project's coding
conventions and checks.
