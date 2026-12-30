//! Local Office components are fetched from the desktop publisher on first use.
mod run;
#[cfg(test)]
mod tests;

use crate::update;
use ows_client::{
    CallError, Client, Release, SYSTEM, Store,
    gate::local::{self, Importer, Preview, Stage, Viewer},
};
use ring::digest;
use semver::Version;
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
};

const PAIR: &str = "preview.release";
const PREVIOUS: &str = "preview.previous";
const PROTOCOL: u32 = 1;
static INSTALL: Mutex<()> = Mutex::new(());
const LIMIT: u64 = 64 << 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    product: String,
    #[serde(default)]
    protocol: u32,
    version: Version,
    editor_version: Version,
    viewer: Asset,
    #[serde(default)]
    languages: std::collections::HashMap<String, Asset>,
    packages: Vec<Helper>,
}

#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Helper {
    system: String,
    arch: String,
    #[serde(flatten)]
    asset: Asset,
    executable_size: u64,
    executable_sha256: String,
}

impl Asset {
    fn cache_name(&self) -> String {
        format!("preview.viewer.{}", self.sha256)
    }
    fn valid(&self) -> bool {
        (1..=LIMIT).contains(&self.size) && valid_digest(&self.sha256)
    }
    fn matches(&self, bytes: &[u8]) -> bool {
        if bytes.len() as u64 != self.size {
            return false;
        }
        let hash = digest::digest(&digest::SHA256, bytes);
        hash.as_ref()
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect::<String>()
            == self.sha256
    }
}

fn valid_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn checked(
    release: &Release,
    key: &str,
    language: &str,
) -> Result<(Version, Vec<Asset>, Helper), Stage> {
    let signature = release.signature.as_deref().ok_or(Stage::Invalid)?;
    if release.manifest.len() > 64 * 1024 || !update::is_signed(&release.manifest, signature, key) {
        return Err(Stage::Invalid);
    }
    let manifest: Manifest = serde_json::from_str(&release.manifest).map_err(|_| Stage::Invalid)?;
    if manifest.product != "open-workspace-preview" {
        return Err(Stage::Invalid);
    }
    if manifest.protocol != PROTOCOL
        || manifest.version < Version::new(1, 7, 0)
        || manifest.editor_version != manifest.version
    {
        return Err(Stage::Incompatible);
    }
    let mut viewers = vec![manifest.viewer];
    if let Some(pack) = manifest.languages.get(language) {
        viewers.push(pack.clone());
    }
    if viewers
        .iter()
        .any(|viewer| !viewer.valid() || viewer.name != format!("viewer-{}.pack", viewer.sha256))
    {
        return Err(Stage::Invalid);
    }
    let arch = std::env::consts::ARCH;
    let helper = manifest
        .packages
        .into_iter()
        .find(|p| p.system == SYSTEM && p.arch == arch)
        .ok_or(Stage::Unsupported)?;
    if !helper.asset.valid()
        || helper.asset.name != format!("import-{SYSTEM}-{arch}.br")
        || !valid_digest(&helper.executable_sha256)
        || !(1..=128 << 20).contains(&helper.executable_size)
    {
        return Err(Stage::Invalid);
    }
    Ok((manifest.version, viewers, helper))
}

fn problem(error: CallError) -> Stage {
    match error {
        CallError::SignedOut => Stage::Stopped,
        _ if error.is_out_of_reach() => Stage::Offline,
        _ => Stage::DownloadFailed,
    }
}

/// This client has no workspace address or session. Only the signed inventory names assets.
struct Publisher<'a> {
    client: &'a Client,
    place: String,
}

impl Publisher<'_> {
    fn release(&self) -> Result<Release, Stage> {
        let read = |name: &str| {
            self.client
                .published(&format!("{}/{name}", self.place))
                .map_err(problem)?
                .ok_or(Stage::DownloadFailed)
        };
        Ok(Release {
            manifest: read("converter.json")?,
            signature: Some(read("converter.json.sig")?),
        })
    }

    fn download(&self, asset: &Asset, progress: impl FnMut(u64) -> bool) -> Result<Vec<u8>, Stage> {
        self.client
            .published_preview(
                &format!("{}/{}", self.place, asset.name),
                asset.size,
                progress,
            )
            .map_err(problem)
    }
}

struct Ready {
    viewer: Arc<Viewer>,
    helper: Helper,
    exe: PathBuf,
    language: String,
}

