//! The project index: every source file's symbols and bridge sites, updated
//! incrementally (by size and modification time) and cached in the
//! repository's git directory between runs.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::bridge::{self, BridgeItem};
use super::libraries::ExternalIndex;
use super::lang::Lang;
use super::anonymous::{self, Anonymous};
use super::symbols::{self, Declared, Symbol, SymbolKind};

/// Bumped whenever extraction or the cache format changes, so stale caches are rebuilt.
const CACHE_VERSION: u32 = 24;
/// Larger files are generated or vendored; skipping them keeps indexing fast.
const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileEntry {
    pub lang: Lang,
    pub mtime: u64,
    pub size: u64,
    pub symbols: Vec<Symbol>,
    pub bridges: Vec<BridgeItem>,
    /// The classes without a name (none for a library's file).
    pub anonymous: Vec<Anonymous>,
}

impl FileEntry {
    /// Whether `symbol`, which no class holds, is written inside another
    /// declaration: a function's own, or a member of an object in one.
    pub fn is_local(&self, symbol: &Symbol) -> bool {
        self.symbols.iter().any(|o| o.line < symbol.line && symbol.end_line <= o.end_line)
    }

    /// The anonymous class `symbol`, one of this file's, is a member of.
    pub fn anonymous_of(&self, symbol: &Symbol) -> Option<&Anonymous> {
        if self.anonymous.is_empty() {
            return None;
        }
        let at = self.symbols.iter().position(|s| (s.line, s.col) == (symbol.line, symbol.col) && s.name == symbol.name)?;
        anonymous::holding(&self.anonymous, at)
    }

    /// [`holding_member`], in this file.
    pub fn holding_member(&self, symbol: &Symbol) -> Option<&Symbol> {
        holding_member(&self.symbols, symbol)
    }
}

/// The member of its class that `symbol` is written inside, so that it
/// isn't one of the class's members: `EMPTY` for the `isValid` of `Result
/// EMPTY = new Result() { boolean isValid() … }`.
pub fn holding_member<'a>(symbols: &'a [Symbol], symbol: &Symbol) -> Option<&'a Symbol> {
    symbol.container.as_ref()?;
    symbols.iter().find(|o| !o.kind.is_type() && o.line < symbol.line && symbol.end_line <= o.end_line && o.container == symbol.container)
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ProjectIndex {
    version: u32,
    #[serde(skip)]
    pub root: PathBuf,
    /// Every file in the project (tracked and untracked, not ignored),
    /// relative with `/` separators — indexed or not, for Go to File.
    pub all_files: Vec<String>,
    pub files: BTreeMap<String, FileEntry>,
    /// Where each symbol name and bridge key occurs: (file, position in
    /// its list). Files share one path string.
    /// Names also keep [`char_mask`] of themselves, so a search can skip
    /// most names without reading them.
    #[serde(skip)]
    names: ShardedMap<(u64, Vec<(Arc<str>, u32)>)>,
    #[serde(skip)]
    keys: FastMap<String, Vec<(Arc<str>, u32)>>,
    /// The symbols naming each supertype (types extending or implementing
    /// it, Rust trait methods), for the gutter's implementation markers.
    #[serde(skip)]
    subtypes: FastMap<String, Vec<(Arc<str>, u32)>>,
    /// The anonymous classes naming each supertype, by position among
    /// their file's.
    #[serde(skip)]
    anonymous: FastMap<String, Vec<(Arc<str>, u32)>>,
    /// Dependencies and SDKs ("External Libraries"), keyed by absolute path.
    #[serde(skip)]
    pub external: std::sync::Arc<ExternalIndex>,
    /// The Gradle modules and what each sees, from the build files.
    #[serde(skip)]
    pub modules: std::sync::Arc<crate::domain::modules::ModuleGraph>,
    /// The variants picked in Build Variants: (module folder, project-
    /// relative, variant).
    #[serde(skip)]
    pub picked: Vec<(String, String)>,
    /// The editor text each file's entry was last checked against or
    /// built from ([`sync_text`](Self::sync_text)): its hash, and the
    /// entry's mtime then.
    #[serde(skip)]
    synced: HashMap<String, (u64, u64)>,
    /// The unsaved editor text of files whose entries were built from it
    /// (mtime 0), so what reads their lines reads the lines the entries
    /// point at ([`read_text`](Self::read_text)).
    #[serde(skip)]
    edited: HashMap<String, Arc<str>>,
}

pub(crate) fn text_hash(text: &str) -> u64 {
    use std::hash::Hasher as _;
    let mut hasher = FxHasher::default();
    hasher.write(text.as_bytes());
    hasher.finish()
}

