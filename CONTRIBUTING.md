# Contributing

Bug reports, ideas and pull requests are welcome.

## Report a wrong result

Real item text is the most useful thing you can send. Copy the item in game with `Ctrl+C` and paste it into a [bug report](https://github.com/instylevii/exile-workbench/issues/new/choose), along with what you expected.

## Change the code

1. Open an issue first for anything bigger than a small fix, so we can agree on the approach.
2. Set up the project using the steps in the [README](README.md#develop).
3. Read [AGENTS.md](AGENTS.md). Its layout notes and rules apply to people as well as AI assistants.
4. Add a test for any change to item rules.
5. Add a line to [CHANGELOG.md](CHANGELOG.md) if users would notice the change.
6. Before opening a pull request, run:

   ```
   npm run build
   npm test
   cargo fmt --all --manifest-path src-tauri/Cargo.toml
   cargo clippy --workspace --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
   ```

## What won't be accepted

Anything that breaks [GGG's third-party rules](https://www.pathofexile.com/developer/docs#policy): sending input to the game, reading its memory, automating play, or using undocumented endpoints.

By contributing, you agree to release your work under the [MIT licence](LICENSE).
