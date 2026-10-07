use std::collections::{HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use super::assets::BIN_MODE;
use crate::clients::CachedFile;
use crate::registry::types::{
    AppAssetDef, AppBinaryDef, AppEntry, AssetType, CompletionSource, ReleasedVersionParseDef,
    ShellKind,
};
use crate::{
    AppVersion, ArchiveExtractor, Assets, Binary, CodebergClient, GithubClient, GitlabClient,
    ManPage, Registry, RelgetClient, ShellCompletion,
};

/// Downloaded release assets keyed by registry asset id: `(archive_name, cached_file)`.
type DownloadedAssets = HashMap<u32, (String, Arc<CachedFile>)>;

fn run_cmd(exe_path: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new(exe_path)
        .args(args)
        .output()
        .with_context(|| format!("Running {exe_path:?} {args:?}"))?;
    Ok(out.stdout)
}

/// Runtime wrapper for a single registry entry.
///
/// `App` combines an [`AppEntry`] (all data parsed from the app's `.jsonc` registry file) with a
/// [`RelgetClient`] (GitHub / GitLab / Codeberg API). There is no per-app Rust code; all behavior
/// is driven by the `AppEntry` fields.
pub struct App {
    entry:  AppEntry,
    client: Arc<dyn RelgetClient>,
}

impl App {
    pub fn new(entry: AppEntry, client: Arc<dyn RelgetClient>) -> Self { Self { entry, client } }

    pub fn from_id(
        id: &str, gh_token: Option<String>, cb_token: Option<String>, gl_token: Option<String>,
        offline: bool,
    ) -> Option<Self> {
        let entry = Registry::entries().iter().find(|e| e.id == id)?;
        let client = Self::client_for(entry, gh_token, cb_token, gl_token, offline);
        Some(Self::new(entry.clone(), client))
    }

    pub fn client_for(
        entry: &AppEntry, gh_token: Option<String>, cb_token: Option<String>,
        gl_token: Option<String>, offline: bool,
    ) -> Arc<dyn RelgetClient> {
        let url = &entry.url;
        if url.contains("codeberg.org") {
            Arc::new(CodebergClient::new(cb_token, offline))
        } else if url.contains("gitlab.com") {
            Arc::new(GitlabClient::new(gl_token, offline))
        } else {
            Arc::new(GithubClient::new(gh_token, offline))
        }
    }

    fn owner_repo(url: &str) -> (&str, &str) {
        let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
        let mut parts = without_scheme.splitn(3, '/');
        let _host = parts.next().unwrap_or("");
        let owner = parts.next().unwrap_or("");
        let repo = parts.next().unwrap_or("");
        (owner, repo)
    }

    fn matches_asset(def: &AppAssetDef, name: &str) -> bool {
        def.starts_with
            .as_deref()
            .is_none_or(|s| name.starts_with(s))
            && def.contains.as_deref().is_none_or(|s| name.contains(s))
            && def
                .not_contains
                .as_deref()
                .is_none_or(|s| !name.contains(s))
            && def.ends_with.as_deref().is_none_or(|s| name.ends_with(s))
            && def.equals.as_deref().is_none_or(|s| name == s)
    }

    fn app_name_from_path(path: &str, shell: ShellKind) -> String {
        let base = Path::new(path)
            .file_name()
            .map_or_else(|| path.to_owned(), |f| f.to_string_lossy().into_owned());
        match shell {
            ShellKind::Zsh => {
                if let Some(s) = base.strip_prefix('_') {
                    s.to_owned()
                } else if let Some(s) = base.strip_suffix(".zsh") {
                    s.to_owned()
                } else {
                    base
                }
            }
            ShellKind::Bash => {
                base.strip_suffix(".bash")
                    .map(str::to_owned)
                    .unwrap_or(base)
            }
            ShellKind::Fish => {
                base.strip_suffix(".fish")
                    .map(str::to_owned)
                    .unwrap_or(base)
            }
        }
    }

    fn man_filename_from_path(path: &str) -> String {
        Path::new(path)
            .file_name()
            .map_or_else(|| path.to_owned(), |f| f.to_string_lossy().into_owned())
    }

    fn binary_name_by_id(&self, id: u32) -> &str {
        self.entry
            .binaries
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.name.as_str())
            .expect("registry validation ensures binary_id exists")
    }

    /// Paths to look for inside an asset for `binary_def`, in the order they are tried.
    fn binary_candidates(binary_def: &AppBinaryDef) -> impl Iterator<Item = &str> {
        std::iter::once(binary_def.name.as_str())
            .chain(binary_def.archive_paths.iter().map(String::as_str))
    }

    fn extract_binary_data(
        binary_def: &AppBinaryDef, assets: &[AppAssetDef],
        downloaded: &HashMap<u32, (String, Arc<CachedFile>)>, content_asset_ids: &HashSet<u32>,
    ) -> Result<Vec<u8>> {
        // Try archive/deb assets in id order
        for asset_def in assets
            .iter()
            .filter(|a| !matches!(a.asset_type, AssetType::Binary))
        {
            if let Some((name, file)) = downloaded.get(&asset_def.id) {
                let extractor = ArchiveExtractor::new(name.as_str(), &file.data);

                // The installed name first, then the registry's declared aliases in order. Order
                // matters: `extract_by_path` falls back to base-name matching, so a later
                // candidate can collide with a man page or completion shipped alongside.
                for candidate in Self::binary_candidates(binary_def) {
                    if let Ok(extracted) = extractor.extract_by_path(candidate) {
                        return Ok(extracted);
                    }
                }

                // Single-member archive (handles single-file .gz like dasel)
                if let Ok(members) = extractor.members()
                    && members.len() == 1
                    && let Ok(extracted) = extractor.extract(&members[0])
                {
                    return Ok(extracted);
                }
            }
        }

        // Fallback: Binary-type asset not referenced by any Extracted source
        for asset_def in assets
            .iter()
            .filter(|a| matches!(a.asset_type, AssetType::Binary))
        {
            if content_asset_ids.contains(&asset_def.id) {
                continue;
            }
            if let Some((_, file)) = downloaded.get(&asset_def.id) {
                return Ok(file.data.clone());
            }
        }

        bail!(
            "Cannot extract binary '{}' (tried: {}): not found in any downloaded asset",
            binary_def.name,
            Self::binary_candidates(binary_def)
                .collect::<Vec<_>>()
                .join(", ")
        )
    }

    fn extract_from_asset(
        asset_def: &AppAssetDef, asset_name: &str, asset_data: &[u8], path: &str,
    ) -> Result<Vec<u8>> {
        if matches!(asset_def.asset_type, AssetType::Binary) {
            Ok(asset_data.to_vec())
        } else {
            ArchiveExtractor::new(asset_name, asset_data).extract_by_path(path)
        }
    }

    /// Extract from archive, decompressing a `.gz` inner file if the installed path
    /// doesn't end in `.gz` but the archive only has the compressed form.
    fn extract_man_page(
        asset_def: &AppAssetDef, asset_name: &str, asset_data: &[u8], path: &str,
    ) -> Result<Vec<u8>> {
        if matches!(asset_def.asset_type, AssetType::Binary) {
            return Ok(asset_data.to_vec());
        }
        let extractor = ArchiveExtractor::new(asset_name, asset_data);
        // Direct extraction first
        if let Ok(data) = extractor.extract_by_path(path) {
            return Ok(data);
        }
        // If not found and path doesn't end in .gz, try the compressed form (debs ship man pages
        // gzipped)
        if !path.ends_with(".gz") {
            let gz_path = format!("{path}.gz");
            if let Ok(compressed) = extractor.extract_by_path(&gz_path) {
                let decompressor = ArchiveExtractor::new("inner.gz", &compressed);
                return decompressor.extract("inner");
            }
        }
        bail!("Cannot extract man page '{path}' from asset '{asset_name}'")
    }
}

