# Dev notes

## Contributing a new app

Each supported app is described by a single JSONC file in the source tree. No Rust code is
required — the registry file is all you need.

### File location

```
relget/src/registry/data/<first-letter-of-id>/<app-id>.jsonc
```

For example: `relget/src/registry/data/b/bat.jsonc`. The file name (without `.jsonc`) must match the `id`
field and must be globally unique in the registry.

### Registry file structure

```jsonc
{
  // Required. Must match the filename (without .jsonc) and be globally unique.
  "id": "myapp",

  // Required. Must match a category id in `relget/src/registry/data/categories.jsonc`.
  "category_id": "files",

  // Optional but encouraged.
  "description": "One-line description of what the app does",

  // Forge URL. Determines which API client is used automatically:
  // github.com → GithubClient, codeberg.org → CodebergClient, gitlab.com → GitlabClient
  "url": "https://github.com/owner/myapp",

  // Optional. Ids of apps this app shares binary names with — see "conflicts" below.
  // "conflicts": ["myapp-all"],

  // One entry per binary that gets installed. At least one entry required.
  "binaries": [
    {
      "id": 1,              // Numeric id; referenced by shell_completions[].binary_id
                            // and man_pages[].binary_id entries.
      "name": "myapp",     // Name the binary is installed under, in <prefix>/bin. Also the
                            // first path looked for inside a downloaded asset.
      // Optional. Extra paths to look for inside a downloaded asset, tried in order after
      // "name", for projects whose archive member isn't named after the binary. The binary
      // is still installed as "name". Order matters: lookup falls back to base-name
      // matching, so a later entry can collide with a man page or completion script
      // shipped alongside the executable.
      // "archive_paths": ["myapp_linux_amd64"],
      "version_cmdline": "--version", // Arg(s) to pass to get the version string.
                            // Try --version, then version (subcommand), then -v.
      "is_main": true       // Exactly one binary must be true. Its version is used for
                            // update checks and its name is the app's main exe name.
    }
    // Additional binaries (e.g. "uvx", "hurlfmt") follow the same shape with is_main: false.
  ],

  // One entry per release artifact to download. At least one entry required.
  "assets": [
    {
      "id": 1,              // Numeric id; referenced by shell_completions[].asset_id
                            // and man_pages[].asset_id entries.
      "type": "archive",   // "archive" (tar/zip), "deb", or "binary" (raw executable).
      // Matching conditions — all specified conditions must hold simultaneously.
      // Use the minimum set needed to uniquely identify the asset.
      "contains": "x86_64-unknown-linux-musl",
      "ends_with": ".tar.gz"
      // Other matchers: "starts_with", "not_contains", "equals".
      // Special sentinel: "equals": "tarball" downloads the repo source tarball.
    }
  ],

  // One entry per (shell, binary) completion pair. Empty array if none.
  "shell_completions": [
    // Option A: binary generates it on stdout.
    { "shell": "bash", "self_generated": { "binary_id": 1, "command": "completions bash" } },
    { "shell": "zsh",  "self_generated": { "binary_id": 1, "command": "completions zsh" } },
    { "shell": "fish", "self_generated": { "binary_id": 1, "command": "completions fish" } }
    // Option B: extract a file from a downloaded asset.
    // { "shell": "zsh", "extracted": { "asset_id": 1, "path": "_myapp" } }
  ],

  // One entry per man page. Empty array if none.
  "man_pages": [
    // Option A: binary generates it (stdout captured, named "<binary>.<section>").
    { "section": 1, "self_generated": { "binary_id": 1, "command": "man" } }
    // Option B: binary generates many pages into a directory — see {{ tmp-dir }} below.
    // Option C: extract a file from a downloaded asset.
    // { "section": 1, "extracted": { "asset_id": 1, "path": "myapp.1" } }
  ]

  // Optional. Omit if the default behavior works (latest release, version from tag).
  // "released_version_parse": { ... }  — see below
}
```

### `released_version_parse`

By default `relget` fetches the latest release and parses the version from its tag. Two fields
let you override that behavior:

```jsonc
"released_version_parse": {
  // Only consider releases whose tag starts with this prefix.
  // Use when the repo publishes nightly/pre-release tags (e.g. "nightly-20240101")
  // alongside stable ones (e.g. "v1.2.3") and you only want the stable ones.
  "tag_starts_with": "v",

  // Scan the release body for a version string before falling back to the tag.
  // Use when the tag format (e.g. CalVer "2026-05-18") is not the same value the
  // binary reports at runtime (e.g. "0.3.2904"). Upstream rust-analyzer releases look
  // like this: CalVer tags, with the comparable version only in the release body.
  "try_in_body": false
}
```

### `conflicts` — apps sharing binary names

Binary names must normally be unique across the whole registry. When two apps genuinely provide
the same binary (e.g. [`qsv`](relget/src/registry/data/q/qsv.jsonc) and
[`qsv-all`](relget/src/registry/data/q/qsv-all.jsonc) both install a `qsv` executable), each of them
must list the other in `conflicts`:

```jsonc
// in qsv.jsonc
"conflicts": ["qsv-all"],
// in qsv-all.jsonc
"conflicts": ["qsv"],
```

The declaration must be mutual, may only reference existing app ids, and the conflicting apps
must differ in at least one binary name so `relget` can tell which one is installed. At most one
app of a conflict group can be installed into a prefix at a time: `install` refuses to install an
app while a conflicting one is present (uninstall it first, or use `sync` which replaces it), and
`update` only touches the app that actually occupies the prefix.

### `{{ tmp-dir }}` — batch man page generators

Some apps generate all their man pages at once by writing them to a directory:

```jsonc
{ "section": 8, "self_generated": { "binary_id": 1, "command": "manpage --directory {{ tmp-dir }}" } }
```

`relget` substitutes `{{ tmp-dir }}` (spelling is load-bearing — use a hyphen, not an underscore)
with a real temp directory path, runs the command, and collects every file written there.

When a batch generator is present, you must also list each expected man page as an `extracted`
entry. These entries are never actually downloaded — they exist only so the uninstaller knows
which files to remove. Any `asset_id` is fine for these metadata entries. See
`relget/src/registry/data/c/caddy.jsonc` for a complete example.

### Preference rules

- **Architecture**: always choose the `x86_64` Linux artifact.
- **musl vs glibc**: prefer musl builds when available; point the asset matcher at the
  musl archive.
- **Generated vs extracted**: if the binary can self-generate man pages or shell completions,
  prefer `self_generated` — the output is always current. Only use `extracted` when the binary
  can't generate them.
- **Shell completions to include**: Bash, Fish, and Zsh only.
- **Using `.deb` for man pages / completions**: if the main archive doesn't include man pages
  or completions and the binary can't generate them, add a second `deb` asset and point the
  relevant `extracted` entries at it. The primary binary still comes from the tar.gz or musl
  archive. See `relget/src/registry/data/d/dust.jsonc` for an example.
- **Version cmdline**: download the binary locally and try `--version`, then `version`
  (subcommand style), then `-v`. Use whichever works in `version_cmdline`.

### Validation

After adding the file:

```sh
cargo check --workspace
cargo run -- registry list-apps-ids   # your new id should appear
cargo run -- install --prefix tmp/try-relget/ --apps <id>
```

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
