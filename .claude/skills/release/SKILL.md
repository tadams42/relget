---
name: release
description: Release relget. Commit pending work, regenerate docs, verify, bump, tag, push, and confirm that GitHub Actions built and published the release.
argument-hint: "patch | minor | major | X.Y.Z (default: patch)"
disable-model-invocation: true
allowed-tools: Bash(cargo release *), Bash(cargo xtask update-docs), Bash(gh run list *), Bash(gh run watch *), Bash(gh run view *), Bash(gh release view *)
---

Release `relget`. Argument: `$ARGUMENTS` (`patch`, `minor`, `major` or an explicit `X.Y.Z`. Empty
means `patch`).

Do the steps in order, from the workspace root. Running this command is the go-ahead for all of
them, including `git push`, so don't ask for confirmation. Stop and report only where a step says
**stop**.

Pushing the tag in step 5 publishes the release. No CI runs on `main`, so step 3 is the only check
before that.

Shell variables don't survive between Bash calls. Replace `X.Y.Z` in the commands below with the
actual version.

## 1. Pre-flight

- `git branch --show-current` must be `main`, otherwise **stop**.
- `git config user.email` must be the personal address used by earlier commits
  (`git log -5 --format=%ae`), otherwise **stop**.
- `git fetch origin`. If `main` is behind `origin/main` or has diverged, **stop**. Being ahead is
  normal: those commits are part of the release.
- `gh auth status` must succeed, otherwise **stop** and ask the user to run `! gh auth login`.
- `git status --short`. Commit changes that clearly belong to the release as their own commits,
  following "Code conventions" in `CLAUDE.md`. If any look unrelated or unfinished, **stop** and
  list them.

## 2. Docs and version

```sh
cargo xtask update-docs
git diff
```

This regenerates `SUPPORTED_APPS.md` and rewrites the whole `## unreleased` section of
`CHANGELOG.md` from commit subjects since the last tag. If the diff removes text that somebody wrote
by hand in that section, put the text back.

- Never rename or edit the `## unreleased` heading. `cargo release` does that.
- If the section is empty, **stop**: there is nothing to release.
- If anything changed, commit `CHANGELOG.md` and `SUPPORTED_APPS.md` as
  `build: updated docs for next release`. The `build:` prefix keeps the commit out of the changelog.

Preview the bump. This is a dry run and changes nothing:

```sh
cargo release patch    # or minor, major, X.Y.Z
```

Take the new version from its `Upgrading relget from ... to ...` line. The warning about skipping
`xtask` is expected. The tag `vX.Y.Z` must not exist locally (`git tag -l vX.Y.Z`) or on GitHub
(`git ls-remote --tags origin vX.Y.Z`), otherwise **stop**.

## 3. Verify

```sh
cargo +nightly fmt --all --check
cargo clippy --no-deps --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked --target x86_64-unknown-linux-musl
```

The last command is the build that GitHub Actions runs. It uses its own target directory, so run it
in parallel with the others. Its setup is in `DEV_NOTES.md`, "`musl` build locally".

Clippy warnings block the release. A Rust update can add lints that fail on unchanged code. Fix a
failure when its cause is clear and the fix is small, in its own commit, then repeat steps 2 and 3.
Otherwise **stop**.

## 4. Bump, commit and tag

```sh
cargo release X.Y.Z --execute --no-confirm
git show --stat HEAD
git rev-parse HEAD 'vX.Y.Z^{commit}'
```

This bumps the version, puts the `## vX.Y.Z (date)` heading under `## unreleased` in
`CHANGELOG.md`, commits `build: bumped version to vX.Y.Z` and creates the lightweight tag `vX.Y.Z`.
It doesn't push.

The commit must touch exactly `CHANGELOG.md`, `Cargo.lock` and `relget/Cargo.toml`, and both hashes
must be equal. If not, **stop**. Nothing is pushed yet, so the commit and tag can be redone.

Don't run `cargo xtask update-docs` after this commit.

## 5. Push

```sh
git push --atomic origin main vX.Y.Z
```

Name the tag. `--follow-tags` skips lightweight tags. Never use `--force` or `--tags`.

The tag starts `.github/workflows/release.yml`, which builds the binary and creates the GitHub
release. Don't create the release yourself.

## 6. Confirm the release

```sh
gh run list --workflow release.yml --branch vX.Y.Z --limit 1 --json databaseId,headSha,status,conclusion
gh run watch <databaseId> --exit-status
```

The run can take a few seconds to appear in the list. `headSha` must be the release commit. The run
takes about two minutes, so give the watch command a long enough timeout.

If the run fails for a temporary reason, use `gh run rerun <databaseId> --failed` and watch it again.
Otherwise **stop** and report the output of `gh run view <databaseId> --log-failed`. Don't move or
delete the pushed tag without asking.

A passing run isn't enough. Check what it published:

```sh
gh release view vX.Y.Z --json url,isDraft,isPrerelease,body,assets
gh release view --json tagName --jq .tagName
dir=$(mktemp -d)
gh release download vX.Y.Z --pattern relget-x86_64-unknown-linux-musl.tar.gz --output - | tar xz -C "$dir"
"$dir/relget" --version
```

- `isDraft` and `isPrerelease` must be `false`.
- `body` must hold this version's changelog entries and a **Full Changelog** link from the previous
  tag. The workflow doesn't fail when it finds no entries. It publishes a release without them.
- The second command must print `vX.Y.Z`, which means GitHub shows it as the latest release.
- The downloaded binary must print `relget X.Y.Z`.

If any check fails, **stop** and report it.

## 7. Report

Give the old and new version, the release commit hash, the link to the GitHub release, and its
changelog entries.
