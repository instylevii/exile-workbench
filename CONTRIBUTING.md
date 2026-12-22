# Contributing

Bug reports, ideas and pull requests are welcome.

## Report a wrong result

Include the item text where possible. Copy the item in game with `Ctrl+C` and paste it into a [bug report](https://github.com/instylevii/exile-workbench/issues/new/choose), and describe the expected result.

## Change the code

1. For anything beyond a small fix, open an issue first to agree on the approach.
2. Set up the project using the steps in the [README](README.md#development).
3. Read [AGENTS.md](AGENTS.md). Its layout notes and rules apply to people as well as AI assistants.
4. Add a test for any change to item rules or how the app behaves.
5. Add a line to [CHANGELOG.md](CHANGELOG.md) if users would notice the change.
6. Before opening a pull request, run:

   ```
   npm run format
   npm run test:all
   ```

   The tests run the app against stand-ins for every website. They use the clipboard and briefly show the overlay. `npm run test:live` is separate: it makes one search on the real trade site, which counts against your own search limit, so it is only needed before a release.

## What will not be accepted

Changes that break [GGG's third-party rules](https://www.pathofexile.com/developer/docs#policy): sending input to the game, reading its memory, automating play, or using undocumented endpoints.

By contributing, you agree to release your work under the [MIT licence](LICENSE).
