use anyhow::Result;

use super::Repository;

/// One row of the log, with only what the table and graph need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    /// Shared between a person's commits.
    pub author_name: std::sync::Arc<str>,
    pub author_email: std::sync::Arc<str>,
    /// Unix seconds.
    pub author_time: i64,
    pub subject: String,
    /// The project root the commit belongs to (its index in the model's
    /// roots), when the Log shows several repositories.
    pub root: u16,
}

impl Commit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(8)]
    }

}

/// What the Log's filter bar selects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogFilter {
    /// Branch or tag names; empty means all refs (`--all`).
    pub branches: Vec<String>,
    /// Matches the commit message or a hash prefix.
    pub text: String,
    pub regex: bool,
    pub match_case: bool,
    /// Authors (names or emails); a commit by any of them matches.
    pub authors: Vec<String>,
    /// Passed to `--since`, e.g. `7 days ago`.
    pub since: Option<String>,
    /// Passed to `--until` (a custom date range's end).
    pub until: Option<String>,
    pub paths: Vec<String>,
    /// History for Selection: 1-based inclusive line range in the single path (`git log -L`).
    pub lines: Option<(usize, usize)>,
    /// View Options › Sort by date (`--date-order`); set from the settings.
    pub date_order: bool,
    /// Paths › the roots shown in a multi-root project; empty shows all.
    pub roots: Vec<std::path::PathBuf>,
}

const FIELD: char = '\u{1f}';
const RECORD: char = '\u{1e}';

/// How many commits the Log shows before the rest is loaded in the background.
pub const FIRST_PAGE: usize = 1000;

pub fn load_log(repository: &Repository, filter: &LogFilter, limit: Option<usize>) -> Result<Vec<Commit>> {
    load(repository, filter, limit, false)
}

/// The first page shown while the whole log loads. Sorting needs git to
/// walk the history up to the oldest ref first, which takes seconds in a
/// large repository unless git has a commit-graph; without one the page
/// comes in commit date order. Tags pointing deep into the history slow
/// the walk too, so the page leaves them out (it is replaced moments later).
pub fn load_first_page(repository: &Repository, filter: &LogFilter) -> Result<Vec<Commit>> {
    load(repository, filter, Some(FIRST_PAGE), true)
}

/// The Log of several repositories: each root's commits (in git's order)
/// interleaved newest first, each keeping its own order, as IntelliJ shows
/// a multi-root project. A commit listed by two roots (the same history
/// cloned twice) is shown once.
pub fn merge_logs(mut logs: Vec<(u16, Vec<Commit>)>) -> Vec<Commit> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashMap, binary_heap::PeekMut};

    // One repository (the usual case): nothing to merge.
    if logs.len() == 1 {
        let (root, mut commits) = logs.pop().expect("one log");
        for commit in &mut commits {
            commit.root = root;
        }
        return commits;
    }
    let total: usize = logs.iter().map(|(_, l)| l.len()).sum();
    // Only commits listed by more than one root can repeat: find those
    // first, from the smaller logs, instead of remembering every hash of
    // a big history (a second on the Linux kernel).
    let (mut shared, distinct) = {
        let Some((biggest, (_, largest))) = logs.iter().enumerate().max_by_key(|(_, (_, l))| l.len()) else { return Vec::new() };
        // Bound the initial reservation: many roots can share one history.
        let mut repeated = HashMap::with_capacity((total - largest.len()).min(65_536));
        for (ix, (_, log)) in logs.iter().enumerate() {
            if ix != biggest {
                for commit in log {
                    repeated.entry(commit.hash.as_str()).and_modify(|seen| *seen = true).or_insert(false);
                }
            }
        }
        let mut distinct = repeated.len() + largest.len();
        if !repeated.is_empty() {
            for commit in largest {
                if let Some(seen) = repeated.get_mut(commit.hash.as_str()) {
                    *seen = true;
                    distinct -= 1;
                }
            }
        }
        // Keep only shared hashes. The flag now tracks emission into the result.
        let shared: HashMap<String, bool> = repeated.into_iter().filter(|(_, duplicate)| *duplicate).map(|(h, _)| (h.to_owned(), false)).collect();
        (shared, distinct)
    };
    let mut out = Vec::with_capacity(distinct);
    // Only a root's next commit participates. Dates within a root need
    // not be monotonic, and the first input root wins a tie.
    let mut iters: Vec<_> = logs.into_iter().map(|(root, commits)| (root, commits.into_iter())).collect();
    let mut heads: BinaryHeap<_> = iters
        .iter()
        .enumerate()
        .filter_map(|(ix, (_, it))| it.as_slice().first().map(|c| (c.author_time, Reverse(ix))))
        .collect();
    while let Some(mut head) = heads.peek_mut() {
        let (_, Reverse(ix)) = *head;
        let (root, it) = &mut iters[ix];
        let mut commit = it.next().expect("nonempty root");
        if let Some(next) = it.as_slice().first() {
            head.0 = next.author_time;
        } else {
            PeekMut::pop(head);
        }
        if shared.get_mut(&commit.hash).is_some_and(|seen| std::mem::replace(seen, true)) {
            continue;
        }
        commit.root = *root;
        out.push(commit);
    }
    out
}

