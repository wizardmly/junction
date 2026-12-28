//! Backend timings on a real repository, for performance work:
//! `JUNCTION_BENCH=/path/to/repo cargo test --release bench_backend -- --ignored --nocapture`
//! Optional: `JUNCTION_BENCH_AT=file:needle,...` (jumps), `JUNCTION_BENCH_DIFF=file`
//! (diffs that file against its version 50 commits back).

use std::path::PathBuf;
use std::time::Instant;

use gpui_kit::component::input::{Rope, RopeExt as _};

use crate::git::{self, GitConsole, Repository};
use crate::index;

fn rss() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find(|l| l.starts_with("VmRSS")).unwrap_or("").split_whitespace().nth(1).map(|kb| format!("{} MB", kb.parse::<u64>().unwrap_or(0) / 1024)).unwrap_or_default()
}

fn time<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    println!("{label:<34} {:>10.1} ms   rss {}", t.elapsed().as_secs_f64() * 1000.0, rss());
    out
}

#[test]
#[ignore]
fn bench_backend() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let repository = Repository::discover(&root, GitConsole::default()).unwrap();
    let filter = git::log::LogFilter::default();

    let skip_log = std::env::var("JUNCTION_BENCH_SKIP_LOG").is_ok();
    time("refs", || git::refs::RepositoryRefs::load(&repository).unwrap());
    let page = time("log first page", || git::log::load_first_page(&repository, &filter).unwrap());
    time("graph first page", || git::graph::GraphLayout::build(&page));
    if !skip_log {
    let all = time("log full", || git::log::load_log(&repository, &filter, None).unwrap());
    println!("  {} commits", all.len());
    let graph = time("graph full", || git::graph::GraphLayout::build(&all));
    time("commit rows", || git::log::CommitRows::build(&all));
    if let Ok(n) = std::env::var("JUNCTION_BENCH_CHECK_GRAPH") {
        time("graph check vs eager layout", || git::graph::reference::assert_same(&all[..all.len().min(n.parse().unwrap())]));
    }
    time("graph rows (long edges hidden)", || graph.rows(graph.len() / 2..graph.len() / 2 + 60, false));
    {
        // Lanes per row on the first 5000 rows, as drawn by default.
        let mut widths: Vec<usize> = graph.rows(0..graph.len().min(5000), false).iter().map(|r| r.width).collect();
        widths.sort_unstable();
        if let Some(&max) = widths.last() {
            println!("  graph widths: median {} p90 {} max {max}", widths[widths.len() / 2], widths[widths.len() * 9 / 10]);
        }
    }
    drop((graph, all));
    }
    time("status", || git::status::WorkingTreeStatus::load(&repository).unwrap());
    time("status again", || git::status::WorkingTreeStatus::load(&repository).unwrap());

    if let Ok(file) = std::env::var("JUNCTION_BENCH_DIFF") {
        let old = repository.run(["show", &format!("HEAD~50:{file}")]).unwrap();
        let new = std::fs::read_to_string(root.join(&file)).unwrap();
        let diff = time("diff big file", || git::diff::compute(&old, &new, git::diff::DiffOptions::default()));
        println!("  {} rows, {} changes", diff.rows.len(), diff.changes);
        let options = git::diff::DiffOptions { context: None, ..Default::default() };
        time("diff big file (no folding)", || git::diff::compute(&old, &new, options));
    }

    if std::env::var("JUNCTION_BENCH_SKIP_INDEX").is_ok() {
        return;
    }
    let cache = PathBuf::from(repository.run(["rev-parse", "--absolute-git-dir"]).unwrap().trim()).join("junction/index.bin");
    std::fs::remove_file(&cache).ok();
    let mut idx = time("index load (no cache)", || index::store::ProjectIndex::load(&root));
    time("index build", || idx.update(&|_, _| {}));
    println!("  {} files, {} symbols", idx.files.len(), idx.symbol_count());
    time("index save", || idx.save());
    println!("  cache {} MB", std::fs::metadata(&cache).map(|m| m.len() / 1_000_000).unwrap_or(0));
    drop(idx);
    let mut idx = time("index load (cache)", || index::store::ProjectIndex::load(&root));
    time("index update (unchanged)", || idx.update(&|_, _| {}));
    time("index clone", || idx.clone());
    if let Some(rel) = idx.files.keys().nth(idx.files.len() / 2).cloned() {
        time("index refresh one file", || idx.refresh_file(&rel));
    }
    // An edit in the largest source file: what each pause in typing costs.
    if let Some((rel, _)) = idx.files.iter().filter(|(_, e)| e.size < 2 * 1024 * 1024).max_by_key(|(_, e)| e.size).map(|(p, e)| (p.clone(), e.size)) {
        let saved = std::fs::read_to_string(root.join(&rel)).unwrap_or_default();
        let edited = format!("// edited\n{saved}");
        println!("  edit in {rel} ({} lines)", saved.lines().count());
        time("index sync edited text", || idx.sync_text(&rel, &edited));
        time("index check synced text", || idx.indexes_text(&rel, &edited));
        time("index sync saved text", || idx.sync_text(&rel, &saved));
    }
    time("search symbols 'sched'", || index::nav::search_symbols(&idx, "sched", false, false, 200));
    time("search symbols 'kmalloc'", || index::nav::search_symbols(&idx, "kmalloc", false, false, 200));
    time("search files 'core.c'", || index::nav::search_files(&idx, "core.c", false, 200));
    time("search files 'schcore'", || index::nav::search_files(&idx, "schcore", false, 200));
    if let Ok(spec) = std::env::var("JUNCTION_BENCH_AT") {
        for spec in spec.split(',') {
            let (file, needle) = spec.split_once(':').unwrap();
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            let offset = text.find(needle).unwrap() + 1;
            let lang = index::service::CodeIndex::lang_of(file, &text).unwrap();
            let targets = time(&format!("definitions {needle}"), || index::nav::definitions(&idx, file, lang, &text, offset));
            println!("  {} targets", targets.len());
            let word = needle.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            let usages = time(&format!("usages {word}"), || index::nav::usages(&idx, &root, word, Some(lang)));
            println!("  {} usages", usages.len());
        }
    }
}