impl App {
    pub fn exe_name(&self) -> &str { self.entry.main_exe_name() }

    pub fn cli_version_arg(&self) -> &str {
        self.entry
            .binaries
            .iter()
            .find(|b| b.is_main)
            .map_or("--version", |b| b.version_cmdline.as_str())
    }

    /// Returns the version of the latest release on the forge.
    ///
    /// If `released_version_parse.tag_starts_with` is set, only releases whose tag starts with
    /// that prefix are considered (via `latest_release_where`). This lets you skip nightly or
    /// pre-release tags when the repo publishes both.
    ///
    /// If `released_version_parse.try_in_body` is true, the release body is scanned for a version
    /// string first; the tag is used as fallback. Needed when the tag format (e.g. CalVer
    /// `2026-05-18`) is not comparable to what the installed binary reports at runtime.
    ///
    /// **Asymmetry with `download()`**: this method may select a filtered release via
    /// `latest_release_where`, but `download()` always calls `latest_release()` unconditionally.
    /// If `tag_starts_with` is in use, version comparison and the actual download may therefore
    /// reference different releases — intentional design for repos where CalVer tags coexist
    /// with a different stable-release tag scheme (e.g. upstream rust-analyzer).
    pub fn released_version(&self) -> Result<AppVersion> {
        let (owner, repo) = Self::owner_repo(&self.entry.url);
        let release = match &self.entry.released_version_parse {
            Some(ReleasedVersionParseDef {
                tag_starts_with: Some(prefix),
                ..
            }) => {
                self.client
                    .latest_release_where(owner, repo, &|tag| tag.starts_with(prefix))?
            }
            _ => self.client.latest_release(owner, repo)?,
        };
        if let Some(cfg) = &self.entry.released_version_parse
            && cfg.try_in_body
            && let Some(body) = release.data["body"].as_str()
            && let Some(v) = AppVersion::find_in(body)
        {
            return Ok(v);
        }
        release.version()
    }

