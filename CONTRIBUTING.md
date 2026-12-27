# Contributing to Arc

Thank you for helping make Arc better!

## Before you start

- **Found a bug?** [Open an issue](https://github.com/Muhammad-Owais-Warsi/arc/issues) with your system, your Arc version, and the steps that cause it. Remove tokens and passwords from anything you paste.
- **Fixing a small bug or the docs?** Go ahead and open a pull request.
- **Want to add a feature?** Open an issue first, so we can agree on it before you spend time on the code.

New here? Look for [good first issues](https://github.com/Muhammad-Owais-Warsi/arc/issues?q=is%3Aissue%20state%3Aopen%20label%3A%22good%20first%20issue%22) and [issues that need help](https://github.com/Muhammad-Owais-Warsi/arc/issues?q=is%3Aissue%20state%3Aopen%20label%3A%22help%20wanted%22).

### We love pull requests that

- Fix a bug, with a test that fails without the fix
- Make something that exists work better, or on more systems
- Improve the docs

### We probably won't merge

- Large features nobody has discussed
- Big refactors, or style changes that don't affect how Arc works
- Code its author can't explain

## Running Arc

[Build Arc](README.md#building-arc), then start it with:

```bash
cargo run
```

This copy keeps its own settings and workspaces, so it won't touch an installed Arc.

Run the tests with:

```bash
cargo test --test "*"
```

A plain `cargo test` also tries to build tests for the app itself, which takes extremely long.

## Writing code

- **Match the rest of Arc.** New screens should look and behave like the ones already there.
- **Only send work that's yours to share.** Don't copy code or artwork from other apps.
- **Use theme colours.** Never write a fixed colour in the app, so every theme keeps working.
- **Keep modules small.** Put logic that doesn't need a window in its own file, so it can be tested.
- **Let names explain the code.** If a line needs a comment, try a clearer name first.
- **Protect secrets.** Passwords and tokens must never reach logs, error messages or agents.

## Opening a pull request

- Try your change in the app first.
- Keep each pull request about one thing.
- Say what changed and how you checked it.
- For anything visible, add a screenshot in a light and a dark theme.
- Fill in the release notes at the end of the description: one line per change people will notice, starting with New:, Better: or Fixed:, or N/A for changes nobody will see. These lines go into What's New, with your name, when the next version ships.

A pull request may still be declined if it doesn't fit where Arc is going. Asking first is the best way to avoid that.

## Using AI

AI tools are welcome. You're still responsible for the result, so read it, test it, and be ready to explain it. Please write issues, descriptions and replies in your own words. Pull requests opened by agents with nobody behind them will be closed.

## License

By contributing, you agree that your work is licensed under [Apache 2.0](LICENSE), like the rest of Arc.