/// Where indexing time goes: parsing, symbol extraction, bridges.
#[test]
#[ignore]
fn bench_index_stages() {
    use crate::index::{bridge, lang::Lang, symbols};
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let files: Vec<String> = index::store::list_files(&root).into_iter().filter(|f| Lang::from_path(f).is_some()).step_by(10).collect();
    let texts: Vec<(Lang, String, String)> = files
        .iter()
        .filter_map(|f| {
            let text = std::fs::read_to_string(root.join(f)).ok()?;
            let mut lang = Lang::from_path(f)?;
            if f.ends_with(".h") {
                lang = Lang::for_header(&text);
            }
            Some((lang, f.clone(), text))
        })
        .collect();
    println!("{} files", texts.len());
    let trees: Vec<_> = time("parse", || texts.iter().map(|(l, _, t)| symbols::parse(*l, t)).collect());
    let syms: Vec<_> = time("extract symbols", || texts.iter().zip(&trees).map(|((l, _, t), tree)| tree.as_ref().map(|tree| symbols::extract_from(*l, t, tree)).unwrap_or_default()).collect());
    time("bridges", || texts.iter().zip(&syms).map(|((l, p, t), s)| bridge::extract(*l, p, t, s).len()).sum::<usize>());
}

#[test]
#[ignore]
fn bench_symbol_search() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let idx = time("index load (cache)", || index::store::ProjectIndex::load(&root));
    println!("  {} names", idx.names().count());
    let fuzzy = index::nav::Fuzzy::new("sched");
    let n = time("score all names", || idx.names().filter(|n| fuzzy.score(n).is_some()).count());
    println!("  {n} match");
    let n = time("iterate names", || idx.names().map(|n| n.len()).sum::<usize>());
    println!("  {n}");
    for q in ["sched", "kmalloc", "KMC", "x", "init", "spin_lock"] {
        let r = time(&format!("search symbols '{q}'"), || index::nav::search_symbols(&idx, q, false, false, 200));
        println!("  {} results", r.len());
        // The plain way: every name, every symbol.
        let mut all: Vec<(i32, usize, String)> = Vec::new();
        for name in idx.names() {
            let Some(score) = index::nav::fuzzy_score(q, name) else { continue };
            for (p, _, s) in idx.symbols_named(name) {
                let exact = if name.eq_ignore_ascii_case(q) { 50 } else { 0 };
                all.push((score + exact - s.decl as i32 * 5, s.name.len(), p.to_owned()));
            }
        }
        all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        all.truncate(200);
        let got: Vec<(i32, usize, String)> = r.iter().map(|m| (m.score, m.target.name.len(), m.target.path.clone())).collect();
        assert_eq!(got, all, "{q}");
    }
}