    /// Returns static asset metadata derived from the registry entry — no network calls.
    ///
    /// Used by the uninstaller to know which files to remove. `SelfGenerated` man page entries
    /// whose command contains `{{ tmp-dir }}` are excluded: a batch generator produces a dynamic
    /// set of files at runtime, so the *extracted* sibling entries in the same registry file serve
    /// as the authoritative static list for uninstall purposes (see
    /// `src/registry/data/c/caddy.jsonc`).
    pub fn assets(&self) -> Assets {
        let binary = Some(Binary::new(self.entry.main_exe_name()));
        let other_bins: Vec<Binary> = self
            .entry
            .binaries
            .iter()
            .filter(|b| !b.is_main)
            .map(|b| Binary::new(&b.name))
            .collect();

        let completions: Vec<ShellCompletion> = self
            .entry
            .shell_completions
            .iter()
            .map(|sc| {
                let app_name = match &sc.source {
                    CompletionSource::SelfGenerated { binary_id, .. } => {
                        self.binary_name_by_id(*binary_id).to_owned()
                    }
                    CompletionSource::Extracted { path, .. } => {
                        Self::app_name_from_path(path, sc.shell)
                    }
                };
                ShellCompletion::new(sc.shell, app_name)
            })
            .collect();

        let man_pages: Vec<ManPage> = self
            .entry
            .man_pages
            .iter()
            .filter(|mp| {
                // Batch generators ({{ tmp-dir }}) produce a dynamic set of files at runtime;
                // the extracted entries alongside them serve as the static list for assets()/uninstaller
                !matches!(&mp.source, CompletionSource::SelfGenerated { command, .. } if command.contains("{{ tmp-dir }}"))
            })
            .map(|mp| {
                let file_name = match &mp.source {
                    CompletionSource::SelfGenerated { binary_id, .. } => {
                        format!("{}.{}", self.binary_name_by_id(*binary_id), mp.section)
                    }
                    CompletionSource::Extracted { path, .. } => Self::man_filename_from_path(path),
                };
                ManPage::new(mp.section, file_name)
            })
            .collect();

        Assets {
            binary,
            other_bins,
            completions,
            man_pages,
        }
    }