pub struct Library {
    downloads: String,
    store: Store,
    account: String,
    closed: AtomicBool,
    // Share only the immutable, signed code while its windows are alive.
    loaded: Mutex<std::collections::HashMap<Vec<String>, Weak<Viewer>>>,
}
type Report<'a> = dyn Fn(Stage) -> bool + Sync + 'a;

impl Library {
    pub fn for_account(store: Store, account: String) -> Self {
        Self {
            downloads: crate::local::DOWNLOADS.into(),
            store,
            account,
            closed: AtomicBool::new(false),
            loaded: Mutex::default(),
        }
    }

    pub fn stop(&self) {
        self.closed.store(true, Relaxed);
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn with_downloads(mut self, downloads: String) -> Self {
        self.downloads = downloads;
        self
    }

    fn remember(&self, parts: &[Asset], viewer: Viewer) -> Arc<Viewer> {
        let mut loaded = self.loaded.lock().unwrap();
        loaded.retain(|_, viewer| viewer.strong_count() > 0);
        let viewer = Arc::new(viewer);
        let id = parts
            .iter()
            .map(|part| part.sha256.clone())
            .collect::<Vec<_>>();
        loaded.insert(id, Arc::downgrade(&viewer));
        viewer
    }

    // Opening a working release never waits for a background update or asks the
    // workspace whether it is current. Only optional language packs may be absent.
    fn cached(
        &self,
        slot: &str,
        key: &str,
        language: &str,
        fallback: bool,
    ) -> Result<Option<Ready>, Stage> {
        let Some(release) = self.store.answer::<Release>(&self.account, slot) else {
            return Ok(None);
        };
        let (_, viewers, helper) = checked(&release, key, language)?;
        let exe = run::path(&self.store.place().ok_or(Stage::Failed)?, &helper);
        if !exe.is_file() {
            return Ok(None);
        }
        let id = viewers
            .iter()
            .map(|part| part.sha256.clone())
            .collect::<Vec<_>>();
        if let Some(viewer) = self.loaded.lock().unwrap().get(&id).and_then(Weak::upgrade) {
            return Ok(Some(Ready {
                viewer,
                helper,
                exe,
                language: language.into(),
            }));
        }
        let mut editor = Vec::new();
        let mut language = language.to_owned();
        for (index, part) in viewers.iter().enumerate() {
            let Some(content) = self.store.bytes(&self.account, &part.cache_name()) else {
                if index > 0 && fallback {
                    language = "en-US".into();
                    break;
                }
                return Ok(None);
            };
            if !part.matches(&content) {
                self.store.drop_answer(&self.account, &part.cache_name());
                if index > 0 && fallback {
                    language = "en-US".into();
                    break;
                }
                return Err(Stage::Invalid);
            }
            if editor.is_empty() {
                editor = content;
            } else {
                editor.extend(content);
            }
        }
        Ok(Some(Ready {
            viewer: self.remember(
                if language == "en-US" {
                    &viewers[..1]
                } else {
                    &viewers
                },
                Viewer::read(editor).ok_or(Stage::Invalid)?,
            ),
            helper,
            exe,
            language,
        }))
    }

    fn prepare(&self, key: &str, language: &str, report: &Report<'_>) -> Result<Ready, Stage> {
        if self.closed.load(Relaxed) {
            return Err(Stage::Stopped);
        }
        if let Ok(Some(ready)) = self.cached(PAIR, key, language, false) {
            return Ok(ready);
        }
        if !report(Stage::Preparing) {
            return Err(Stage::Stopped);
        }
        let _guard = INSTALL.lock().unwrap();
        if self.closed.load(Relaxed) || !report(Stage::Preparing) {
            return Err(Stage::Stopped);
        }
        // Another file may have finished installing the pair while this one waited.
        if let Ok(Some(ready)) = self.cached(PAIR, key, language, false) {
            return Ok(ready);
        }
        let client = Client::default();
        let mut last = Stage::Unsupported;
        for base in self.downloads.split_whitespace() {
            if self.closed.load(Relaxed) || !report(Stage::Preparing) {
                return Err(Stage::Stopped);
            }
            let publisher = Publisher {
                client: &client,
                place: format!("{base}/v{}", ows_client::VERSION),
            };
            match self.install(publisher, key, language, report) {
                Ok(ready) => return Ok(ready),
                Err(Stage::Stopped) => return Err(Stage::Stopped),
                Err(reason @ (Stage::Offline | Stage::DownloadFailed)) => last = reason,
                Err(reason) => {
                    last = reason;
                    break;
                }
            }
        }
        for slot in [PAIR, PREVIOUS] {
            if let Ok(Some(ready)) = self.cached(slot, key, language, true) {
                return Ok(ready);
            }
        }
        Err(last)
    }

    fn install(
        &self,
        source: Publisher<'_>,
        key: &str,
        language: &str,
        report: &Report<'_>,
    ) -> Result<Ready, Stage> {
        let root = self.store.place().ok_or(Stage::Failed)?;
        let release = source.release()?;
        let (version, viewers, helper) = checked(&release, key, language)?;
        let old = self.store.answer::<Release>(&self.account, PAIR);
        let active = old.as_ref().and_then(|r| checked(r, key, language).ok());
        if active.as_ref().is_some_and(|(prior, ..)| *prior > version) {
            return Err(Stage::Incompatible);
        }
        let exe = run::path(&root, &helper);
        let installed = run::verified(&exe, &helper)?;
        let same = installed && old.as_ref().is_some_and(|r| r.manifest == release.manifest);
        if same && let Ok(Some(ready)) = self.cached(PAIR, key, language, false) {
            return Ok(ready);
        }
        let size = viewers.iter().map(|part| part.size).sum::<u64>()
            + if installed { 0 } else { helper.asset.size };
        let total = AtomicU64::new(0);
        let get = |asset: &Asset, editor: bool| -> Result<Vec<u8>, Stage> {
            let mut had = 0;
            let mut progress = |at| {
                let now = total.fetch_add(at - had, Relaxed) + (at - had);
                had = at;
                !self.closed.load(Relaxed) && report(Stage::Download(now, size))
            };
            if editor
                && let Some(data) = self.store.viewer(&asset.sha256)
                && asset.matches(&data)
            {
                if !progress(asset.size) {
                    return Err(Stage::Stopped);
                }
                return Ok(data);
            }
            let bytes = source.download(asset, progress)?;
            if !asset.matches(&bytes) {
                return Err(Stage::Invalid);
            }
            Ok(bytes)
        };
        let mut parts = thread::scope(|scope| {
            let download = scope.spawn(|| {
                if !installed {
                    let bytes = get(&helper.asset, false)?;
                    run::install(&root, &helper, &bytes)?;
                }
                Ok::<_, Stage>(())
            });
            let parts = viewers
                .iter()
                .map(|asset| get(asset, true))
                .collect::<Result<Vec<_>, _>>()?;
            download.join().map_err(|_| Stage::Failed)??;
            Ok::<_, Stage>(parts)
        })?;
        let stopped = || self.closed.load(Relaxed) || !report(Stage::Download(size, size));
        if stopped() {
            return Err(Stage::Stopped);
        }
        let mut bytes = parts.remove(0);
        for part in parts {
            bytes.extend(part);
        }
        let viewer = Viewer::read(bytes).ok_or(Stage::Invalid)?;
        if !same {
            // Probe the importer with a known workbook before changing the offline pair.
            let frame = run::read(
                &exe,
                &helper,
                "xlsx",
                include_bytes!("../../../../../tests/fixtures/sales-chart.xlsx"),
                stopped,
            )?;
            if frame.get(8) != Some(&0) {
                return Err(Stage::Incompatible);
            }
        }
        if stopped() {
            return Err(Stage::Stopped);
        }
        let mut offset = 0;
        for asset in &viewers {
            let end = offset + asset.size as usize;
            self.store.keep_bytes(
                &self.account,
                &asset.cache_name(),
                &viewer.packed()[offset..end],
            );
            offset = end;
        }
        if !same
            && let (Some(old), Some(_)) = (&old, &active)
            && old.manifest != release.manifest
        {
            self.store.keep(&self.account, PREVIOUS, old);
        }
        self.store.keep(&self.account, PAIR, &release);
        self.prune(key);
        Ok(Ready {
            viewer: self.remember(&viewers, viewer),
            helper,
            exe,
            language: language.into(),
        })
    }

    fn prune(&self, key: &str) {
        let mut keep = Vec::new();
        for slot in [PAIR, PREVIOUS] {
            if let Some(release) = self.store.answer::<Release>(&self.account, slot)
                && let Ok((_, parts, _)) = checked(&release, key, "en-US")
            {
                keep.push(parts[0].cache_name());
            }
        }
        self.store.trim_viewers(&self.account, &keep);
        let imports = self
            .store
            .preview_releases()
            .into_iter()
            .filter_map(|release| {
                checked(&release, key, "en-US")
                    .ok()
                    .map(|(_, _, helper)| helper.executable_sha256)
            })
            .collect::<Vec<_>>();
        if !imports.is_empty() {
            for file in executables(&self.store) {
                if !imports
                    .iter()
                    .any(|hash| file.file_stem() == Some(hash.as_ref()))
                {
                    let _ = std::fs::remove_file(file);
                }
            }
        }
    }
}

fn executables(store: &Store) -> impl Iterator<Item = PathBuf> {
    store
        .place()
        .and_then(|root| {
            let path = root.join("office-preview");
            if !std::fs::symlink_metadata(&path).ok()?.is_dir() {
                return None;
            }
            std::fs::read_dir(path).ok()
        })
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| {
            file.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(valid_digest)
                && file.extension()
                    == if cfg!(windows) {
                        Some("exe".as_ref())
                    } else {
                        None
                    }
        })
}