/// A repeatable mix of broad, narrow, path and no-match file queries.
#[test]
#[ignore]
fn bench_file_search() {
    let mut index = index::store::ProjectIndex::default();
    let names = ["MainActivity", "SettingsView", "NetworkModel", "HomeScreen", "DetailsFragment", "Player", "Cache", "Reader", "AppModule", "Utils"];
    index.all_files = (0..100_000)
        .map(|i| format!("module{}/src/main/kotlin/com/example/feature{}/{}{i}.kt", i / 1000, i % 100, names[i % names.len()]))
        .collect();
    for q in ["*", "a", "kt", "ma", "app", "main/k", "xyz"] {
        let search = || index::nav::search_files(&index, q, false, 200);
        let expected = search();
        let mut samples = Vec::new();
        for _ in 0..9 {
            let start = Instant::now();
            let results = search();
            samples.push(start.elapsed());
            assert_eq!(results, expected);
        }
        samples.sort_unstable();
        println!("{q:8} {:3} files, median {:?}", expected.len(), samples[samples.len() / 2]);
    }
}

/// Steps of switching a file in the diff viewer (run in this repository).
#[test]
#[ignore]
fn bench_diff_switch() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let repository = Repository::discover(&root, GitConsole::default()).unwrap();
    let hash = repository.run(["rev-parse", "449b918"]).unwrap().trim().to_owned();
    for path in ["src/git/graph.rs", "src/ui/log_view.rs", "src/model.rs"] {
        println!("{path}");
        let rev = git::diff::Revisions::Commit { hash: hash.clone(), path: path.into(), old_path: None };
        let (old, new, _, _) = time("load_versions", || git::diff::load_versions(&repository, &rev).unwrap());
        time("compute", || git::diff::compute(&old, &new, Default::default()));
        let texts = vec![old, new];
        time("highlight_texts", || crate::ui::text_panes::highlight_texts(&texts, "rust"));
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Switching the Log's Branch filter: the first page and what it waits on.
#[test]
#[ignore]
fn bench_filter_switch() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let repository = Repository::discover(&root, GitConsole::default()).unwrap();
    for branches in [vec!["master".to_owned()], vec![], vec!["HEAD".to_owned()]] {
        let filter = git::log::LogFilter { branches, ..Default::default() };
        println!("{:?}", filter.branches);
        time("refs tips", || repository.run(["for-each-ref", "--format=%(objectname) %(refname)"]).unwrap());
        let page = time("first page", || git::log::load_first_page(&repository, &filter).unwrap());
        time("graph", || git::graph::GraphLayout::build(&page));
        time("rows", || git::log::CommitRows::build(&page));
    }
}

/// The editor gutter's implementation markers on big files:
/// `JUNCTION_BENCH_GUTTER=file,file` (default: a sample of the project).
#[test]
#[ignore]
fn bench_gutter() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let mut idx = time("index load (cache)", || index::store::ProjectIndex::load(&root));
    time("index update", || idx.update(&|_, _| {}));
    let files: Vec<String> = match std::env::var("JUNCTION_BENCH_GUTTER") {
        Ok(list) => list.split(',').map(str::to_owned).collect(),
        Err(_) => idx.files.keys().step_by((idx.files.len() / 200).max(1)).cloned().collect(),
    };
    let mut total = std::time::Duration::ZERO;
    let mut worst = (std::time::Duration::ZERO, String::new());
    for file in &files {
        let Ok(text) = std::fs::read_to_string(root.join(file)) else { continue };
        let Some(lang) = index::service::CodeIndex::lang_of(file, &text) else { continue };
        let declared = index::symbols::declared(lang, &text);
        let t = Instant::now();
        let marks = index::hierarchy::gutter_marks(&idx, file, &text, &declared);
        let took = t.elapsed();
        total += took;
        if let Ok(dump) = std::env::var("JUNCTION_BENCH_GUTTER_DUMP") {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dump).unwrap();
            for m in &marks {
                writeln!(f, "{file}:{} {:?} {} {:?}", m.line, m.kind, m.name, m.targets.iter().map(|t| format!("{}:{}:{}", t.path, t.line, t.name)).collect::<Vec<_>>()).unwrap();
            }
        }
        if took > worst.0 {
            worst = (took, file.clone());
        }
        if files.len() <= 10 {
            println!("{file:<60} {:>8.1} ms  {} marks, {} targets", took.as_secs_f64() * 1000.0, marks.len(), marks.iter().map(|m| m.targets.len()).sum::<usize>());
        }
    }
    println!("{} files: total {:.1} ms, worst {:.1} ms ({})", files.len(), total.as_secs_f64() * 1000.0, worst.0.as_secs_f64() * 1000.0, worst.1);
}

