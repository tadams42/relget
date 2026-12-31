## unreleased

- feat: added [watchexec](https://github.com/watchexec/watchexec)
- feat: added [just](https://github.com/casey/just)

## v0.8.7 (2026-12-29)

- feat: added [actionlint](https://github.com/rhysd/actionlint)

## v0.8.6 (2026-10-15)

- feat: added [vm-curator](https://github.com/mroboff/vm-curator)
- feat: renamed category "Containers" to "Containers and VMs"
- feat: removed rust-analyzer (install it with `rustup component add rust-analyzer`)

## v0.8.5 (2026-09-29)

- feat: added [tree-sitter-cli](https://github.com/tree-sitter/tree-sitter)

## v0.8.4 (2026-09-29)

- feat: added [herdr](https://github.com/herdrdev/herdr)
- fix: GitHub prereleases are now skipped when picking the latest release
- feat: added [tuios](https://github.com/Gaurav-Gosain/tuios)
- feat: added [zellij](https://github.com/zellij-org/zellij) in new "Terminal Multiplexers" category

## v0.8.3 (2026-09-21)

- fix: [netwatch](https://github.com/matthart1983/netwatch) asset name and archive member changed
- fix: [difftastic](https://github.com/Wilfred/difftastic) asset name gained a version
- feat: added `archive_paths` so a binary can be found under other names in an asset

## v0.8.2 (2026-08-25)

- fix: `doggo` registry description didn't work for latest release
- fix: .deb assets now extract from the nested data.tar
- fix: version parse stops at a non-numeric component instead of treating it as zero
- fix: install/update/sync now exit non-zero when any app fails to install
- fix: uninstall now distinguishes missing files from real removal errors
- fix: cached assets are now served even after a rate limit was hit

## v0.8.1 (2026-07-02)

- fix: install logs now print app id instead of main binary name
- feat: re-added [qsv-all](https://github.com/dathere/qsv) using new 'conflicts' attribute
- feat: added optional 'conflicts' registry attribute for apps sharing binary names

## v0.8.0 (2026-07-02)

- feat: added resterm registry entry
- feat: added slumber registry entry
- feat: added atac registry entry
- feat: added jnv registry entry
- feat: removed `has_musl` registry flag
- fix: used from_jsonc_slice in validate_json_schemas to strip comments
- feat: added declarative released_version_parse, removed App trait and apps_factory
- feat: added JSONC support for registry data files
- feat: migrated caddy to GenericApp using batch {{ tmp-dir }} man page generator
- fix: handle tarball sentinel in GenericApp download
- feat: replaced 121 hand-written App implementations with GenericApp
- feat: removed qsv-all
- feat: added registry validation rules and unit tests
- feat: added JSON-based declarative app registry with schema validation
- feat: added relget app in coding category
- feat: added deadbranch app in coding category
- feat: added diskwatch app in system category
- feat: added netwatch app in system category
- feat: added syswatch app in system category
- feat: added axe app in shell category
- feat: added rust-parallel app in shell category

## v0.7.2 (2026-06-12)

- feat: added rgxg
- feat: removed pdot
- feat: added [gohugoio/hugo](https://github.com/gohugoio/hugo)

## v0.7.1 (2026-06-08)

- feat: added lnav
- feat: added vector
- feat: XDG Base Directory spec compliance
- feat: added csvtk

## v0.7.0 (2026-06-07)

- feat: added sync subcommand

## v0.6.2 (2026-06-07)

- feat: added latest_release_where() for tag-filtered release lookup
- fix: used correct version args for sttr, tbls, and ctop
- fix: used correct version subcommand for mailpit and loggo
- fix: used correct version subcommand for vacuum
- fix: used atomic rename when installing binaries to avoid ETXTBSY
- fix: used correct version subcommand for boring and git-flow-next

## v0.6.1 (2026-06-06)

- fix: update command no longer installs apps that are not already installed

## v0.6.0 (2026-06-06)

- feat: added vivid app
- feat: added mkcert app
- feat: added vacuum app
- feat: added mailpit app
- feat: added scooter app
- feat: added tombi app
- feat: added serie app
- feat: added git-flow-next app
- feat: added termscp app
- feat: added choose app
- feat: added hl app
- feat: added nerdlog app
- feat: added tailspin app
- feat: added loggo app
- feat: added dtop app
- feat: added rhit app
- feat: added fq app
- feat: added jsongrep app
- feat: added jd app
- feat: added taplo app
- feat: added jiq app
- feat: added tabiew app
- feat: added tv app
- feat: added xan app
- feat: added xplr app
- feat: added ctop app
- feat: added tbls app
- feat: added agg app
- feat: added asciinema app
- feat: added rage app
- feat: added hyperfine app
- feat: added sqruff app
- feat: added fend app
- feat: added sttr app
- feat: added replibyte app
- feat: added erdtree app
- feat: added duf app
- feat: added qq app
- feat: added miller app
- feat: added doggo app
- feat: added dog app
- feat: added boring app
- feat: removed pass-cli app
- feat: removed gopass app
- feat: added btop app
- feat: added bottom (btm) app
- feat: removed --minimal-set option
- feat: removed mise app (jdx/mise)
- feat: removed aqua app (aquaproj/aqua)
- feat: removed usql app (xo/usql)
- feat: removed squix app (eduardofuncao/squix)
- feat: removed sabiql app (riii111/sabiql)
- feat: added jaq app (01mf02/jaq)
- feat: removed spotatui app (LargeModGames/spotatui)
- feat: added gocryptfs app (rfjakob/gocryptfs)

## v0.5.4 (2026-06-05)

- feat: added pyrefly app (facebook/pyrefly)
- feat: added ty app (astral-sh/ty)
- feat: added ruff app (astral-sh/ruff)

## v0.5.3 (2026-06-05)

- feat: added d2 app (terrastruct/d2)
- feat: added rgx app (brevity1swos/rgx)

## v0.5.2 (2026-06-04)

- refactor: added explicit `install` subcommand, move options to per-command scope
- feat: added `gopass`
- feat: added `pass-cli`
- feat: added `doppler`
- feat: added `procs`
- feat: added `worktrunk`
- feat: added `curlie`
- feat: added `grex`

## v0.5.1 (2026-06-03)

- feat: update command respects --apps / --minimal-set / --configured-set selectors
- feat: add color styling to --help output via clap's built-in Styles API
- fix: suppress exe_name collision warning for apps not installed in prefix
- refactor: remove reinstall subcommand
- refactor: eliminate download() boilerplate across all apps
- refactor: move install() from App trait into installer.rs

## v0.5.0 (2026-06-03)

- feat: add exe_name to registry and update subcommand
- refactor: use Self::EXE_NAME in assets() instead of hardcoded strings
- refactor: remove CATEGORY, URL, DESCRIPTION constants from app structs
- refactor: replace ALL_APP_ENTRIES with embedded registry.yaml
- refactor: deterministic uninstaller via App::assets()
- feat: add age (FiloSottile/age) in new encryption category
- feat: add hurl app (Orange-OpenSource/hurl)
- feat: removed `go`

## v0.4.1 (2026-05-27)

- feat: switch delta and difftastic to musl builds

## v0.4.0 (2026-05-27)

- feat: add --configured-set option for named app sets in config

## v0.3.1 (2026-05-27)

- feat: log info/warn after token loading for each service

## v0.3.0 (2026-05-27)

- feat: require --apps or --minimal-set; error if neither provided
- feat: add dysk (df alternative / filesystem info TUI)

## v0.2.5 (2026-05-26)

- build: config for `cargo release` should be in `workspace` section
- feat: add GitLab client and pdot (PostgreSQL schema visualizer)
- fix: usql binary in archive is named usql_static, not usql
- feat: add squix (interactive SQL TUI) to databases
- feat: add sabiql (PostgreSQL TUI client) to databases
- feat: add pgplan (PostgreSQL query plan visualizer) to databases
- feat: add usql (universal SQL CLI) in new databases category
- feat: add logdy (web-based log viewer) to logs category
- feat: add tlrc (tldr-pages client) to other category
- feat: add spotatui (Spotify TUI) in new music category
- feat: add trash-cli-rs (safe rm replacement) to files
- feat: add f2 (batch file renamer) to files
- feat: add scc (code counter) to dev_tools
- feat: detect rate limits and stop further requests to the affected site
- feat: consolidate config into ~/.config/relget.toml with new env vars
- refact: cleanup and improved modularization
- refactor: replace build.rs Rust-source parsing with xtask crate
- refact: `apps` no longer exports internal organization
- refactor: add pub const ID to every app struct
- refactor: make ALL_APP_ENTRIES a static slice instead of Vec
- refact: added some private static consts for readability
- refactor: replace installed_version_word_index with regex scan

## v0.2.4 (2026-05-24)

- fix: exclude non-executable files from qsv-all qsvpy* glob
- feat: add qsv and qsv-all apps
- feat: add DESCRIPTION and URL consts to all apps, render in README
- feat: add rsv CSV/TSV toolkit

## v0.2.3 (2026-05-24)

- feat: add yazi file manager
- feat: group supported apps by category in README
- build: don't add message to tag generated by `cargo release`

## v0.2.2 (2026-05-23)

- build: updated dependencies
- refactor: group apps into category subdirectories
- feat: added `dust` to `--minimal-set`
- feat: add dust app
- feat: add xh app
- feat: another refinement of minimal set.

## v0.2.1 (2026-05-20)

- fix: resolve all clippy warnings
- fix: update build.rs to parse multi-line AppEntry blocks in mod.rs
- feat: include minimal set app list in --minimal-set help text
- feat: changed apps that are part of `--minimal-set`
- feat: add --offline flag to install from cache without network access

## v0.2.0 (2026-05-20)

- feat: add uninstall and reinstall CLI commands
- refactor: rename project from binup to relget

## v0.1.4 (2026-05-20)

- feat: prefer musl builds for bat, eza, fd, rg, sd, starship, uv, zoxide
- build: add Rust dependency caching to release workflow

## v0.1.3 (2026-05-20)

- feat: try using `musl` version of chezmoi - might have better chance on older hosts
- build: bumped versions for used GH actions

## v0.1.2 (2026-05-20)

- fix: raise asset download limit and show full error chain

## v0.1.1 (2026-05-19)

- feat(CLI): default value for `--gh-token-source` to be `load`
- feat: accept comma-separated list for --apps

## v0.1.0 (2026-05-18)

- build: remove man page generation
- refactor: rename project from rutils-downloader to binup
- build: added automatically generated man page.
- feat: added build step that updates readme
- feat: added support for CodeBerg and mergiraf
- build: updated dependencies
- feat: initial Rust rewrite