/// A hash map with a fast, non-cryptographic hasher: the name maps hold
/// millions of short strings on big projects, where SipHash showed up as
/// a tenth of loading the index.
pub type FastMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<FxHasher>>;

/// The Firefox / rustc hash: a multiply and rotate per word.
#[derive(Default, Clone, Copy)]
pub struct FxHasher(u64);

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl std::hash::Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.add(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut word = [0u8; 8];
            word[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(word));
        }
    }

    #[inline]
    fn write_u8(&mut self, n: u8) {
        self.add(n as u64);
    }

    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.add(n as u64);
    }

    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// Shards of the name map, built in parallel when the index loads.
const SHARDS: usize = 16;

/// A string-keyed map split by key hash into [`SHARDS`] maps, so that
/// rebuilding it from millions of symbols can use every core.
#[derive(Clone)]
struct ShardedMap<V> {
    shards: Vec<FastMap<String, V>>,
}

impl<V> Default for ShardedMap<V> {
    fn default() -> Self {
        Self { shards: (0..SHARDS).map(|_| FastMap::default()).collect() }
    }
}

impl<V> ShardedMap<V> {
    /// A hash independent of the one inside each shard (different seed),
    /// so a shard's keys still spread over all of its buckets.
    fn shard_of(key: &str) -> usize {
        let mut hasher = FxHasher(0x9e37_79b9_7f4a_7c15);
        std::hash::Hasher::write(&mut hasher, key.as_bytes());
        (std::hash::Hasher::finish(&hasher) >> 60) as usize % SHARDS
    }

    fn get(&self, key: &str) -> Option<&V> {
        self.shards[Self::shard_of(key)].get(key)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.shards[Self::shard_of(key)].get_mut(key)
    }

    fn remove(&mut self, key: &str) -> Option<V> {
        self.shards[Self::shard_of(key)].remove(key)
    }

    fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    fn clear(&mut self) {
        self.shards.iter_mut().for_each(FastMap::clear);
    }

    fn iter(&self) -> impl Iterator<Item = (&String, &V)> {
        self.shards.iter().flat_map(|shard| shard.iter())
    }

    fn shard_mut(&mut self, key: &str) -> &mut FastMap<String, V> {
        &mut self.shards[Self::shard_of(key)]
    }
}

/// Appends a posting under `key`, allocating the key only when it is new
/// (most names are seen many times).
fn push_posting<V: Default>(map: &mut FastMap<String, V>, key: &str, value: impl FnOnce() -> V, push: impl FnOnce(&mut V)) {
    match map.get_mut(key) {
        Some(v) => push(v),
        None => push(map.entry(key.to_owned()).or_insert_with(value)),
    }
}

/// Adds a posting where [`ProjectIndex::rebuild_maps`] would have it, so
/// which of two same-named declarations is found first never depends on the
/// order the files were indexed or saved in.
fn insert_by_path(list: &mut Vec<(Arc<str>, u32)>, path: &Arc<str>, i: usize) {
    let at = list.partition_point(|(p, _)| p <= path);
    list.insert(at, (path.clone(), i as u32));
}

pub fn stat(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    Some((meta.len(), mtime))
}

/// Files git would show: tracked plus untracked, minus ignored; with the
/// files of every nested root (Directory Mappings) under their folder, as
/// IntelliJ indexes all of a multi-root project. A folder that isn't a
/// repository itself (a folder of roots) adds its own loose files.
pub fn list_files(root: &Path) -> Vec<String> {
    let mut files = git_files(root).unwrap_or_else(|| loose_files(root));
    // (Unregistered nested repositories are project files too.)
    let scan = crate::git::roots::scan(root);
    for nested in scan.roots.into_iter().chain(scan.unmapped) {
        let Ok(rel) = nested.strip_prefix(root) else { continue };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let prefix = format!("{}/", rel.to_string_lossy().replace('\\', "/"));
        // (A repository git refuses, say one owned by another user, still
        // shows its files.)
        let inner = git_files(&nested).unwrap_or_else(|| loose_files(&nested));
        files.retain(|f| !f.starts_with(&prefix));
        files.extend(inner.into_iter().map(|f| format!("{prefix}{f}")));
    }
    // Mark Directory As › Excluded.
    let excluded = crate::infra::excluded_store::load_for_mappings(scan.file.as_deref());
    if !excluded.is_empty() {
        files.retain(|f| !excluded.is_excluded(f));
    }
    files.sort();
    files.dedup();
    files
}