/// Where loading the index cache goes: decoding vs. the name maps.
#[test]
#[ignore]
fn bench_index_load() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let repository = Repository::discover(&root, GitConsole::default()).unwrap();
    let cache = PathBuf::from(repository.run(["rev-parse", "--absolute-git-dir"]).unwrap().trim()).join("junction/index.bin");
    let version = u32::from_le_bytes(std::fs::read(&cache).unwrap()[..4].try_into().unwrap());
    let decoded = time("decode", || index::store::read_cache::<index::store::ProjectIndex>(&cache, version).unwrap());
    drop(decoded);
    let idx = time("load (decode + maps)", || index::store::ProjectIndex::load(&root));
    time("drop", || drop(idx));
}

/// Finding the External Libraries (runs at every start):
/// `JUNCTION_BENCH_LIBS_DUMP=file` writes what was found, for comparing.
#[test]
#[ignore]
fn bench_libraries() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let files = index::store::list_files(&root);
    let libraries = time("discover", || index::libraries::discover(&root, &files));
    println!("  {} libraries", libraries.len());
    if let Ok(dump) = std::env::var("JUNCTION_BENCH_LIBS_DUMP") {
        std::fs::write(dump, format!("{libraries:#?}")).unwrap();
    }
}

/// A multi-root project's Log: every root's log, merged, then the graph.
/// `JUNCTION_BENCH_ROOTS=/repo/a,/repo/b`
#[test]
#[ignore]
fn bench_multi_root_log() {
    let roots: Vec<Repository> = std::env::var("JUNCTION_BENCH_ROOTS").expect("JUNCTION_BENCH_ROOTS").split(',').map(|p| Repository::discover(std::path::Path::new(p), GitConsole::default()).unwrap()).collect();
    let filter = git::log::LogFilter::default();
    let logs: Vec<(u16, Vec<git::log::Commit>)> = time("logs", || roots.iter().enumerate().map(|(i, r)| (i as u16, git::log::load_log(r, &filter, None).unwrap())).collect());
    let merged = time("merge", || git::log::merge_logs(logs));
    println!("  {} commits", merged.len());
    time("graph", || git::graph::GraphLayout::build(&merged));
    time("rows", || git::log::CommitRows::build(&merged));
}

/// The Android helpers that run as the project changes or a file is
/// edited: the resource table, gutter previews, version catalogs and the
/// newer-version sites. `JUNCTION_BENCH_FILE=rel/path` previews that file.
#[test]
#[ignore]
fn bench_android() {
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let source = crate::infra::resource_scanner::ResFolders { root: root.clone() };
    time("resource stamp", || source.stamp());
    let table = time("resource table build", || crate::usecase::android_resources::ResourceTable::build(&source));
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: malloc_trim only releases free heap memory.
        unsafe { malloc_trim(0) };
        println!("after trim: rss {}", rss());
    }
    println!("decl size {}", std::mem::size_of::<crate::domain::android_resources::Declaration>());
    println!("{:?}", table.stats());
    let files = time("list files", || index::store::list_files(&root));
    let query = index::text_search::TextQuery { text: crate::domain::todo::DEFAULT_PATTERN.into(), case_sensitive: false, whole_words: false, regex: true, mask: None, context: index::text_search::SearchContext::InComments };
    let re = index::text_search::compile(&query).unwrap();
    let found = time("TODO search", || index::text_search::search(&root, &files, &query, &re, 10_000, &std::sync::atomic::AtomicBool::new(false)).matches.len());
    println!("  {found} TODO items in {} files", files.len());
    time("catalogs load", || crate::infra::catalog_files::load(&root, &files));
    if let Ok(rel) = std::env::var("JUNCTION_BENCH_FILE") {
        let text = std::fs::read_to_string(root.join(&rel)).unwrap();
        let n = time("previews", || crate::usecase::android_resources::previews(&table, None, &rel, &text).len());
        println!("  {n} previews");
        time("version sites", || crate::usecase::dependency_updates::sites_with(&rel, &text, &[]).len());
    }
}


