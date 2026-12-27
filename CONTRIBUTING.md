# Contributing to Tê Tê

Thank you for taking a look. These rules apply to every change.

## Priorities

1. The safety of the user's data.
2. Clean code that is easy to read and change.
3. Speed and size.
4. New features.

When two of them pull in different directions, the higher one wins.

## Code

- **One responsibility each.** A module has one reason to change. If describing it takes an "and", split it.
- **The core does not know the operating system.** Windows, macOS and Linux live behind small traits.
- **Screens hold no rules.** A screen receives state and emits intent. It never reads the disk or decides what counts as junk.
- **Dependencies point one way:** interface, then application, then core.
- **Extend by adding, not by editing.** A new cleaning rule does not touch the others.
- **Use a pattern when it makes the code simpler.** Do not build abstractions for needs that do not exist yet.
- **Let types prevent mistakes.** An invalid state should not be representable.
- **Handle errors or pass them up.** No `unwrap`, `expect` or `panic!` outside tests.
- **No quick hacks.** No magic numbers, no sleeping until an error goes away, no silenced warnings.
- **Keep `unsafe` in the platform layer,** in small blocks, each with a `SAFETY` comment.
- **All visible text exists in English and Vietnamese,** written side by side, so that a missing translation does not compile.

## Deleting files

- Not knowing means not deleting. A read error, a denied permission or a timeout all count as not knowing.
- Every cleaning rule comes with at least two tests: one item it must accept and a similar one it must refuse.
- Tests only touch temporary folders that they created themselves.

## Git

- `main` always works. Changes arrive through a branch and a pull request.
- Branch names: `feat/…`, `fix/…`, `docs/…`, `chore/…`.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/), in English, in the imperative mood. One idea per commit.
- Keep pull requests small. Say what changed, why, and how you checked it.
- Never commit keys, passwords, scans of a personal computer or copyrighted sample files.

## Versions

Versions follow [Semantic Versioning](https://semver.org/). Both channels are tagged on `main`:

| Channel | Tag | Published as |
| --- | --- | --- |
| beta | `v1.2.3-beta.1` | pre-release, to try first |
| stable | `v1.2.3` | latest release, once a beta has held up |

## Releasing

1. Set the version in `Cargo.toml` and run `cargo check` so that `Cargo.lock` follows.
2. Add a section for that version to `CHANGELOG.md`.
3. Merge, then tag that commit: `v` followed by the version, for example `v0.1.0-beta.1`.
4. Push the tag. The release workflow tests, builds the Windows program and publishes it with its checksum. A version with a suffix is published as a pre-release.

## Before opening a pull request

These four commands must pass. CI runs the same ones.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```
