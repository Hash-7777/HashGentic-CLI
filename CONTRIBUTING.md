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

## Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