fn load(repository: &Repository, filter: &LogFilter, limit: Option<usize>, first_page: bool) -> Result<Vec<Commit>> {
    let sorted = !first_page || has_commit_graph(repository);
    let mut args: Vec<String> = vec!["log".into()];
    if sorted {
        // IntelliJ's default is IntelliSort; topological order keeps branches
        // contiguous in the graph the same way.
        args.push(if filter.date_order { "--date-order" } else { "--topo-order" }.into());
    }
    args.push("--no-color".into());
    args.push(format!("--format={RECORD}%H{FIELD}%P{FIELD}%an{FIELD}%ae{FIELD}%at{FIELD}%s"));
    if filter.branches.is_empty() && first_page {
        args.extend(["--branches".into(), "--remotes".into()]);
        // (An unborn HEAD, as in a clone of a repository whose default branch is gone, isn't listed.)
        if repository.run(["rev-parse", "--verify", "-q", "HEAD"]).is_ok() {
            args.push("HEAD".into());
        }
    } else if filter.branches.is_empty() {
        // Stashes and shelves are listed separately, as in IntelliJ.
        // (`--exclude` only applies to the `--all` after it.)
        args.push("--exclude=refs/stash".into());
        args.push("--exclude=refs/junction/*".into());
        args.push("--all".into());
    }
    for author in &filter.authors {
        args.push(format!("--author={author}"));
    }
    if let Some(since) = &filter.since {
        args.push(format!("--since={since}"));
    }
    if let Some(until) = &filter.until {
        args.push(format!("--until={until}"));
    }
    let text = filter.text.trim();
    let hash_search = !text.is_empty() && text.len() >= 4 && text.chars().all(|c| c.is_ascii_hexdigit());
    if let Some(limit) = limit.filter(|_| !hash_search) {
        args.push(format!("--max-count={limit}"));
    }
    if !text.is_empty() && !hash_search {
        args.push(format!("--grep={text}"));
        if !filter.regex {
            args.push("--fixed-strings".into());
        }
        if !filter.match_case {
            args.push("--regexp-ignore-case".into());
        }
    }
    args.extend(filter.branches.iter().cloned());
    // An empty repository has no HEAD; log of nothing is an empty list.
    if filter.branches.is_empty() && repository.run(["rev-parse", "--verify", "-q", "HEAD"]).is_err()
        && repository.run(["for-each-ref", "--count=1"]).map(|o| o.trim().is_empty()).unwrap_or(true)
    {
        return Ok(Vec::new());
    }
    match (filter.lines, filter.paths.as_slice()) {
        // History for Selection: commits that touched these lines (`-s` drops the patches).
        (Some((start, end)), [path]) => {
            args.push(format!("-L{start},{end}:{path}"));
            args.push("-s".into());
        }
        _ => {
            // File History follows renames, like IntelliJ's.
            // (`--follow` only works for a single file, not a folder.)
            if let [path] = filter.paths.as_slice() {
                if !repository.root().join(path).is_dir() {
                    args.push("--follow".into());
                }
            }
            args.push("--".into());
            // The repository's own folder ("" from the project root) is all of it.
            args.extend(filter.paths.iter().map(|p| if p.is_empty() { ".".to_owned() } else { p.clone() }));
        }
    }

    let mut commits = repository.run_streaming(&args, |out| {
        let mut commits = Vec::new();
        let mut record = Vec::new();
        let mut people = People::default();
        loop {
            record.clear();
            match out.read_until(RECORD as u8, &mut record) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if record.last() == Some(&(RECORD as u8)) {
                record.pop();
            }
            if let Some(commit) = parse_record(&String::from_utf8_lossy(&record), &mut people) {
                commits.push(commit);
            }
        }
        commits.shrink_to_fit();
        commits
    })?;
    if hash_search {
        // A hex string may be a hash prefix or a word in a message; IntelliJ matches both.
        let needle = text.to_ascii_lowercase();
        commits.retain(|c| c.hash.starts_with(&needle) || c.subject.to_lowercase().contains(&needle));
    }
    Ok(commits)
}

fn objects_dir(repository: &Repository) -> Option<std::path::PathBuf> {
    // Linked worktrees keep their objects in the main repository.
    let git_dir = repository.git_dir();
    let common = std::fs::read_to_string(git_dir.join("commondir")).ok().map(|c| git_dir.join(c.trim()));
    Some(common.unwrap_or_else(|| git_dir.to_path_buf()).join("objects"))
}