/// Completion's cost in a big file:
/// `JUNCTION_BENCH=<repo> JUNCTION_BENCH_FILE=<file> JUNCTION_BENCH_AT=<needle>`
/// (completes just after the first occurrence of the needle).
#[test]
#[ignore]
fn bench_completion() {
    use crate::infra::index_code_model::IndexCodeModel;
    use crate::domain::completion::CodeModel;
    use crate::usecase::complete_code;
    let root = PathBuf::from(std::env::var("JUNCTION_BENCH").expect("JUNCTION_BENCH"));
    let file = std::env::var("JUNCTION_BENCH_FILE").expect("JUNCTION_BENCH_FILE");
    let needle = std::env::var("JUNCTION_BENCH_AT").expect("JUNCTION_BENCH_AT");
    let mut idx = time("index load", || index::store::ProjectIndex::load(&root));
    time("index update", || idx.update(&|_, _| {}));
    let text = std::fs::read_to_string(root.join(&file)).unwrap();
    let offset = text.find(&needle).unwrap() + needle.len();
    let lang = index::service::CodeIndex::lang_of(&file, &text).unwrap();
    let model = IndexCodeModel::new(&idx, lang, &file);
    time("parse", || index::symbols::parse(lang, &text));
    time("context", || model.context(&text, offset));
    time("locals", || model.locals(&text, offset).len());
    time("file symbols", || model.file_symbols(&text, offset).len());
    time("declarations", || model.declarations(&needle, 200, &|_| true).len());
    // As typing: each completion on the text with one more character.
    let mut text = text;
    let mut offset = offset;
    for _ in 0..4 {
        let n = time("complete", || complete_code::complete(&model, &text, offset, false, IndexCodeModel::import_style(lang)).items.len());
        println!("  {n} items");
        text.insert(offset, 'o');
        offset += 1;
    }
}

/// A Kotlin class of `methods` small methods, each with a line comment and
/// a string template.
fn kotlin_class(methods: usize) -> String {
    let mut src = String::from("class Big {\n");
    for i in 0..methods {
        src.push_str(&format!(
            "    fun method{i}(a: String, b: Int): Int {{\n        // comment {i}\n        val s = \"text ${{a}} {i}\"\n        if (b > {i}) {{ return a.length + b }}\n        return listOf(1, 2, 3).map {{ it * b }}.sum()\n    }}\n\n"
        ));
    }
    src.push_str("}\n");
    src
}

/// The edit for `len` bytes just inserted at `at` of `text`, within a line.
fn single_line_insert(text: &Rope, at: usize, len: usize) -> tree_sitter::InputEdit {
    let point = |offset: usize| {
        let point = text.offset_to_point(offset);
        tree_sitter::Point::new(point.row, point.column)
    };
    tree_sitter::InputEdit {
        start_byte: at,
        old_end_byte: at,
        new_end_byte: at + len,
        start_position: point(at),
        old_end_position: point(at),
        new_end_position: point(at + len),
    }
}