pub fn held(store: &Store) -> u64 {
    store.preview_held()
        + executables(store)
            .filter_map(|path| path.metadata().ok())
            .map(|meta| meta.len())
            .sum::<u64>()
}
pub fn clear(store: &Store) {
    let _guard = INSTALL.lock().unwrap();
    store.clear_previews();
    for path in executables(store) {
        let _ = std::fs::remove_file(path);
    }
}

impl Importer for Library {
    fn prepare_offline(&self, language: &str, report: &Report<'_>) -> Result<(), Stage> {
        let key = update::KEY.ok_or(Stage::Unsupported)?;
        // Do not read and unpack the entire viewer on every online visit.
        // Opening a preview still verifies the assets before using them.
        if let Some(release) = self.store.answer::<Release>(&self.account, PAIR)
            && let Ok((_, viewers, helper)) = checked(&release, key, language)
            && let Some(root) = self.store.place()
            && run::path(&root, &helper).is_file()
            && viewers
                .iter()
                .all(|part| self.store.has(&self.account, &part.cache_name()))
        {
            return Ok(());
        }
        self.prepare(key, language, report).map(drop)
    }

    fn open_cached(
        &self,
        original: &local::Original,
        kind: &str,
        language: &str,
        report: &Report<'_>,
    ) -> Result<Preview, Stage> {
        let key = update::KEY.ok_or(Stage::Unsupported)?;
        // No network or publisher lookup on the offline path, even if the chosen
        // language pack is missing. A previous signed release can still be usable.
        let ready = [PAIR, PREVIOUS]
            .into_iter()
            .find_map(|slot| self.cached(slot, key, language, true).ok().flatten())
            .ok_or(Stage::Offline)?;
        let preview = self.convert(ready, kind, language, report, || original.read())?;
        original
            .available()
            .then_some(preview)
            .ok_or(Stage::Offline)
    }