/// Whether git keeps a commit-graph, which lets it sort the log without
/// reading the whole history first.
pub fn has_commit_graph(repository: &Repository) -> bool {
    objects_dir(repository).is_some_and(|objects| {
        let info = objects.join("info");
        info.join("commit-graph").is_file() || info.join("commit-graphs").join("commit-graph-chain").is_file()
    })
}

/// Writes or extends git's commit-graph (what `git gc` and `git maintenance`
/// do), so the next log loads sorted in moments. Adding a layer for new
/// commits is cheap; the first write of a large history takes a while.
pub fn write_commit_graph(repository: &Repository) {
    let disabled = repository.run(["config", "--bool", "core.commitGraph"]).is_ok_and(|v| v.trim() == "false");
    if disabled {
        return;
    }
    crate::git::git_process()
        .args(["commit-graph", "write", "--reachable", "--split", "--no-progress"])
        .current_dir(repository.root())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok();
}

/// The rows of the parents (or else the children) of the commit at `row`,
/// top first: the edges the graph leads from it. A parent the log leaves
/// out (filtered) has no row.
pub fn linked_rows(commits: &[Commit], rows: &CommitRows, row: usize, parents: bool) -> Vec<usize> {
    let Some(commit) = commits.get(row) else { return Vec::new() };
    let mut linked: Vec<usize> = if parents {
        commit.parents.iter().filter_map(|p| rows.get(commits, p)).collect()
    } else {
        // A child is above its parents in every order the log is read in.
        (0..row).filter(|&ix| commits[ix].parents.contains(&commit.hash)).collect()
    };
    linked.sort_unstable();
    linked.dedup();
    linked
}

/// Finds a commit's row by its hash without scanning the log.
#[derive(Debug, Default)]
pub struct CommitRows(std::collections::HashMap<u64, u32>);

impl CommitRows {
    pub fn build(commits: &[Commit]) -> Self {
        let mut map = std::collections::HashMap::with_capacity(commits.len());
        for (ix, commit) in commits.iter().enumerate() {
            if let Some(key) = row_key(&commit.hash) {
                map.entry(key).or_insert(ix as u32);
            }
        }
        Self(map)
    }

    pub fn get(&self, commits: &[Commit], hash: &str) -> Option<usize> {
        let ix = row_key(hash).and_then(|key| self.0.get(&key)).map(|&ix| ix as usize);
        match ix {
            Some(ix) if commits.get(ix).is_some_and(|c| c.hash == hash) => Some(ix),
            // Not a full hash, or two hashes sharing the first 16 digits.
            _ => (hash.len() < 40 || ix.is_some()).then(|| commits.iter().position(|c| c.hash == hash)).flatten(),
        }
    }

    /// Selected rows in display order, skipping hashes left over from
    /// an earlier load. Merged logs already deduplicate shared commits.
    pub fn selected(&self, commits: &[Commit], lead: Option<&str>, extra: &std::collections::HashSet<String>) -> Vec<usize> {
        if extra.is_empty() {
            return lead.and_then(|h| self.get(commits, h)).into_iter().collect();
        }
        // For large ranges (especially Select All), one scan is cheaper
        // than looking up each hash and sorting the resulting indices.
        if extra.len() > commits.len() / 16 {
            return commits
                .iter()
                .enumerate()
                .filter(|(_, c)| Some(c.hash.as_str()) == lead || extra.contains(&c.hash))
                .map(|(ix, _)| ix)
                .collect();
        }
        let mut rows: Vec<usize> = extra
            .iter()
            .map(String::as_str)
            .chain(lead)
            .filter_map(|hash| self.get(commits, hash))
            .collect();
        rows.sort_unstable();
        rows.dedup();
        rows
    }
}

fn row_key(hash: &str) -> Option<u64> {
    u64::from_str_radix(hash.get(..16)?, 16).ok()
}

pub(crate) fn parse_log(output: &str) -> Vec<Commit> {
    let mut people = People::default();
    output.split(RECORD).filter_map(|r| parse_record(r, &mut people)).collect()
}

/// Author names and emails, each kept once.
#[derive(Default)]
struct People(std::collections::HashSet<std::sync::Arc<str>>);

impl People {
    fn get(&mut self, name: &str) -> std::sync::Arc<str> {
        if let Some(known) = self.0.get(name) {
            return known.clone();
        }
        let name: std::sync::Arc<str> = name.into();
        self.0.insert(name.clone());
        name
    }
}