    /// Downloads and extracts all release assets, returning ready-to-install [`Assets`].
    ///
    /// Always calls `latest_release()` — `released_version_parse` is not consulted here.
    ///
    /// **Asset matching**: each `AppAssetDef` in the registry is matched against the release's
    /// asset list; all specified conditions (`starts_with`, `ends_with`, `contains`, etc.) must
    /// hold. The special sentinel `"equals": "tarball"` bypasses matching entirely and downloads
    /// the repository source tarball, which is handed to `ArchiveExtractor` as a `.tar.gz`.
    ///
    /// **Self-generated completions/man pages**: all binaries are written to a shared temp dir
    /// before any generation commands run. Each `self_generated` entry's command is invoked
    /// against the appropriate binary in that dir and stdout is captured as the completion/man
    /// page content. If the command contains `{{ tmp-dir }}`, each whitespace-separated token
    /// equal to `{{ tmp-dir }}` is replaced with a second temp dir path; the command writes
    /// multiple man page files there and `download()` collects them all. When a batch generator
    /// is present, the `extracted` man page entries in the registry are treated as metadata only
    /// and are never actually extracted.
    ///
    /// **Binary extraction priority**: archive/deb assets are tried in `id` order; a `Binary`
    /// asset not referenced by any `Extracted` completion or man page source is the final fallback.
    pub fn download(&self) -> Result<Assets> {
        let (owner, repo) = Self::owner_repo(&self.entry.url);
        let release = self.client.latest_release(owner, repo)?;

        let downloaded = self.download_release_assets(&release, owner, repo)?;
        let binary_data = self.extract_binaries(&downloaded)?;

        let (mut completions, mut man_pages) = self.generate_self_generated(&binary_data)?;
        completions.extend(self.extract_bundled_completions(&downloaded)?);
        man_pages.extend(self.extract_bundled_man_pages(&downloaded)?);

        Ok(self.assemble_assets(binary_data, completions, man_pages))
    }

    /// True when a self-generated man page command writes multiple files into a temp dir
    /// (`{{ tmp-dir }}` placeholder); the `extracted` man page entries are then metadata-only.
    fn has_batch_man_page_generator(&self) -> bool {
        self.entry.man_pages.iter().any(|mp| {
            matches!(&mp.source, CompletionSource::SelfGenerated { command, .. } if command.contains("{{ tmp-dir }}"))
        })
    }

    /// Downloads every asset defined in the registry entry, keyed by asset id.
    fn download_release_assets(
        &self, release: &crate::ReleaseMetadata, owner: &str, repo: &str,
    ) -> Result<DownloadedAssets> {
        let mut downloaded: DownloadedAssets = HashMap::new();
        for asset_def in &self.entry.assets {
            // "tarball" is a sentinel that bypasses find_asset and fetches the source tarball
            let is_tarball = asset_def.equals.as_deref() == Some("tarball");
            let name = if is_tarball {
                "tarball".to_owned()
            } else {
                release.find_asset(|a| Self::matches_asset(asset_def, a))?
            };
            log::info!("app={} msg=Downloading {}", self.entry.id, name);
            let cached = self.client.download_asset(owner, repo, &name)?;
            // ArchiveExtractor needs a recognizable extension; tarball is always .tar.gz
            let archive_name = if is_tarball {
                format!("{}.tar.gz", cached.name)
            } else {
                name
            };
            downloaded.insert(asset_def.id, (archive_name, cached));
        }
        Ok(downloaded)
    }