    fn open(&self, path: &Path, language: &str, report: &Report<'_>) -> Result<Preview, Stage> {
        let kind = local::kind(path).ok_or(Stage::Unsupported)?;
        let key = update::KEY.ok_or(Stage::Unsupported)?;
        let ready = self.prepare(key, language, report)?;
        self.convert(ready, kind, language, report, || local::Source::read(path))
    }
}

impl Library {
    fn convert(
        &self,
        ready: Ready,
        kind: &str,
        language: &str,
        report: &Report<'_>,
        read: impl FnOnce() -> Result<local::Source, Stage>,
    ) -> Result<Preview, Stage> {
        let extension = match kind {
            "sheet" => "xlsx",
            "doc" => "docx",
            "slide" => "pptx",
            _ => return Err(Stage::Unsupported),
        };
        let key = update::KEY.ok_or(Stage::Unsupported)?;
        let stopped = || self.closed.load(Relaxed) || !report(Stage::Reading);
        if stopped() {
            return Err(Stage::Stopped);
        }
        let source = read()?;
        let import = |ready: Ready| {
            let frame = run::read(&ready.exe, &ready.helper, extension, &source.bytes, stopped)?;
            Preview::open(ready.viewer, frame, source.digest, ready.language)
                .map_err(|_| Stage::Failed)
        };
        match import(ready) {
            Err(reason @ (Stage::Invalid | Stage::Failed)) => {
                if let Ok(Some(previous)) = self.cached(PREVIOUS, key, language, true) {
                    import(previous)
                } else {
                    Err(reason)
                }
            }
            result => result,
        }
    }
}