fn parse_record(record: &str, people: &mut People) -> Option<Commit> {
    let record = record.trim_end_matches('\n');
    if record.is_empty() {
        return None;
    }
    let mut fields = record.splitn(6, FIELD);
    let hash = fields.next()?.to_owned();
    let parents = fields.next()?.split_whitespace().map(str::to_owned).collect();
    let author_name = people.get(fields.next()?);
    let author_email = people.get(fields.next()?);
    let author_time = fields.next()?.parse().unwrap_or(0);
    let subject = fields.next().unwrap_or_default().to_owned();
    Some(Commit { hash, parents, author_name, author_email, author_time, subject, root: 0 })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl FileChangeKind {
    fn from_status(status: &str) -> Self {
        match status.chars().next() {
            Some('A') => Self::Added,
            Some('D') => Self::Deleted,
            Some('R') => Self::Renamed,
            Some('C') => Self::Copied,
            Some('T') => Self::TypeChanged,
            _ => Self::Modified,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub kind: FileChangeKind,
    pub path: String,
    /// The source path for renames and copies.
    pub old_path: Option<String>,
}

/// Everything the details pane shows for one selected commit.
#[derive(Clone, Debug)]
pub struct CommitDetails {
    pub hash: String,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_time: i64,
    pub message: String,
    pub changes: Vec<FileChange>,
    /// Branches that contain this commit ("In 3 branches: main, …").
    pub containing_branches: Vec<String>,
    pub signature: Option<Signature>,
    /// The branches and signature are loaded (they come a moment after
    /// the rest: `branch --contains` walks history, verifying runs gpg).
    pub complete: bool,
}

/// A commit's GPG / SSH signature, as git verifies it (`%G?`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub status: char,
    pub signer: String,
    pub key: String,
}

impl Signature {
    pub fn is_good(&self) -> bool {
        self.status == 'G' || self.status == 'U'
    }

    /// The details pane wording, after IntelliJ's signature tooltip.
    pub fn describe(&self) -> String {
        let who = if self.signer.is_empty() { String::new() } else { format!(" by {}", self.signer) };
        let key = if self.key.is_empty() { String::new() } else { format!(" (key {})", self.key) };
        match self.status {
            'G' => format!("Verified signature{who}{key}"),
            'U' => format!("Good signature with unknown validity{who}{key}"),
            'X' => format!("Good signature, expired{who}{key}"),
            'Y' => format!("Good signature made by an expired key{who}{key}"),
            'R' => format!("Good signature made by a revoked key{who}{key}"),
            'B' => format!("Bad signature{who}{key}"),
            // `N` with a signature present: git couldn't check it (an SSH
            // signature without gpg.ssh.allowedSignersFile).
            'E' | 'N' => format!("Signed, but the signature can't be checked (missing key, gpg, or SSH allowed signers){key}"),
            _ => "Signed".to_owned(),
        }
    }
}

/// Verifies a commit's signature, only when it has one (verification runs gpg).
fn load_signature(repository: &Repository, hash: &str) -> Option<Signature> {
    let raw = repository.run(["cat-file", "commit", hash]).ok()?;
    let header = raw.split("\n\n").next().unwrap_or_default();
    if !header.lines().any(|l| l.starts_with("gpgsig")) {
        return None;
    }
    let output = repository
        .run(["-c", "log.showSignature=false", "show", "-s", &format!("--format=%G?{FIELD}%GS{FIELD}%GK"), hash])
        .unwrap_or_else(|_| "E".into());
    let mut fields = output.trim_end().splitn(3, FIELD);
    Some(Signature {
        status: fields.next().and_then(|f| f.chars().next()).unwrap_or('E'),
        signer: fields.next().unwrap_or_default().to_owned(),
        key: fields.next().unwrap_or_default().to_owned(),
    })
}

pub fn load_details(repository: &Repository, hash: &str) -> Result<CommitDetails> {
    let mut details = load_details_basic(repository, hash)?;
    (details.containing_branches, details.signature) = load_details_extra(repository, &details.hash);
    details.complete = true;
    Ok(details)
}

/// The header and the changed files, what the details pane shows first.
/// The two git calls run side by side (process start-up is most of their
/// time, on Windows especially).
pub fn load_details_basic(repository: &Repository, hash: &str) -> Result<CommitDetails> {
    let (header, changes) = std::thread::scope(|scope| {
        // Against the first parent; a root commit, against nothing.
        let changes = scope.spawn(|| {
            let parent = format!("{hash}^1");
            repository
                .run(["diff-tree", "--no-commit-id", "-r", "-M", "--name-status", "-z", &parent, hash])
                .or_else(|_| repository.run(["diff-tree", "--no-commit-id", "-r", "-M", "--name-status", "-z", "--root", hash]))
        });
        let header = repository.run([
            "show",
            "-s",
            &format!("--format=%H{FIELD}%P{FIELD}%an{FIELD}%ae{FIELD}%at{FIELD}%cn{FIELD}%ce{FIELD}%ct{FIELD}%B"),
            hash,
        ]);
        (header, changes.join().unwrap_or_else(|_| Err(anyhow::anyhow!("diff-tree failed"))))
    });
    let header = header?;
    let mut fields = header.splitn(9, FIELD);
    let mut next = || fields.next().unwrap_or_default().to_owned();
    let hash = next();
    // (The parents: like IntelliJ, a merge shows its changes against the first.)
    let _parents = next();
    let author_name = next();
    let author_email = next();
    let author_time = next().parse().unwrap_or(0);
    let committer_name = next();
    let committer_email = next();
    let committer_time = next().parse().unwrap_or(0);
    let message = next().trim_end().to_owned();
    let changes = parse_name_status(&changes?);
    Ok(CommitDetails {
        hash,
        author_name,
        author_email,
        author_time,
        committer_name,
        committer_email,
        committer_time,
        message,
        changes,
        signature: None,
        containing_branches: Vec::new(),
        complete: false,
    })
}

/// The branches containing the commit and its signature, side by side.
pub fn load_details_extra(repository: &Repository, hash: &str) -> (Vec<String>, Option<Signature>) {
    std::thread::scope(|scope| {
        let signature = scope.spawn(|| load_signature(repository, hash));
        let branches = repository
            .run(["branch", "-a", "--contains", hash, "--format=%(refname)"])
            .map(|output| {
                // Full names, so "(HEAD detached at …)" and origin/HEAD (short: "origin") drop out.
                output
                    .lines()
                    .filter(|l| l.starts_with("refs/") && !l.ends_with("/HEAD"))
                    .map(|l| l.strip_prefix("refs/heads/").or_else(|| l.strip_prefix("refs/remotes/")).unwrap_or(l).to_owned())
                    .collect()
            })
            .unwrap_or_default();
        (branches, signature.join().ok().flatten())
    })
}

/// Parses `git diff-tree --name-status -z` output.
pub(crate) fn parse_name_status(output: &str) -> Vec<FileChange> {
    let mut parts = output.split('\0').filter(|p| !p.is_empty());
    let mut changes = Vec::new();
    while let Some(status) = parts.next() {
        let kind = FileChangeKind::from_status(status);
        let (old_path, path) = if matches!(kind, FileChangeKind::Renamed | FileChangeKind::Copied) {
            let old = parts.next().map(str::to_owned);
            (old, parts.next())
        } else {
            (None, parts.next())
        };
        if let Some(path) = path {
            changes.push(FileChange { kind, path: path.to_owned(), old_path });
        }
    }
    changes
}

/// A commit that changed a file, for Compare with Revision.
#[derive(Clone)]
pub struct FileRevision {
    pub hash: String,
    pub author: String,
    pub time: i64,
    pub subject: String,
    /// The file's path in that revision (it may have been renamed since).
    pub path: String,
}

/// The commits that changed a file, newest first, following renames.
pub fn file_revisions(repository: &Repository, path: &str) -> Vec<FileRevision> {
    let Ok(out) = repository.run(["log", "--follow", "-n", "1000", "--format=%x1e%H%x1f%an%x1f%at%x1f%s", "--name-only", "--", path]) else {
        return Vec::new();
    };
    out.split('\x1e')
        .filter_map(|record| {
            let mut lines = record.lines();
            let mut fields = lines.next()?.split('\x1f');
            let (hash, author, time, subject) = (fields.next()?, fields.next()?, fields.next()?, fields.next().unwrap_or_default());
            let at = lines.map(str::trim).find(|l| !l.is_empty()).unwrap_or(path);
            Some(FileRevision { hash: hash.to_owned(), author: author.to_owned(), time: time.parse().unwrap_or(0), subject: subject.to_owned(), path: at.to_owned() })
        })
        .collect()
}

/// What a commit of a file's history did to the file, for the History tab.
#[derive(Clone, Debug)]
pub struct FileAt {
    pub change: FileChange,
    /// Unix seconds, the committer's (View Options › Commit Timestamp).
    pub commit_time: i64,
}

/// Each commit of a file's history (following renames) on `branches`
/// (empty: all refs): the file's path there and what the commit did to it.
pub fn file_history_paths(repository: &Repository, path: &str, branches: &[String]) -> std::collections::HashMap<String, FileAt> {
    let mut args: Vec<String> = ["log", "--follow", "--name-status", "-z", "--format=%x1e%H%x1f%ct%x1f"].map(str::to_owned).to_vec();
    if branches.is_empty() {
        args.push("--all".into());
    } else {
        args.extend(branches.iter().cloned());
    }
    args.extend(["--".into(), path.to_owned()]);
    let Ok(out) = repository.run(&args) else { return Default::default() };
    out.split(RECORD)
        .filter_map(|record| {
            let mut fields = record.splitn(3, FIELD);
            let (hash, time, rest) = (fields.next()?.trim(), fields.next()?, fields.next().unwrap_or_default());
            let change = parse_name_status(rest.trim_start_matches(['\n', '\0'])).into_iter().next()?;
            Some((hash.to_owned(), FileAt { change, commit_time: time.trim().parse().unwrap_or(0) }))
        })
        .collect()
}

/// A pull request's default title and description from the commits in
/// `range`: a single commit gives both; several give the first subject and
/// a list of all subjects.
pub fn pull_request_message(repository: &Repository, range: &str) -> (String, String) {
    let subjects = repository.run(["log", "--reverse", "--format=%s", range]).unwrap_or_default();
    let subjects: Vec<&str> = subjects.lines().collect();
    match subjects.as_slice() {
        [] => (String::new(), String::new()),
        [only] => (only.to_string(), repository.run(["log", "-1", "--format=%b"]).map(|b| b.trim().to_owned()).unwrap_or_default()),
        [first, ..] => (first.to_string(), subjects.iter().map(|s| format!("- {s}")).collect::<Vec<_>>().join("\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_records() {
        let output = format!(
            "{RECORD}abc{FIELD}p1 p2{FIELD}Jane{FIELD}j@x{FIELD}100{FIELD}Merge branch 'x'\n\n{RECORD}p1{FIELD}{FIELD}Jane{FIELD}j@x{FIELD}50{FIELD}Initial\n"
        );
        let commits = parse_log(&output);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].parents, vec!["p1", "p2"]);
        assert!(commits[1].parents.is_empty());
        assert_eq!(commits[1].subject, "Initial");
    }

    #[test]
    fn parses_renames() {
        let changes = parse_name_status("M\0a.rs\0R100\0old.rs\0new.rs\0A\0b.rs\0");
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[1].kind, FileChangeKind::Renamed);
        assert_eq!(changes[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(changes[1].path, "new.rs");
    }

    #[test]
    fn file_history_paths_follow_renames() {
        let t = crate::git::test_support::TestRepo::new("log-file-history-paths");
        t.commit("a.txt", "1\n2\n3\n4\n5\n", "grow");
        t.git(&["mv", "a.txt", "b.txt"]);
        t.git(&["commit", "-qm", "rename"]);
        let head = t.git(&["rev-parse", "HEAD"]).trim().to_owned();
        let paths = file_history_paths(&t.repo, "b.txt", &["HEAD".into()]);
        assert_eq!(paths.len(), 3);
        let renamed = &paths[&head];
        assert_eq!((renamed.change.path.as_str(), renamed.change.old_path.as_deref()), ("b.txt", Some("a.txt")));
        assert!(renamed.commit_time > 0);
        assert!(paths.values().filter(|at| at.change.path == "a.txt").count() == 2);
        assert_eq!(file_history_paths(&t.repo, "b.txt", &[]).len(), 3);
    }

    #[test]
    fn file_revisions_follow_renames() {
        let t = crate::git::test_support::TestRepo::new("log-file-revisions");
        t.commit("a.txt", "1\n2\n3\n4\n5\n", "grow");
        t.git(&["mv", "a.txt", "b.txt"]);
        t.git(&["commit", "-qm", "rename"]);
        let revisions = file_revisions(&t.repo, "b.txt");
        let summary: Vec<(&str, &str)> = revisions.iter().map(|r| (r.subject.as_str(), r.path.as_str())).collect();
        assert_eq!(summary, [("rename", "b.txt"), ("grow", "a.txt"), ("first", "a.txt")]);
        assert!(revisions.iter().all(|r| r.author == "T" && r.hash.len() == 40 && r.time > 0));
        assert!(file_revisions(&t.repo, "missing.txt").is_empty());
    }

    #[test]
    fn pull_request_message_from_commits() {
        let t = crate::git::test_support::TestRepo::new("log-pr-message");
        t.git(&["branch", "base"]);
        assert_eq!(pull_request_message(&t.repo, "base..HEAD"), (String::new(), String::new()));
        t.git(&["commit", "-q", "--allow-empty", "-m", "Add login", "-m", "Details here"]);
        assert_eq!(pull_request_message(&t.repo, "base..HEAD"), ("Add login".into(), "Details here".into()));
        t.commit("c.txt", "c", "Fix typo");
        assert_eq!(pull_request_message(&t.repo, "base..HEAD"), ("Add login".into(), "- Add login\n- Fix typo".into()));
    }
}

/// IntelliJ's "Collapse Linear Branches": runs of commits with one parent
/// and one child (and no refs) are hidden, and the commit above each run
/// points straight past it. Returns the visible commits and, per commit
/// whose edges skip a run, how many commits it hides. Commits in `expanded`
/// keep their runs.
pub fn collapse_linear(
    commits: &[Commit],
    has_refs: impl Fn(&str) -> bool,
    expanded: &std::collections::HashSet<String>,
) -> (Vec<Commit>, std::collections::HashMap<String, usize>) {
    use std::collections::HashMap;
    let index: HashMap<&str, usize> = commits.iter().enumerate().map(|(ix, c)| (c.hash.as_str(), ix)).collect();
    // Resolve edges once. The exact child count stops mattering above one.
    let mut children = vec![0u8; commits.len()];
    let mut next = vec![None; commits.len()];
    for (ix, commit) in commits.iter().enumerate() {
        for parent in &commit.parents {
            if let Some(&p) = index.get(parent.as_str()) {
                children[p] = children[p].saturating_add(1);
                if commit.parents.len() == 1 {
                    next[ix] = Some(p);
                }
            }
        }
    }
    // Only interior rows lead to the next row of a foldable run.
    for (ix, parent) in next.iter_mut().enumerate() {
        if parent.is_some() && (children[ix] != 1 || has_refs(&commits[ix].hash)) {
            *parent = None;
        }
    }
    let mut hidden = vec![false; commits.len()];
    let mut hidden_count = HashMap::new();
    let mut redirects = Vec::new();
    for (ix, commit) in commits.iter().enumerate() {
        if next[ix].is_some() || expanded.contains(&commit.hash) {
            continue;
        }
        let mut count = 0;
        for (slot, parent) in commit.parents.iter().enumerate() {
            let Some(&start) = index.get(parent.as_str()) else { continue };
            // A single commit isn't worth a fold.
            if next[start].and_then(|p| next[p]).is_none() {
                continue;
            }
            let mut end = start;
            while let Some(p) = next[end] {
                hidden[end] = true;
                count += 1;
                end = p;
            }
            redirects.push((ix, slot, end));
        }
        if count > 0 {
            *hidden_count.entry(commit.hash.clone()).or_insert(0) += count;
        }
    }
    drop((index, children, next));
    // A parent need not follow its child in date order. Emit rows only
    // after all folds are known, applying the redirects in discovery order.
    let mut redirects = redirects.into_iter().peekable();
    let mut visible = Vec::with_capacity(commits.len() - hidden_count.values().sum::<usize>());
    for (ix, commit) in commits.iter().enumerate() {
        if hidden[ix] {
            continue;
        }
        let mut row = commit.clone();
        while let Some((_, slot, end)) = redirects.next_if(|&(from, _, _)| from == ix) {
            row.parents[slot].clone_from(&commits[end].hash);
        }
        visible.push(row);
    }
    (visible, hidden_count)
}

#[cfg(test)]
mod collapse_tests {
    use super::*;

    #[test]
    fn links_a_row_to_its_parents_and_children() {
        let log = [commit("merge", &["left", "right"]), commit("left", &["base"]), commit("right", &["base"]), commit("base", &["gone"])];
        let rows = CommitRows::build(&log);
        assert_eq!(linked_rows(&log, &rows, 0, true), [1, 2]);
        assert_eq!(linked_rows(&log, &rows, 3, false), [1, 2]);
        assert_eq!(linked_rows(&log, &rows, 2, false), [0]);
        assert!(linked_rows(&log, &rows, 3, true).is_empty(), "a parent outside the log has no row");
        assert!(linked_rows(&log, &rows, 0, false).is_empty());
    }

    fn commit(hash: &str, parents: &[&str]) -> Commit {
        Commit {
            hash: hash.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            author_name: "".into(),
            author_email: "".into(),
            author_time: 0,
            subject: hash.into(),
            root: 0,
        }
    }

    #[test]
    fn selected_rows_stay_in_display_order_across_selection_sizes() {
        let mut commits: Vec<_> = (0..128).map(|i| commit(&format!("{i:016x}{i:024x}"), &[])).collect();
        commits[7].root = 1;
        commits[20].hash = "short".into();
        // Same row key as row 7. The full hash still identifies the row.
        commits[23].hash = format!("{:016x}{:024x}", 7, 23);
        let rows = CommitRows::build(&commits);
        let lead = Some(commits[7].hash.as_str());
        let mut extra = std::collections::HashSet::new();
        assert_eq!(rows.selected(&commits, lead, &extra), [7]);
        assert!(rows.selected(&commits, None, &extra).is_empty());
        extra.insert("f".repeat(40));
        for ix in [23, 7, 20, 1] {
            extra.insert(commits[ix].hash.clone());
        }
        assert_eq!(rows.selected(&commits, lead, &extra), [1, 7, 20, 23]);
        for c in commits.iter().step_by(3) {
            extra.insert(c.hash.clone());
        }
        let expected: Vec<_> = (0..128).filter(|i| i % 3 == 0 || [1, 7, 20, 23].contains(i)).collect();
        assert_eq!(rows.selected(&commits, lead, &extra), expected);
    }

    #[test]
    fn merges_root_logs_by_time_keeping_each_order() {
        let at = |hash: &str, time: i64| Commit { author_time: time, ..commit(hash, &[]) };
        let a = vec![at("a3", 30), at("a2", 10), at("a1", 20)];
        let b = vec![at("b2", 25), at("a2", 10), at("b1", 5)];
        let merged = merge_logs(vec![(0, a), (1, b)]);
        let order: Vec<(&str, u16)> = merged.iter().map(|c| (c.hash.as_str(), c.root)).collect();
        // a1 is older than b2 by time but stays after a2, its root's order.
        assert_eq!(order, vec![("a3", 0), ("b2", 1), ("a2", 0), ("a1", 0), ("b1", 1)]);
    }

    #[test]
    fn folds_each_parent_in_place_even_when_the_base_appears_first() {
        let commits = vec![
            commit("base", &[]),
            commit("a2", &["base"]),
            commit("merge", &["a1", "outside", "b1"]),
            commit("b1", &["b2"]),
            commit("a1", &["a2"]),
            commit("b2", &["base"]),
        ];
        let (visible, hidden) = collapse_linear(&commits, |_| false, &Default::default());
        assert_eq!(visible, [commit("base", &[]), commit("merge", &["base", "outside", "base"])]);
        assert_eq!(hidden["merge"], 4);
        // A label splits one run, leaving just a single commit above it.
        let (visible, hidden) = collapse_linear(&commits, |h| h == "a2", &Default::default());
        assert_eq!(visible[2], commit("merge", &["a1", "outside", "base"]));
        assert_eq!(hidden["merge"], 2);
    }

    #[test]
    #[ignore]
    fn bench_collapse_linear() {
        let hashes: Vec<_> = (0..100_000u64).map(|i| format!("{:016x}{i:024x}", i.wrapping_mul(0xfe2384a10e50fbd7))).collect();
        for stride in [0, 50] {
            let commits: Vec<_> = hashes.iter().enumerate().map(|(i, hash)| {
                let mut c = commit(hash, &[]);
                if let Some(parent) = hashes.get(i + 1) {
                    c.parents.push(parent.clone());
                }
                if stride > 0 && i % stride == 0 {
                    c.parents.push(hashes[i + stride / 2].clone());
                }
                c
            }).collect();
            let refs: std::collections::HashSet<_> = hashes.iter().step_by(137).filter(|_| stride > 0).map(String::as_str).collect();
            let mut samples = Vec::new();
            for _ in 0..7 {
                let start = std::time::Instant::now();
                let (visible, hidden) = collapse_linear(&commits, |h| refs.contains(h), &Default::default());
                samples.push(start.elapsed());
                assert_eq!(visible.len() + hidden.values().sum::<usize>(), commits.len());
            }
            samples.sort_unstable();
            println!("100k commits, merge stride {stride}: median {:?}", samples[samples.len() / 2]);
        }
    }

    #[test]
    fn collapses_runs_between_branch_points() {
        // m merges b into a; a1..a3 is a linear run under a; b has one commit.
        let commits = vec![
            commit("m", &["a", "b"]),
            commit("a", &["a1"]),
            commit("b", &["base"]),
            commit("a1", &["a2"]),
            commit("a2", &["a3"]),
            commit("a3", &["base"]),
            commit("base", &[]),
        ];
        let refs = |h: &str| h == "m";
        let (visible, hidden) = collapse_linear(&commits, refs, &Default::default());
        let hashes: Vec<&str> = visible.iter().map(|c| c.hash.as_str()).collect();
        // m's first parent run a..a3 (4 commits) folds, b (1 commit) stays.
        assert_eq!(hashes, vec!["m", "b", "base"]);
        assert_eq!(visible[0].parents, vec!["base".to_string(), "b".to_string()]);
        assert_eq!(hidden.get("m"), Some(&4));
        let expanded: std::collections::HashSet<String> = ["m".to_string()].into();
        let (all, _) = collapse_linear(&commits, refs, &expanded);
        assert_eq!(all.len(), commits.len());
    }

    #[test]
    fn multi_root_ties_use_input_order_and_keep_the_first_copy() {
        assert!(merge_logs(Vec::new()).is_empty());
        let at = |hash: &str, time: i64| Commit { author_time: time, ..commit(hash, &[]) };
        let merged = merge_logs(vec![
            (9, vec![at("a", 7), at("shared", 7), at("tail", 1)]),
            (4, vec![]),
            (2, vec![at("b", 7), at("shared", 7), at("newer", 9), at("pair", 3)]),
            (1, vec![at("shared", 7), at("pair", 3), at("tail", 1)]),
        ]);
        let order: Vec<_> = merged.iter().map(|c| (c.hash.as_str(), c.root)).collect();
        assert_eq!(order, [("a", 9), ("shared", 9), ("b", 2), ("newer", 2), ("pair", 2), ("tail", 9)]);
        assert_eq!(merge_logs(vec![(1, vec![]), (2, vec![])]), []);
    }
}