/// `git ls-files` of a repository's folder; `None` outside a repository.
/// (Nested repositories, listed as folders, are left out.)
fn git_files(dir: &Path) -> Option<Vec<String>> {
    let ls_files = |args: &[&str]| {
        crate::git::git_process()
            .args(["ls-files", "-z"])
            .args(args)
            .current_dir(dir)
            .output()
            .ok()
            .filter(|o| o.status.success())
    };
    // The two listings run side by side: each one reads the whole index, and
    // one after the other they made listing a project's files twice as slow.
    let (output, deleted) = std::thread::scope(|scope| {
        let deleted = scope.spawn(|| ls_files(&["--deleted"]));
        let output = ls_files(&["--cached", "--others", "--exclude-standard"]);
        (output, deleted.join().ok().flatten())
    });
    let output = output?;
    // Files still in the index but gone from disk (deleted, moved away)
    // aren't in the project any more.
    let deleted: std::collections::HashSet<Vec<u8>> = deleted
        .map(|o| o.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect())
        .unwrap_or_default();
    Some(
        output
            .stdout
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty() && !p.ends_with(b"/") && !deleted.contains(*p))
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect(),
    )
}

/// Files of a folder outside any repository, not descending into
/// repositories (listed on their own) or build folders.
fn loose_files(root: &Path) -> Vec<String> {
    const CAP: usize = 200_000;
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => {
                    let name = entry.file_name();
                    if !crate::git::roots::SKIP.contains(&name.to_string_lossy().as_ref()) && !path.join(".git").exists() {
                        stack.push(path);
                    }
                }
                Ok(t) if t.is_file() => {
                    if let Ok(rel) = path.strip_prefix(root) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
                _ => {}
            }
            if out.len() >= CAP {
                return out;
            }
        }
    }
    out
}

pub fn index_file(root: &Path, rel: &str) -> Option<FileEntry> {
    index_path(&root.join(rel), Lang::from_path(rel)?, true)
}

/// Indexes one file; `.h` files get their language from their contents.
/// Library files skip bridges: those are the project's own boundaries.
pub fn index_path(path: &Path, mut lang: Lang, with_bridges: bool) -> Option<FileEntry> {
    let (size, mtime) = stat(path)?;
    if size > MAX_FILE_SIZE || !path.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut text = String::from_utf8_lossy(&bytes);
    if path.extension().is_some_and(|e| e == "h") {
        lang = Lang::for_header(&text);
    }
    // System headers hide declarations behind attribute macros the
    // parser can't see through (glibc's __THROW, libstdc++'s _GLIBCXX_…).
    if !with_bridges && matches!(lang, Lang::C | Lang::Cpp | Lang::ObjC) {
        text = std::borrow::Cow::Owned(super::libraries::blank_macros(&text));
    }
    let Declared { symbols, mut anonymous } = symbols::declared(lang, &text);
    if !with_bridges {
        anonymous = Vec::new();
    }
    let rel = path.to_string_lossy();
    let bridges = if with_bridges { bridge::extract(lang, &rel, &text, &symbols) } else { Vec::new() };
    Some(FileEntry { lang, mtime, size, symbols, bridges, anonymous })
}

/// Which letters and digits (case-insensitive) a name contains, one bit
/// each: a query matches only names having all of its own.
pub fn char_mask(text: &str) -> u64 {
    text.bytes().fold(0, |mask, b| match b.to_ascii_lowercase() {
        c @ b'a'..=b'z' => mask | 1 << (c - b'a'),
        c @ b'0'..=b'9' => mask | 1 << (26 + c - b'0'),
        _ => mask,
    })
}

/// Files that changed since the index was taken, see [`ProjectIndex::scan`].
pub struct IndexChanges {
    all_files: Vec<String>,
    removed: Vec<String>,
    updated: Vec<(String, FileEntry)>,
}

