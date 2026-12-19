# Contributing

Thank you for looking. A few things keep HashGentic trustworthy.

## Before a pull request

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` takes pictures of every screen at several widths. If your change alters how
something is drawn, the pictures change: look at each one, and accept it only when the new
picture is the one you meant (`cargo insta review`, or delete the old `.snap` and run
the tests again).

Run it for real, in a normal-width and a narrow terminal, for any change to the screen, the
keys or the agent loop. Say in the pull request what you tried.

## Rules the code keeps

- **Claims match code.** A line in the README or the docs that says the tool does
  something must point at code that does it. Change both in the same pull request.
- **One cell per character.** Marks on screen are plain characters (`#`, `›`, `─`, `[ ]`),
  so every column lines up on every terminal. No emoji anywhere.
- **Nothing leaves the computer** without the person turning it on.
- **The same on Linux, macOS and Windows.** Anything system-specific sits behind
  `cfg` and has a path for each system.

## Hooks

```bash
git config core.hooksPath .githooks
```

They refuse a commit that holds a key, a private note, build output or an oversized file.

## Every release

1. **Lead with the result.** Write a short headline, a hook someone can share and a working example they can try. Put the install commands near the top. Show what changed, the limits, signing status, digest checks, manual steps and links to the evidence. Use the [1.6.5 notes](docs/release-notes/v1.6.5.md) as a layout example.
2. **Create original SVG artwork for this version.** Start with a dark, gold-accented banner and a strip of verified figures. Add a divider and matching section marks. Write alt text, check contrast at narrow and wide widths in both themes, then commit the artwork separately. Pin every release image to its full commit ID.
3. **Audit the whole README before tagging.** Check claims, examples, permissions, installers, supported systems, links and screenshots. Regenerate the hero with `cargo test --locked --test readme_art draw_readme_hero -- --ignored --exact`. Clear the previous download table between its markers until measured sizes are available. Run `python3 scripts/check-release.py "$TAG"` with the intended tag.
4. **Refresh the README after publication.** Run `python3 scripts/check-release.py "$TAG" --refresh-readme` on the release branch with the published tag. Check the full README again against the shipped binaries, correct stale information, and run `python3 scripts/check-release.py "$TAG" --published`. Review and push the signed documentation update. Verify the live notes, images, downloads and installation before announcing the release.

## Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
