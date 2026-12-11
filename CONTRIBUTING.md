# Contributing to SAS Planet Linux

Thanks for your interest in contributing! Bug reports, feature requests,
documentation fixes, testing, and code are all welcome.

## Ways to contribute

- **Report a bug** — open an issue using the bug report template.
- **Request a feature** — open an issue using the feature request template.
- **Improve documentation** — the README, the
  [user guide](docs/user-guide.md), and code comments all benefit from
  corrections and clearer explanations.
- **Submit code** — open a pull request (see below).
- **Test** — build on your distribution/hardware and report what works and
  what doesn't.

## Getting started (code)

```bash
git clone https://github.com/darrenedward/sas-planet-linux.git
cd sas-planet-linux
cargo build --release
cargo run --release        # or: cargo run --release -- --gps-sim
cargo test
```

A Rust toolchain is required; on some distributions you may also need the
usual X11/Wayland development libraries required by egui/eframe.

## Pull request guidelines

- Keep pull requests **small and focused** — one topic per PR. Large changes
  are hard to review and hard to revert; split by dependency order
  (types/modules first, UI/pages last) when a change spans several areas.
  Each PR should build and pass tests on its own. Pure renames/moves and
  generated files are fine at any size if called out in the PR description.
- Run `cargo test` (and `cargo fmt` for your changes) before submitting, and
  mention the results in the PR description.
- Follow the existing commit-message style: a short imperative subject with a
  prefix such as `feat:`, `fix:`, `docs:`, or `chore:`.
- Keep new files focused and reasonably sized; prefer adding a module in a
  fitting directory over growing an already-large file. UI-heavy areas are
  split by panel/tab where practical.
- Before removing existing code, check what uses it and why it was added — it
  may be incomplete work-in-progress rather than dead code.
- Add or update tests for behaviour changes where practical.

## What not to commit

Please do not commit any of the following — `.gitignore` already excludes the
common cases, but check your file list before pushing:

- Map/chart data: chart packs (`.mbtiles`), map definition folders, stitched
  chart images, or any downloaded tiles
- Databases and caches (`.sqlite*`, `.db`, tile caches)
- Secrets or credentials of any kind (tokens, API keys, private keys), local
  config files, or `.env` files
- Personal paths, usernames, or private location data in docs, tests, or
  example configs
- Build artefacts (`target/`), logs, editor/OS files, or local tooling output

## Reporting bugs

Please include:

- Your distribution, desktop environment (X11/Wayland), and how you built or
  installed the app
- The exact steps to reproduce, and what you expected vs. what happened
- Relevant log output — **with personal data redacted** (no tokens,
  credentials, home-directory paths, or precise private locations)
- A screenshot if it helps describe a UI or rendering problem

Feature requests: describe the problem you want to solve, how the original
SAS.Planet handles it (if applicable), and any workaround you currently use.

## Maintainers: chart catalogue release check

The built-in official-chart catalogues (`src/catalog.rs`) are data the
project must keep correct: users should be able to pick a source and have
the download simply work. Before each release, run the live validation:

```bash
cargo test live_catalogues -- --ignored
```

It fetches every enabled catalogue and checks its first chart zip is
reachable. If a source fails, fix its entry; if it cannot be fixed yet,
disable it in `DISABLED_CHART_SOURCES` with the reason and add a note to
`WISHLIST.md` describing the work needed. Never ship a source that fails
validation as if it were downloadable.

## License

By contributing, you agree that your contributions are licensed under the
GPL-3.0-or-later license (see [LICENSE](LICENSE)).