/// Smart typing asks the highlighter's tree, which follows every edit, so a
/// document too large to parse afresh per keystroke still tells comments and
/// strings from code right after an edit.
#[test]
fn syntax_context_follows_edits_in_large_documents() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    use gpui_kit::component::input::SyntaxContext;

    let src = kotlin_class(3000);
    let mut text = Rope::from(src.as_str());
    let mut highlighter = SyntaxHighlighter::new("kotlin");
    let budget = std::time::Duration::from_secs(10);
    assert_eq!(highlighter.syntax_contexts(&text, &[0], budget), None, "no tree before the first parse");
    assert!(highlighter.update(None, &text, None));
    assert_eq!(highlighter.syntax_contexts(&Rope::from("val a = 1"), &[0], budget), None, "only the text it follows");

    let mid = src[..src.len() / 2].rfind("        return").unwrap();
    for (inserted, round) in ["\"", "x\"", "// "].iter().zip(0..) {
        // Past the synchronous parse size the tree is only edited to follow.
        text.replace(mid..mid, inserted);
        let edit = single_line_insert(&text, mid, inserted.len());
        highlighter.edit_tree(Some(edit), &text);
        let now = text.to_string();
        let comment = now[..mid].rfind("// comment").unwrap() + 3;
        let string = now[..mid].rfind("\"text").unwrap() + 2;
        let code = now[..mid].rfind("listOf").unwrap();
        // `"|        return`, then `x""|        return`, then `// x""|...`.
        let after = mid + inserted.len() + usize::from(round == 1);
        let contexts = highlighter.syntax_contexts(&text, &[comment, string, code, after], budget).unwrap();
        let expected_at_edit = match round {
            0 => SyntaxContext::String,
            1 => SyntaxContext::Code,
            _ => SyntaxContext::Comment,
        };
        assert_eq!(contexts, [SyntaxContext::Comment, SyntaxContext::String, SyntaxContext::Code, expected_at_edit], "after inserting {inserted:?}");
    }
}

/// Inside Kotlin's `${…}` is code, so brackets and quotes pair there; just
/// before `${` and just after its `}` is still the string.
#[test]
fn kotlin_string_template_is_code_inside() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    use gpui_kit::component::input::SyntaxContext::{Code, String};

    let src = "val a = \"x${foo(1)}y$name\"\nval e = \"${}\"\n";
    let text = Rope::from(src);
    let mut highlighter = SyntaxHighlighter::new("kotlin");
    assert!(highlighter.update(None, &text, None));
    let at = |needle: &str, delta: usize| src.find(needle).unwrap() + delta;
    let offsets = [at("x$", 1), at("x$", 0), at("foo", 1), at("(1)", 1), at("}y", 1), at("}y", 0), at("${}", 2), at("$name", 2)];
    let contexts = highlighter.syntax_contexts(&text, &offsets, std::time::Duration::from_secs(1)).unwrap();
    assert_eq!(contexts, [String, String, Code, Code, String, Code, Code, String]);
}

/// Where strings, comments and interpolations are, language by language:
/// `§S` marks a place inside a string, `§C` code, `§M` a comment.
#[test]
fn syntax_context_across_languages() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    use gpui_kit::component::input::SyntaxContext;

    crate::ui::file_editor::register_grammars();
    let samples: &[(&str, &str)] = &[
        ("kotlin", "val a = \"\"\"x§S ${b§C} §S\"\"\"\nval c = '§Sx'\nval d = §C'x'\n// §M\nf(§C// x\n§C/* y */)\n/** §M */\n"),
        ("java", "class A { String a = \"x§S\"; char c = '§Sx'; §C/* §M */ void f() { g(§C); } §C// §M\n}\n"),
        ("groovy", "def a = \"x ${b§C} §S\"\ndef c = 'x§S'\ndef e = \"\"\"x ${f§C} y§S\"\"\"\nplugins { id 'java§S' }\n// §M\n"),
        ("swift", "let a = \"x \\(b§C) §S\"\n// §M\n"),
        ("rust", "let c = 'x§S'; §C// §M\n"),
        ("c", "char c = 'x§S'; int f(§C); // §M\n"),
        ("xml", "<a b=\"x§S\">te§Cxt§C<!-- §M --></a>\n"),
        ("yaml", "a: \"x§S\" §C# §M\nb: 'y§S'\n"),
        ("bash", "a=\"x $(b§C) §S\" # §M\n"),
    ];
    for (language, sample) in samples {
        // (offset, expected) for each mark, with the marks taken out.
        let (mut text, mut marks, mut rest) = (String::new(), Vec::new(), *sample);
        while let Some(i) = rest.find('§') {
            text.push_str(&rest[..i]);
            let kind = rest[i + '§'.len_utf8()..].chars().next().unwrap();
            marks.push((text.len(), kind));
            rest = &rest[i + '§'.len_utf8() + 1..];
        }
        text.push_str(rest);
        let rope = Rope::from(text.as_str());
        let mut highlighter = SyntaxHighlighter::new(language);
        assert!(highlighter.update(None, &rope, None), "{language} parses");
        let offsets: Vec<usize> = marks.iter().map(|(at, _)| *at).collect();
        let got = highlighter.syntax_contexts(&rope, &offsets, std::time::Duration::from_secs(1)).unwrap();
        for ((at, kind), got) in marks.iter().zip(got) {
            let expected = match kind {
                'S' => SyntaxContext::String,
                'M' => SyntaxContext::Comment,
                _ => SyntaxContext::Code,
            };
            assert_eq!(got, expected, "{language} at `{}|{}`", &text[..*at], &text[*at..]);
        }
    }
}