    /// Extracts every registry-declared binary from the downloaded assets, keyed by name.
    fn extract_binaries(&self, downloaded: &DownloadedAssets) -> Result<HashMap<String, Vec<u8>>> {
        // Asset IDs used exclusively for content (completions/man pages) must not be
        // consumed by the Binary-asset fallback in extract_binary_data.
        let has_batch_man_gen = self.has_batch_man_page_generator();
        let content_asset_ids: HashSet<u32> = self
            .entry
            .shell_completions
            .iter()
            .filter_map(|sc| {
                match &sc.source {
                    CompletionSource::Extracted { asset_id, .. } => Some(*asset_id),
                    _ => None,
                }
            })
            .chain(self.entry.man_pages.iter().filter_map(|mp| {
                // When a batch generator is present, extracted entries are metadata-only
                // (never downloaded), so exclude their asset_ids from this protection set
                if has_batch_man_gen {
                    return None;
                }
                match &mp.source {
                    CompletionSource::Extracted { asset_id, .. } => Some(*asset_id),
                    _ => None,
                }
            }))
            .collect();

        let mut binary_data: HashMap<String, Vec<u8>> = HashMap::new();
        for bin in &self.entry.binaries {
            let data =
                Self::extract_binary_data(bin, &self.entry.assets, downloaded, &content_asset_ids)?;
            binary_data.insert(bin.name.clone(), data);
        }
        Ok(binary_data)
    }

    /// Runs all self-generated completion and man page commands against the extracted
    /// binaries, staged into a shared temp dir.
    fn generate_self_generated(
        &self, binary_data: &HashMap<String, Vec<u8>>,
    ) -> Result<(Vec<ShellCompletion>, Vec<ManPage>)> {
        let mut completions: Vec<ShellCompletion> = Vec::new();
        let mut man_pages: Vec<ManPage> = Vec::new();

        let has_self_gen = self
            .entry
            .shell_completions
            .iter()
            .any(|sc| matches!(sc.source, CompletionSource::SelfGenerated { .. }))
            || self
                .entry
                .man_pages
                .iter()
                .any(|mp| matches!(mp.source, CompletionSource::SelfGenerated { .. }));
        if !has_self_gen {
            return Ok((completions, man_pages));
        }

        let tmp = tempfile::tempdir()?;
        for (name, data) in binary_data {
            let path = tmp.path().join(name);
            std::fs::write(&path, data)?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(BIN_MODE))?;
        }

        for sc in &self.entry.shell_completions {
            if let CompletionSource::SelfGenerated { binary_id, command } = &sc.source {
                let bin_name = self.binary_name_by_id(*binary_id);
                let exe_path = tmp.path().join(bin_name);
                let args: Vec<&str> = command.split_whitespace().collect();
                let data = run_cmd(&exe_path, &args)?;
                completions.push(ShellCompletion::new_with_data(sc.shell, bin_name, data));
            }
        }

        for mp in &self.entry.man_pages {
            if let CompletionSource::SelfGenerated { binary_id, command } = &mp.source {
                let bin_name = self.binary_name_by_id(*binary_id);
                let exe_path = tmp.path().join(bin_name);

                if command.contains("{{ tmp-dir }}") {
                    man_pages
                        .extend(Self::generate_batch_man_pages(&exe_path, command, mp.section)?);
                } else {
                    let filename = format!("{}.{}", bin_name, mp.section);
                    let args: Vec<&str> = command.split_whitespace().collect();
                    let data = run_cmd(&exe_path, &args)?;
                    man_pages.push(ManPage::new_with_data(mp.section, filename, data));
                }
            }
        }