/// Indexes files on every core, reporting (done, total).
fn index_files(root: &Path, files: &[String], progress: &(dyn Fn(usize, usize) + Sync)) -> Vec<(String, FileEntry)> {
    let total = files.len();
    if total == 0 {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(rel) = files.get(i) else { break };
                        if let Some(entry) = index_file(root, rel) {
                            out.push((rel.clone(), entry));
                        }
                        let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if d % 64 == 0 || d == total {
                            progress(d, total);
                        }
                    }
                    out
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

impl ProjectIndex {
    fn cache_path(root: &Path) -> Option<PathBuf> {
        let output = crate::git::git_process()
            .args(["rev-parse", "--absolute-git-dir"])
            .current_dir(root)
            .output()
            .ok()?;
        let dir = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        // A folder outside every repository keeps it in Junction's own.
        let dir = if dir.is_empty() { crate::settings::folder_data_dir(root) } else { PathBuf::from(dir).join("junction") };
        Some(dir.join("index.bin"))
    }

    /// The cached index for a project, or an empty one.
    pub fn load(root: &Path) -> Self {
        let path = Self::cache_path(root);
        if let Some(path) = &path {
            // The JSON cache of earlier versions.
            std::fs::remove_file(path.with_extension("json")).ok();
        }
        let cached = path
            .and_then(|p| read_cache::<ProjectIndex>(&p, CACHE_VERSION))
            .filter(|index| index.version == CACHE_VERSION);
        let mut index = cached.unwrap_or_default();
        index.version = CACHE_VERSION;
        index.root = root.to_path_buf();
        index.rebuild_maps();
        index.refresh_modules();
        index
    }

    /// Re-reads the module graph from the build files.
    pub fn refresh_modules(&mut self) {
        let root = self.root.clone();
        let read = |rel: &str| std::fs::read_to_string(root.join(rel)).ok();
        let mut modules = crate::domain::modules::ModuleGraph::build(&self.all_files, &read);
        for (dir, variant) in &self.picked {
            modules.pick(dir, variant);
        }
        self.modules = std::sync::Arc::new(modules);
    }

    pub fn save(&self) {
        let Some(path) = Self::cache_path(&self.root) else { return };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let tmp = path.with_extension("bin.tmp");
        let written = std::fs::File::create(&tmp).ok().is_some_and(|file| {
            let mut out = std::io::BufWriter::with_capacity(1 << 20, file);
            bincode::serialize_into(&mut out, self).is_ok() && std::io::Write::flush(&mut out).is_ok()
        });
        if written {
            std::fs::rename(&tmp, &path).ok();
        } else {
            std::fs::remove_file(&tmp).ok();
        }
    }

    /// Re-lists the project and re-indexes changed files in parallel,
    /// reporting (done, total) of the files that needed work. Returns
    /// whether anything changed.
    pub fn update(&mut self, progress: &(dyn Fn(usize, usize) + Sync)) -> bool {
        match self.scan(progress) {
            Some(changes) => {
                self.apply(changes);
                true
            }
            None => false,
        }
    }

    /// What changed on disk since the index was taken, with the changed
    /// files already parsed; `None` when nothing did. Only reads the
    /// index, so queries keep answering from it meanwhile.
    pub fn scan(&self, progress: &(dyn Fn(usize, usize) + Sync)) -> Option<IndexChanges> {
        let all = list_files(&self.root);
        let mut stale: Vec<String> = Vec::new();
        let mut kept = HashSet::new();
        for rel in &all {
            if Lang::from_path(rel).is_none() {
                continue;
            }
            let current = stat(&self.root.join(rel));
            match (self.files.get(rel), current) {
                (Some(entry), Some((size, mtime))) if entry.size == size && entry.mtime == mtime => {
                    kept.insert(rel.as_str());
                }
                (_, Some((size, _))) if size <= MAX_FILE_SIZE => stale.push(rel.clone()),
                _ => {}
            }
        }
        // Deleted, now ignored, too large, or about to be re-indexed.
        let removed: Vec<String> = self.files.keys().filter(|rel| !kept.contains(rel.as_str())).cloned().collect();
        if stale.is_empty() && removed.is_empty() && all == self.all_files {
            return None;
        }
        let updated = index_files(&self.root, &stale, progress);
        Some(IndexChanges { all_files: all, removed, updated })
    }

    /// Applies what [`scan`](Self::scan) found.
    pub fn apply(&mut self, changes: IndexChanges) {
        self.all_files = changes.all_files;
        // Many changes (a branch switch): rebuilding the lookups is quicker.
        let rebuild = changes.removed.len() + changes.updated.len() > 1000.max(self.files.len() / 8);
        for rel in &changes.removed {
            if let Some(old) = self.files.remove(rel) {
                if !rebuild {
                    self.unmap(rel, &old);
                }
            }
        }
        for (rel, entry) in changes.updated {
            if !rebuild {
                self.map(&rel, &entry);
            }
            self.files.insert(rel, entry);
        }
        if rebuild {
            self.rebuild_maps();
        }
        self.refresh_modules();
    }

    /// Re-indexes one file now (after a save in the editor).
    pub fn refresh_file(&mut self, rel: &str) {
        if let Some(old) = self.files.remove(rel) {
            self.unmap(rel, &old);
        }
        if let Some(entry) = index_file(&self.root, rel) {
            self.map(rel, &entry);
            self.files.insert(rel.to_owned(), entry);
        }
        if rel.ends_with("build.gradle.kts") || rel.ends_with("build.gradle") {
            self.refresh_modules();
        }
    }

    fn map(&mut self, path: &str, entry: &FileEntry) {
        let path: Arc<str> = path.into();
        for (i, s) in entry.symbols.iter().enumerate() {
            push_posting(self.names.shard_mut(&s.name), &s.name, || (char_mask(&s.name), Vec::new()), |v| insert_by_path(&mut v.1, &path, i));
            for parent in &s.supers {
                push_posting(&mut self.subtypes, parent, Vec::new, |v| insert_by_path(v, &path, i));
            }
        }
        for (i, a) in entry.anonymous.iter().enumerate() {
            for parent in &a.class.supers {
                push_posting(&mut self.anonymous, parent, Vec::new, |v| insert_by_path(v, &path, i));
            }
        }
        for (i, b) in entry.bridges.iter().enumerate() {
            push_posting(&mut self.keys, &b.key, Vec::new, |v| insert_by_path(v, &path, i));
        }
    }

    fn unmap(&mut self, path: &str, entry: &FileEntry) {
        for s in &entry.symbols {
            if let Some((_, list)) = self.names.get_mut(&s.name) {
                list.retain(|(p, _)| &**p != path);
                if list.is_empty() {
                    self.names.remove(&s.name);
                }
            }
            for parent in &s.supers {
                if let Some(list) = self.subtypes.get_mut(parent) {
                    list.retain(|(p, _)| &**p != path);
                    if list.is_empty() {
                        self.subtypes.remove(parent);
                    }
                }
            }
        }
        for parent in entry.anonymous.iter().flat_map(|a| &a.class.supers) {
            if let Some(list) = self.anonymous.get_mut(parent) {
                list.retain(|(p, _)| &**p != path);
                if list.is_empty() {
                    self.anonymous.remove(parent);
                }
            }
        }
        for b in &entry.bridges {
            if let Some(list) = self.keys.get_mut(&b.key) {
                list.retain(|(p, _)| &**p != path);
                if list.is_empty() {
                    self.keys.remove(&b.key);
                }
            }
        }
    }

    /// Builds the name, supertype and bridge maps from the files: the name
    /// map's shards on every core (seconds on the Linux kernel otherwise),
    /// the two small maps beside them.
    fn rebuild_maps(&mut self) {
        self.names.clear();
        self.keys.clear();
        self.subtypes.clear();
        self.anonymous.clear();
        // By path: what is found first is the same on every run.
        let mut files: Vec<(Arc<str>, &FileEntry)> = self.files.iter().map(|(path, entry)| (Arc::from(path.as_str()), entry)).collect();
        files.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, SHARDS);
        let per_thread = SHARDS.div_ceil(threads);
        let (names, subtypes, anonymous, keys) = (&mut self.names, &mut self.subtypes, &mut self.anonymous, &mut self.keys);
        std::thread::scope(|scope| {
            for (chunk, shards) in names.shards.chunks_mut(per_thread).enumerate() {
                let files = &files;
                scope.spawn(move || {
                    let first = chunk * per_thread;
                    for (path, entry) in files {
                        for (i, s) in entry.symbols.iter().enumerate() {
                            let Some(shard) = ShardedMap::<()>::shard_of(&s.name).checked_sub(first).and_then(|at| shards.get_mut(at)) else { continue };
                            push_posting(shard, &s.name, || (char_mask(&s.name), Vec::new()), |v| v.1.push((path.clone(), i as u32)));
                        }
                    }
                });
            }
            for (path, entry) in &files {
                for (i, s) in entry.symbols.iter().enumerate() {
                    for parent in &s.supers {
                        push_posting(subtypes, parent, Vec::new, |v| v.push((path.clone(), i as u32)));
                    }
                }
                for (i, a) in entry.anonymous.iter().enumerate() {
                    for parent in &a.class.supers {
                        push_posting(anonymous, parent, Vec::new, |v| v.push((path.clone(), i as u32)));
                    }
                }
                for (i, b) in entry.bridges.iter().enumerate() {
                    push_posting(keys, &b.key, Vec::new, |v| v.push((path.clone(), i as u32)));
                }
            }
        });
    }

    pub fn symbol_count(&self) -> usize {
        self.files.values().map(|f| f.symbols.len()).sum()
    }

    /// Symbols with this exact name: the project's, then the libraries'.
    pub fn symbols_named<'a>(&'a self, name: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a Symbol)> + 'a {
        self.project_symbols_named(name).chain(self.external.symbols_named(name))
    }

    pub fn project_symbols_named<'a>(&'a self, name: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a Symbol)> + 'a {
        self.names.get(name).into_iter().flat_map(|(_, at)| at).filter_map(|(path, i)| {
            let (path, entry) = self.files.get_key_value(&**path)?;
            Some((path.as_str(), entry, entry.symbols.get(*i as usize)?))
        })
    }

    /// The symbols that name `parent`, or a `typealias` of it, as a
    /// supertype: the project's, then the libraries'.
    pub fn subtypes_of<'a>(&'a self, parent: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a Symbol)> + 'a {
        let mut names = vec![parent.to_owned()];
        let mut next = 0;
        while next < names.len() && names.len() < 8 {
            for (_, _, s) in self.naming(&names[next]) {
                if s.kind == SymbolKind::TypeAlias && !names.contains(&s.name) && self.only_means(&s.name, &names[next]) {
                    names.push(s.name.clone());
                }
            }
            next += 1;
        }
        names.into_iter().flat_map(move |name| self.naming(&name)).filter(|(_, _, s)| s.kind != SymbolKind::TypeAlias)
    }

    /// Whether every type called `alias` is a `typealias` of `target`: a
    /// class or another alias of that name, and a supertype written so can't
    /// be told apart.
    fn only_means(&self, alias: &str, target: &str) -> bool {
        self.symbols_named(alias).all(|(_, _, s)| !s.kind.is_type() || s.kind == SymbolKind::TypeAlias && s.supers.first().is_some_and(|t| t == target))
    }

    /// The symbols with `parent` among their [`Symbol::supers`].
    fn naming<'a>(&'a self, parent: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a Symbol)> + use<'a> {
        let project = self.subtypes.get(parent).into_iter().flatten().filter_map(|(path, i)| {
            let (path, entry) = self.files.get_key_value(&**path)?;
            Some((path.as_str(), entry, entry.symbols.get(*i as usize)?))
        });
        // Libraries' too, as IntelliJ lists them after the project's.
        project.chain(self.external.subtypes_of(parent))
    }

    /// The project's anonymous classes that name `parent` as a supertype.
    pub fn anonymous_subtypes_of<'a>(&'a self, parent: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a Anonymous)> + 'a {
        self.anonymous.get(parent).into_iter().flatten().filter_map(|(path, i)| {
            let (path, entry) = self.files.get_key_value(&**path)?;
            Some((path.as_str(), entry, entry.anonymous.get(*i as usize)?))
        })
    }

    /// Whether a file's entry already reflects this editor text.
    pub fn indexes_text(&self, rel: &str, text: &str) -> bool {
        self.files.get(rel).is_none_or(|entry| self.synced.get(rel) == Some(&(text_hash(text), entry.mtime)))
    }

    /// Re-indexes a file from the editor's text when it has unsaved
    /// changes, as IntelliJ's PSI follows the document: navigation in an
    /// edited file otherwise lands on the lines the saved file had. The
    /// entry gets mtime 0, so the next scan reads the saved file again.
    /// Returns whether the entry's symbols changed.
    pub fn sync_text(&mut self, rel: &str, text: &str) -> bool {
        let Some(entry) = self.files.get(rel) else { return false };
        let hash = text_hash(text);
        if self.synced.get(rel) == Some(&(hash, entry.mtime)) {
            return false;
        }
        let saved = entry.mtime != 0
            && entry.size == text.len() as u64
            && std::fs::read(self.root.join(rel)).is_ok_and(|bytes| bytes == text.as_bytes());
        if !saved {
            let lang = entry.lang;
            let Declared { symbols, anonymous } = symbols::declared_shared(lang, text);
            let bridges = bridge::extract(lang, &self.root.join(rel).to_string_lossy(), text, &symbols);
            let edited = FileEntry { lang, mtime: 0, size: text.len() as u64, symbols, bridges, anonymous };
            if let Some(old) = self.files.remove(rel) {
                self.unmap(rel, &old);
            }
            self.map(rel, &edited);
            self.files.insert(rel.to_owned(), edited);
            self.edited.insert(rel.to_owned(), Arc::from(text));
        } else {
            self.edited.remove(rel);
        }
        let mtime = self.files.get(rel).map_or(0, |e| e.mtime);
        self.synced.insert(rel.to_owned(), (hash, mtime));
        !saved
    }

    #[cfg(test)]
    pub fn insert_for_test(&mut self, path: &str, entry: FileEntry) {
        self.map(path, &entry);
        self.files.insert(path.to_owned(), entry);
    }

    /// A project file's text as its entry was built from: the unsaved
    /// editor text when the entry came from it, else the file on disk;
    /// a library file (absolute path) from disk.
    pub fn read_text(&self, path: &str) -> Option<String> {
        if let Some(text) = self.edited.get(path).filter(|_| self.files.get(path).is_some_and(|e| e.mtime == 0)) {
            return Some(text.to_string());
        }
        super::file_facts::read(path, || {
            let full = if Self::is_external(path) { PathBuf::from(path) } else { self.root.join(path) };
            std::fs::read_to_string(full).ok()
        })
    }

    /// The hash of [`read_text`](Self::read_text)'s unsaved text, when the
    /// entry came from one: a cache keyed by the entry's mtime can't tell
    /// two edits apart (both are 0).
    pub fn edited_hash(&self, path: &str) -> Option<u64> {
        self.edited.get(path).filter(|_| self.files.get(path).is_some_and(|e| e.mtime == 0)).map(|t| text_hash(t))
    }

    /// A project or library file's entry.
    pub fn file(&self, path: &str) -> Option<&FileEntry> {
        self.files.get(path).or_else(|| self.external.files.get(path))
    }

    /// Every file, the project's first.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &FileEntry)> {
        self.files.iter().chain(self.external.files.iter()).map(|(path, entry)| (path.as_str(), entry))
    }

    /// Whether a path is a library file rather than the project's.
    pub fn is_external(path: &str) -> bool {
        Path::new(path).is_absolute()
    }

    /// Bridge sites with this key.
    pub fn bridges_keyed<'a>(&'a self, key: &str) -> impl Iterator<Item = (&'a str, &'a FileEntry, &'a BridgeItem)> + 'a {
        self.keys.get(key).into_iter().flatten().filter_map(|(path, i)| {
            let (path, entry) = self.files.get_key_value(&**path)?;
            Some((path.as_str(), entry, entry.bridges.get(*i as usize)?))
        })
    }

    /// The project's symbol names, for Go to Symbol.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.names.iter().map(|(name, _)| name)
    }

    /// The project's symbol names with their [`char_mask`].
    pub fn names_with_masks(&self) -> impl Iterator<Item = (&String, u64)> {
        self.names.iter().map(|(name, (mask, _))| (name, *mask))
    }

    /// Symbol names only libraries have.
    pub fn external_names(&self) -> impl Iterator<Item = &String> {
        self.external.names().filter(|n| !self.names.contains_key(*n))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_named_symbols_come_by_path_however_they_were_indexed() {
        let dir = std::env::temp_dir().join(format!("junction-order-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["c", "a", "b"] {
            std::fs::write(dir.join(format!("{name}.kt")), "fun same() {}\nfun same(x: Int) {}\n").unwrap();
        }
        let mut index = super::ProjectIndex::default();
        index.root = dir.clone();
        for name in ["c.kt", "a.kt", "b.kt", "a.kt"] {
            index.refresh_file(name);
        }
        let found: Vec<(String, u32)> = index.symbols_named("same").map(|(p, _, s)| (p.to_owned(), s.line)).collect();
        let expected: Vec<(String, u32)> = ["a.kt", "b.kt", "c.kt"].iter().flat_map(|p| [(p.to_string(), 0), (p.to_string(), 1)]).collect();
        assert_eq!(found, expected);
        std::fs::remove_dir_all(&dir).ok();
    }

    use super::*;

    #[test]
    fn lists_the_files_of_nested_and_sibling_roots() {
        let dir = std::env::temp_dir().join(format!("junction-list-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let git = |at: &Path, args: &[&str]| {
            std::process::Command::new("git").args(args).current_dir(at).output().unwrap();
        };
        // A project repository ignoring its nested one, and a folder of two repositories.
        for (repo, file) in [("proj", "a.kt"), ("proj/libs/core", "b.kt"), ("ws/app", "c.kt"), ("ws/lib", "src/d.kt")] {
            let at = dir.join(repo);
            std::fs::create_dir_all(at.join(file).parent().unwrap()).unwrap();
            std::fs::write(at.join(file), "x").unwrap();
            git(&at, &["init", "-q"]);
        }
        std::fs::write(dir.join("proj/.gitignore"), "libs/\n").unwrap();
        std::fs::write(dir.join("ws/README.md"), "x").unwrap();
        assert_eq!(list_files(&dir.join("proj")), vec![".gitignore", "a.kt", "libs/core/b.kt"]);
        assert_eq!(list_files(&dir.join("ws")), vec!["README.md", "app/c.kt", "lib/src/d.kt"]);
        // Ignoring a repository in Directory Mappings keeps its files in
        // the index. Explicit folder exclusions still win.
        let ws = dir.join("ws");
        crate::git::roots::register(&ws, &[ws.join("lib")], false).unwrap();
        assert_eq!(list_files(&ws), vec!["README.md", "app/c.kt", "lib/src/d.kt"]);
        use crate::domain::excluded_folders::{ExcludedFolders, ExcludedStore};
        let store = crate::infra::excluded_store::DiskExcluded::for_project(&ws).unwrap();
        store.save(&ExcludedFolders::parse("lib/src")).unwrap();
        assert_eq!(list_files(&ws), vec!["README.md", "app/c.kt"]);
        store.save(&ExcludedFolders::default()).unwrap();
        let _ = std::fs::remove_file(crate::git::roots::mappings_file(&dir.join("ws")).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn leaves_out_files_deleted_from_disk() {
        let dir = std::env::temp_dir().join(format!("junction-list-deleted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["gone.kt", "staged.kt", "untracked.kt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        for args in [&["init", "-q"][..], &["add", "gone.kt", "staged.kt"]] {
            std::process::Command::new("git").args(args).current_dir(&dir).output().unwrap();
        }
        std::fs::remove_file(dir.join("gone.kt")).unwrap();
        assert_eq!(list_files(&dir), vec!["staged.kt", "untracked.kt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_old_and_corrupt_caches() {
        let path = std::env::temp_dir().join(format!("junction-cache-{}.bin", std::process::id()));
        // A string's bytes where a length should be: read as a length they ask
        // for exabytes, which used to abort at startup.
        let mut bytes = CACHE_VERSION.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"keystore/release.jks");
        std::fs::write(&path, &bytes).unwrap();
        assert!(read_cache::<ProjectIndex>(&path, CACHE_VERSION).is_none());
        bytes[..4].copy_from_slice(&3u32.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        assert!(read_cache::<ProjectIndex>(&path, CACHE_VERSION).is_none());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn indexes_incrementally() {
        let dir = std::env::temp_dir().join(format!("junction-index-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let git = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(&dir).output().unwrap();
        git(&["init", "-q"]);
        std::fs::write(dir.join("src/lib.rs"), "pub fn alpha() {}\n").unwrap();
        std::fs::write(dir.join("api.h"), "int alpha(void);\n").unwrap();
        std::fs::write(dir.join(".gitignore"), "target/\n").unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("target/gen.rs"), "fn ignored() {}\n").unwrap();

        let mut index = ProjectIndex::load(&dir);
        assert!(index.update(&|_, _| {}));
        assert_eq!(index.files.len(), 2);
        assert_eq!(index.symbols_named("alpha").count(), 2);
        assert!(index.symbols_named("ignored").next().is_none());
        assert_eq!(index.bridges_keyed("c:alpha").count(), 1);
        index.save();

        let mut reloaded = ProjectIndex::load(&dir);
        assert_eq!(reloaded.files.len(), 2);
        assert!(!reloaded.update(&|_, _| panic!("nothing should be re-indexed")));

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("src/lib.rs"), "pub fn beta() {}\n").unwrap();
        assert!(reloaded.update(&|_, _| {}));
        assert!(reloaded.symbols_named("alpha").all(|(p, _, _)| p == "api.h"));
        assert_eq!(reloaded.symbols_named("beta").count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn follows_unsaved_editor_text() {
        let dir = std::env::temp_dir().join(format!("junction-index-sync-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let saved = "class A {\n    fun f() {}\n}\n";
        std::fs::write(dir.join("A.kt"), saved).unwrap();
        let mut index = ProjectIndex::load(&dir);
        assert!(index.update(&|_, _| {}));
        let line_of = |index: &ProjectIndex, name: &str| index.symbols_named(name).map(|(_, _, s)| s.line).next();
        assert_eq!(line_of(&index, "f"), Some(1));

        // The saved text: nothing to re-index.
        assert!(!index.indexes_text("A.kt", saved));
        index.sync_text("A.kt", saved);
        assert!(index.indexes_text("A.kt", saved));
        assert_ne!(index.file("A.kt").unwrap().mtime, 0);

        let edited = "class A {\n    val x = 1\n    fun f() {}\n    fun g() {}\n}\n";
        assert!(!index.indexes_text("A.kt", edited));
        index.sync_text("A.kt", edited);
        assert!(index.indexes_text("A.kt", edited));
        assert_eq!(line_of(&index, "f"), Some(2));
        assert_eq!(line_of(&index, "g"), Some(3));
        // What reads the entry's lines reads the text they came from.
        assert_eq!(index.read_text("A.kt").as_deref(), Some(edited));
        assert!(index.edited_hash("A.kt").is_some());

        // Changes discarded: back to the saved file.
        index.sync_text("A.kt", saved);
        assert_eq!(line_of(&index, "f"), Some(1));
        assert!(index.symbols_named("g").next().is_none());
        assert_eq!(index.read_text("A.kt").as_deref(), Some(saved));
        // Files the index doesn't have stay out of it.
        index.sync_text("B.kt", "class B");
        assert!(index.file("B.kt").is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Reads a bincode cache whose first field is its `version: u32`. A file
/// from another version is skipped before decoding: its layout differs, so a
/// string's bytes could be read as a length, and allocating that aborts the
/// process instead of failing. Decoding is also capped at the file's size so
/// a truncated or corrupt file fails cleanly.
pub fn read_cache<T: serde::de::DeserializeOwned>(path: &Path, version: u32) -> Option<T> {
    use bincode::Options;
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut head = [0u8; 4];
    file.read_exact(&mut head).ok()?;
    if u32::from_le_bytes(head) != version {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .allow_trailing_bytes()
        .with_limit(len)
        .deserialize_from(std::io::BufReader::with_capacity(1 << 20, file))
        .ok()
}
