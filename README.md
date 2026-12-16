# Kane no Codex

Codex, Gemini, DeepSeek, and Claude have opened 48 pull requests. You have five
hearts, one coffee mug, and a strict policy on pelicans.

![Reviewing a Codex pull request with a suspicious bell](docs/gameplay.png)

Run `cargo run --release` and press Enter. Use Up and Down to select a lane, X
to reject anything in the hazard strip, and Z to merge clean work. Six correct
calls charge a three-second coffee break. Hit Space to take it.

The original [Merge Rush](assets/merge-rush.mod) soundtrack runs on four
tracker channels. The longer your queue gets, the faster it plays. Press N for
effects only, or M for silence.

See the [user guide](docs/users-guide.md) for build prerequisites, controls,
and scoring.

This project relies on the Polonius alpha borrow checker, the default on the
dated nightly pinned in `rust-toolchain.toml`. See
[the Polonius policy](docs/polonius.md) for the compiler and API contract.

## Documentation

- [Documentation contents](docs/contents.md)
- [User guide](docs/users-guide.md)
- [Developer guide](docs/developers-guide.md)
