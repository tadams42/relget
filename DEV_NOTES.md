# Dev notes

## Releasing new version

Run this in Claude Code:

```text
/release          # patch
/release minor    # or major, or an explicit version like 0.9.0
```

It commits pending work, updates the docs, runs the checks, bumps the version, tags, pushes, and
confirms that GitHub published the release. It doesn't ask for confirmation. The steps are in
[`.claude/skills/release/SKILL.md`](.claude/skills/release/SKILL.md), and all of them can also be
run by hand.

**Pushing a `v*` tag is what releases.** It starts `.github/workflows/release.yml`, which builds the
`musl` binary and creates the `GitHub` release. The release body is the `## vX.Y.Z (...)` section of
`CHANGELOG.md` and a **Full Changelog** comparison link. No CI runs on `main`, so run the checks
before pushing the tag.

Things to know when releasing by hand:

- `cargo xtask update-docs` needs a heading that is exactly `## unreleased` (lowercase, no trailing
  whitespace) in `CHANGELOG.md`. It overwrites everything in that section, so make manual edits
  after running it. `cargo release` renames the heading, so don't change it yourself.
- `cargo release` never pushes, because the workspace `Cargo.toml` sets `push = false`.
- `cargo release` creates lightweight tags, and `git push --follow-tags` skips those. Push the tag
  by name: `git push --atomic origin main vX.Y.Z`.

## `musl` build locally

```sh
sudo apt install musl-tools
rustup target add x86_64-unknown-linux-musl
```

and add this to `./cargo/config.toml`:

```toml
[target.x86_64-unknown-linux-musl]
# linker = "x86_64-linux-musl-gcc" or just "musl-gcc" on Linux hosts
linker = "musl-gcc"
```

Finally:

```sh
cargo build --release --target x86_64-unknown-linux-musl
```