/// What a context query costs right after a one-character edit:
/// `cargo test --release bench_syntax_context -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_syntax_context() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    for methods in [100, 500, 1000, 3000, 10000] {
        let src = kotlin_class(methods);
        let mut text = Rope::from(src.as_str());
        let language: tree_sitter::Language = tree_sitter_kotlin_sg::LANGUAGE.into();
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language).unwrap();
        let t = Instant::now();
        parser.parse(&src, None).unwrap();
        let full = t.elapsed();

        let mut highlighter = SyntaxHighlighter::new("kotlin");
        highlighter.update(None, &text, None);
        let mid = src.len() / 2;
        let mut total = std::time::Duration::ZERO;
        for k in 0..20 {
            text.replace(mid + k..mid + k, "x");
            highlighter.edit_tree(Some(single_line_insert(&text, mid + k, 1)), &text);
            let t = Instant::now();
            highlighter.syntax_contexts(&text, &[mid], std::time::Duration::from_millis(5)).unwrap();
            total += t.elapsed();
        }
        // The editor hands over a clone of its rope for every further query.
        let clone = text.clone();
        let t = Instant::now();
        for k in 0..1000 {
            highlighter.syntax_contexts(&clone, &[k * 7], std::time::Duration::from_millis(5)).unwrap();
        }
        let repeat = t.elapsed();
        println!("{:>7} lines {:>9} bytes   full parse {:>8.2} ms   query after edit {:>6.3} ms   further query {:>6.4} ms", src.lines().count(), src.len(), full.as_secs_f64() * 1000.0, total.as_secs_f64() * 50.0, repeat.as_secs_f64());
    }
}

/// Compose's `@Composable () -> Unit`, which the grammar alone reads as the
/// annotation's arguments, parses in the editor, typed or loaded.
#[test]
fn annotated_function_types_parse_in_the_editor() {
    use gpui_kit::component::highlighter::{syntax_folds, SyntaxHighlighter};

    crate::ui::file_editor::register_grammars();
    let src = "fun Screen(\n    content: @Composable () -> Unit,\n) {\n    content()\n}\n";
    let mut highlighter = SyntaxHighlighter::new("kotlin");
    let mut text = Rope::from(src);
    assert!(highlighter.update(None, &text, None));
    let tree = highlighter.tree().unwrap();
    assert!(!tree.root_node().has_error(), "{}", tree.root_node().to_sexp());
    assert!(syntax_folds(tree, "kotlin").iter().any(|f| (f.start_line, f.end_line) == (2, 4)), "the body folds");

    // Typing the `(` that makes it one: the same tree as a fresh parse.
    let at = src.find("() ->").unwrap();
    text.replace(at..at + 1, "");
    let mut typed = SyntaxHighlighter::new("kotlin");
    assert!(typed.update(None, &text, None));
    text.replace(at..at, "(");
    assert!(typed.update(Some(single_line_insert(&text, at, 1)), &text, None));
    assert_eq!(typed.tree().unwrap().root_node().to_sexp(), tree.root_node().to_sexp());
}

/// A call's parentheses fold with two arguments, a trailing lambda being
/// one of them.
#[test]
fn a_trailing_lambda_counts_for_folding_a_call() {
    use gpui_kit::component::highlighter::{syntax_folds, SyntaxHighlighter};

    let text = Rope::from("fun f() {\n    Column(\n        modifier = m,\n    ) {\n        g()\n    }\n    h(\n        a,\n    )\n}\n");
    let mut highlighter = SyntaxHighlighter::new("kotlin");
    assert!(highlighter.update(None, &text, None));
    let folds: Vec<usize> = syntax_folds(highlighter.tree().unwrap(), "kotlin").iter().map(|f| f.start_line).collect();
    assert!(folds.contains(&1), "{folds:?}");
    assert!(!folds.contains(&6), "one argument alone doesn't: {folds:?}");
}