        Ok((completions, man_pages))
    }

    /// Batch generator: the command writes multiple man page files into a fresh temp dir
    /// (substituted for `{{ tmp-dir }}`); collect all of them.
    fn generate_batch_man_pages(
        exe_path: &Path, command: &str, section: u8,
    ) -> Result<Vec<ManPage>> {
        let man_tmp = tempfile::tempdir()?;
        let dir_str = man_tmp.path().to_str().context("non-UTF8 temp dir")?;
        let args: Vec<String> = command
            .split_whitespace()
            .map(|t| t.replace("{{ tmp-dir }}", dir_str))
            .collect();
        let args_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run_cmd(exe_path, &args_refs)?;

        let mut man_pages = Vec::new();
        for dir_entry in std::fs::read_dir(man_tmp.path())? {
            let dir_entry = dir_entry?;
            let path = dir_entry.path();
            if !path.is_file() {
                continue;
            }
            let filename = path
                .file_name()
                .and_then(|f| f.to_str())
                .map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("non-UTF8 filename in man page tmpdir"))?;
            let data = std::fs::read(&path)?;
            man_pages.push(ManPage::new_with_data(section, filename, data));
        }
        Ok(man_pages)
    }

    /// Extracts registry-declared `extracted` shell completions from downloaded assets.
    fn extract_bundled_completions(
        &self, downloaded: &DownloadedAssets,
    ) -> Result<Vec<ShellCompletion>> {
        let mut completions = Vec::new();
        for sc in &self.entry.shell_completions {
            if let CompletionSource::Extracted { asset_id, path } = &sc.source {
                let (asset_name, file) = downloaded
                    .get(asset_id)
                    .expect("registry validates asset_id");
                let asset_def = self
                    .entry
                    .assets
                    .iter()
                    .find(|a| a.id == *asset_id)
                    .expect("registry validates asset_id");
                let data = Self::extract_from_asset(asset_def, asset_name, &file.data, path)?;
                completions.push(ShellCompletion::new_with_data(
                    sc.shell,
                    Self::app_name_from_path(path, sc.shell),
                    data,
                ));
            }
        }
        Ok(completions)
    }

    /// Extracts registry-declared `extracted` man pages from downloaded assets. Returns
    /// nothing when a batch generator already produced the real files at runtime.
    fn extract_bundled_man_pages(&self, downloaded: &DownloadedAssets) -> Result<Vec<ManPage>> {
        let mut man_pages = Vec::new();
        if self.has_batch_man_page_generator() {
            return Ok(man_pages);
        }
        for mp in &self.entry.man_pages {
            if let CompletionSource::Extracted { asset_id, path } = &mp.source {
                let (asset_name, file) = downloaded
                    .get(asset_id)
                    .expect("registry validates asset_id");
                let asset_def = self
                    .entry
                    .assets
                    .iter()
                    .find(|a| a.id == *asset_id)
                    .expect("registry validates asset_id");
                let data = Self::extract_man_page(asset_def, asset_name, &file.data, path)?;
                let filename = Self::man_filename_from_path(path);
                man_pages.push(ManPage::new_with_data(mp.section, filename, data));
            }
        }
        Ok(man_pages)
    }

    /// Splits extracted binaries into main / other and packages everything as [`Assets`].
    fn assemble_assets(
        &self, mut binary_data: HashMap<String, Vec<u8>>, completions: Vec<ShellCompletion>,
        man_pages: Vec<ManPage>,
    ) -> Assets {
        let main_name = self.entry.main_exe_name().to_owned();
        let main_data = binary_data
            .remove(&main_name)
            .expect("all registry binaries were extracted above");
        let binary = Some(Binary::new_with_data(&main_name, main_data));
        let other_bins: Vec<Binary> = self
            .entry
            .binaries
            .iter()
            .filter(|b| !b.is_main)
            .map(|b| {
                let data = binary_data
                    .remove(&b.name)
                    .expect("all registry binaries were extracted above");
                Binary::new_with_data(&b.name, data)
            })
            .collect();

        Assets {
            binary,
            other_bins,
            completions,
            man_pages,
        }
    }

    /// Returns the version of the currently installed binary, or `None` if not installed.
    ///
    /// Runs the main binary with `version_cmdline` from the registry (`--version`, `version`,
    /// `-v`, etc.) and scans both stdout and stderr for a version string. Returning `None` on
    /// a missing binary or a crashed process is intentional — it means "needs install", not an
    /// error.
    pub fn installed_version(&self, prefix: &Path) -> Result<Option<AppVersion>> {
        let bin = prefix.join("bin").join(self.exe_name());
        if !bin.exists() {
            return Ok(None);
        }
        let out = std::process::Command::new(&bin)
            .arg(self.cli_version_arg())
            .output();
        match out {
            Err(_) => Ok(None),
            Ok(o) => {
                let stdout = String::from_utf8_lossy(&o.stdout);
                let stderr = String::from_utf8_lossy(&o.stderr);
                let combined = format!("{stdout}{stderr}");
                Ok(AppVersion::find_in(&combined))
            }
        }
    }

    pub fn needs_install(&self, prefix: &Path) -> Result<bool> {
        let installed = self.installed_version(prefix)?;
        match installed {
            None => Ok(true),
            Some(iv) => Ok(iv != self.released_version()?),
        }
    }

    pub fn install(&self, prefix: &Path) -> Result<Vec<PathBuf>> {
        if !self.needs_install(prefix)? {
            log::info!("app={} msg=Already at latest version", self.entry.id);
            return Ok(vec![]);
        }
        let assets = self.download()?;
        let mut installed = Vec::new();
        if let Some(bin) = &assets.binary {
            installed.push(bin.install(prefix)?);
        }
        for bin in &assets.other_bins {
            installed.push(bin.install(prefix)?);
        }
        for man in &assets.man_pages {
            installed.push(man.install(prefix)?);
        }
        for completion in &assets.completions {
            installed.push(completion.install(prefix)?);
        }
        log::info!("app={} msg=Installed", self.entry.id);
        Ok(installed)
    }

    pub fn uninstall(&self, prefix: &Path) -> Result<Vec<PathBuf>> {
        let assets = self.assets();
        let mut removed = Vec::new();
        if let Some(bin) = &assets.binary
            && let Some(uninstalled) = bin.uninstall(prefix)?
        {
            removed.push(uninstalled);
        }
        for bin in &assets.other_bins {
            if let Some(uninstalled) = bin.uninstall(prefix)? {
                removed.push(uninstalled);
            }
        }
        for man in &assets.man_pages {
            if let Some(uninstalled) = man.uninstall(prefix)? {
                removed.push(uninstalled);
            }
        }
        for comp in &assets.completions {
            if let Some(uninstalled) = comp.uninstall(prefix)? {
                removed.push(uninstalled);
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    const BIN: &[u8] = b"\x7fELF-the-real-binary";
    const MAN: &[u8] = b".TH YQ 1";
    const SCRIPT: &[u8] = b"#!/bin/sh\ninstall-man-page";

    /// Builds a gzipped tar with one file per `(path, contents)` pair.
    fn tar_gz_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, contents) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, path, *contents).unwrap();
        }
        let tar = builder.into_inner().unwrap();
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    /// The exact member layout of `yq_linux_amd64.tar.gz` as of yq v4.53.
    fn yq_tar_gz() -> Vec<u8> {
        tar_gz_with(&[
            ("./yq_linux_amd64", BIN),
            ("yq.1", MAN),
            ("install-man-page.sh", SCRIPT),
        ])
    }

    fn binary(name: &str, archive_paths: &[&str]) -> AppBinaryDef {
        AppBinaryDef {
            id:              1,
            name:            name.into(),
            archive_paths:   archive_paths.iter().map(|s| (*s).to_string()).collect(),
            version_cmdline: "--version".into(),
            is_main:         true,
        }
    }

    fn asset(id: u32, asset_type: AssetType) -> AppAssetDef {
        AppAssetDef {
            id,
            asset_type,
            starts_with: None,
            contains: None,
            not_contains: None,
            ends_with: None,
            equals: None,
        }
    }

    fn downloaded(entries: &[(u32, &str, Vec<u8>)]) -> DownloadedAssets {
        entries
            .iter()
            .map(|(id, name, data)| {
                let file = CachedFile {
                    api_id: u64::from(*id),
                    owner:  "mikefarah".into(),
                    repo:   "yq".into(),
                    name:   (*name).to_string(),
                    data:   data.clone(),
                };
                (*id, ((*name).to_string(), Arc::new(file)))
            })
            .collect()
    }

    fn extract(
        binary_def: &AppBinaryDef, assets: &[AppAssetDef], downloaded: &DownloadedAssets,
    ) -> Result<Vec<u8>> {
        App::extract_binary_data(binary_def, assets, downloaded, &HashSet::new())
    }

    #[test]
    fn plain_name_alone_cannot_find_the_platform_suffixed_member() {
        // Reproduces the yq breakage: no member is named `yq`, and the three-member archive
        // rules out the single-member fallback.
        let assets = [asset(1, AssetType::Archive)];
        let dl = downloaded(&[(1, "yq_linux_amd64.tar.gz", yq_tar_gz())]);

        let err = extract(&binary("yq", &[]), &assets, &dl).unwrap_err();

        assert!(err.to_string().contains("Cannot extract binary 'yq'"), "{err}");
    }

    #[test]
    fn archive_paths_find_the_platform_suffixed_member() {
        let assets = [asset(1, AssetType::Archive)];
        let dl = downloaded(&[(1, "yq_linux_amd64.tar.gz", yq_tar_gz())]);

        let data = extract(&binary("yq", &["yq_linux_amd64"]), &assets, &dl).unwrap();

        // Not the man page and not the installer script: a base-name misfire would pick one of
        // those and still return `Ok`.
        assert_eq!(data, BIN);
    }

    #[test]
    fn name_is_tried_before_archive_paths() {
        let assets = [asset(1, AssetType::Archive)];
        let dl = downloaded(&[(
            1,
            "app.tar.gz",
            tar_gz_with(&[("app", BIN), ("app_linux_amd64", MAN)]),
        )]);

        let data = extract(&binary("app", &["app_linux_amd64"]), &assets, &dl).unwrap();

        assert_eq!(data, BIN);
    }

    #[test]
    fn archive_paths_are_tried_in_declared_order() {
        let assets = [asset(1, AssetType::Archive)];
        let dl =
            downloaded(&[(1, "app.tar.gz", tar_gz_with(&[("app_musl", BIN), ("app_gnu", MAN)]))]);

        let data = extract(&binary("app", &["app_musl", "app_gnu"]), &assets, &dl).unwrap();

        assert_eq!(data, BIN);
    }

    #[test]
    fn assets_are_tried_in_id_order_and_all_candidates_run_per_asset() {
        let assets = [asset(1, AssetType::Archive), asset(2, AssetType::Archive)];
        let dl = downloaded(&[
            (1, "docs.tar.gz", tar_gz_with(&[("app.1", MAN), ("README", SCRIPT)])),
            (
                2,
                "app.tar.gz",
                tar_gz_with(&[("app_linux_amd64", BIN), ("LICENSE", SCRIPT)]),
            ),
        ]);

        let data = extract(&binary("app", &["app_linux_amd64"]), &assets, &dl).unwrap();

        assert_eq!(data, BIN);
    }

    #[test]
    fn single_member_archive_fallback_still_applies() {
        // `dasel` ships a bare `.gz` whose only member is the platform-suffixed binary; it must
        // keep working without declaring `archive_paths`.
        let assets = [asset(1, AssetType::Archive)];
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(BIN).unwrap();
        let dl = downloaded(&[(1, "dasel_linux_amd64.gz", enc.finish().unwrap())]);

        let data = extract(&binary("dasel", &[]), &assets, &dl).unwrap();

        assert_eq!(data, BIN);
    }

    #[test]
    fn raw_binary_asset_fallback_still_applies() {
        // `jq` publishes the executable as a bare asset, matched after every archive fails.
        let assets = [asset(1, AssetType::Archive), asset(2, AssetType::Binary)];
        let dl = downloaded(&[
            (
                1,
                "jq-1.8.tar.gz",
                tar_gz_with(&[("jq-1.8/jq.1", MAN), ("jq-1.8/README", SCRIPT)]),
            ),
            (2, "jq-linux-amd64", BIN.to_vec()),
        ]);

        let data = extract(&binary("jq", &[]), &assets, &dl).unwrap();

        assert_eq!(data, BIN);
    }
}
