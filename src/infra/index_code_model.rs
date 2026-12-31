//! The completion use case's code model over the project's tree-sitter
//! index: the edited file's syntax tree for locals and its own
//! declarations, the index for the project's and libraries' declarations.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::domain::completion::{self, Candidate, CandidateKind, CodeContext, CodeModel, DocPlace, Flavor, ImplicitMembers, LambdaNames, Scope};
use crate::domain::imports::ImportStyle;
use crate::domain::{java_in_kotlin, kotlin_in_java};
use crate::index::data_class;
use crate::index::doc_completion;
use crate::index::extensions;
use crate::index::functional;
use crate::index::implicit_receivers;
use crate::index::java_interop::{self, Seen};
use crate::index::java_types;
use crate::index::kotlin_types;
use crate::index::lambda_names;
use crate::index::lang::Lang;
use crate::index::light_members::{self, Holder, LightMember};
use crate::index::nav;
use crate::index::nested_types;
use crate::index::presentation;
use crate::index::store::{FileEntry, ProjectIndex};
use crate::index::symbols::{self, SymbolKind};
use crate::index::type_info;

/// How many listed locals have their types inferred.
const INFERRED_LOCALS: usize = 24;

/// [presentation::completion_texts] of a file.
type CompletionTexts = HashMap<(u32, String), presentation::CompletionText>;

pub struct IndexCodeModel<'a> {
    index: &'a ProjectIndex,
    lang: Lang,
    /// The file being edited, relative to the project (absolute for a
    /// library file); its indexed symbols are left to the live text.
    path: &'a str,
    /// Packages of declaring files, read once per request.
    packages: RefCell<HashMap<String, Option<String>>>,
}

impl<'a> IndexCodeModel<'a> {
    pub fn new(index: &'a ProjectIndex, lang: Lang, path: &'a str) -> Self {
        Self { index, lang, path, packages: RefCell::default() }
    }

    pub fn import_style(lang: Lang) -> Option<ImportStyle> {
        match lang {
            Lang::Java => Some(ImportStyle::Java),
            Lang::Kotlin => Some(ImportStyle::Kotlin),
            _ => None,
        }
    }

    fn jvm(&self) -> bool {
        matches!(self.lang, Lang::Java | Lang::Kotlin)
    }

    /// What a Kotlin file's `@file:JvmName` calls its top level, read again
    /// only when the file changed.
    fn jvm_name(&self, path: &str, entry: &FileEntry) -> Option<String> {
        type Names = HashMap<PathBuf, (u64, Option<String>)>;
        static NAMES: std::sync::LazyLock<std::sync::Mutex<Names>> = std::sync::LazyLock::new(Default::default);
        let (key, version) = (self.index.root.join(path), version_of(self.index, path, entry));
        if let Some((_, name)) = NAMES.lock().ok()?.get(&key).filter(|(v, _)| *v == version) {
            return name.clone();
        }
        let name = self.index.read_text(path).and_then(|text| {
            let annotations = &text[text.find("@file:")?..];
            annotations.lines().take_while(|l| !l.starts_with("package ")).find_map(|l| l.split_once("JvmName(\"")?.1.split('"').next().map(str::to_owned))
        });
        NAMES.lock().ok()?.insert(key, (version, name.clone()));
        name
    }

    /// The package line of a declaring file (JVM only).
    fn package_of(&self, path: &str) -> Option<String> {
        if let Some(known) = self.packages.borrow().get(path) {
            return known.clone();
        }
        let full = if ProjectIndex::is_external(path) { PathBuf::from(path) } else { self.index.root.join(path) };
        let head = read_head(&full);
        let package = package_line(&head);
        self.packages.borrow_mut().insert(path.to_owned(), package.clone());
        package
    }

    /// A declaring file's members as completion writes them.
    fn completion_texts(&self, path: &str, entry: &FileEntry) -> std::sync::Arc<CompletionTexts> {
        texts_of(self.index, path, entry)
    }

    /// The types of the value before the member at `start`, nearest first;
    /// none when it is only a class's name.
    fn value_types(&self, text: &str, start: usize, receivers: &[String], type_access: bool) -> Vec<String> {
        let types = match receivers.first() {
            Some(ty) if type_access => {
                let header = crate::domain::imports::header(text);
                let ctx = CodeContext { package: Some(header.package).filter(|p| !p.is_empty()), imports: header.imports.into_iter().map(|(_, q)| q).chain(header.wildcards.into_iter().map(|w| format!("{w}.*"))).collect(), ..CodeContext::default() };
                extensions::object_types_where(self.index, ty, &|found| self.of_scope(&ctx, ty.split('.').next().unwrap_or(ty), found))
            }
            _ => extensions::value_types(self.index, text, start, receivers),
        };
        types.iter().map(|ty| presentation::short_type(ty)).collect()
    }

    /// The classes around `at`, each with those it is in.
    fn class_paths_around(&self, text: &str, at: usize) -> Vec<String> {
        let line = text[..at].matches('\n').count() as u32;
        let symbols = symbols::extract_shared(self.lang, text);
        symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).map(nested_types::path_of).collect()
    }

    /// Whether the caret is where the file's own private member `m` can be
    /// used: in its class, for Java in the same top-level one. A companion
    /// object's members are the class's around it.
    fn in_reach_of_private(&self, ctx: &CodeContext, entry: &FileEntry, m: &symbols::Symbol) -> bool {
        let (Some(classes), Some(container)) = (&ctx.classes, m.container.as_deref()) else { return true };
        if entry.lang == Lang::Java {
            let top = |path: &str| path.split('.').next().map(str::to_owned);
            return classes.iter().any(|c| top(c) == top(container));
        }
        let companion = entry.symbols.iter().any(|s| s.kind.is_type() && extensions::says(s, "companion") && nested_types::path_of(s) == container);
        let class = container.rsplit_once('.').map(|(outer, _)| outer).filter(|_| companion).unwrap_or(container);
        classes.iter().any(|c| c == class)
    }

    /// The classes around `at` and the types above them.
    fn classes_around(&self, text: &str, at: usize) -> Vec<String> {
        let line = text[..at].matches('\n').count() as u32;
        let symbols = symbols::extract_shared(self.lang, text);
        let mut out = Vec::new();
        for class in symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line) {
            out.push(class.name.clone());
            // What is written here, which the index may not have yet.
            for ty in class.supers.iter().map(|s| kotlin_types::class_name(s)).chain([class.name.clone()]) {
                out.extend(nav::with_supers(self.index, ty));
            }
        }
        out
    }

    /// The types that are `this` at `at`: the classes around it, the
    /// receivers of the lambdas around it, and the types above them.
    fn implicit_receivers(&self, text: &str, at: usize) -> Vec<String> {
        let line = text[..at].matches('\n').count() as u32;
        let symbols = symbols::extract_shared(self.lang, text);
        let mut out: Vec<String> = symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).map(|s| s.name.clone()).collect();
        out.extend(implicit_receivers::classes(self.index, self.lang, text, at));
        let supers: Vec<String> = out.iter().flat_map(|ty| nav::with_supers(self.index, ty.clone())).collect();
        // What is written here, which the index may not have yet.
        out.extend(symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).flat_map(|s| s.supers.clone()));
        out.extend(supers);
        out
    }

    /// The `copy` of a data class `ty`, for a value of the type `actual`.
    fn copy_of(&self, ty: &str, actual: Option<&str>, scope: Scope) -> Option<Candidate> {
        let class = data_class::of(self.index, ty)?;
        let mut c = Candidate::new("copy", CandidateKind::Method, scope);
        let params: Vec<String> = class.params.iter().map(|(name, ty)| format!("{name}: {} = ...", presentation::short_type(ty))).collect();
        c.owner = Some(class.symbol.name.clone());
        c.tail = Some(format!("({})", params.join(", ")));
        let generic = if class.type_params.is_empty() { class.symbol.name.clone() } else { format!("{}<{}>", class.symbol.name, class.type_params.join(", ")) };
        c.type_text = Some(generic.clone());
        if let Some(actual) = actual {
            kotlin_types::instantiate(&generic, actual, &class.type_params, &mut [&mut c.tail, &mut c.type_text]);
        }
        Some(c)
    }

    /// What the class `container` of `path`, or its top level, declares as
    /// this file's list shows it: to Kotlin, a nested class with those it is
    /// in (`AlertDialog.Builder!`), and a function taking a functional
    /// interface can be called with a lambda alone
    /// (`createTrailingFunctionDescriptor`).
    fn seen<'t>(&self, path: &str, container: Option<&str>, text: &'t presentation::CompletionText) -> std::borrow::Cow<'t, presentation::CompletionText> {
        let mut seen = text.seen_from(self.lang);
        if self.lang == Lang::Kotlin {
            let placed = |ty: &Option<String>| ty.as_deref().and_then(|ty| Some(nested_types::declared_type(self.index, path, container, ty)).filter(|placed| placed != ty));
            let (params, ty, trailing) = (placed(&seen.params), placed(&seen.ty), placed(&seen.trailing));
            if params.is_some() || ty.is_some() || trailing.is_some() {
                let seen = seen.to_mut();
                for (shown, placed) in [(&mut seen.params, params), (&mut seen.ty, ty), (&mut seen.trailing, trailing)] {
                    if placed.is_some() {
                        *shown = placed;
                    }
                }
            }
        }
        if self.lang == Lang::Kotlin && let Some((name, ty)) = &text.functional
            && let Some((function, names)) = self.function(path, ty)
        {
            let seen = seen.to_mut();
            seen.trailing = Some(format!(" {{ {name}: {function} }}"));
            seen.lambda_names = names;
        }
        seen
    }

    /// The function type that the interface `ty`, written in `path`, stands
    /// for, as the list shows it (`(View!) -> Unit`), and its parameters'
    /// names.
    fn function(&self, path: &str, ty: &str) -> Option<(String, Vec<Option<String>>)> {
        let method = functional::method(self.index, functional::Place::File(path), ty)?;
        let texts = self.completion_texts(method.path, method.entry);
        let text = texts.get(&(method.symbol.line, method.symbol.name.clone()))?;
        let shown = text.seen_from(Lang::Kotlin);
        let (params, returns) = (shown.params.as_deref()?, shown.ty.as_deref()?);
        let names = functional::parameter_names(params);
        let function = format!("{}{} -> {returns}", method.suspend(), presentation::short_type(params));
        let mut function = Some(nested_types::declared_type(self.index, method.path, Some(&nested_types::path_of(method.class)), &function));
        if !text.class_params.is_empty() {
            let pattern = format!("{}<{}>", method.class.name, text.class_params.join(", "));
            // A Java file's types are shown as Kotlin's.
            let java = self.index.file(path).is_some_and(|e| e.lang == Lang::Java);
            let actual = if java { java_in_kotlin::shown_type(&method.ty, java_in_kotlin::Null::Never) } else { method.ty };
            kotlin_types::instantiate(&pattern, &actual, &text.class_params, &mut [&mut function]);
            // `String!` for the `T` of `T!`.
            function = function.map(|f| f.replace("!!", "!"));
        }
        Some((function?, names))
    }

    /// What Java finds in the class `class` (its path in its file) that the
    /// Kotlin file at `path` declares, in its companion object, or at the
    /// file's top level.
    fn light_members(&self, ctx: &CodeContext, path: &str, entry: &FileEntry, holder: Holder, class: &str, simple: &str) -> Vec<Candidate> {
        let texts = self.completion_texts(path, entry);
        let mut out = Vec::new();
        for m in &entry.symbols {
            let Some(text) = texts.get(&(m.line, m.name.clone())) else { continue };
            let here = match (holder, m.container.as_deref()) {
                (Holder::File, container) => container.is_none(),
                (Holder::Class, Some(c)) => c == class || text.class_level && c.rsplit_once('.').is_some_and(|(outer, _)| outer == class),
                (_, Some(c)) => c == class,
                _ => false,
            };
            if !here || entry.holding_member(m).is_some() || holder == Holder::File && entry.is_local(m) {
                continue;
            }
            let unreachable = |t: &presentation::CompletionText| {
                let below = ctx.inherited.as_ref().is_none_or(|c| c.iter().any(|c| nav::owned_by(m.container.as_deref(), c)));
                self.out_of_reach(path, t) || t.protected && !below && ctx.package != self.package_of(path)
            };
            out.extend(light_members::of(m, text, holder).into_iter().filter(|l| l.text.class_level == ctx.type_access && !unreachable(&l.text)).map(|l| light_candidate(ctx, path, simple, l)));
        }
        out
    }

    /// What the compiler adds to the Kotlin class `class` for Java:
    /// `INSTANCE`, `Companion`, an enum's `values()`, a data class's
    /// `component1()` and `copy(…)`.
    fn light_synthetics(&self, ctx: &CodeContext, path: &str, entry: &FileEntry, class: &symbols::Symbol, ty: &str) -> Vec<Candidate> {
        let mut out = Vec::new();
        let scope = scope_of(path);
        let field = |name: &str, of: String| Candidate { owner: Some(class.name.clone()), type_text: Some(of), ..Candidate::new(name, CandidateKind::Field, scope) };
        if ctx.type_access {
            if extensions::says(class, "object") {
                out.push(field("INSTANCE", class.name.clone()));
            } else if let Some(companion) = extensions::object_types(self.index, ty).first()
                && let Some((_, name)) = companion.rsplit_once('.')
            {
                out.push(field(name, companion.clone()));
            }
            if class.kind == SymbolKind::Enum {
                out.extend(java_enum_members(&class.name, &class.name, scope, true));
            }
            return out;
        }
        let Some(data) = data_class::of(self.index, ty).filter(|d| std::ptr::eq(d.symbol, class)) else { return out };
        let texts = self.completion_texts(path, entry);
        let method = |name: String, params: String, ty: String| {
            let text = presentation::CompletionText { params: Some(params), ty: Some(ty), class_params: data.type_params.clone(), ..Default::default() };
            light_candidate(ctx, path, &class.name, LightMember { name, method: true, text })
        };
        for (i, (name, ty)) in data.params.iter().enumerate() {
            // As visible as the property is.
            let property = entry.symbols.iter().filter(|s| s.name == *name && s.container.as_deref().and_then(|c| c.rsplit('.').next()) == Some(&class.name)).find_map(|s| texts.get(&(s.line, s.name.clone())));
            if property.is_some_and(|p| !p.private && !p.internal) {
                out.push(method(format!("component{}", i + 1), "()".to_owned(), kotlin_in_java::returned(ty)));
            }
        }
        let params: Vec<String> = data.params.iter().map(|(name, ty)| format!("{} {name}", kotlin_in_java::parameter(ty, &data.type_params))).collect();
        let generic = if data.type_params.is_empty() { class.name.clone() } else { format!("{}<{}>", class.name, data.type_params.join(", ")) };
        out.push(method("copy".to_owned(), format!("({})", params.join(", ")), generic));
        out
    }

    /// The members of what Java alone has as a class: a companion object
    /// without a name, and `TopicKt`, the top level of `Topic.kt`.
    fn light_only(&self, ctx: &CodeContext) -> Vec<Candidate> {
        let mut out = Vec::new();
        let Some(ty) = ctx.receivers.first() else { return out };
        if !ctx.type_access {
            let Some(outer) = ty.strip_suffix(".Companion") else { return out };
            let simple = outer.rsplit('.').next().unwrap_or(outer);
            for (path, entry, class) in self.index.symbols_named(simple).filter(|(_, e, s)| e.lang == Lang::Kotlin && s.kind.is_type() && nav::names_type(s, outer)) {
                let class = class.container.as_ref().map_or_else(|| class.name.clone(), |c| format!("{c}.{}", class.name));
                // The class's own have the same container.
                let texts = self.completion_texts(path, entry);
                let symbols = entry.symbols.iter().filter(|s| texts.get(&(s.line, s.name.clone())).is_some_and(|t| t.class_level)).cloned().collect();
                let companion = FileEntry { symbols, anonymous: Vec::new(), ..entry.clone() };
                out.extend(self.light_members(ctx, path, &companion, Holder::Companion, &class, "Companion"));
            }
            return out;
        }
        if self.index.symbols_named(ty).any(|(_, _, s)| s.kind.is_type()) {
            return out;
        }
        let mut files: Vec<(&str, &FileEntry)> = self.facades(|name| name == ty).map(|(_, path, entry)| (path, entry)).collect();
        // The one imported, or the package's own.
        let imported = |path: &str| self.package_of(path).is_some_and(|p| ctx.imports.contains(&format!("{p}.{ty}")) || ctx.imports.contains(&format!("{p}.*")));
        if files.iter().any(|(path, _)| imported(path)) {
            files.retain(|(path, _)| imported(path));
        } else if files.iter().any(|(path, _)| self.package_of(path) == ctx.package) {
            files.retain(|(path, _)| self.package_of(path) == ctx.package);
        }
        files.sort_by_key(|(path, _)| *path);
        for (path, entry) in files {
            out.extend(self.light_members(ctx, path, entry, Holder::File, "", ty));
        }
        out
    }

    /// What the classes around a place in a Java file inherit, which the
    /// file's symbols aren't: only the static members where there is no
    /// `this`.
    fn inherited_members(&self, text: &str, ctx: &CodeContext, symbols: &[symbols::Symbol]) -> Vec<Candidate> {
        let mut out = Vec::new();
        let around = std::cell::OnceCell::new();
        for body in java_types::bodies(text, ctx.prefix.start) {
            let ty = if body.anonymous { self.nested(&body.ty, around.get_or_init(|| self.classes_around(text, ctx.prefix.start)), &ctx.imports) } else { body.path.clone() };
            let mut classes = implicit_receivers::chain(self.index, &ty);
            // The classes above one being written are in its text.
            let written = symbols.iter().filter(|s| s.kind.is_type() && classes.first().is_some_and(|c| nav::names_type(s, c))).flat_map(|s| s.supers.iter()).flat_map(|s| implicit_receivers::chain(self.index, s)).collect::<Vec<_>>();
            for class in written {
                if !classes.contains(&class) {
                    classes.push(class);
                }
            }
            if !body.anonymous {
                classes.remove(0);
            }
            let value_types = extensions::value_types_of(self.index, &ty, &classes);
            let of = CodeContext { receivers: classes, value_types, member_access: true, type_access: false, inherited: None, ..ctx.clone() };
            if !body.is_static {
                out.extend(self.members(&of));
            }
            // What the classes above it have through their name.
            for class in &of.receivers {
                out.extend(self.members(&CodeContext { receivers: vec![class.clone()], type_access: true, ..of.clone() }));
            }
        }
        out.iter_mut().for_each(|c| c.scope = Scope::BaseMember);
        out
    }

    /// `Listener` as `Screen.Listener` where the file means that one, of
    /// several of the name: it is imported, or one of the classes `around`
    /// has it.
    fn nested(&self, ty: &str, around: &[String], imports: &[String]) -> String {
        let (class, args) = ty.split_at(ty.find('<').unwrap_or(ty.len()));
        let outers: std::collections::HashSet<&str> = self.index.symbols_named(class).filter(|(_, _, s)| s.kind.is_type()).filter_map(|(_, _, s)| s.container.as_deref()?.rsplit('.').next()).collect();
        if class.contains('.') || outers.is_empty() {
            return ty.to_owned();
        }
        let imported = imports.iter().filter_map(|i| i.rsplit_once('.')).filter(|(_, name)| *name == class).map(|(outer, _)| outer.rsplit('.').next().unwrap_or(outer).to_owned());
        let outer = imported.chain(around.iter().cloned()).find(|o| outers.contains(o.as_str()));
        outer.map_or_else(|| ty.to_owned(), |outer| format!("{outer}.{class}{args}"))
    }

    fn shown(&self, mut c: Candidate) -> Candidate {
        if self.lang == Lang::Java {
            as_java_shows(&mut c);
        }
        c
    }

    /// Keeps, of the classes called `class` or in one, those of the package
    /// that the file means by it: the one imported, its own, one imported
    /// with `.*`.
    fn of_scope(&self, ctx: &CodeContext, class: &str, found: &mut Vec<(&str, &FileEntry, &symbols::Symbol)>) {
        if found.len() < 2 {
            return;
        }
        let imported = |package: &str, name: &str| ctx.imports.iter().any(|i| i.strip_suffix(name).and_then(|i| i.strip_suffix('.')) == Some(package));
        let tiers: [&dyn Fn(&str) -> bool; 4] = [&|p| imported(p, class), &|p| ctx.package.as_deref() == Some(p), &|p| imported(p, "*"), &|p| p == "java.lang"];
        // Kotlin imports `kotlin.*` before `java.lang.*`.
        let tiers = &tiers[..if self.lang == Lang::Java { 4 } else { 3 }];
        for tier in tiers {
            let seen: Vec<bool> = found.iter().map(|(path, _, _)| self.package_of(path).is_some_and(|p| tier(&p))).collect();
            if seen.contains(&true) {
                let mut seen = seen.into_iter();
                found.retain(|_| seen.next() == Some(true));
                return;
            }
        }
    }

    /// The Kotlin files whose top level Java has as a class `wanted`, with
    /// that name: `TopicKt`, or what the file calls it (`@file:JvmName`).
    fn facades<'b>(&'b self, wanted: impl Fn(&str) -> bool + 'b) -> impl Iterator<Item = (String, &'b str, &'b FileEntry)> + 'b {
        self.index.entries().filter(|(path, entry)| entry.lang == Lang::Kotlin && (*path == self.path || self.index.modules.visible(self.path, path))).filter_map(move |(path, entry)| {
            let by_file = kotlin_in_java::facade(path)?;
            // A library's files are too many to look into.
            let name = if ProjectIndex::is_external(path) && !wanted(&by_file) { None } else { self.jvm_name(path, entry) }.unwrap_or(by_file);
            let has_any = || entry.symbols.iter().any(|s| s.container.is_none() && !s.kind.is_type() && !entry.is_local(s));
            (wanted(&name) && has_any()).then_some((name, path, entry))
        })
    }

    /// Not to be used from the file: another file's private one, another
    /// Java package's own, a library's internal one, one deprecated as hidden (IntelliJ's first
    /// completion leaves out what isn't accessible).
    fn out_of_reach(&self, path: &str, text: &presentation::CompletionText) -> bool {
        text.hidden || text.private && path != self.path || text.internal && ProjectIndex::is_external(path) || text.package && path != self.path && self.package_of(path) != self.package_of(self.path)
    }

    /// The declaration of another file, unless this one can't use it.
    fn offered(&self, path: &str, entry: &FileEntry, s: &symbols::Symbol) -> Option<Candidate> {
        // What the file's module and source set can't see isn't offered.
        if path == self.path || !self.lang.family().contains(&entry.lang) || matches!(s.kind, SymbolKind::Variable | SymbolKind::Constructor | SymbolKind::Module) || !self.index.modules.visible(self.path, path) {
            return None;
        }
        // Java has what Kotlin's files declare at their top level in
        // their `TopicKt`, and no aliases.
        if self.lang == Lang::Java && entry.lang == Lang::Kotlin && s.container.is_none() && (!s.kind.is_type() || s.kind == SymbolKind::TypeAlias) {
            return None;
        }
        // Nor is what a function declares, or an object written in one.
        if self.jvm() && (s.container.is_none() && entry.is_local(s) || java_interop::has_another(self.index, self.lang, path, s)) {
            return None;
        }
        let scope = if ProjectIndex::is_external(path) { Scope::Library } else { Scope::Project };
        let mut c = self.candidate(path, entry.lang, s, scope);
        // `Map.Entry`, in `java.util.Map`.
        if self.jvm() && s.kind.is_type() && matches!(entry.lang, Lang::Java | Lang::Kotlin) {
            if let Some(container) = &s.container {
                nest(&mut c, container, self.package_of(path).as_deref());
            }
        }
        Some(c)
    }

    fn candidate(&self, path: &str, lang: Lang, s: &symbols::Symbol, scope: Scope) -> Candidate {
        let mut c = Candidate::new(s.name.clone(), kind_of(s.kind), scope);
        c.flavor = flavor(s);
        c.source = Some((path.to_owned(), s.line));
        c.owner = s.container.as_deref().map(|o| o.rsplit(['.', ':']).next().unwrap_or(o).to_owned()).filter(|o| !o.is_empty());
        // Top-level types and Kotlin top-level functions are imported.
        if self.jvm() && matches!(lang, Lang::Java | Lang::Kotlin) && c.owner.is_none() {
            if let Some(package) = self.package_of(path) {
                c.import = Some(format!("{package}.{}", s.name));
                c.location = Some(package);
            }
        } else if c.owner.is_none() {
            c.location = Some(short_location(path));
        }
        c
    }
}

/// The files read last, by path.
#[derive(Default)]
struct TextsCache {
    files: HashMap<String, CachedTexts>,
    uses: u64,
}

struct CachedTexts {
    version: u64,
    texts: std::sync::Arc<CompletionTexts>,
    /// When it was last asked for, counted in uses.
    used: u64,
}

impl TextsCache {
    /// A receiver's extensions are in many files (Compose's modifiers).
    const KEEP: usize = 512;

    fn get(&mut self, path: &str, version: u64) -> Option<std::sync::Arc<CompletionTexts>> {
        self.uses += 1;
        let found = self.files.get_mut(path).filter(|f| f.version == version)?;
        found.used = self.uses;
        Some(found.texts.clone())
    }

    /// The half not asked for the longest gives way: the standard
    /// library's large files, which most completions need, stay.
    fn put(&mut self, path: &str, version: u64, texts: std::sync::Arc<CompletionTexts>) {
        if self.files.len() >= Self::KEEP {
            let mut used: Vec<u64> = self.files.values().map(|f| f.used).collect();
            used.sort_unstable();
            let since = used[used.len() / 2];
            self.files.retain(|_, f| f.used > since);
        }
        self.uses += 1;
        self.files.insert(path.to_owned(), CachedTexts { version, texts, used: self.uses });
    }
}

fn texts_cache() -> &'static std::sync::Mutex<TextsCache> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<TextsCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// What the version of `path` that `entry` was read from is known by: an
/// open file's unsaved text, whose lines the entry has, by its hash (its
/// entry's mtime is 0 for every edit).
fn version_of(index: &ProjectIndex, path: &str, entry: &FileEntry) -> u64 {
    index.edited_hash(path).unwrap_or(entry.mtime)
}

/// [presentation::completion_texts] of `path`, read again only when the
/// file changed.
fn texts_of(index: &ProjectIndex, path: &str, entry: &FileEntry) -> std::sync::Arc<CompletionTexts> {
    let version = version_of(index, path, entry);
    if let Some(texts) = texts_cache().lock().ok().and_then(|mut c| c.get(path, version)) {
        return texts;
    }
    let texts = std::sync::Arc::new(index.read_text(path).map(|text| presentation::completion_texts(entry.lang, &text, None)).unwrap_or_default());
    if let Ok(mut cache) = texts_cache().lock() {
        cache.put(path, version, texts.clone());
    }
    texts
}

/// Reads those of `files` that weren't yet, several at a time: the first
/// completion among a library's names needs dozens.
fn read_ahead(index: &ProjectIndex, mut files: Vec<(&str, &FileEntry)>) {
    files.sort_by_key(|f| f.0);
    files.dedup_by_key(|f| f.0);
    if let Ok(mut cache) = texts_cache().lock() {
        files.retain(|(path, entry)| matches!(entry.lang, Lang::Java | Lang::Kotlin) && cache.get(path, version_of(index, path, entry)).is_none());
    }
    if files.len() < 2 {
        return;
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(files.len());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((path, entry)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    texts_of(index, path, entry);
                }
            });
        }
    });
}

impl CodeModel for IndexCodeModel<'_> {
    fn context(&self, text: &str, offset: usize) -> CodeContext {
        let start = text[..offset].char_indices().rev().take_while(|(_, c)| nav::is_word_char(*c)).last().map_or(offset, |(i, _)| i);
        // `"${|}"`: right after the string's text, but in code.
        let in_braces = text[..offset].ends_with("${");
        let in_comment_or_string = nav::comments_and_strings(text, self.lang).iter().any(|r| r.start < offset && (offset < r.end || offset == r.end && !in_braces));
        let receivers = nav::member_receivers(self.index, self.lang, text, start);
        let (package, imports) = if self.jvm() { (package_line(text), import_lines(text)) } else { (None, Vec::new()) };
        // As it is written now.
        self.packages.borrow_mut().insert(self.path.to_owned(), package.clone());
        let implicit_packages = Self::import_style(self.lang).map(crate::domain::imports::implicit_packages).unwrap_or_default();
        let type_access = receivers.as_ref().and_then(|r| r.first()).is_some_and(|ty| nav::type_qualified(self.lang, text, start, ty));
        let reference = nav::reference(self.lang, text, start, receivers.as_ref().and_then(|r| r.first()).map(String::as_str));
        let value_types = match &receivers {
            Some(receivers) if self.lang == Lang::Kotlin => self.value_types(text, start, receivers, type_access),
            Some(_) if self.lang == Lang::Java && !type_access => java_types::value_types(self.index, text, start),
            _ => Vec::new(),
        };
        let inherited = (self.jvm() && receivers.is_some()).then(|| self.classes_around(text, start));
        let classes = self.jvm().then(|| self.class_paths_around(text, start));
        let in_type = self.lang == Lang::Kotlin && receivers.is_none() && reference.is_none() && !in_comment_or_string && crate::index::kotlin_syntax::in_type(text, self.path.ends_with(".kts"), start, offset);
        let declaration = receivers.is_none() && reference.is_none() && !in_comment_or_string && match self.lang {
            Lang::Kotlin => !self.path.ends_with(".kts") && crate::index::kotlin_syntax::declares(text, start),
            Lang::Java => crate::index::java_syntax::member_start(text, start),
            _ => false,
        };
        CodeContext { declaration, in_type, prefix: start..offset, member_access: receivers.is_some(), receivers: receivers.unwrap_or_default(), value_types, type_access, reference, inherited, classes, as_declared: false, in_comment_or_string, package, imports, implicit_packages }
    }

    fn locals(&self, text: &str, offset: usize) -> Vec<Candidate> {
        let Some(tree) = symbols::parse(self.lang, text) else { return Vec::new() };
        crate::index::locals::visible_in(self.lang, &tree, text, offset)
            .into_iter()
            .map(|v| Candidate { flavor: Flavor { read_only: v.read_only, ..Flavor::default() }, type_text: v.ty, ..Candidate::new(v.name, if v.param { CandidateKind::Parameter } else { CandidateKind::Local }, Scope::Local) })
            // A type parameter has a class's icon (`KotlinIconProvider`).
            .chain(crate::index::type_parameters::visible(self.lang, &tree, text, offset).into_iter().map(|name| Candidate::new(name, CandidateKind::Class, Scope::Local)))
            .map(|c| self.shown(c))
            .collect()
    }

    fn infer_locals(&self, text: &str, word: std::ops::Range<usize>, candidates: &mut [Candidate]) {
        let untyped = |c: &&mut Candidate| c.scope == Scope::Local && matches!(c.kind, CandidateKind::Local | CandidateKind::Parameter) && c.type_text.is_none();
        let mut rest = None;
        // Each costs a parse of the file; the best matches come first.
        for c in candidates.iter_mut().filter(untyped).take(INFERRED_LOCALS) {
            // Without the word being typed, which would be read as a name.
            let rest = rest.get_or_insert_with(|| format!("{}{}", &text[..word.start], &text[word.end..]));
            c.type_text = type_info::receiver_type(self.index, self.lang, rest, word.start, &c.name);
        }
    }

    fn file_symbols(&self, text: &str, offset: usize) -> Vec<Candidate> {
        let line = text[..offset].matches('\n').count() as u32;
        let symbols = symbols::extract_shared(self.lang, text);
        // The types around the caret: their members are `this`'s.
        let enclosing: Vec<&str> = symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).map(|s| s.name.as_str()).collect();
        let visible = self.jvm().then(|| visible_containers(&symbols, text, line));
        // Java's tell where a class's body ends and what is static; none
        // where they can't be parsed.
        let bodies = if self.lang == Lang::Java { java_types::bodies(text, offset - text[..offset].chars().rev().take_while(|c| nav::is_word_char(*c)).map(char::len_utf8).sum::<usize>()) } else { Vec::new() };
        let bodies = if enclosing.iter().all(|c| bodies.iter().any(|b| b.ty.split('<').next() == Some(c))) { bodies } else { Vec::new() };
        let texts = presentation::completion_texts(self.lang, text, Some(line));
        let package = if self.jvm() { package_line(text) } else { None };
        symbols
            .iter()
            // Not the declaration being typed.
            .filter(|s| !(s.line == line && text[..offset].ends_with(&s.name)))
            // Another class's members need qualifying, as in IntelliJ.
            .filter(|s| visible.as_ref().is_none_or(|v| s.container.as_ref().is_none_or(|c| v.contains(c))))
            // Nor what an object in another function's body declares.
            .filter(|s| self.lang != Lang::Kotlin || s.container.is_some() || !matches!(s.kind, SymbolKind::Function | SymbolKind::Property) || texts.contains_key(&(s.line, s.name.clone())))
            .filter(|s| {
                let place = (s.line, s.name.clone());
                let class_level = || s.kind.is_type() || s.kind == SymbolKind::EnumMember || texts.get(&place).is_none_or(|t| t.class_level);
                bodies.is_empty() || s.container.is_none() || bodies.iter().any(|b| b.declared.contains(&place) && (!b.is_static || class_level()))
            })
            .map(|s| {
                let own = s.container.as_deref().and_then(|c| c.rsplit(['.', ':']).next()).is_some_and(|c| enclosing.contains(&c));
                let mut c = Candidate::new(s.name.clone(), kind_of(s.kind), if own { Scope::Member } else { Scope::File });
                c.owner = s.container.clone();
                c.flavor = flavor(s);
                match texts.get(&(s.line, s.name.clone())) {
                    Some(text) if !text.is_type => describe(&mut c, text, package.as_deref()),
                    _ if s.kind.is_type() && c.owner.is_none() => describe_type(&mut c, package.as_deref()),
                    _ => {}
                }
                self.shown(c)
            })
            .collect()
    }

    fn nested_types(&self, text: &str, offset: usize) -> Vec<Candidate> {
        if !self.jvm() {
            return Vec::new();
        }
        let line = text[..offset].matches('\n').count() as u32;
        let symbols = symbols::extract_shared(self.lang, text);
        let (visible, package) = (visible_containers(&symbols, text, line), package_line(text));
        let away = symbols.iter().filter(|s| s.kind.is_type() && s.line != line).filter_map(|s| Some((s, s.container.as_ref().filter(|c| !visible.contains(*c))?)));
        away.map(|(s, container)| {
            let mut c = Candidate::new(s.name.clone(), kind_of(s.kind), Scope::Project);
            c.flavor = flavor(s);
            c.owner = Some(container.rsplit('.').next().unwrap_or(container).to_owned());
            nest(&mut c, container, package.as_deref());
            c
        })
        .collect()
    }

    fn members(&self, ctx: &CodeContext) -> Vec<Candidate> {
        let (types, type_access) = (&ctx.receivers, ctx.type_access);
        let family = self.lang.family();
        let mut out = Vec::new();
        let mut seen_files = std::collections::HashSet::new();
        let mut accessors: Vec<Accessor> = Vec::new();
        if self.lang == Lang::Kotlin && !type_access {
            out.extend(types.first().and_then(|ty| self.copy_of(ty, ctx.value_types.first().map(String::as_str), Scope::Project)));
        }
        // The type's name of an `object` is its value: what it inherits is
        // reached through it too.
        let mut object_value = false;
        for (depth, ty) in types.iter().enumerate() {
            // A smart cast's `Outer.Inner`: that class only, not others of its name.
            let simple = ty.rsplit('.').next().unwrap_or(ty);
            let mut classes: Vec<_> = self.index.symbols_named(simple).filter(|(_, entry, s)| s.kind.is_type() && nav::names_type(s, ty) && family.contains(&entry.lang)).collect();
            // `Modifier` of the file's import, not the JDK's too.
            if self.jvm() && depth == 0 {
                self.of_scope(ctx, ty.split('.').next().unwrap_or(ty), &mut classes);
            }
            match self.lang {
                Lang::Java => nested_types::named_by_java(ty, &mut classes),
                Lang::Kotlin => nested_types::top_level_first(ty, &mut classes),
                _ => {}
            }
            for (path, entry, s) in classes {
                if !seen_files.insert((path.to_owned(), ty.clone())) {
                    continue;
                }
                let scope = if ProjectIndex::is_external(path) { Scope::Library } else { Scope::Project };
                let kotlin = entry.lang == Lang::Kotlin;
                let type_path = s.container.as_ref().map_or_else(|| s.name.clone(), |c| format!("{c}.{}", s.name));
                // `object Repo`: its members go through its name too.
                let object = s.detail.as_deref().is_some_and(|d| d.split_whitespace().any(|w| w == "object"));
                object_value |= type_access && depth == 0 && kotlin && object;
                let through_name = type_access && !(object_value && depth > 0);
                let mut texts = None;
                let seen = if self.jvm() && scope == Scope::Library && s.container.is_none() { Seen::of(self.index, self.lang, path, &s.name) } else { Seen::All };
                let to_java = kotlin && self.lang == Lang::Java;
                if to_java {
                    let holder = if extensions::says(s, "companion") { Holder::Companion } else if object { Holder::Object } else { Holder::Class };
                    out.extend(self.light_members(ctx, path, entry, holder, &type_path, simple).into_iter().filter(|c| seen.has(&c.name, types)));
                    out.extend(self.light_synthetics(ctx, path, entry, s, ty));
                } else if self.lang == Lang::Java && type_access && depth == 0 && s.kind == SymbolKind::Enum {
                    out.extend(java_enum_members(&s.name, simple, scope, false));
                }
                for m in &entry.symbols {
                    if to_java && !m.kind.is_type() && m.kind != SymbolKind::EnumMember {
                        continue;
                    }
                    // An extension declared in the class is a member of
                    // what it extends, there (see [Self::extensions]).
                    if matches!(m.kind, SymbolKind::Constructor) || !seen.has(&m.name, types) || kotlin && extensions::says(m, "extension") {
                        continue;
                    }
                    let own = if self.jvm() { m.container.as_deref() == Some(type_path.as_str()) } else { nav::owned_by(m.container.as_deref(), ty) };
                    // A named companion's members, `companion object Named`.
                    let in_named_companion = kotlin && m.container.as_deref().and_then(|c| c.rsplit_once('.')).is_some_and(|(outer, _)| outer == type_path);
                    if !own && !in_named_companion {
                        continue;
                    }
                    // An anonymous class's, in a member's initializer.
                    if self.jvm() && entry.holding_member(m).is_some() {
                        continue;
                    }
                    let texts = texts.get_or_insert_with(|| self.completion_texts(path, entry));
                    let text = texts.get(&(m.line, m.name.clone()));
                    let class_level = text.is_some_and(|t| t.class_level);
                    if in_named_companion && (!class_level || own) {
                        continue;
                    }
                    // IntelliJ's completion: a value reaches the instance
                    // members, the type's name its class-level ones (and its
                    // nested types and enum entries). Kotlin: an object's
                    // name reaches all of them, and a supertype's companion
                    // members are not inherited. Java: a supertype's static
                    // members are (`JavaCompletionProcessor`'s
                    // `staticAfterInstance` / `instanceAfterStatic`).
                    let java = entry.lang == Lang::Java;
                    // Without the declaration's text (a library without
                    // sources) it can't be told: offered either way.
                    let offered = !(kotlin || java)
                        || text.is_none() && !m.kind.is_type() && m.kind != SymbolKind::EnumMember
                        || if through_name {
                            (java || depth == 0) && (kotlin && object || class_level || m.kind.is_type() || m.kind == SymbolKind::EnumMember)
                        } else {
                            !class_level && !m.kind.is_type() && m.kind != SymbolKind::EnumMember
                        };
                    let kept = |t: &presentation::CompletionText| {
                        t.protected && ctx.inherited.as_ref().is_some_and(|c| !c.iter().any(|c| nav::owned_by(m.container.as_deref(), c))) && ((self.lang == Lang::Kotlin && kotlin) || ctx.package != self.package_of(path))
                    };
                    let private = |t: &presentation::CompletionText| t.private && path == self.path && !self.in_reach_of_private(ctx, entry, m);
                    if !offered || text.is_some_and(|t| self.out_of_reach(path, t) || kept(t) || private(t)) {
                        continue;
                    }
                    if self.lang == Lang::Kotlin && java && java_interop::is_renamed(&m.name, types) {
                        continue;
                    }
                    let mut c = Candidate::new(m.name.clone(), kind_of(m.kind), scope);
                    c.owner = Some(simple.to_owned());
                    c.flavor = flavor(m);
                    if let Some(text) = text.filter(|t| !t.is_type) {
                        if self.lang == Lang::Kotlin && java && !type_access && !ctx.as_declared && m.kind.is_callable() && text.type_params.is_empty() {
                            accessors.extend(Accessor::of(out.len(), text));
                        }
                        describe(&mut c, &self.seen(path, m.container.as_deref(), text), None);
                        c.deprecated = text.deprecated;
                        instantiate(&mut c, ctx, simple, text);
                    }
                    out.push(c);
                }
                // An enum's `name` / `ordinal`, or `entries` / `valueOf`
                // through its name: after its own members (`kotlin.Enum`'s).
                if self.lang == Lang::Kotlin && depth == 0 && s.kind == SymbolKind::Enum {
                    let inherited = if type_access { scope } else { Scope::Library };
                    out.extend(completion::kotlin_enum_members(simple, type_access, inherited));
                }
            }
        }
        if self.lang == Lang::Java {
            out.extend(self.light_only(ctx));
            // Every class is an `Object`, also where no file says so.
            if !type_access && !types.is_empty() && !types.iter().any(|t| t == "Object") {
                out.extend(self.members(&CodeContext { receivers: vec!["Object".to_owned()], value_types: Vec::new(), ..ctx.clone() }));
            }
            for c in out.iter_mut() {
                as_java_shows(c);
            }
            for c in out.iter_mut().filter(|c| c.owner.as_deref() == Some("Object")) {
                c.scope = Scope::AnyValue;
                if c.name == "getClass" && let Some(ty) = types.first() {
                    c.type_text = Some(format!("Class<? extends {}>", ty.rsplit('.').next().unwrap_or(ty)));
                }
            }
        }
        as_properties(&mut out, &accessors);
        out
    }

    fn seen_declarations(&self, prefix: &str, ctx: &CodeContext) -> Vec<Candidate> {
        let mut out = Vec::new();
        for import in &ctx.imports {
            let name = import.rsplit('.').next().unwrap_or(import);
            if completion::match_score(prefix, name).is_some() {
                let meant = |c: &Candidate| c.import.as_ref() == Some(import) || c.location.as_ref().is_some_and(|l| c.outer.is_some() && import.strip_suffix(name).and_then(|i| i.strip_suffix('.')) == Some(l));
                out.extend(self.index.symbols_named(name).filter_map(|(path, entry, s)| {
                    let mut c = self.offered(path, entry, s)?;
                    if meant(&c) {
                        return Some(c);
                    }
                    // `import a.Theme.ANDROID`: an enum entry, or a member
                    // of an object, which is typed by its name alone.
                    let container = s.container.as_ref().filter(|_| !s.kind.is_type())?;
                    let package = self.package_of(path)?;
                    let whole = format!("{package}.{}.{name}", container.replace("::", "."));
                    // (A companion's members have its class as container.)
                    (*import == whole || import.replace(".Companion.", ".") == whole).then(|| {
                        c.import = Some(import.clone());
                        c
                    })
                }));
            }
        }
        let folder = |path: &str| path.rfind('/').map_or(0, |i| i + 1);
        let own = &self.path[..folder(self.path)];
        let beside = self.index.files.iter().filter(|(path, _)| path.starts_with(own) && folder(path) == own.len());
        for (path, entry) in beside {
            let top_level = entry.symbols.iter().filter(|s| s.container.is_none() && completion::match_score(prefix, &s.name).is_some());
            out.extend(top_level.filter_map(|s| self.offered(path, entry, s)).filter(|c| !c.flavor.extension));
        }
        out.sort_by(|a, b| a.source.cmp(&b.source));
        out
    }

    fn declarations(&self, prefix: &str, limit: usize, wanted: &dyn Fn(&Candidate) -> bool) -> Vec<Candidate> {
        let first = prefix.chars().next();
        // Best-matching names first, then their declarations.
        let mut names: Vec<(i32, &String)> = self
            .index
            .names()
            .chain(self.index.external_names())
            .filter(|n| n.chars().next().zip(first).is_some_and(|(a, b)| a.eq_ignore_ascii_case(&b)))
            .filter_map(|n| completion::match_score(prefix, n).map(|s| (s, n)))
            .collect();
        // The same order each time, whatever the index's.
        names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(b.1)));
        names.dedup();
        let mut out = Vec::new();
        if self.lang == Lang::Java {
            // `TopicKt`: what `Topic.kt` has at its top level.
            for (name, path, _) in self.facades(|name| first.is_some_and(|f| name.starts_with(|c: char| c.eq_ignore_ascii_case(&f))) && completion::match_score(prefix, name).is_some()) {
                let mut c = Candidate::new(name, CandidateKind::Class, scope_of(path));
                c.location = self.package_of(path);
                c.import = c.location.as_ref().map(|p| format!("{p}.{}", c.name));
                let package = c.location.clone();
                describe_type(&mut c, package.as_deref());
                if wanted(&c) {
                    out.push(c);
                }
            }
            out.sort_by(|a, b| (&a.name, &a.import).cmp(&(&b.name, &b.import)));
        }
        for (_, name) in names {
            let from = out.len();
            out.extend(self.index.symbols_named(name).filter_map(|(path, entry, s)| self.offered(path, entry, s)).filter(|c| wanted(c)));
            out[from..].sort_by(|a, b| a.source.cmp(&b.source));
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    fn extensions(&self, text: &str, ctx: &CodeContext) -> Vec<Candidate> {
        let (start, prefix) = (ctx.prefix.start, &text[ctx.prefix.clone()]);
        let around = std::cell::OnceCell::new();
        let known = completion::kotlin_any_members(None);
        let mut out = Vec::new();
        for found in extensions::applying(self.index, &ctx.value_types, &|name| completion::match_score(prefix, name).is_some()) {
            let extensions::Extension { path, entry, symbol, receiver, distance } = found;
            let external = ProjectIndex::is_external(path);
            // A private one is its file's, an internal one its module's.
            let own = path == self.path;
            if !own && (extensions::says(symbol, "private") || external && extensions::says(symbol, "internal") || !self.index.modules.visible(self.path, path)) {
                continue;
            }
            let package = self.package_of(path);
            let qualified = |name: String| package.as_ref().map_or(name.clone(), |p| format!("{p}.{name}"));
            let mut c = Candidate::new(symbol.name.clone(), kind_of(symbol.kind), Scope::AnyValue);
            match &symbol.container {
                None => {
                    // `let`, `also`… are listed anyway.
                    if distance.is_none() && package.as_deref().is_some_and(|p| matches!(p, "kotlin" | "kotlin.jvm")) && known.iter().any(|k| k.name == c.name) {
                        continue;
                    }
                    c.import = Some(qualified(symbol.name.clone()));
                    c.location = package;
                }
                // A class's: where that class is `this`; an object's can be
                // imported.
                Some(container) => {
                    let around = around.get_or_init(|| self.implicit_receivers(text, start));
                    if !around.iter().any(|ty| nav::owned_by(Some(container), ty)) {
                        let holder = entry.symbols.iter().find(|s| s.kind.is_type() && s.container.as_ref().map_or_else(|| s.name == *container, |outer| format!("{outer}.{}", s.name) == *container));
                        let Some(holder) = holder else { continue };
                        if extensions::says(holder, "object") || extensions::says(holder, "companion") {
                            c.import = Some(qualified(format!("{container}.{}", symbol.name)));
                        } else if extensions::says(symbol, "in-object") {
                            c.import = Some(qualified(format!("{container}.Companion.{}", symbol.name)));
                        } else {
                            continue;
                        }
                    }
                    c.owner = Some(container.rsplit('.').next().unwrap_or(container).to_owned());
                }
            }
            c.scope = match distance {
                Some(0) => Scope::Extension,
                Some(_) => Scope::BaseExtension,
                None => Scope::AnyValue,
            };
            c.flavor = flavor(symbol);
            c.source = Some((path.to_owned(), symbol.line));
            c.receiver = Some(receiver);
            c.deprecated = extensions::says(symbol, "deprecated");
            out.push(c);
        }
        out
    }

    fn lambda_names(&self, text: &str, ctx: &CodeContext) -> Option<LambdaNames> {
        if self.lang != Lang::Kotlin || ctx.member_access {
            return None;
        }
        let place = lambda_names::place(text, ctx.prefix.start, ctx.prefix.end)?;
        let visible = |path: &str, name: &str| self.package_of(path).is_none_or(|p| crate::domain::imports::is_callable_visible(&format!("{p}.{name}"), ctx.package.as_deref(), &ctx.imports, &ctx.implicit_packages));
        let names = lambda_names::suggestions(self.index, text, &place, &visible)
            .into_iter()
            .map(|n| {
                let mut c = Candidate::new(n.text, CandidateKind::LambdaParameters, Scope::Local);
                c.tail = Some(" ->".to_owned());
                c.type_text = Some(n.ty);
                c.aliases = if n.names.len() > 1 { n.names } else { Vec::new() };
                c
            })
            .collect();
        Some(LambdaNames { names, only: place.only })
    }

    fn implicit_members(&self, text: &str, ctx: &CodeContext) -> ImplicitMembers {
        let at = ctx.prefix.start;
        if !self.jvm() || !implicit_receivers::expected(self.lang, text, at) {
            return ImplicitMembers { members: Vec::new(), known: true };
        }
        let symbols = symbols::extract_shared(self.lang, text);
        if self.lang == Lang::Java {
            return ImplicitMembers { members: self.inherited_members(text, ctx, &symbols), known: true };
        }
        let receivers = implicit_receivers::at(self.index, self.lang, text, at);
        let mut members = Vec::new();
        let mut extensions = std::collections::HashSet::new();
        for receiver in &receivers {
            // The classes above one being written are in its text.
            let supers: Vec<String> = symbols.iter().filter(|s| receiver.class && s.kind.is_type() && nested_types::path_of(s) == receiver.ty).flat_map(|s| s.supers.iter()).flat_map(|s| implicit_receivers::chain(self.index, s)).collect();
            let mut classes = implicit_receivers::chain(self.index, &receiver.ty);
            for class in supers {
                if !classes.contains(&class) {
                    classes.push(class);
                }
            }
            let mut value_types = extensions::value_types_of(self.index, &receiver.ty, &classes);
            value_types.iter_mut().for_each(|ty| *ty = presentation::short_type(ty));
            let own = classes.first().cloned().unwrap_or_default();
            // The class around it: the file's symbols are its own members.
            let receivers = if receiver.class { classes.iter().filter(|c| **c != own).cloned().collect() } else { classes.clone() };
            let inherited = (!receiver.class).then(|| self.classes_around(text, at));
            let of = CodeContext { receivers, value_types, member_access: true, type_access: false, inherited, ..ctx.clone() };
            let scoped = |mut c: Candidate| {
                c.scope = if !receiver.class && c.owner.as_deref() == own.rsplit('.').next() { Scope::Member } else { Scope::BaseMember };
                c
            };
            members.extend(self.members(&of).into_iter().map(scoped));
            if receiver.class {
                members.extend(self.copy_of(&own, None, Scope::Member));
                // What the classes above it have through their name.
                for class in &of.receivers {
                    members.extend(self.members(&CodeContext { receivers: vec![class.clone()], type_access: true, ..of.clone() }).into_iter().map(scoped));
                }
            }
            for mut c in self.extensions(text, &of) {
                if extensions.insert(c.source.clone()) {
                    c.scope = match c.scope {
                        Scope::Extension => Scope::ThisExtension,
                        Scope::BaseExtension => Scope::BaseThisExtension,
                        other => other,
                    };
                    members.push(c);
                }
            }
        }
        if let Some(first) = receivers.first() {
            members.extend(completion::kotlin_any_members(Some(&presentation::short_type(&first.ty))));
        }
        ImplicitMembers { members, known: implicit_receivers::known(self.index, self.lang, text, at) }
    }

    fn doc_place(&self, text: &str, offset: usize, explicit: bool) -> Option<DocPlace> {
        let user = ["USER", "USERNAME"].iter().find_map(|name| std::env::var(name).ok()).filter(|user| !user.is_empty());
        doc_completion::place(self.lang, text, offset, explicit, user.as_deref())
    }

    fn qualified_type(&self, c: &Candidate) -> Option<String> {
        if c.import.is_some() {
            return c.import.clone();
        }
        let (path, line) = c.source.as_ref()?;
        let symbol = self.index.file(path)?.symbols.iter().find(|s| s.kind.is_type() && s.line == *line && s.name == c.name)?;
        Some(match self.package_of(path) {
            Some(package) => format!("{package}.{}", nested_types::path_of(symbol)),
            None => nested_types::path_of(symbol),
        })
    }

    fn unseen_type(&self, name: &str, ctx: &CodeContext) -> Option<String> {
        let types = self.index.symbols_named(name).filter(|(_, entry, s)| s.kind.is_type() && s.container.is_none() && matches!(entry.lang, Lang::Java | Lang::Kotlin));
        let mut found: Vec<String> = types.filter_map(|(path, _, _)| Some(format!("{}.{name}", self.package_of(path)?))).collect();
        found.sort();
        found.dedup();
        let seen = |qualified: &String| crate::domain::imports::is_visible(qualified, ctx.package.as_deref(), &ctx.imports, &ctx.implicit_packages);
        if found.len() == 1 && !seen(&found[0]) { found.pop() } else { None }
    }

    fn is_exception(&self, name: &str) -> bool {
        nav::with_supers(self.index, name.to_owned()).iter().any(|ty| matches!(ty.as_str(), "Throwable" | "Exception" | "Error"))
    }

    fn overridables(&self, text: &str, word: std::ops::Range<usize>) -> Vec<Candidate> {
        if self.lang == Lang::Java {
            return crate::index::overrides::java_methods(self.index, self.path, text, word)
                .into_iter()
                .map(|m| {
                    let mut c = Candidate::new(m.signature, CandidateKind::Method, Scope::Member);
                    c.distance = m.order;
                    c.aliases = vec![m.name];
                    if text[m.overriding.from..].starts_with("@Override") {
                        c.aliases.push("Override".to_owned());
                    }
                    c.tail = Some(m.tail);
                    c.type_text = m.owner;
                    c.overriding = Some(Box::new(m.overriding));
                    c
                })
                .collect();
        }
        if self.lang != Lang::Kotlin {
            return Vec::new();
        }
        crate::index::overrides::overridables(self.index, self.path, text, word)
            .into_iter()
            .map(|(owner, m, overriding)| {
                let (keyword, kind) = match m.kind {
                    crate::domain::overrides::MemberKind::Fun => ("fun", CandidateKind::Method),
                    crate::domain::overrides::MemberKind::Val => ("val", CandidateKind::Property),
                    crate::domain::overrides::MemberKind::Var => ("var", CandidateKind::Property),
                };
                // As IntelliJ's lookup shows it: `override fun name(…): T {...}`.
                let ty = m.ty.as_ref().map(|t| format!(": {t}")).unwrap_or_default();
                let tail = match m.kind {
                    crate::domain::overrides::MemberKind::Fun => format!("({}){ty} {{...}}", m.params.join(", ")),
                    _ => ty,
                };
                let mut c = Candidate::new(format!("override {keyword} {}", m.name), kind, Scope::Member);
                // Abstract ones first (`PreferAbstractForOverrideWeigher`).
                c.distance = u8::from(!m.is_abstract);
                c.aliases = vec![m.name.clone(), "override".to_owned()];
                c.tail = Some(tail);
                c.type_text = Some(owner);
                c.overriding = Some(Box::new(overriding));
                c
            })
            .collect()
    }

    fn keywords(&self, text: &str, word: std::ops::Range<usize>) -> Vec<&'static str> {
        let typed = &text[word.clone()];
        // By its first letter, as typed: keywords are matched from the start.
        let wanted = |k: &str| typed.is_empty() || k.starts_with(typed.chars().next().unwrap_or_default()) && completion::match_score(typed, k).is_some();
        match self.lang {
            Lang::Kotlin => crate::index::kotlin_syntax::keywords(text, self.path.ends_with(".kts"), word.start, word.end, &wanted),
            Lang::Java => crate::index::java_syntax::keywords(text, word.start, &wanted),
            lang => keywords(lang).iter().copied().filter(|k| wanted(k)).collect(),
        }
    }

    fn describe(&self, candidates: &mut Vec<Candidate>) {
        read_ahead(self.index, candidates.iter().filter_map(|c| c.source.as_ref()).filter_map(|(path, _)| Some((path.as_str(), self.index.file(path)?))).collect());
        candidates.retain_mut(|c| {
            let Some((path, line)) = c.source.clone() else { return true };
            // Kotlin's name in backticks, which Java can't write.
            if self.lang == Lang::Java && !c.name.chars().all(nav::is_word_char) {
                return false;
            }
            // A JVM top-level declaration's location is its package.
            let package = c.location.clone().filter(|_| c.import.is_some() || c.receiver.is_some());
            let texts = self.index.file(&path).filter(|e| matches!(e.lang, Lang::Java | Lang::Kotlin)).map(|entry| self.completion_texts(&path, entry));
            let text = texts.as_ref().and_then(|t| t.get(&(line, c.name.clone())));
            if c.kind.is_type() {
                if c.owner.is_none() {
                    describe_type(c, package.as_deref());
                }
            } else if let Some(text) = text {
                let declared = |e: &'_ FileEntry| e.symbols.iter().find(|s| s.line == line && s.name == c.name).and_then(|s| s.container.clone());
                let container = c.owner.as_ref().and_then(|_| declared(self.index.file(&path)?));
                describe(c, &self.seen(&path, container.as_deref(), text), package.as_deref());
                if self.lang == Lang::Java {
                    as_java_shows(c);
                }
            }
            match text {
                Some(text) => !self.out_of_reach(&path, text),
                // One that a function declares in its body, where the parser
                // didn't tell the index so.
                // An enum's entries have no such text, and no body declares them.
                None => c.kind == CandidateKind::EnumMember || !matches!(c.scope, Scope::Project | Scope::Library) || texts.is_none_or(|t| t.is_empty()),
            }
        });
    }
}

/// Places a type nested in `container`, of `package`.
fn nest(c: &mut Candidate, container: &str, package: Option<&str>) {
    let within = |name: &str| package.map_or_else(|| name.to_owned(), |package| format!("{package}.{name}"));
    c.location = Some(within(container));
    c.outer = Some(within(container.split('.').next().unwrap_or(container)));
}

fn scope_of(path: &str) -> Scope {
    if ProjectIndex::is_external(path) { Scope::Library } else { Scope::Project }
}

/// A Kotlin declaration's `member` in a Java file's list.
fn light_candidate(ctx: &CodeContext, path: &str, class: &str, member: LightMember) -> Candidate {
    let LightMember { name, method, text } = member;
    let mut c = Candidate::new(name, if method { CandidateKind::Method } else { CandidateKind::Field }, scope_of(path));
    c.owner = Some(class.to_owned());
    describe(&mut c, &text, None);
    c.deprecated = text.deprecated;
    instantiate(&mut c, ctx, class, &text);
    c
}

/// Puts the type arguments of the value that `c`, a member of the class
/// `simple`, is a member of into its texts: `get(index: Int): Topic` of a
/// `List<Topic>`.
fn instantiate(c: &mut Candidate, ctx: &CodeContext, simple: &str, text: &presentation::CompletionText) {
    let params: Vec<String> = text.class_params.iter().filter(|p| !text.type_params.contains(p)).cloned().collect();
    if !params.is_empty()
        && let Some(actual) = ctx.value_types.iter().find(|t| kotlin_types::class_name(t).rsplit('.').next() == Some(simple))
    {
        let pattern = format!("{simple}<{}>", text.class_params.join(", "));
        kotlin_types::instantiate(&pattern, actual, &params, &mut [&mut c.tail, &mut c.trailing, &mut c.type_text]);
    }
}

/// What every enum has through its name for Java, a Kotlin one `getEntries()`
/// too.
fn java_enum_members(name: &str, owner: &str, scope: Scope, kotlin: bool) -> Vec<Candidate> {
    let method = |method: &str, params: &str, ty: String| Candidate { owner: Some(owner.to_owned()), tail: Some(params.to_owned()), type_text: Some(ty), ..Candidate::new(method, CandidateKind::Method, scope) };
    let mut out = vec![method("values", "()", format!("{name}[]")), method("valueOf", if kotlin { "(String value)" } else { "(String name)" }, name.to_owned())];
    if kotlin {
        out.push(method("getEntries", "()", format!("EnumEntries<{name}>")));
    }
    out
}

/// A Java method that may be a property's getter or setter in Kotlin.
struct Accessor {
    /// Which candidate it is.
    at: usize,
    /// What a setter takes; None for a getter.
    takes: Option<String>,
    returns: String,
}

impl Accessor {
    fn of(at: usize, text: &presentation::CompletionText) -> Option<Accessor> {
        let returns = text.ty.clone()?;
        let params = text.params.as_deref()?.trim_start_matches('(').trim_end_matches(')');
        if params.is_empty() {
            return (returns != "void").then_some(Accessor { at, takes: None, returns });
        }
        let one = !params.contains(',') || params.contains('<') && completion::parameter_types(text.params.as_deref()?).len() == 1;
        let (ty, _) = params.rsplit_once(' ').filter(|(ty, _)| one && !ty.ends_with("..."))?;
        Some(Accessor { at, takes: Some(ty.to_owned()), returns })
    }
}

/// Java's getters among a Kotlin value's `members` as the properties they
/// are there, ` (from getText()/setText())`; without the setters, but for
/// those that return something.
fn as_properties(members: &mut Vec<Candidate>, accessors: &[Accessor]) {
    let mut gone = vec![false; members.len()];
    let mut setters: HashMap<&str, Vec<&Accessor>> = HashMap::new();
    let names: Vec<String> = accessors.iter().map(|a| members[a.at].name.clone()).collect();
    for (accessor, name) in accessors.iter().zip(&names).filter(|(a, _)| a.takes.is_some()) {
        setters.entry(name).or_default().push(accessor);
    }
    let fields: std::collections::HashSet<String> = members.iter().filter(|c| !c.kind.is_callable()).map(|c| c.name.clone()).collect();
    for (accessor, name) in accessors.iter().zip(&names).filter(|(a, _)| a.takes.is_none()) {
        let Some(property) = java_in_kotlin::property(name) else { continue };
        let owner = members[accessor.at].owner.clone().unwrap_or_default();
        if fields.contains(&property) || java_in_kotlin::is_not_property(&owner, name) {
            continue;
        }
        let setter_name = java_in_kotlin::setter(name);
        let all: Vec<&&Accessor> = setters.get(setter_name.as_str()).into_iter().flatten().filter(|s| s.takes.as_ref() == Some(&accessor.returns)).collect();
        let deprecated = |a: &Accessor| members[a.at].deprecated;
        let struck = deprecated(accessor) && all.iter().all(|s| deprecated(s));
        for s in all.iter().filter(|s| s.returns == "void") {
            gone[s.at] = true;
        }
        let c = &mut members[accessor.at];
        c.aliases = vec![name.clone()];
        c.tail = Some(match all.is_empty() {
            true => format!(" (from {name}())"),
            false => format!(" (from {name}()/{setter_name}())"),
        });
        if !all.is_empty() {
            c.aliases.push(setter_name);
        }
        c.name = property;
        c.kind = CandidateKind::Property;
        c.flavor.read_only = Some(all.is_empty());
        c.deprecated = struck;
    }
    let mut gone = gone.into_iter();
    members.retain(|_| !gone.next().unwrap_or(false));
}

/// The containers (as symbols write them, `Outer.Inner`) whose members a
/// Kotlin / Java file sees unqualified at `line`: the types around it and
/// their companion objects (an unnamed one's members already name the
/// class).
fn visible_containers(symbols: &[symbols::Symbol], text: &str, line: u32) -> Vec<String> {
    let path = |s: &symbols::Symbol| s.container.as_ref().map_or_else(|| s.name.clone(), |c| format!("{c}.{}", s.name));
    let enclosing: Vec<String> = symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).map(path).collect();
    let lines: Vec<&str> = text.lines().collect();
    let companions = symbols.iter().filter(|s| {
        s.kind.is_type()
            && s.container.as_ref().is_some_and(|c| enclosing.contains(c))
            && lines.get(s.line as usize).is_some_and(|l| l.split_whitespace().collect::<Vec<_>>().windows(2).any(|w| w == ["companion", "object"]))
    });
    let companions: Vec<String> = companions.map(path).collect();
    enclosing.into_iter().chain(companions).collect()
}

/// A callable's or property's tail and type text, as IntelliJ's Kotlin
/// lookup writes them (`TailTextProvider`): the parameters; an extension's
/// ` for Receiver in Container`; a top-level declaration's ` (package)`.
/// The type text is empty when the declaration leaves it to inference.
fn describe(c: &mut Candidate, text: &presentation::CompletionText, package: Option<&str>) {
    let (mut params, mut trailing, mut ty) = (text.params.clone(), text.trailing.clone(), text.ty.clone());
    if let (Some(receiver), Some(actual)) = (&text.receiver, &c.receiver) {
        kotlin_types::instantiate(receiver, actual, &text.type_params, &mut [&mut params, &mut trailing, &mut ty]);
    }
    let params = params.unwrap_or_default();
    let mut tail = String::new();
    match (&text.receiver, &c.owner) {
        (Some(receiver), owner) => {
            tail.push_str(&format!(" for {receiver}"));
            let owner = owner.as_deref().map(|o| o.rsplit(['.', ':']).next().unwrap_or(o));
            if let Some(container) = owner.or(package) {
                tail.push_str(&format!(" in {container}"));
            }
        }
        (None, None) => {
            if let Some(package) = package {
                tail.push_str(&format!(" ({package})"));
            }
        }
        (None, Some(_)) => {}
    }
    c.trailing = trailing.map(|t| t + &tail);
    c.lambda_names = text.lambda_names.clone();
    c.tail = Some(params + &tail).filter(|t| !t.is_empty());
    c.type_text = Some(ty.unwrap_or_default());
}

/// The types of a Java member without what they are in, as IntelliJ shows
/// them: `Set<Entry<K, V>>` for a `Set<Map.Entry<K, V>>`.
fn as_java_shows(c: &mut Candidate) {
    // The tail has the package of a class or of what isn't a member.
    let params = (c.location.is_none() && !c.kind.is_type()).then_some([&mut c.tail, &mut c.trailing]);
    for text in params.into_iter().flatten().chain([&mut c.type_text]).flatten().filter(|t| t.contains('.')) {
        *text = nested_types::presentable(text);
    }
}

/// A top-level type's tail: ` (package)`.
fn describe_type(c: &mut Candidate, package: Option<&str>) {
    if let Some(package) = package {
        c.tail = Some(format!(" ({package})"));
        c.type_text = Some(String::new());
    }
}

/// A Kotlin declaration's `val` / `var`, `suspend`, abstract, extension,
/// as the index recorded them.
fn flavor(s: &symbols::Symbol) -> Flavor {
    let words: Vec<&str> = s.detail.as_deref().unwrap_or_default().split(' ').collect();
    let read_only = if words.contains(&"val") { Some(true) } else if words.contains(&"var") { Some(false) } else { None };
    let callable = s.kind.is_callable();
    Flavor { read_only, suspend: callable && words.contains(&"suspend"), is_abstract: (callable || s.kind.is_type()) && words.contains(&"abstract"), extension: words.contains(&"extension") }
}

fn kind_of(kind: SymbolKind) -> CandidateKind {
    match kind {
        SymbolKind::Class | SymbolKind::Struct => CandidateKind::Class,
        SymbolKind::Interface | SymbolKind::Protocol | SymbolKind::Trait => CandidateKind::Interface,
        SymbolKind::Enum => CandidateKind::Enum,
        SymbolKind::EnumMember => CandidateKind::EnumMember,
        SymbolKind::TypeAlias => CandidateKind::TypeAlias,
        SymbolKind::Function | SymbolKind::Extension => CandidateKind::Function,
        SymbolKind::Method => CandidateKind::Method,
        SymbolKind::Constructor => CandidateKind::Constructor,
        SymbolKind::Field | SymbolKind::Variable => CandidateKind::Field,
        SymbolKind::Property => CandidateKind::Property,
        SymbolKind::Constant => CandidateKind::Constant,
        SymbolKind::Module | SymbolKind::Namespace => CandidateKind::Module,
        SymbolKind::Macro => CandidateKind::Macro,
    }
}

/// The start of a file: enough for its package line.
fn read_head(path: &std::path::Path) -> String {
    use std::io::Read as _;
    let mut buf = vec![0u8; 4096];
    let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn package_line(text: &str) -> Option<String> {
    text.lines().map(str::trim).find_map(|l| l.strip_prefix("package ")).map(|p| p.split(';').next().unwrap_or(p).trim().trim_matches('`').to_owned()).filter(|p| !p.is_empty())
}

fn import_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix("import "))
        .map(|i| i.trim_start_matches("static ").trim_end_matches(';').split(" as ").next().unwrap_or("").trim().to_owned())
        .collect()
}

/// A declaring file's name for the popup's right column, outside the JVM.
fn short_location(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

fn keywords(lang: Lang) -> &'static [&'static str] {
    match lang {
        // Those of the JVM languages depend on the place.
        Lang::Kotlin | Lang::Java => &[],
        Lang::Rust => &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl",
            "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
            "true", "type", "unsafe", "use", "where", "while",
        ],
        Lang::C | Lang::Cpp | Lang::ObjC => &[
            "auto", "bool", "break", "case", "char", "class", "const", "constexpr", "continue", "default", "delete", "do", "double", "else",
            "enum", "explicit", "extern", "false", "float", "for", "if", "inline", "int", "long", "namespace", "new", "nullptr", "private",
            "protected", "public", "return", "short", "signed", "sizeof", "static", "struct", "switch", "template", "this", "true", "typedef",
            "typename", "union", "unsigned", "using", "virtual", "void", "volatile", "while",
        ],
        Lang::Go => &[
            "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go", "goto", "if",
            "import", "interface", "map", "package", "range", "return", "select", "struct", "switch", "type", "var", "nil", "true", "false",
        ],
        Lang::Swift => &[
            "as", "break", "case", "catch", "class", "continue", "default", "defer", "do", "else", "enum", "extension", "false", "for",
            "func", "guard", "if", "import", "in", "init", "inout", "internal", "is", "let", "nil", "private", "protocol", "public", "return",
            "self", "Self", "static", "struct", "super", "switch", "throw", "throws", "true", "try", "var", "where", "while",
        ],
        Lang::Dart => &[
            "abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum",
            "extends", "extension", "false", "final", "finally", "for", "if", "implements", "import", "in", "is", "late", "mixin", "new",
            "null", "required", "return", "super", "switch", "this", "throw", "true", "try", "var", "void", "while", "with",
        ],
        Lang::Python => &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "False", "finally",
            "for", "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True",
            "try", "while", "with", "yield",
        ],
        Lang::JavaScript | Lang::TypeScript | Lang::Tsx => &[
            "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else", "enum", "export",
            "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "interface", "let", "new", "null", "return",
            "super", "switch", "this", "throw", "true", "try", "type", "typeof", "undefined", "var", "void", "while", "yield",
        ],
        Lang::V => &[
            "as", "break", "const", "continue", "defer", "else", "enum", "false", "fn", "for", "go", "if", "import", "in", "interface", "is",
            "match", "module", "mut", "none", "or", "pub", "return", "struct", "true", "type", "unsafe",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usecase::{complete_code, complete_doc};

    /// The files as a project's; one under `/`, a library's (an absolute
    /// path, in the same directory).
    fn project(files: &[(&str, &str)]) -> (tempfile_dir::Dir, ProjectIndex) {
        let dir = tempfile_dir::Dir::new();
        let mut index = ProjectIndex::default();
        index.root = dir.path.clone();
        for (path, text) in files {
            let full = dir.path.join(path.trim_start_matches('/'));
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(&full, text).unwrap();
            let lang = Lang::from_path(path).unwrap();
            let path = if path.starts_with('/') { full.to_string_lossy().into_owned() } else { path.to_string() };
            index.insert_for_test(&path, FileEntry { lang, mtime: 0, size: 0, symbols: symbols::extract(lang, text), bridges: Vec::new(), anonymous: Vec::new() });
        }
        (dir, index)
    }

    #[test]
    fn a_java_value_reaches_instance_members_and_a_type_name_its_static_ones() {
        let base = "package a;\n\npublic class Base {\n    public static int count() { return 0; }\n    public void reset() {}\n}\n";
        let repo = "package a;\n\npublic class Repo extends Base {\n    public static final int MAX = 1;\n    private int id;\n    public static Repo create() { return new Repo(); }\n    public int load() { return id; }\n    static class Nested {}\n}\n";
        let keys = "package a;\n\npublic interface Keys {\n    String NAME = \"n\";\n    void open();\n}\n";
        let (_dir, index) = project(&[("a/Base.java", base), ("a/Repo.java", repo), ("a/Keys.java", keys)]);
        let model = IndexCodeModel::new(&index, Lang::Java, "a/Main.java");
        let names = |expr: &str| {
            let head = format!("package a;\nclass Main {{\n    void f(Repo repo, Keys keys) {{\n        {expr}");
            let text = format!("{head}\n    }}\n}}\n");
            let out = complete_code::complete(&model, &text, head.len(), false, Some(ImportStyle::Java));
            let mut names: Vec<String> = out.items.into_iter().map(|c| c.candidate.name).collect();
            names.sort();
            names
        };
        // `id` is private to Repo.
        assert_eq!(names("repo."), ["load", "reset"]);
        assert_eq!(names("Repo."), ["MAX", "Nested", "count", "create"]);
        assert_eq!(names("Keys."), ["NAME"]);
        assert_eq!(names("keys."), ["open"]);
    }

    #[test]
    fn a_kotlin_value_reaches_instance_members_and_a_type_name_its_companion() {
        let repo = "package a\n\nclass Repo(val id: Int, private val dao: Int) {\n    private val cache = 0\n    private fun reload() {}\n    companion object {\n        const val MAX = 1\n        fun create() = Repo(MAX)\n    }\n    class Nested\n    fun load(): Int = id\n}\n\nclass Named {\n    companion object Factory {\n        fun make() = Named()\n    }\n    val size = 0\n}\n\nobject Util {\n    fun help() {}\n}\n";
        let (_dir, index) = project(&[("a/Repo.kt", repo)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "a/Main.kt");
        let names = |text: &str| {
            let out = complete_code::complete(&model, text, text.len(), false, Some(ImportStyle::Kotlin));
            // What every value has aside.
            let mut names: Vec<String> = out.items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(|c| c.candidate.name).collect();
            names.sort();
            names
        };
        // Its private members are out of reach here.
        assert_eq!(names("package a\nfun f() = Repo(1)."), ["id", "load"]);
        assert_eq!(names("package a\nfun f() = Repo."), ["MAX", "Nested", "create"]);
        assert_eq!(names("package a\nfun f() = Named."), ["Factory", "make"]);
        assert_eq!(names("package a\nfun f() = Named()."), ["size"]);
        assert_eq!(names("package a\nfun f() = Util."), ["help"]);
        // In Repo's own file too, but in Repo.
        let own = IndexCodeModel::new(&index, Lang::Kotlin, "a/Repo.kt");
        let names = |text: &str| {
            let at = text.find('|').unwrap();
            let out = complete_code::complete(&own, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Kotlin));
            let mut names: Vec<String> = out.items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(|c| c.candidate.name).collect();
            names.sort();
            names
        };
        assert_eq!(names(&format!("{repo}fun g(r: Repo) = r.|")), ["id", "load"]);
        assert_eq!(names(&repo.replace("fun load(): Int = id\n", "fun load(r: Repo): Int = r.|\n")), ["cache", "dao", "id", "load", "reload"]);
        assert_eq!(names(&repo.replace("class Nested\n", "class Nested { fun n(r: Repo) = r.| }\n")), ["cache", "dao", "id", "load", "reload"]);
    }

    #[test]
    fn an_object_and_an_enum_entry_reach_inherited_members() {
        let screen = "package a\n\nsealed class Screen(val route: String) {\n    object Home : Screen(\"home\")\n    object Player : Screen(\"p\") {\n        fun createRoute(u: String) = u\n    }\n}\n\nenum class Size(val maxWidth: Int) {\n    Small(1),\n    Medium(2);\n\n    companion object {\n        fun pick(): Int = 0\n    }\n}\n";
        let (_dir, index) = project(&[("a/Screen.kt", screen)]);
        let listed = |path: &str, text: &str, at: usize| {
            let model = IndexCodeModel::new(&index, Lang::Kotlin, path);
            let out = complete_code::complete(&model, text, at, false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| c.candidate.name).collect::<Vec<_>>()
        };
        let has = |typed: &str, member: &str| {
            let text = format!("package b\n\nimport a.Screen\nimport a.Size.Medium\n\nval x = {typed}");
            listed("b/Use.kt", &text, text.len()).iter().any(|n| n == member)
        };
        assert!(has("Screen.Home.", "route"));
        assert!(has("Screen.Player.", "createRoute") && has("Screen.Player.", "route"));
        // A class's name reaches no instance members.
        assert!(!has("Screen.", "route"));
        assert!(has("Medium.", "maxWidth"));
        let inside = screen.replace("fun pick(): Int = 0", "fun pick(): Int = Small.");
        let at = inside.find("Small.\n").unwrap() + 6;
        assert!(listed("a/Screen.kt", &inside, at).iter().any(|n| n == "maxWidth"));
    }

    #[test]
    fn a_member_imported_by_name_completes_by_it() {
        let uses = "package b\n\nimport a.Theme.ANDROID\nimport a.Detector.Companion.METHOD_NAMES\n";
        let theme = "package a\n\nenum class Theme { ANDROID, DEFAULT }\n\nclass Detector {\n    companion object {\n        val METHOD_NAMES = 1\n    }\n}\n";
        let (_dir, index) = project(&[("a/Theme.kt", theme), ("b/Use.kt", uses)]);
        let listed = |typed: &str| {
            let text = format!("{uses}\nfun f() {{\n    val x = {typed}");
            let out = complete_code::complete(&IndexCodeModel::new(&index, Lang::Kotlin, "b/Use.kt"), &text, text.len(), false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| (c.candidate.name, c.import.is_some())).collect::<Vec<_>>()
        };
        assert_eq!(listed("AN"), [("ANDROID".to_owned(), false)]);
        assert_eq!(listed("METH"), [("METHOD_NAMES".to_owned(), false)]);
        // Not imported: it needs its enum's name.
        assert_eq!(listed("DEF"), []);
    }

    /// What `|` in the only file of a project lists of the names that start with `v`.
    fn in_own_file(lang: Lang, path: &str, text: &str) -> Vec<String> {
        let at = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let (_dir, index) = project(&[(path, &text)]);
        let out = complete_code::complete(&IndexCodeModel::new(&index, lang, path), &text, at, false, IndexCodeModel::import_style(lang));
        let mut names: Vec<String> = out.items.into_iter().map(|c| c.candidate).filter(|c| c.scope != Scope::Keyword && c.name.starts_with('v')).map(|c| c.name).collect();
        names.sort();
        names.dedup();
        names
    }

    /// IntelliJ's completion/testData/basic/common/visibility.
    #[test]
    fn a_class_of_the_file_keeps_its_private_members() {
        let of = |rest: &str| {
            let base = "package a\n\nopen class Base(private val vParam: Int) {\n    val vPublic = 1\n    protected val vProtected = 1\n    private val vPrivate = 1\n\n    companion object {\n        val vShared = 1\n        protected val vShielded = 1\n        private val vSecret = 1\n    }\n\n    class Nested {\n        private val vNested = 1\n    }\n";
            in_own_file(Lang::Kotlin, "a/InFile.kt", &format!("{base}{rest}"))
        };
        let instance = ["vParam", "vPrivate", "vProtected", "vPublic"];
        assert_eq!(of("}\n\nfun f(b: Base) {\n    b.|\n}\n"), ["vPublic"]);
        assert_eq!(of("}\n\nfun Base.f() {\n    v|\n}\n"), ["vPublic"]);
        assert_eq!(of("}\n\nclass Other {\n    fun f(b: Base) {\n        b.|\n    }\n}\n"), ["vPublic"]);
        assert_eq!(of("}\n\nclass Sub : Base(1) {\n    fun f() {\n        this.|\n    }\n}\n"), ["vProtected", "vPublic"]);
        assert_eq!(of("\n    fun f(b: Base) {\n        b.|\n    }\n}\n"), instance);
        assert_eq!(of("\n    fun f(b: Base) {\n        class Local {\n            fun g() {\n                b.|\n            }\n        }\n    }\n}\n"), instance);
        // A nested class's own are not the outer one's.
        assert!(of("\n    fun f(n: Nested) {\n        n.|\n    }\n}\n").is_empty());
        // The companion object's are the class's.
        assert_eq!(of("}\n\nfun f() {\n    Base.|\n}\n"), ["vShared"]);
        assert_eq!(of("}\n\nclass Sub : Base(1) {\n    fun f() {\n        Base.|\n    }\n}\n"), ["vShared", "vShielded"]);
        assert_eq!(of("\n    fun f() {\n        Base.|\n    }\n}\n"), ["vSecret", "vShared", "vShielded"]);
    }

    #[test]
    fn a_java_files_private_members_are_its_top_level_classes() {
        let of = |rest: &str| {
            let base = "package a;\n\nclass Base {\n    public int vPublic;\n    protected int vProtected;\n    private int vPrivate;\n    private static int vStatic;\n\n    static class Nested {\n        private int vNested;\n    }\n";
            in_own_file(Lang::Java, "a/InFile.java", &format!("{base}{rest}"))
        };
        assert_eq!(of("}\n\nclass Other {\n    void f(Base b) {\n        b.|\n    }\n}\n"), ["vProtected", "vPublic"]);
        assert!(of("}\n\nclass Other {\n    void f() {\n        Base.|\n    }\n}\n").is_empty());
        assert_eq!(of("\n    void f(Base b) {\n        b.|\n    }\n}\n"), ["vPrivate", "vProtected", "vPublic"]);
        assert_eq!(of("\n    void f(Nested n) {\n        n.|\n    }\n}\n"), ["vNested"]);
    }

    #[test]
    fn members_carry_their_kotlin_flavor() {
        let repo = "interface Repo {\n    val items: List<Int>\n    var count: Int\n    suspend fun sync(): Boolean\n    fun all(): List<Int>\n    fun Int.twice(): Int\n}\n";
        let (_dir, index) = project(&[("Repo.kt", repo)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let got: Vec<(String, Flavor)> = model.members(&CodeContext { receivers: vec!["Repo".to_owned()], ..Default::default() }).into_iter().map(|c| (c.name, c.flavor)).collect();
        let f = |read_only, suspend, is_abstract, extension| Flavor { read_only, suspend, is_abstract, extension };
        assert_eq!(
            got,
            [
                ("items".to_owned(), f(Some(true), false, false, false)),
                ("count".to_owned(), f(Some(false), false, false, false)),
                ("sync".to_owned(), f(None, true, true, false)),
                ("all".to_owned(), f(None, false, true, false)),
                // `twice` is an Int's.
            ]
        );
    }

    #[test]
    fn members_out_of_reach_are_left_out() {
        let lib = "package lib\n\nclass Box {\n    val open = 1\n    internal val inside = 2\n    @Deprecated(\"\", level = DeprecationLevel.HIDDEN)\n    fun gone() {}\n    @Deprecated(\"private since 2\")\n    fun old() {}\n}\n";
        let (_dir, index) = project(&[("/lib/Box.kt", lib), ("Mine.kt", "class Mine {\n    internal val inside = 2\n    private val own = 3\n}\n")]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let of = |ty: &str| -> Vec<(String, bool)> { model.members(&CodeContext { receivers: vec![ty.to_owned()], ..Default::default() }).into_iter().map(|c| (c.name, c.deprecated)).collect() };
        assert_eq!(of("Box"), [("open".to_owned(), false), ("old".to_owned(), true)]);
        assert_eq!(of("Mine"), [("inside".to_owned(), false)]);
    }

    #[test]
    fn members_carry_their_parameters_and_type() {
        let vm = "class Vm {\n    val feed: Flow<Feed> = flow\n    val inferred = 1\n    fun update(topicId: String, isChecked: Boolean) {}\n}\n";
        let (_dir, index) = project(&[("Vm.kt", vm)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let got: Vec<(String, Option<String>, Option<String>)> = model.members(&CodeContext { receivers: vec!["Vm".to_owned()], ..Default::default() }).into_iter().map(|c| (c.name, c.tail, c.type_text)).collect();
        assert_eq!(
            got,
            [
                ("feed".to_owned(), None, Some("Flow<Feed>".to_owned())),
                // Left to inference: as its initializer shows it.
                ("inferred".to_owned(), None, Some("Int".to_owned())),
                ("update".to_owned(), Some("(topicId: String, isChecked: Boolean)".to_owned()), Some("Unit".to_owned())),
            ]
        );
    }

    mod tempfile_dir {
        pub struct Dir {
            pub path: std::path::PathBuf,
        }
        impl Dir {
            pub fn new() -> Self {
                static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!("junction-complete-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
                std::fs::create_dir_all(&path).unwrap();
                Self { path }
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }
    }

    fn names(out: &complete_code::Completions) -> Vec<&str> {
        out.items.iter().map(|c| c.candidate.name.as_str()).collect()
    }

    #[test]
    fn kotlin_class_with_auto_import() {
        let (_dir, index) = project(&[("ui/src/main/java/com/app/ui/Badge.kt", "package com.app.ui\n\nclass BadgeView {\n    fun show() {}\n    val count = 0\n}\n")]);
        let text = "package com.app\n\nfun main() {\n    val total = 1\n    Bad\n}\n";
        let at = text.find("Bad\n").unwrap() + 3;
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "app/Main.kt");
        let out = complete_code::complete(&model, text, at, false, Some(ImportStyle::Kotlin));
        assert_eq!(names(&out), ["BadgeView"]);
        assert_eq!(out.items[0].candidate.location.as_deref(), Some("com.app.ui"));
        assert_eq!(out.items[0].import.as_ref().unwrap().1, "\nimport com.app.ui.BadgeView\n");
        // Locals and keywords for a short prefix.
        let text2 = "fun main() {\n    val total = 1\n    t\n}\n";
        let at2 = text2.find("t\n}").unwrap() + 1;
        let out2 = complete_code::complete(&model, text2, at2, false, Some(ImportStyle::Kotlin));
        let n = names(&out2);
        assert_eq!(n[0], "total", "{n:?}");
        assert!(n.contains(&"true") && n.contains(&"try"), "{n:?}");
    }

    #[test]
    fn members_of_a_declared_receiver() {
        let (_dir, index) = project(&[("Badge.kt", "package com.app\n\nclass BadgeView {\n    fun show() {}\n    val count = 0\n}\n")]);
        let text = "fun main() {\n    val badge: BadgeView = make()\n    badge.\n}\n";
        let at = text.find("badge.\n").unwrap() + 6;
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let out = complete_code::complete(&model, text, at, false, Some(ImportStyle::Kotlin));
        assert_eq!(names(&out)[..2], ["count", "show"]);
        assert!(out.items.iter().all(|c| c.import.is_none()));
    }

    #[test]
    fn members_after_a_class_literal_an_alias_and_a_shared_name() {
        let (_dir, index) = project(&[
            ("ui/Modifier.kt", "package ui\n\ninterface Modifier {\n    /**\n     * The companion object `Modifier` is the empty one.\n     */\n    fun then(other: Modifier): Modifier\n    companion object : Modifier {\n        override fun then(other: Modifier) = other\n    }\n}\n\nfun Modifier.testTag(tag: String) = this\n"),
            ("reflect/Modifier.java", "package java.lang.reflect;\n\npublic class Modifier {\n    public static boolean isPublic(int mod) { return true; }\n}\n"),
            ("kotlin/KClass.kt", "package kotlin.reflect\n\ninterface KClass<T> {\n    val simpleName: String?\n}\n\nval <T> KClass<T>.java: Class<T> get() = TODO()\n"),
            ("a/Bar.kt", "package a\n\nobject Bar {\n    val xyz = 1\n}\n\nclass Repo {\n    val items = 0\n    companion object {\n        fun create() = Repo()\n    }\n}\n"),
        ]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let complete = |text: &str| {
            let at = text.find('|').unwrap();
            let out = complete_code::complete(&model, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| c.candidate.name).collect::<Vec<_>>()
        };
        let has = |names: &[String], name: &str| names.iter().any(|n| n == name);
        for text in ["class Foo\nfun f() {\n    Foo::class.|\n}\n", "class Foo\nfun f() {\n    val k = Foo::class\n    k.|\n}\n", "fun f(foo: a.Repo) {\n    foo::class.|\n}\n"] {
            let got = complete(text);
            assert!(has(&got, "java") && has(&got, "simpleName"), "{text}: {got:?}");
        }
        let got = complete("import a.Bar as Baz\n\nfun f() {\n    Baz.|\n}\n");
        assert!(has(&got, "xyz"), "{got:?}");
        // The alias of a class is its name: the companion's members, and a
        // value's.
        let got = complete("import a.Repo as Store\n\nfun f() {\n    Store.|\n}\n");
        assert!(has(&got, "create") && !has(&got, "items"), "{got:?}");
        let got = complete("import a.Repo as Store\n\nfun f(store: Store) {\n    store.|\n}\n");
        assert!(has(&got, "items"), "{got:?}");
        let got = complete("import ui.Modifier\n\nfun f() {\n    Modifier.|\n}\n");
        assert!(has(&got, "testTag") && has(&got, "then") && !has(&got, "isPublic"), "{got:?}");
        let got = complete("import java.lang.reflect.Modifier\n\nfun f() {\n    Modifier.|\n}\n");
        assert!(has(&got, "isPublic") && !has(&got, "then"), "{got:?}");
    }

    #[test]
    fn an_enum_value_has_name_and_ordinal_not_the_entries() {
        let (_dir, index) = project(&[("Brand.kt", "/*\n * License\n */\npackage com.app\n\nenum class ThemeBrand {\n    DEFAULT,\n    ANDROID,\n}\n")]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let complete = |text: &str| {
            let at = text.find(".\n").unwrap() + 1;
            let out = complete_code::complete(&model, text, at, false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| (c.candidate.name, c.candidate.type_text.unwrap_or_default())).collect::<Vec<_>>()
        };
        // Through a value: kotlin.Enum's members, then any value's.
        let got = complete("package com.app\n\nfun f(brand: ThemeBrand) {\n    brand.\n}\n");
        let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names[..7], ["compareTo", "equals", "hashCode", "name", "ordinal", "toString", "also"], "{names:?}");
        assert!(!names.contains(&"ANDROID"), "{names:?}");
        assert!(got.contains(&("ordinal".to_owned(), "Int".to_owned())));
        // Through its name: the entries, then `entries` / `valueOf` / `values`.
        let got = complete("package com.app\n\nfun f() {\n    ThemeBrand.\n}\n");
        let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["ANDROID", "DEFAULT", "entries", "valueOf", "values"]);
        assert!(got.contains(&("entries".to_owned(), "EnumEntries<ThemeBrand>".to_owned())));
    }

    /// What `X` in `text` completes to: name, tail, type, import added.
    fn completed(files: &[(&str, &str)], text: &str) -> Vec<String> {
        let (_dir, index) = project(files);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let at = text.find('X').unwrap();
        let text = text.replacen('X', "", 1);
        let out = complete_code::complete(&model, &text, at, false, Some(ImportStyle::Kotlin));
        let line = |c: complete_code::Completion| {
            let import = c.import.map_or(String::new(), |(_, line)| format!(" +{}", line.trim()));
            format!("{}{}: {}{import}", c.candidate.name, c.candidate.tail.unwrap_or_default(), c.candidate.type_text.unwrap_or_default())
        };
        out.items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(line).collect()
    }

    /// What `X` in the string of `f` lists, `explicit`ly or not: each name,
    /// in the braces it gets.
    fn in_template(string: &str, explicit: bool) -> Vec<String> {
        in_template_of("f", string, explicit)
    }

    fn in_template_of(function: &str, string: &str, explicit: bool) -> Vec<String> {
        let files = [("Templates.kt", "package t\n\nclass TemplateUser(val title: TemplateTitle, val age: Int) {\n    fun zebraIn() {}\n}\nclass TemplateTitle(val short: String)\nfun TemplateUser.zebraOut() = 1\nfun zebraTop() = 1\nobject ZebraCrossing\n")];
        let (_dir, index) = project(&files);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let text = format!("package t\n\nfun {function}(user: TemplateUser, zebraArg: Int, other: Unknown) {{\n    println({string})\n}}\n");
        let at = text.find('X').unwrap();
        let out = complete_code::complete(&model, &text.replacen('X', "", 1), at, explicit, Some(ImportStyle::Kotlin));
        assert!(out.items.is_empty() || out.replace.end == at && out.template.is_some(), "{string}: {:?}", out.replace);
        out.items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(|c| if c.braces { format!("{{{}}}", c.candidate.name) } else { c.candidate.name }).collect()
    }

    #[test]
    fn a_string_templates_name() {
        assert_eq!(in_template("\"a $zebX\"", false), ["zebraArg", "{zebraTop}"]);
        assert_eq!(in_template("\"a $ZebX\"", false), ["ZebraCrossing"]);
        // The braces keep the text after it apart.
        assert_eq!(in_template("\"a $zebXbla\"", false), ["{zebraArg}", "{zebraTop}"]);
        assert_eq!(in_template("\"\"\"$zebraAX\"\"\"", false), ["zebraArg"]);
        // Only asked for before anything is typed.
        assert!(in_template("\"$X\"", false).is_empty());
        let all = in_template("\"$X\"", true);
        assert!(["user", "zebraArg", "{f}"].iter().all(|n| all.iter().any(|a| a == n)), "{all:?}");
        // The keywords of an expression alone.
        assert!(in_template("\"$thX\"", false).starts_with(&["{throw}".to_owned()]));
        assert!(in_template_of("TemplateUser.f", "\"$thX\"", false).starts_with(&["this".to_owned(), "{throw}".to_owned()]));
        assert!(in_template("\"$prX\"", false).iter().all(|n| n != "{private}"));
        for text in ["\"a zebX\"", "\"\\$zebX\"", "\"$zebraArg zebX\"", "'$zebX"] {
            assert!(in_template(text, true).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_string_templates_members() {
        assert_eq!(in_template("\"$user.X\"", false), ["{age}", "{title}", "{zebraIn}", "{zebraOut}"]);
        assert_eq!(in_template("\"$user.zebXbla\"", false), ["{zebraIn}", "{zebraOut}"]);
        assert_eq!(in_template("\"$user.title.shX\"", false), ["{short}"]);
        // Text after a value: `"$count. A"`, `"$other.txt"`.
        for text in ["\"$user. zebX\"", "\"$user.1X\"", "\"$other.zebX\"", "\"${user}.zebX\"", "\"\\$user.zebX\"", "\"\"\"$user\n.zebX\"\"\"", "\"\" // $user.zebX"] {
            assert!(in_template(text, false).is_empty(), "{text}");
        }
    }

    /// What `X` in `code` of a class lists, without what every value has.
    fn referable(lang: Lang, code: &str) -> Vec<String> {
        let files = [
            ("w/RefShape.kt", "package w\n\nabstract class RefShape {\n    fun member() {}\n    fun map(block: (Int) -> Unit) {}\n    val size: Int = 1\n    class Nested\n    companion object { fun make() {} }\n}\nfun RefShape.ext() {}\nfun Int.wrong() {}\nfun refTop(p: Int) {}\nenum class RefKind { AA }\nclass RefConcrete(val x: Int)\n"),
            ("w/RefJava.java", "package w;\n\npublic class RefJava {\n    public static void st() {}\n    public void inst() {}\n    public int field;\n}\n"),
        ];
        let (_dir, index) = project(&files);
        let (path, style, text) = match lang {
            Lang::Java => ("a/Main.java", ImportStyle::Java, format!("package a;\n\nimport w.*;\n\nclass Main {{\n    void refOwn() {{}}\n    void f(RefJava j) {{ Object o = {code}; }}\n}}\n")),
            _ => ("a/Main.kt", ImportStyle::Kotlin, format!("package a\n\nimport w.*\n\nclass Main {{\n    fun refOwn() {{}}\n    val refValue = 1\n    fun f(s: RefShape, refParam: Int) {{ val r = {code} }}\n}}\n")),
        };
        let at = text.find('X').unwrap();
        let model = IndexCodeModel::new(&index, lang, path);
        let out = complete_code::complete(&model, &text.replacen('X', "", 1), at, false, Some(style));
        assert!(out.items.is_empty() || out.reference);
        assert!(out.items.iter().all(|c| !c.candidate.lambda));
        out.items.into_iter().map(|c| c.candidate).filter(|c| !of_any(&c.name)).map(|c| if c.kind == CandidateKind::Keyword { c.name + c.tail.as_deref().unwrap_or_default() } else { c.name }).collect()
    }

    #[test]
    fn a_kotlin_callable_reference() {
        let of = |code: &str| referable(Lang::Kotlin, code);
        // Through the type its companion's too, not the enum's constants.
        assert_eq!(of("RefShape::X"), ["class", "class.java", "make", "map", "member", "Nested", "size", "ext"]);
        assert_eq!(of("s::X"), ["class", "class.java", "map", "member", "size", "ext"]);
        assert_eq!(of("listOf(s).map(RefShape::meX)"), ["member"]);
        assert_eq!(of("RefShape::claX"), ["class", "class.java"]);
        assert!(!of("RefKind::X").contains(&"AA".to_owned()));
        // Not a parameter, an abstract class or a keyword.
        assert_eq!(of("::refX"), ["refOwn", "refValue", "refTop"]);
        assert_eq!(of("::RefX"), ["RefJava", "RefConcrete"]);
        assert!(["refOwn", "refValue", "Main"].iter().all(|n| of("::X").iter().any(|c| c == n)));
        assert_eq!(of("Unresolved::X"), ["class", "class.java"]);
    }

    #[test]
    fn a_java_method_reference() {
        let of = |code: &str| referable(Lang::Java, code);
        assert_eq!(of("RefJava::X"), ["inst", "st", "new"]);
        assert_eq!(of("RefJava::nX"), ["new"]);
        assert_eq!(of("RefJava[]::X"), ["new"]);
        assert_eq!(of("list.toArray(RefJava[]::nX)"), ["new"]);
        assert_eq!(of("j::X"), ["inst"]);
        assert!(of("::refX").is_empty());
    }

    #[test]
    fn names_in_backticks() {
        let files = [("Ticks.kt", "package p\n\nclass TicksTest {\n    fun `loads a user`(n: Int) {}\n}\nfun `zebra of`(n: Int) {}\n")];
        assert_eq!(completed(&files, "package p\n\nfun f(t: TicksTest) {\n    t.loX\n}\n"), ["loads a user(n: Int): Unit"]);
        assert_eq!(completed(&files, "package p\n\nfun f() {\n    zebX\n}\n"), ["zebra of(n: Int) (p): Unit"]);
    }

    #[test]
    fn what_a_function_declares_inside_is_its_own() {
        let inside = "    val o = object : Runnable {\n        override fun zebraRun() {}\n    }\n";
        let other = format!("package p\n\nfun zebraOut(n: Int) {{\n{inside}}}\nclass Z {{\n    companion object Zebra\n}}\n");
        let own = |at: &str| format!("package p\n\nfun zebraNear(s: String): Int {{\n{inside}    return 1\n}}\n\nfun g() {{\n    {at}\n}}\n");
        let files = [("ZebraInside.kt", other.as_str())];
        // The parameters of the functions that are seen, but not the ones
        // of an object that a function makes, in this file or another.
        let names = completed(&files, &own("zebraX"));
        assert_eq!(names, ["zebraNear(s: String) (p): Int", "zebraOut(n: Int) (p): Unit"]);
        // In the object itself.
        let text = own("").replace("zebraRun() {}", "zebraRun() { zebraRX }");
        assert!(completed(&files, &text)[0].starts_with("zebraRun()"));
    }

    /// Whether every value has it.
    fn of_any(name: &str) -> bool {
        completion::kotlin_any_members(None).iter().any(|c| c.name == name)
    }

    /// What Java lists at `|` in the class `Main`'s `body`, without keywords.
    fn in_java(files: &[(&str, &str)], body: &str) -> Vec<String> {
        let (_dir, index) = project(files);
        let text = format!("package a;\n\nimport k.Topic;\n\npublic class Main extends Base {{\n{body}\n}}\n");
        let at = text.find('|').unwrap();
        let model = IndexCodeModel::new(&index, Lang::Java, "a/Main.java");
        let out = complete_code::complete(&model, &text.replacen('|', "", 1), at, true, Some(ImportStyle::Java));
        let shown = out.items.into_iter().map(|c| c.candidate).filter(|c| c.scope != Scope::Keyword);
        shown.map(|c| format!("{}{}: {}", c.name, c.tail.unwrap_or_default(), c.type_text.unwrap_or_default())).collect()
    }

    /// The types listed at `|` in the file at `path`, each with its package
    /// or class, what is written before its name and the import it brings.
    fn types(lang: Lang, path: &str, text: &str) -> Vec<String> {
        let class = |package: &str, name: &str| format!("package {package};\n\npublic class {name} {{}}\n");
        let kotlins = "package kotlin.collections\n\npublic interface List<out E>\npublic interface ListIterator<out T>\npublic interface Map<K, out V> {\n    public interface Entry<out K, out V>\n}\npublic typealias ArrayList<E> = java.util.ArrayList<E>\npublic fun <T> listOf(): List<T> = TODO()\npublic fun List(size: Int): List<Int> = TODO()\n";
        let files = [
            ("/l/java/util/List.java", &class("java.util", "List") as &str),
            ("/l/java/util/ListIterator.java", &class("java.util", "ListIterator")),
            ("/l/java/util/ListResourceBundle.java", &class("java.util", "ListResourceBundle")),
            ("/l/java/util/ArrayList.java", &class("java.util", "ArrayList")),
            ("/l/java/util/Map.java", "package java.util;\n\npublic interface Map<K, V> {\n    interface Entry<K, V> {}\n}\n"),
            ("/l/java/util/Date.java", &class("java.util", "Date")),
            ("/l/java/sql/Date.java", &class("java.sql", "Date")),
            ("/l/java/awt/List.java", &class("java.awt", "List")),
            ("/l/kotlin/collections/Collections.kt", kotlins),
            ("app/Data.kt", "package app\n\nclass Data {\n    class Datum\n}\n"),
            ("other/Date.kt", "package other\n\nclass Dates\nclass Outer {\n    class Listed\n}\n"),
        ];
        let (_dir, index) = project(&files);
        let model = IndexCodeModel::new(&index, lang, path);
        let at = text.find('|').unwrap();
        let out = complete_code::complete(&model, &text.replacen('|', "", 1), at, false, IndexCodeModel::import_style(lang));
        let shown = |c: complete_code::Completion| {
            let import = c.import.map_or(String::new(), |(_, line)| format!(" +{}", line.trim()));
            format!("{}{} ({}){import}", c.qualifier, c.candidate.name, c.candidate.location.unwrap_or_default())
        };
        out.items.into_iter().filter(|c| c.candidate.kind != CandidateKind::Keyword).map(shown).collect()
    }

    #[test]
    fn the_class_a_name_means_goes_first() {
        let kotlin = |imports: &str, code: &str| types(Lang::Kotlin, "app/A.kt", &format!("package app\n\n{imports}\n{code}\n"));
        // Kotlin's own, not the JDK's; in a type no functions.
        let lists = ["List (kotlin.collections)", "ListIterator (kotlin.collections)", "ListResourceBundle (java.util) +import java.util.ListResourceBundle", "List (java.awt) +import java.awt.List"];
        assert_eq!(kotlin("", "val a: List|"), [lists[0], lists[3], lists[1], "Outer.Listed (other.Outer) +import other.Outer", lists[2]]);
        assert_eq!(kotlin("", "val a = List|")[..2], ["List (kotlin.collections)", "List (kotlin.collections)"], "the function and the class");
        assert_eq!(kotlin("", "val a: ArrayL|"), ["ArrayList (kotlin.collections)"]);
        // The common one, then what is imported.
        assert_eq!(kotlin("", "val a: Date|"), ["Date (java.util) +import java.util.Date", "Date (java.sql) +import java.sql.Date", "Dates (other) +import other.Dates"]);
        assert_eq!(kotlin("import java.sql.Date\n", "val a: Dat|"), ["Date (java.sql)", "Data (app)", "Data.Datum (app.Data)", "Dates (other) +import other.Dates", "java.util.Date (java.util)"]);
        // A nested one by the class it is in.
        assert_eq!(kotlin("", "val a: Ent|"), ["Map.Entry (kotlin.collections.Map)"]);
        assert_eq!(kotlin("import other.Outer.Listed\n", "val a: Liste|"), ["Listed (other.Outer)"]);
        // One of the file itself, by the class it is in; what the file
        // declares keeps its name to itself.
        assert_eq!(kotlin("class Shape {\n    class Corner\n    val inside: Int = 1\n}\n", "val a: Corn|"), ["Shape.Corner (app.Shape)"]);
        assert_eq!(kotlin("class Shape {\n    class Corner\n    val a: Corn|\n}\n", ""), ["Corner ()"]);
        assert_eq!(kotlin("class Outer\nclass Dates\n", "val a: Dates|"), ["Dates ()", "other.Dates (other)"]);
        assert_eq!(kotlin("class Outer\n", "val a: Listed|"), ["other.Outer.Listed (other.Outer)"]);

        let java = |imports: &str, code: &str| types(Lang::Java, "app/A.java", &format!("package app;\n\n{imports}\nclass A {{\n    {code}\n}}\n"));
        assert_eq!(java("", "List|"), ["List (java.util) +import java.util.List;", "List (java.awt) +import java.awt.List;", "Outer.Listed (other.Outer) +import other.Outer;", "ListIterator (java.util) +import java.util.ListIterator;", "ListResourceBundle (java.util) +import java.util.ListResourceBundle;"]);
        assert_eq!(java("import java.awt.List;\n", "Lis|")[..2], ["List (java.awt)", "Outer.Listed (other.Outer) +import other.Outer;"]);
        assert_eq!(java("import java.awt.List;\n", "Lis|")[2], "java.util.List (java.util)", "right after the longer name");
        assert_eq!(java("", "Entr|"), ["Map.Entry (java.util.Map) +import java.util.Map;"]);
    }

    #[test]
    fn a_nested_java_class_is_the_one_meant_where_it_is_named() {
        let files = [
            ("k/NestDialog.java", "package k;\n\npublic class NestDialog {\n    public static class Builder extends Base {\n        public Builder setTitle(String s) { return this; }\n        public NestDialog create() { return null; }\n        public java.util.List<Entry> entries() { return null; }\n        public Entry[] all() { return null; }\n        public void put(java.util.Map.Entry<String, Entry> e) {}\n    }\n    public static class Base { public Builder reset() { return null; } }\n    public static class Entry { public void inDialog() {} }\n}\n"),
            ("k/NestRequest.java", "package k;\n\npublic class NestRequest {\n    public static class Builder extends Base {\n        public Builder url(String s) { return this; }\n        public static Builder of() { return null; }\n    }\n    public static class Base { public void clear() {} }\n    public static class Entry { public void inRequest() {} }\n    public Builder newBuilder() { return null; }\n    public static final Entry EMPTY = null;\n}\n"),
            ("a/NestOwn.java", "package a;\n\npublic class NestOwn extends k.NestDialog {\n    public Entry one() { return null; }\n}\n"),
            ("a/NestBase.java", "package a;\n\npublic class Base {}\n"),
        ];
        let of = |code: &str| in_java(&files, &format!("    k.NestDialog.Builder made;\n    void f(k.NestRequest r, NestOwn own) {{\n        {code}\n    }}")).into_iter().map(|c| c.split('(').next().unwrap().to_owned()).collect::<Vec<_>>();
        let builder = ["all", "create", "entries", "put", "reset", "setTitle"];
        assert_eq!(of("made.|"), builder);
        assert_eq!(of("made.setTitle(\"\").|"), builder);
        assert_eq!(of("made.reset().|"), builder);
        assert_eq!(of("r.newBuilder().url(\"\").|"), ["clear", "url"]);
        assert_eq!(of("made.all()[0].|"), ["inDialog"]);
        assert_eq!(of("for (var e : made.all()) e.|"), ["inDialog"]);
        assert_eq!(of("own.one().|"), ["inDialog"]);
        assert_eq!(of("k.NestRequest.Builder.|"), ["of"]);
        // Its types by their own names.
        let shown = in_java(&files, "    void f(k.NestDialog.Builder made) { made.|");
        assert!(shown.contains(&"put(Entry<String, Entry> e): void".to_owned()) && shown.contains(&"entries(): List<Entry>".to_owned()), "{shown:?}");
    }

    #[test]
    fn a_nested_kotlin_class_is_the_one_meant_where_it_is_named() {
        let files = [
            ("w/KtNestDialog.java", "package w;\n\npublic class KtNestDialog {\n    public static class Builder extends Base {\n        public Builder setTitle(String s) { return this; }\n        public void put(Entry e) {}\n    }\n    public static class Base { public Builder reset() { return null; } }\n    public static class Entry { public void inDialog() {} }\n    public interface Listener { void onDialog(Entry d); }\n    public void listen(Listener l) {}\n}\n"),
            ("w/KtNestRequest.kt", "package w\n\nclass KtNestRequest {\n    class Builder : Base() {\n        fun url(s: String): Builder = this\n    }\n    open class Base { fun clear() {} }\n    class Entry { fun inRequest() {} }\n    fun newBuilder(): Builder = TODO()\n    fun all(f: (Entry) -> Unit) {}\n}\nclass Entry { fun ofFile() {} }\n"),
            ("w/KtNestState.kt", "package w\n\nsealed interface FeedState {\n    data class Shown(val feed: String) : FeedState\n    fun shown(): Shown = TODO()\n}\nsealed interface SearchState {\n    data class Shown(val query: String) : SearchState\n}\n"),
        ];
        let of = |imports: &str, body: &str| completed(&files, &format!("package a\n\n{imports}\n\nfun f(r: KtNestRequest, d: KtNestDialog, s: FeedState) {{\n    {body}\n}}\n"));
        let all = "import w.*";
        let builder = ["put(e: KtNestDialog.Entry!): Unit", "reset(): KtNestDialog.Builder!", "setTitle(s: String!): KtNestDialog.Builder!"];
        assert_eq!(of(all, "KtNestDialog.Builder().X"), builder);
        assert_eq!(of(all, "val b = KtNestDialog.Builder().setTitle(\"\").reset()\n    b.X"), builder);
        assert_eq!(of("import w.*\nimport w.KtNestDialog.Builder", "val b: Builder = x\n    b.X"), builder);
        assert_eq!(of(all, "r.newBuilder().url(\"\").X"), ["clear(): Unit", "url(s: String): KtNestRequest.Builder"]);
        assert_eq!(of(all, "r.all { it.X }"), ["inRequest(): Unit"]);
        assert_eq!(of(all, "d.listen { it.X }"), ["inDialog(): Unit"]);
        assert_eq!(of(all, "val e: Entry = x\n    e.X"), ["ofFile(): Unit"]);
        assert_eq!(of(all, "s.shown().X"), ["copy(feed: String = ...): Shown", "feed: String", "shown(): FeedState.Shown"]);
        // The methods of the class around it, whose nested ones need no more
        // than their names.
        let inside = "package w\n\nclass Screen : KtNestDialog() {\n    fun f(e: Entry) {\n        e.X\n    }\n}\n";
        assert_eq!(completed(&files, inside), ["inDialog(): Unit"]);
    }

    #[test]
    fn java_has_a_kotlin_classs_accessors() {
        let files = [
            ("k/LightTopic.kt", "package k\n\ndata class Topic(val title: String, var isRead: Boolean, private val secret: Int) {\n    fun load(n: Int? = 1): List<Topic> = x\n    internal fun own() {}\n    fun String.shown() {}\n    companion object {\n        const val MAX = 3\n        fun of(s: String): Topic = x\n        @JvmStatic fun make(): Topic = x\n    }\n}\nobject Store {\n    fun open() {}\n}\nenum class Kind { ONE }\nclass Box<T>(val value: T)\nfun Topic.shorten(): String = title\nval count = 1\n"),
            ("a/LightBase.java", "package a;\n\npublic class Base {}\n"),
        ];
        let of = |code: &str| in_java(&files, &format!("    void f(Topic topic, k.Box<Topic> box) {{\n        {code}\n    }}"));
        assert_eq!(
            of("topic.|"),
            ["component1(): String", "component2(): boolean", "copy(String title, boolean isRead, int secret): Topic", "getTitle(): String", "isRead(): boolean", "load(Integer n): List<Topic>", "setRead(boolean value): void", "shown(String $this$shown): void"]
        );
        assert_eq!(of("Topic.|"), ["Companion: Companion", "make(): Topic", "MAX: int"]);
        assert_eq!(of("Topic.Companion.|"), ["make(): Topic", "of(String s): Topic"]);
        assert_eq!(of("k.Store.|"), ["INSTANCE: Store"]);
        assert_eq!(of("k.Store.INSTANCE.|"), ["open(): void"]);
        assert_eq!(of("k.Kind.|"), ["getEntries(): EnumEntries<Kind>", "ONE: ", "valueOf(String value): Kind", "values(): Kind[]"]);
        assert_eq!(of("box.|"), ["getValue(): Topic"]);
        let object = ("java/lang/Object.java", "package java.lang;\n\npublic class Object {\n    public final native Class<?> getClass();\n    public String toString() { return null; }\n    protected void finalize() {}\n}\n");
        assert_eq!(in_java(&[files[0], files[1], object], "    void f(k.Box<Topic> box) {\n        box.|\n    }"), ["getValue(): Topic", "getClass(): Class<? extends Box>", "toString(): String"]);
        // The file's top level is a class.
        assert_eq!(of("k.LightTopicKt.|"), ["getCount(): int", "shorten(Topic $this$shorten): String"]);
        assert_eq!(of("LightT|"), ["LightTopicKt (k): "]);
        assert_eq!(of("shor|"), [""; 0]);
    }

    #[test]
    fn java_inherits_static_members_and_an_anonymous_classs() {
        let files = [
            ("k/PlainTopic.kt", "package k\n\nclass Topic\n"),
            ("z/OtherSocket.java", "package z;\n\npublic class Socket {\n    public interface Listener {\n        void onLost();\n    }\n}\n"),
            ("a/ScopedBase.java", "package a;\n\npublic class Base {\n    public static final int LIMIT = 1;\n    public static Base create() { return null; }\n    protected int count;\n    protected void onStart() {}\n    public interface Listener {\n        void onClick(int which);\n        default void onLong() {}\n    }\n}\n"),
        ];
        let of = |body: &str| in_java(&files, &format!("    private static int own;\n    private int field;\n{body}")).into_iter().filter(|c| !c.starts_with(|c: char| c.is_uppercase() && c != 'L')).collect::<Vec<_>>();
        assert_eq!(of("    void f() {\n        |\n    }"), ["f(): void", "field: int", "own: int", "count: int", "create(): Base", "LIMIT: int", "Listener: ", "onStart(): void"]);
        assert_eq!(of("    static void f() {\n        |\n    }"), ["f(): void", "own: int", "create(): Base", "LIMIT: int", "Listener: "]);
        assert_eq!(of("    static void f() {\n        cre|\n    }"), ["create(): Base"]);
        // Its own `which` is not seen outside of it.
        let listener = |code: &str, after: &str| format!("    static void f() {{\n        new Listener() {{\n            int taps;\n            public void onClick(int which) {{\n                {code}\n            }}\n        }};\n        {after}\n    }}");
        assert_eq!(of(&listener("on|", "")), ["onClick(int which): void", "onLong(): void"]);
        assert_eq!(of(&listener("ta|", "")), ["taps: int"]);
        assert_eq!(of(&listener("", "ta|")), [""; 0]);
    }

    const COLLECTIONS: &str = "package kotlin.collections\n\npublic inline fun <T, R> Iterable<T>.map(transform: (T) -> R): List<R> = x\npublic fun <T> List<T>.last(): T = x\npublic inline fun <T> Iterable<T>.last(predicate: (T) -> Boolean): T = x\npublic fun <T : Comparable<T>> Iterable<T>.sorted(): List<T> = x\npublic fun <T> Iterable<T>.joinToString(separator: CharSequence = \", \", transform: ((T) -> CharSequence)? = null): String = x\npublic val <T> List<T>.lastIndex: Int get() = 0\ninternal fun <T> List<T>.hidden() {}\nprivate fun <T> List<T>.own() {}\npublic inline fun <T> T.let(block: (T) -> Int) {}\n";

    #[test]
    fn a_line_after_a_comments_full_stop_is_no_member() {
        for (lang, end) in [(Lang::Kotlin, ""), (Lang::Java, ";")] {
            let (_dir, index) = project(&[("Topic.kt", "class Topic(val size: Int)\n")]);
            let model = IndexCodeModel::new(&index, lang, "Main");
            let text = format!("class A {{\n    // Every topic.\n    si{end}\n}}\n");
            assert!(!model.context(&text, text.find("si").unwrap() + 2).member_access, "{lang:?}");
        }
    }

    #[test]
    fn a_lambda_starts_with_its_parameters_names() {
        let files = [("kotlin/Collections.kt", COLLECTIONS), ("lib/Topic.kt", "package lib\n\ndata class Topic(val id: String, val size: Int)\nclass Spot\noperator fun Spot.component1(): Int = 1\noperator fun Spot.component2(): Int = 2\n")];
        let at = |head: &str, body: &str| completed(&files, &format!("package app\n\n{head}fun f(topics: List<Topic>, topicIds: List<String>, spot: Spot) {{\n    {body}\n}}\n"));
        let found = at("", "topics.map { toX }");
        assert_eq!(found[..2], ["topic ->: Topic", "topics: List<Topic>"]);
        assert_eq!(at("", "topics.map { iX }")[..1], ["(id, size) ->: (String, Int)"], "by any of its names");
        assert_eq!(at("", "topics.map { toX -> topic }"), [""; 0], "a parameter's own name");
        // An extension that has to be imported doesn't take it apart.
        assert_eq!(at("", "listOf(spot).map { iX }").iter().filter(|l| l.contains("->:")).count(), 0);
        assert_eq!(at("import lib.component1\nimport lib.component2\n", "spot.let { iX }")[..1], ["(i, i1) ->: (Int, Int)"]);
    }

    #[test]
    fn a_kotlin_value_has_the_extensions_of_its_type() {
        let files = [
            ("/lib/kotlin/Collections.kt", COLLECTIONS),
            ("Topic.kt", "package com.app\n\nclass Topic(val id: Int)\n"),
            ("Map.kt", "package com.app.data\n\nfun List<Topic>.entities(): List<Int> = x\nprivate fun List<Topic>.secret() {}\nfun Topic.entity(): Int = 1\n"),
        ];
        let got = completed(&files, "package com.app\n\nfun f(topics: List<Topic>) {\n    topics.X\n}\n");
        assert_eq!(
            got,
            [
                // On the list itself, on the types above it, to be imported.
                "last() for List<T> in kotlin.collections: Topic",
                "lastIndex for List<T> in kotlin.collections: Int",
                "joinToString { transform: ((Topic) -> CharSequence)? } for Iterable<T> in kotlin.collections: String",
                "joinToString(separator: CharSequence = ..., transform: ((Topic) -> CharSequence)? = ...) for Iterable<T> in kotlin.collections: String",
                "last { predicate: (Topic) -> Boolean } for Iterable<T> in kotlin.collections: Topic",
                "last(predicate: (Topic) -> Boolean) for Iterable<T> in kotlin.collections: Topic",
                "map { transform: (Topic) -> R } for Iterable<T> in kotlin.collections: List<R>",
                "map(transform: (Topic) -> R) for Iterable<T> in kotlin.collections: List<R>",
                "entities() for List<Topic> in com.app.data: List<Int> +import com.app.data.entities",
            ]
        );
        // After the type's own members, through a safe call too; imported.
        let got = completed(&files, "package com.app\n\nimport com.app.data.entity\n\nfun f(topic: Topic?) {\n    topic?.X\n}\n");
        assert_eq!(got, ["id: Int", "entity() for Topic in com.app.data: Int"]);
        let got = completed(&files, "package com.app\n\nfun f(ids: List<Int>) {\n    ids.soX\n}\n");
        assert_eq!(got, ["sorted() for Iterable<T> in kotlin.collections: List<Int>"]);
        // Members with the class's type parameters put in; an extension a
        // member has the parameters of, or a nearer one, isn't offered.
        let bag = "package com.app\n\ninterface Bag<E> : Iterable<E> {\n    val first: E\n    fun put(item: E, at: Int): Bag<E>\n    fun Int.inside() {}\n}\nfun Bag<Topic>.put(topic: Topic, index: Int) {}\nfun Bag<Topic>.put(topic: Topic) {}\nfun <T> Iterable<T>.own() {}\nfun <T> Bag<T>.own() {}\n@Deprecated(\"\") fun <T> Bag<T>.old() {}\n";
        let got = completed(&[("Bag.kt", bag)], "package com.app\n\nfun f(bag: Bag<Topic>) {\n    bag.X\n}\n");
        assert_eq!(got, ["first: Topic", "put(item: Topic, at: Int): Bag<Topic>", "own() for Bag<T> in com.app: Unit", "put(topic: Topic) for Bag<Topic> in com.app: Unit", "old() for Bag<T> in com.app: Unit"]);
        let got = completed(&[("S.kt", "package a\nfun String.shout() {}\n")], "package a\nfun f(s: String?) {\n    \"a\".shX\n}\n");
        assert_eq!(got, ["shout() for String in a: Unit"]);
        let got = completed(&[("S.kt", "package a\nfun String.shout() {}\n")], "package a\nfun f(s: String?) {\n    (s ?: \"\").shX\n}\n");
        assert_eq!(got, ["shout() for String in a: Unit"]);
    }

    #[test]
    fn a_member_extension_needs_its_class() {
        let files = [
            ("Modifier.kt", "package ui\n\ninterface Modifier {\n    companion object : Modifier\n}\nfun Modifier.padding(all: Int): Modifier = this\n"),
            ("Row.kt", "package ui\n\ninterface RowScope {\n    fun Modifier.weight(weight: Float): Modifier\n}\ninline fun Row(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {}\nfun Box(content: @Composable () -> Unit) {}\n"),
            ("Dates.kt", "package util\n\nobject Dates {\n    fun Int.days(): Int = 1\n}\nclass Duration {\n    companion object {\n        val Int.seconds: Duration get() = x\n    }\n}\nclass Repo {\n    fun Int.own() {}\n    fun f() {}\n}\n"),
        ];
        let got = completed(&files, "package ui\n\nfun f() {\n    Row {\n        Box { Modifier.X }\n    }\n}\n");
        assert_eq!(got, ["padding(all: Int) for Modifier in ui: Modifier", "weight(weight: Float) for Modifier in RowScope: Modifier"]);
        let got = completed(&files, "package ui\n\nfun f() {\n    Box { Modifier.X }\n}\n");
        assert_eq!(got, ["padding(all: Int) for Modifier in ui: Modifier"]);
        // An object's and a companion's can be imported, a class's can't.
        let got = completed(&files, "package ui\n\nfun f(n: Int) {\n    n.X\n}\n");
        assert_eq!(got, ["days() for Int in Dates: Int +import util.Dates.days", "seconds for Int in Duration: Duration +import util.Duration.Companion.seconds"]);
        let got = completed(&files, "package ui\n\nclass Local : Repo() {\n    fun f(n: Int) {\n        n.owX\n    }\n}\n");
        assert_eq!(got, ["own() for Int in Repo: Unit"]);
    }

    #[test]
    fn a_smart_cast_offers_that_class_members_only() {
        let feed = "package com.app\n\nsealed interface FeedState {\n    data object Loading : FeedState\n    data class Success(val feed: List<String>) : FeedState\n}\n";
        let search = "package com.app\n\nsealed interface SearchState {\n    data class Success(val results: List<String>) : SearchState\n}\n";
        let (_dir, index) = project(&[("Feed.kt", feed), ("Search.kt", search)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let text = "package com.app\n\nfun f(state: FeedState) {\n    when (state) {\n        is FeedState.Success -> state.\n    }\n}\n";
        let at = text.find(".\n").unwrap() + 1;
        let out = complete_code::complete(&model, text, at, false, Some(ImportStyle::Kotlin));
        let names: Vec<String> = out.items.into_iter().map(|c| c.candidate.name).collect();
        assert_eq!(names[..2], ["copy", "feed"], "{names:?}");
        assert!(!names.contains(&"results".to_owned()), "another Success class: {names:?}");
    }

    #[test]
    fn top_level_declarations_show_their_package_and_receiver() {
        let util = "package com.a\n\nclass Repo\nfun load(id: Int): String = \"\"\nfun String.twice(): String = this + this\n";
        let (_dir, index) = project(&[("a/Util.kt", util)]);
        let text = "package com.b\n\nfun local(flag: Boolean) {}\n\nfun main() {\n    X\n}\n";
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let shown = |typed: &str, name: &str| {
            let text = text.replace('X', typed);
            let at = text.find(typed).unwrap() + typed.len();
            let out = complete_code::complete(&model, &text, at, false, Some(ImportStyle::Kotlin));
            let c = out.items.into_iter().map(|c| c.candidate).find(|c| c.name == name).unwrap();
            (c.tail.unwrap_or_default(), c.type_text.unwrap_or_default())
        };
        assert_eq!(shown("loa", "load"), ("(id: Int) (com.a)".to_owned(), "String".to_owned()));
        assert_eq!(shown("\"a\".tw", "twice"), ("() for String in com.a".to_owned(), "String".to_owned()));
        assert_eq!(shown("Re", "Repo"), (" (com.a)".to_owned(), String::new()));
        // The edited file's own declarations, from its live text.
        assert_eq!(shown("loc", "local"), ("(flag: Boolean) (com.b)".to_owned(), "Unit".to_owned()));
    }

    #[test]
    fn members_of_the_implied_this() {
        let lib = "package lib\n\n\
            interface Collector<T> : Sink {\n    fun emit(value: T)\n}\n\
            interface Sink {\n    fun embark()\n}\n\
            open class Base : Root() {\n    protected fun emerge() {}\n    private fun emHidden() {}\n    fun embark() {}\n    companion object { const val EMPTY = 1 }\n}\n\
            open class Root {\n    val emblem = 1\n}\n\
            fun <T> source(block: suspend Collector<T>.() -> Unit) {}\n\
            fun <T> Collector<T>.emitAll(values: List<T>) {}\n\
            fun Sink.emSink() {}\n\
            fun String.emString() {}\n\
            fun emTop() {}\n";
        let far = "package far\n\nimport lib.*\n\nfun Sink.emFar() {}\n";
        let (_dir, index) = project(&[("lib/Lib.kt", lib), ("far/Far.kt", far)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let listed = |code: &str| -> Vec<String> {
            let text = format!("import lib.*\n\n{code}");
            let at = text.find('|').unwrap();
            let out = complete_code::complete(&model, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| format!("{}{}{}", c.candidate.name, c.candidate.tail.unwrap_or_default(), if c.import.is_some() { " import" } else { "" })).collect()
        };
        // Its own members, those above it, the extensions, the rest.
        assert_eq!(
            listed("fun f() {\n    source<Int> { em| }\n}\n"),
            ["emit(value: Int)", "embark()", "emitAll(values: List<Int>) for Collector<T> in lib", "emSink() for Sink in lib", "emTop() (lib)", "emFar() for Sink in far import"]
        );
        // A class's inherited ones, and what a class above it has through
        // its name.
        assert_eq!(listed("class A : Base() {\n    fun f() { em| }\n}\n"), ["embark()", "emblem", "emerge()", "emTop() (lib)"]);
        // Both, the lambda's first.
        let both = listed("class A : Base() {\n    fun emOwn() {}\n    fun f() { source<Int> { em| } }\n}\n");
        assert_eq!(both[..4], ["emit(value: Int)", "emOwn()", "embark()", "emblem"]);
        // Where a declaration starts, nothing to call; where no `this` is,
        // no extension.
        assert_eq!(listed("class A : Base() {\n    em|\n}\n"), Vec::<String>::new());
        assert_eq!(listed("fun f() { em| }\n"), ["emTop() (lib)"]);
        // What a lambda is passed to isn't known: any may apply.
        assert!(listed("fun f() { unknown { em| } }\n").iter().any(|c| c.starts_with("emString")));
    }

    #[test]
    fn inherited_members_have_the_types_of_the_class() {
        let dao = "package a\n\nabstract class Store<K, V> {\n    fun put(key: K, value: V) {}\n    val entries: Map<K, V> = x\n    fun all(): List<V> = x\n    interface Slot<S> { val held: S }\n}\nclass RowStore : Store<Long, Row>()\nclass Row(val name: String)\n";
        let (_dir, index) = project(&[("a/Store.kt", dao)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let listed = |code: &str| -> Vec<String> {
            let text = format!("package a\n\n{code}");
            let out = complete_code::complete(&model, &text.replacen('|', "", 1), text.find('|').unwrap(), false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| c.candidate).filter(|c| !of_any(&c.name)).map(|c| format!("{}{}: {}", c.name, c.tail.unwrap_or_default(), c.type_text.unwrap_or_default())).collect()
        };
        assert_eq!(listed("fun f(s: RowStore) {\n    s.|\n}\n"), ["all(): List<Row>", "entries: Map<Long, Row>", "put(key: Long, value: Row): Unit"]);
        assert_eq!(listed("fun f(s: RowStore) {\n    with(s) { pu| }\n}\n")[0], "put(key: Long, value: Row): Unit");
        assert_eq!(listed("fun f(s: RowStore) {\n    s.entries.values.first().|\n}\n"), ["name: String"]);
        assert_eq!(listed("fun f(s: RowStore) {\n    s.all().first().|\n}\n"), ["name: String"]);
        assert_eq!(listed("fun f(s: Store.Slot<Row>) {\n    s.|\n}\n"), ["held: Row"]);
    }

    #[test]
    fn a_data_class_has_copy() {
        let data = "package a\n\ndata class Row(val id: Long, val tags: List<String> = emptyList()) {\n    fun next() = 1\n}\ndata class Cell<T>(val held: T)\nclass Plain(val id: Long)\ndata class Own(val id: Long) {\n    fun copy(): Own = this\n}\n";
        let (_dir, index) = project(&[("a/Row.kt", data)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let listed = |code: &str| -> Vec<String> {
            let text = format!("package a\n\n{code}");
            let out = complete_code::complete(&model, &text.replacen('|', "", 1), text.find('|').unwrap(), false, Some(ImportStyle::Kotlin));
            out.items.into_iter().map(|c| c.candidate).filter(|c| c.name == "copy").map(|c| format!("{}: {}", c.tail.unwrap_or_default(), c.type_text.unwrap_or_default())).collect()
        };
        assert_eq!(listed("fun f(r: Row) {\n    r.|\n}\n"), ["(id: Long = ..., tags: List<String> = ...): Row"]);
        assert_eq!(listed("fun f(c: Cell<Int>) {\n    c.co|\n}\n"), ["(held: Int = ...): Cell<Int>"]);
        assert_eq!(listed("fun f(c: Row) {\n    with(c) { co| }\n}\n").len(), 1);
        assert_eq!(listed("data class Row(val id: Long) {\n    fun f() {\n        co|\n    }\n}\n").len(), 1);
        assert_eq!(listed("fun f(p: Plain) {\n    p.co|\n}\n"), Vec::<String>::new());
        assert_eq!(listed("fun f() {\n    Row.co|\n}\n"), Vec::<String>::new());
        assert_eq!(listed("fun f(o: Own) {\n    o.co|\n}\n"), ["(): Own"]);
    }

    #[test]
    fn declarations_out_of_reach_are_left_out() {
        let lib = "package lib\n\nprivate fun hidA() {}\nprivate class HidB\nprivate val hidC = 1\ninternal class HidD\ninternal val hidE = 1\nfun hideOut(): Any {\n    fun hidF() {}\n    return object : Any() {\n        fun hidG() {}\n    }\n}\nval Int.hidH: Int get() = 1\n";
        let (_dir, index) = project(&[("Reach.kt", lib), ("/x/lib/Reach.kt", &lib.replace("hide", "hidi").replace("package lib", "package other"))]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let text = "fun f() {\n    hid\n}\n";
        let mut listed: Vec<String> = complete_code::complete(&model, text, text.find("hid\n").unwrap() + 3, false, Some(ImportStyle::Kotlin)).items.into_iter().map(|c| c.import.map_or(c.candidate.name, |i| i.1.trim().to_owned())).collect();
        listed.sort();
        // The project's internal ones may be of the same module.
        assert_eq!(listed, ["import lib.hidE", "import lib.hideOut", "import other.hidiOut"]);
    }

    #[test]
    fn a_functional_interface_takes_a_lambda() {
        let view = "package lib;\n\nimport lib.fun.Function;\n\npublic class LambdaView<T> {\n    public interface OnClick {\n        void onClick(LambdaView v);\n    }\n    public interface OnKey {\n        boolean onKey(LambdaView v, int code);\n    }\n    public void onClick(OnClick l) {}\n    public void onKey(OnKey l) {}\n    public <R> R onMap(Function<? super T, R> map) { return null; }\n    public void onPost(OnClick l, long delay) {}\n    public void onName(LambdaView other) {}\n}\n";
        let function = "package lib.fun;\n\npublic interface Function<T, R> {\n    R apply(T t);\n}\n";
        let kotlin = "package lib\n\nfun interface Task<T> {\n    fun run(value: T, times: Int)\n}\nfun <T> onTask(items: List<T> = emptyList(), task: Task<T>) {}\nfun onBoth(block: (first: String, Int) -> Unit) {}\n";
        let (_dir, index) = project(&[("lib/LambdaView.java", view), ("lib/fun/Function.java", function), ("lib/LambdaTask.kt", kotlin)]);
        let listed = |lang: Lang, body: &str| -> Vec<(String, Vec<Option<String>>)> {
            let text = format!("package lib\n\nfun f(view: LambdaView<String>) {{\n    {body}\n}}\n");
            let text = if lang == Lang::Java { format!("package lib;\n\nclass M {{\n    void f(LambdaView<String> view) {{\n        {body}\n    }}\n}}\n") } else { text };
            let at = text.find(&format!("{body}\n")).unwrap() + body.len();
            let path = if lang == Lang::Java { "lib/M.java" } else { "lib/LambdaMain.kt" };
            let model = IndexCodeModel::new(&index, lang, path);
            complete_code::complete(&model, &text, at, false, IndexCodeModel::import_style(lang)).items.into_iter().map(|c| c.candidate).map(|c| (format!("{}{}", c.name, c.tail.unwrap_or_default()), if c.lambda { c.lambda_names } else { Vec::new() })).collect()
        };
        let some = |names: &[&str]| names.iter().map(|n| Some((*n).to_owned())).collect::<Vec<_>>();
        let got = listed(Lang::Kotlin, "view.on");
        assert_eq!(
            got.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(),
            ["onKey { l: (LambdaView!, Int) -> Boolean }", "onKey(l: LambdaView.OnKey!)", "onMap { map: (String!) -> R! }", "onMap(map: Function<in String!, R!>!)", "onName(other: LambdaView!)", "onPost(l: LambdaView.OnClick!, delay: Long)", "onClick { l: (LambdaView!) -> Unit }", "onClick(l: LambdaView.OnClick!)"]
        );
        assert_eq!(got[0].1, some(&["v", "code"]));
        let got = listed(Lang::Kotlin, "onT");
        assert_eq!(got[0], ("onTask { task: (T, Int) -> Unit } (lib)".to_owned(), some(&["value", "times"])));
        assert_eq!(listed(Lang::Kotlin, "onB")[0], ("onBoth { block: (String, Int) -> Unit } (lib)".to_owned(), vec![Some("first".to_owned()), None]));
        assert_eq!(listed(Lang::Java, "view.onK").iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["onKey(OnKey l)"]);
    }

    #[test]
    fn a_java_packages_own_are_for_it() {
        let shelf = "package lib;\n\npublic class Shelf {\n    void shutOwn() {}\n    public void shut() {}\n    static class ShutHelper {}\n    public interface Shutter {\n        void shutAll();\n    }\n}\nclass ShutterImpl {}\n";
        let (_dir, index) = project(&[("lib/PackageShelf.java", shelf)]);
        let listed = |package: &str, body: &str| {
            let text = format!("package {package}\n\nimport lib.Shelf\n\nfun f(shelf: Shelf, shutter: Shelf.Shutter) {{\n    {body}\n}}\n");
            let at = text.find(&format!("{body}\n")).unwrap() + body.len();
            let model = IndexCodeModel::new(&index, Lang::Kotlin, "PackageMain.kt");
            let mut names: Vec<String> = complete_code::complete(&model, &text, at, false, Some(ImportStyle::Kotlin)).items.into_iter().map(|c| c.candidate.name).collect();
            names.sort();
            names
        };
        assert_eq!(listed("app", "shelf.shut"), ["shut"]);
        assert_eq!(listed("lib", "shelf.shut"), ["shut", "shutOwn"]);
        assert_eq!(listed("app", "shutter.shut"), ["shutAll"]);
        assert_eq!(listed("app", "Shut"), ["Shutter"]);
        assert_eq!(listed("lib", "Shut"), ["ShutHelper", "Shutter", "ShutterImpl"]);
    }

    #[test]
    fn what_cannot_be_used_takes_no_place() {
        // More than are listed: private ones, and members needing a receiver.
        let hidden: String = (0..150).map(|i| format!("private fun rep{i:03}() {{}}\n")).collect();
        let members: String = (0..500).map(|i| format!("    fun rek{i:03}() {{}}\n")).collect();
        let (_dir, index) = project(&[("Crowd.kt", &format!("package lib\n\n{hidden}class Crowd {{\n{members}}}\n")), ("Late.kt", "package lib\n\nfun repeatedly() {}\nfun rekindled() {}\n")]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "CrowdMain.kt");
        let text = "package lib\n\nfun f() {\n    re\n}\n";
        let mut names: Vec<String> = complete_code::complete(&model, text, text.find("re\n").unwrap() + 2, false, Some(ImportStyle::Kotlin)).items.into_iter().map(|c| c.candidate.name).collect();
        names.sort();
        assert_eq!(names, ["rekindled", "repeatedly", "return"]);
    }

    #[test]
    fn a_class_body_completes_overrides() {
        let lib = "package lib\n\nclass Bundle\n\nopen class Screen {\n    protected open fun onCreate(saved: Bundle?) {}\n    open val title: String = \"\"\n    fun closed() {}\n}\n\ninterface Clickable {\n    fun onClick(times: Int): Boolean\n}\n";
        // A path of its own: what is read of a file is cached by it.
        let (_dir, index) = project(&[("lib/Screens.kt", lib)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let complete = |body: &str| {
            let text = format!("package app\n\nimport lib.Clickable\nimport lib.Screen\n\nclass Main : Screen(), Clickable {{\n{body}\n}}\n");
            let at = text.find('|').unwrap();
            complete_code::complete(&model, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Kotlin)).items
        };
        let names = |body: &str| complete(body).into_iter().map(|c| c.candidate.name).collect::<Vec<_>>();
        // By the member's name, the typed modifiers replaced.
        let found = complete("    onCr|");
        assert_eq!(found.len(), 1);
        let written = found[0].candidate.overriding.as_ref().unwrap();
        assert_eq!(written.code, "protected override fun onCreate(saved: Bundle?) {\n        super.onCreate(saved)\n    }");
        assert_eq!(found[0].imports.iter().map(|(_, l)| l.trim()).collect::<Vec<_>>(), ["import lib.Bundle"]);
        assert_eq!(names("    override fun onC|"), ["override fun onClick", "override fun onCreate"]);
        assert_eq!(names("    override val ti|"), ["override val title"]);
        // Abstract ones first; `override` lists them with the keyword.
        let all = names("    over|");
        assert_eq!(all.first().map(String::as_str), Some("override fun onClick"), "{all:?}");
        assert!(all.contains(&"override".to_owned()) && !all.iter().any(|n| n.ends_with(" closed")), "{all:?}");
        // Not in a function, nor what is declared already.
        assert!(!names("    fun f() {\n        onCr|\n    }").iter().any(|n| n.starts_with("override")));
        assert!(!names("    override fun onClick(times: Int) = true\n    onCl|").iter().any(|n| n.starts_with("override")));
        assert!(!names("    val x = object : Screen() {\n    }\n    fun g() = onCr|").iter().any(|n| n.starts_with("override")));
    }

    #[test]
    fn a_java_class_body_completes_methods() {
        let lib = "package ovr;\n\npublic class Bundle {\n}\n";
        let screen = "package ovr;\n\npublic class Screen {\n    protected void onCreate(Bundle saved) {}\n    public final void closed() {}\n    public <T extends Screen> T find(Class<T> type) { return null; }\n}\n";
        let view = "package ovr;\n\npublic class View {\n    public interface OnClickListener {\n        void onClick(View v);\n    }\n}\n";
        let dialog = "package ovr;\n\npublic class Dialog {\n    public interface OnClickListener {\n        void onClick(Dialog d, int which);\n    }\n}\n";
        let (_dir, index) = project(&[("ovr/Bundle.java", lib), ("ovr/Screen.java", screen), ("ovr/Dialog.java", dialog), ("ovr/View.java", view)]);
        let model = IndexCodeModel::new(&index, Lang::Java, "app/Main.java");
        let complete = |body: &str| {
            let text = format!("package app;\n\nimport ovr.Screen;\nimport ovr.View;\n\nclass Main extends Screen\n        implements View.OnClickListener {{\n    private String name;\n    private final boolean open = true;\n    public static final int MAX = 1;\n\n{body}\n}}\n");
            let at = text.find('|').unwrap();
            complete_code::complete(&model, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Java)).items
        };
        let names = |body: &str| complete(body).into_iter().filter(|c| c.candidate.overriding.is_some()).map(|c| c.candidate.name).collect::<Vec<_>>();
        let found = complete("    onCr|");
        let create = found.iter().find(|c| c.candidate.name == "protected void onCreate").unwrap();
        assert_eq!(create.candidate.overriding.as_ref().unwrap().code, "@Override\n    protected void onCreate(Bundle saved) {\n        super.onCreate(saved);\n    }");
        assert_eq!(create.imports.iter().map(|(_, l)| l.trim()).collect::<Vec<_>>(), ["import ovr.Bundle;"]);
        // The interface nested in `View`, not the dialog's.
        let click = complete("    onCl|");
        let click = click.iter().find(|c| c.candidate.name == "public void onClick").unwrap();
        assert_eq!(click.candidate.tail.as_deref(), Some("(View v) {...}"));
        // The annotation and the visibility typed are replaced.
        let annotated = complete("    @Override\n    public onC|");
        let annotated: Vec<_> = annotated.iter().filter(|c| c.candidate.overriding.is_some()).collect();
        assert_eq!(annotated.iter().map(|c| c.candidate.name.as_str()).collect::<Vec<_>>(), ["public void onClick"]);
        assert!(annotated[0].candidate.overriding.as_ref().unwrap().code.starts_with("@Override\n    public void onClick(View v) {"));
        assert_eq!(names("    getN|"), ["public String getName"]);
        assert_eq!(names("    isO|"), ["public boolean isOpen"]);
        assert!(names("    set|").iter().eq(["public void setName"].iter()), "no setter of a final field, none of a constant");
        assert!(names("    fin|").iter().any(|n| n == "public T find"));
        // Not inside a method, after a type, or for what is declared.
        assert!(names("    void f() {\n        onCr|\n    }").is_empty());
        assert!(names("    int onCr|").is_empty());
        assert!(names("    Object o = onCr|").is_empty());
        assert!(names("    public void onClick(View v) {}\n    onCl|").is_empty());
        // An anonymous class's.
        let anonymous = names("    void f() {\n        Object o = new View.OnClickListener() {\n            onC|\n        };\n    }");
        assert_eq!(anonymous.first().map(String::as_str), Some("public void onClick"), "{anonymous:?}");
    }

    #[test]
    fn a_java_member_starts_with_no_value() {
        let screen = "package mem;\n\npublic class Screen {\n    public void cancel() {}\n    protected int count;\n}\n";
        let (_dir, index) = project(&[("mem/Screen.java", screen)]);
        let model = IndexCodeModel::new(&index, Lang::Java, "mem/Main.java");
        let names = |body: &str| -> Vec<String> {
            let text = format!("package mem;\n\nclass Main extends Screen {{\n    String caption;\n    void clear() {{}}\n{body}\n}}\n");
            let at = text.find('|').unwrap();
            let items = complete_code::complete(&model, &text.replacen('|', "", 1), at, false, Some(ImportStyle::Java)).items;
            items.into_iter().filter(|c| c.candidate.overriding.is_none()).map(|c| c.candidate.name).collect()
        };
        for body in ["    c|", "    private c|", "    Object o = new Object() {\n        c|\n    };"] {
            let found = names(body);
            assert!(found.contains(&"class".to_owned()) && !found.iter().any(|n| ["clear", "caption", "cancel", "count"].contains(&n.as_str())), "{body}: {found:?}");
        }
        // A value's and a statement's places keep them.
        assert!(names("    int x = c|").contains(&"count".to_owned()));
        assert!(names("    void f() {\n        c|\n    }").contains(&"cancel".to_owned()));
    }

    #[test]
    fn the_cache_keeps_what_was_used_last() {
        let mut cache = TextsCache::default();
        for i in 0..TextsCache::KEEP {
            cache.put(&i.to_string(), 1, Default::default());
        }
        assert!(cache.get("0", 1).is_some());
        assert!(cache.get("1", 2).is_none(), "another version");
        cache.put("new", 1, Default::default());
        assert!(cache.get("0", 1).is_some() && cache.get("new", 1).is_some());
        assert!(cache.get("2", 1).is_none());
        assert_eq!(cache.files.len(), TextsCache::KEEP / 2);
    }

    #[test]
    fn a_java_class_inherits() {
        let base = "package a;\n\npublic class Counting {\n    protected int count;\n    public static int COUNT = 1;\n    public void counted() {}\n    private void country() {}\n}\n";
        let (_dir, index) = project(&[("a/Counting.java", base)]);
        let model = IndexCodeModel::new(&index, Lang::Java, "a/A.java");
        let listed = |method: &str, typed: &str| -> Vec<String> {
            let text = format!("package a;\n\nclass A extends Counting {{\n    {method} {{\n        {typed}\n    }}\n}}\n");
            let at = text.find(&format!("{typed}\n")).unwrap() + typed.len();
            complete_code::complete(&model, &text, at, false, Some(ImportStyle::Java)).items.into_iter().map(|c| c.candidate.name).collect()
        };
        // Match case: each first letter lists its own.
        assert_eq!(listed("void f()", "cou"), ["count", "counted"]);
        assert_eq!(listed("static void f()", "COU"), ["COUNT", "Counting"]);
    }

    #[test]
    fn a_java_value_is_what_its_expression_gives() {
        let repo = "package b;\n\npublic class Shelf<T> {\n    public T load(String id) { return null; }\n    public Shelf<T> next() { return this; }\n    public static final Shelf<Book> EMPTY = new Shelf<>() {\n        public void hidden() {}\n    };\n}\n";
        let book = "package b;\n\npublic class Book {\n    public String title() { return null; }\n}\n";
        let (_dir, index) = project(&[("b/Shelf.java", repo), ("b/Book.java", book)]);
        let model = IndexCodeModel::new(&index, Lang::Java, "b/A.java");
        let listed = |body: &str| -> Vec<String> {
            let text = format!("package b;\n\nclass A {{\n    private Shelf<Book> shelf;\n    void f(Object o) {{\n        {body}\n        f(o);\n    }}\n}}\n");
            let at = text.find('|').unwrap();
            let text = text.replacen('|', "", 1);
            let shown = |c: Candidate| format!("{}{}  {}", c.name, c.tail.unwrap_or_default(), c.type_text.unwrap_or_default());
            complete_code::complete(&model, &text, at, false, Some(ImportStyle::Java)).items.into_iter().map(|c| shown(c.candidate)).collect()
        };
        assert_eq!(listed("shelf.next().|"), ["load(String id)  Book", "next()  Shelf<Book>"]);
        assert_eq!(listed("shelf.next().load(\"a\").|"), ["title()  String"]);
        assert_eq!(listed("((Book) o).ti|"), ["title()  String"]);
        assert_eq!(listed("var b = shelf.load(\"a\"); b.|"), ["title()  String"]);
    }

    /// `c.resources` in Kotlin for Java's `c.getResources()`.
    #[test]
    fn java_getters_are_properties() {
        let context = "package lib;\n\npublic abstract class Screen {\n    public abstract Assets getAssets();\n    public final String getString(int id) { return null; }\n    protected void onDraw() {}\n    public ClassLoader getClassLoader() { return null; }\n}\n";
        let assets = "package lib;\n\npublic class Assets {\n    public java.util.List<String> getNames() { return null; }\n    public boolean isDirty() { return false; }\n    public void setDirty(boolean dirty) {}\n    public java.net.URL getURL() { return null; }\n}\n";
        let label = "package lib;\n\npublic class Label<T> extends Screen {\n    private CharSequence text;\n    public int width;\n    public int getWidth() { return 0; }\n    public @Nullable CharSequence getText() { return null; }\n    public final void setText(CharSequence text) {}\n    public final void setText(int id) {}\n    public T getTag() { return null; }\n    public Label setTag(@NonNull T tag) { return this; }\n    public static int getCount() { return 0; }\n    public void getNothing() {}\n}\n";
        let (_dir, index) = project(&[("lib/Screen.java", context), ("lib/Assets.java", assets), ("lib/Label.java", label)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "a/Getters.kt");
        let code = |body: &str| {
            let text = format!("package a\n\nimport lib.*\n\nfun f(s: Screen, l: Label<String>) {{\n    {body}\n}}\n\nclass Own : Screen() {{\n    fun g() {{\n        onD\n    }}\n}}\n");
            let at = text.find('|').unwrap();
            (text.replacen('|', "", 1), at)
        };
        let listed = |body: &str| -> Vec<String> {
            let (text, at) = code(body);
            let shown = |c: Candidate| format!("{}{}: {}", c.name, c.tail.unwrap_or_default(), c.type_text.unwrap_or_default());
            complete_code::complete(&model, &text, at, false, Some(ImportStyle::Kotlin)).items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(|c| shown(c.candidate)).collect()
        };
        assert_eq!(listed("s.|"), ["assets (from getAssets()): Assets!", "classLoader (from getClassLoader()): ClassLoader!", "getString(id: Int): String!"]);
        assert_eq!(listed("s.getAss|"), ["assets (from getAssets()): Assets!"]);
        let of_assets = ["isDirty (from isDirty()/setDirty()): Boolean", "names (from getNames()): (Mutable)List<String!>!", "url (from getURL()): URL!"];
        assert_eq!(listed("s.assets.|"), of_assets);
        assert_eq!(listed("val a = s.getAssets()\n    a.|"), of_assets);
        assert_eq!(listed("with(s) { asse| }")[0], "assets (from getAssets()): Assets!");
        let of_label = listed("l.|");
        assert!(of_label.contains(&"text (from getText()/setText()): CharSequence?".to_owned()), "{of_label:?}");
        assert!(of_label.contains(&"tag (from getTag()/setTag()): String!".to_owned()), "{of_label:?}");
        assert!(of_label.contains(&"setTag(tag: String): Label!".to_owned()), "one that returns something stays: {of_label:?}");
        assert!(of_label.contains(&"setText(id: Int): Unit".to_owned()), "{of_label:?}");
        assert!(of_label.contains(&"getWidth(): Int".to_owned()) && of_label.contains(&"width: Int".to_owned()), "a field goes first: {of_label:?}");
        assert!(!of_label.iter().any(|l| l.starts_with("onDraw") || l.starts_with("count") || l.starts_with("nothing") || l.starts_with("setText(text")), "{of_label:?}");
        let (text, _) = code("|");
        let own = text.find("onD\n").unwrap() + 3;
        assert_eq!(complete_code::complete(&model, &text, own, false, Some(ImportStyle::Kotlin)).items[0].candidate.name, "onDraw", "a protected one below its class");
        let goes_to = |body: &str| -> Vec<String> {
            let (text, at) = code(body);
            nav::definitions(&index, "a/Getters.kt", Lang::Kotlin, &text, at).into_iter().map(|t| t.name).collect()
        };
        assert_eq!(goes_to("s.asse|ts"), ["getAssets"]);
        assert_eq!(goes_to("s.assets.na|mes"), ["getNames"]);
        assert_eq!(goes_to("s.assets.ur|l"), ["getURL"]);
        assert_eq!(goes_to("with(s) { asse|ts }"), ["getAssets"]);
        assert_eq!(goes_to("l.te|xt = \"a\""), ["setText"]);
        assert_eq!(goes_to("l.te|xt == null"), ["getText"]);
        assert_eq!(goes_to("l.te|xt += \"a\""), ["getText", "setText"]);
        assert_eq!(goes_to("s.assets.is|Dirty = true"), ["setDirty"]);
        assert_eq!(goes_to("println(s.assets.is|Dirty)"), ["isDirty"]);
        assert_eq!(goes_to("l.wid|th"), ["width"]);
        assert_eq!(goes_to("l.cou|nt"), Vec::<String>::new());
    }

    /// The JDK's `List` and Kotlin's, both in the libraries.
    #[test]
    fn each_language_has_its_own_list() {
        let jdk = "package java.util;\n\npublic interface List<E> {\n    int size();\n    E get(int i);\n    Stream<E> stream();\n    default void sort(Comparator<? super E> c) {}\n    default void replaceAll(UnaryOperator<E> o) {}\n}\n";
        let kotlin = "package kotlin.collections\n\npublic interface List<out E> {\n    public val size: Int\n    public operator fun get(index: Int): E\n}\npublic interface MutableList<E> : List<E> {\n    public fun clear(): Unit\n}\n";
        let base = "package a;\n\npublic class Loading {\n    public void load(String name) {}\n}\n";
        let derived = "package a;\n\npublic class Loaded extends Loading {\n    public void load(String s) {}\n}\n";
        let (_dir, index) = project(&[("/java/util/List.java", jdk), ("/kotlin/collections/Collections.kt", kotlin), ("a/Loading.java", base), ("a/Loaded.java", derived)]);
        let listed = |lang: Lang, path: &str, text: &str| -> Vec<String> {
            let model = IndexCodeModel::new(&index, lang, path);
            let at = text.find('|').unwrap();
            let out = complete_code::complete(&model, &text.replacen('|', "", 1), at, false, IndexCodeModel::import_style(lang));
            let mut out: Vec<String> = out.items.into_iter().filter(|c| !of_any(&c.candidate.name)).map(|c| format!("{}{}", c.candidate.name, c.candidate.tail.unwrap_or_default())).collect();
            out.sort();
            out
        };
        let java = |ty: &str| listed(Lang::Java, "a/A.java", &format!("package a;\n\nimport java.util.List;\n\nclass A {{\n    void f({ty} v) {{\n        v.|\n    }}\n}}\n"));
        let in_kotlin = |ty: &str| listed(Lang::Kotlin, "a/K.kt", &format!("package a\n\nfun f(v: {ty}) {{\n    v.|\n}}\n"));
        assert_eq!(java("List<String>"), ["get(int i)", "replaceAll(UnaryOperator<String> o)", "size()", "sort(Comparator<? super String> c)", "stream()"]);
        assert_eq!(in_kotlin("List<String>"), ["get(index: Int)", "size", "stream()"]);
        assert_eq!(in_kotlin("MutableList<String>"), ["clear()", "get(index: Int)", "replaceAll(o: UnaryOperator<String!>!)", "size", "stream()"]);
        assert_eq!(java("Loaded"), ["load(String s)"], "overridden, with another parameter name");
    }

    /// What Java's class behind a Kotlin name is above says with the same
    /// type arguments, so it is one with the list's own.
    #[test]
    fn a_java_supertype_of_a_mapped_class_has_its_type_arguments() {
        let sequenced = "package java.util;\n\npublic interface SequencedCollection<E> {\n    default void addFirst(E e) {}\n}\n";
        let jdk = "package java.util;\n\npublic interface List<E> extends SequencedCollection<E> {\n    default void addFirst(E e) {}\n}\n";
        let kotlin = "package kotlin.collections\n\npublic interface List<out E>\npublic interface MutableList<E> : List<E>\n";
        let (_dir, index) = project(&[("/java/util/SequencedCollection.java", sequenced), ("/java/util/List.java", jdk), ("/kotlin/collections/Collections.kt", kotlin)]);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "a/K.kt");
        let text = "package a\n\nfun f(v: MutableList<String>) {\n    v.addF\n}\n";
        let at = text.find("addF").unwrap() + 4;
        let out = complete_code::complete(&model, text, at, false, IndexCodeModel::import_style(Lang::Kotlin));
        let listed: Vec<String> = out.items.into_iter().map(|c| format!("{}{}", c.candidate.name, c.candidate.tail.unwrap_or_default())).collect();
        assert_eq!(listed, ["addFirst(e: String!)"]);
    }

    #[test]
    fn other_classes_members_need_qualifying() {
        let (_dir, index) = project(&[]);
        let text = "package a\nclass A {\n    val x = 1\n    companion object {\n        const val K = 1\n    }\n    class Nested { fun g() {} }\n    object Obj { val o = 1 }\n    fun f() {\n        X\n    }\n}\nclass B {\n    companion object Named { val n = 1 }\n    fun h() { Y }\n}\nenum class E { ONE }\nfun top() { Z }\n";
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let seen = |mark: char| {
            let at = text.find(mark).unwrap();
            let text = text.replace(['X', 'Y', 'Z'], " ");
            let mut names: Vec<String> = model.file_symbols(&text, at).into_iter().map(|c| c.name).collect();
            names.sort();
            names
        };
        // In A: its members, its companion's, its nested types; not theirs.
        assert_eq!(seen('X'), ["A", "B", "E", "K", "Nested", "Obj", "f", "top", "x"]);
        // A named companion's members count too.
        assert_eq!(seen('Y'), ["A", "B", "E", "Named", "h", "n", "top"]);
        // At the top level, only top-level declarations.
        assert_eq!(seen('Z'), ["A", "B", "E", "top"]);
    }

    #[test]
    fn locals_and_parameters_show_their_types() {
        let (_dir, index) = project(&[]);
        let types = |lang: Lang, path: &str, text: &str| {
            let at = text.find('X').unwrap();
            let text = text.replacen('X', "", 1);
            let model = IndexCodeModel::new(&index, lang, path);
            model.locals(&text, at).into_iter().map(|c| (c.name, c.type_text.unwrap_or_default())).collect::<Vec<_>>()
        };
        let kotlin = "fun main(id: String?, onClick: () -> Unit) {\n    val count = 1\n    val big = 2L\n    val ratio = 0.5f\n    var on = false\n    val name = \"\"\n    val list = ArrayList<Map<String,\n Int>>()\n    val user: User = load()\n    val other = load()\n    val cast = other as Repo\n    for (item in list) { X }\n}\n";
        let mut got = types(Lang::Kotlin, "Main.kt", kotlin);
        got.sort();
        let want = [
            ("big", "Long"), ("cast", "Repo"), ("count", "Int"), ("id", "String?"), ("item", ""), ("list", "ArrayList<Map<String, Int>>"),
            ("name", "String"), ("on", "Boolean"), ("onClick", "() -> Unit"), ("other", ""), ("ratio", "Float"), ("user", "User"),
        ];
        assert_eq!(got, want.map(|(n, t)| (n.to_owned(), t.to_owned())));
        let java = "class A {\n    void run(int id, List<String> names) {\n        var repo = new Repo<>();\n        var n = 3L;\n        String s = null;\n        for (String name : names) { X }\n    }\n}\n";
        let mut got = types(Lang::Java, "A.java", java);
        got.sort();
        let want = [("id", "int"), ("n", "long"), ("name", "String"), ("names", "List<String>"), ("repo", "Repo"), ("s", "String")];
        assert_eq!(got, want.map(|(n, t)| (n.to_owned(), t.to_owned())));
    }

    #[test]
    fn listed_locals_show_their_inferred_types() {
        let (_dir, index) = project(&[("Repo.kt", "package com.app\n\nclass User(val name: String)\n\nfun load(): User = User(\"a\")\n")]);
        let text = "package com.app\n\nfun main() {\n    val user = load()\n    val names = listOf(\"a\").map { it.uppercase() }\n    listOf(user).forEach { one ->\n        X\n    }\n}\n";
        let at = text.find('X').unwrap();
        let text = text.replacen('X', "n", 1);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let mut listed = model.locals(&text, at + 1);
        model.infer_locals(&text, at..at + 1, &mut listed);
        let mut got: Vec<(String, String)> = listed.into_iter().map(|c| (c.name, c.type_text.unwrap_or_default())).collect();
        got.sort();
        let want = [("names", "List<String>"), ("one", "User"), ("user", "User")];
        assert_eq!(got, want.map(|(n, t)| (n.to_owned(), t.to_owned())));
    }

    #[test]
    fn a_fragment_completes_at_the_paused_line() {
        // Evaluate Expression's field: the fragment as if typed at the start of the paused line.
        let (_dir, index) = project(&[("Badge.kt", "package com.app\n\nclass BadgeView {\n    fun show() {}\n    val count = 0\n}\n")]);
        let context = "fun main() {\n    val badge: BadgeView = make()\n    val total = 1\n    println(total)\n    val later = 2\n}\n";
        let at = crate::domain::expression::line_start(context, 3);
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        let complete = |fragment: &str| {
            let text = format!("{}{fragment}\n{}", &context[..at], &context[at..]);
            names(&complete_code::complete(&model, &text, at + fragment.len(), true, Some(ImportStyle::Kotlin))).into_iter().map(str::to_owned).collect::<Vec<_>>()
        };
        // Its own members, then what every Kotlin value has.
        let members = complete("badge.");
        assert_eq!(members[..3], ["count", "show", "equals"], "{members:?}");
        assert!(members.contains(&"let".to_owned()));
        let locals = complete("t");
        assert_eq!(locals[0], "total", "{locals:?}");
        assert!(!complete("lat").contains(&"later".to_owned()));
    }

    /// What a doc comment lists at the `|` of `text`, the file `path`: the
    /// names, and the comment's line with the first picked.
    fn in_doc(files: &[(&str, &str)], path: &str, text: &str) -> (Vec<String>, String) {
        let lang = if path.ends_with(".kt") { Lang::Kotlin } else { Lang::Java };
        let at = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let mut files = files.to_vec();
        files.push((path, &text));
        let (_dir, index) = project(&files);
        let model = IndexCodeModel::new(&index, lang, path);
        let style = IndexCodeModel::import_style(lang).unwrap();
        let found = complete_doc::complete(&model, &text, at, true, style, &doc_completion::erased, doc_completion::NAME).unwrap_or_default();
        let picked = found.items.first().map(|item| {
            let caret = item.range.start + item.caret.unwrap_or(item.text.len());
            let mut out = text.clone();
            out.replace_range(item.range.clone(), &item.text);
            out.insert(caret, '|');
            out.lines().find(|l| l.contains('|')).unwrap().trim_start_matches([' ', '*', '/']).to_owned()
        });
        (found.items.iter().map(|i| i.candidate.name.clone()).collect(), picked.unwrap_or_default())
    }

    #[test]
    fn a_kdoc_link() {
        let files = [
            ("src/lib/Shape.kt", "package lib\n\nopen class Shape {\n    fun area(): Int = 1\n    companion object {\n        fun unit(): Shape = Shape()\n    }\n}\n\nfun shapeOf(sides: Int): Shape = Shape()\n\nfun String.shaped(): Shape = Shape()\n"),
            ("src/lib/Holder.java", "package lib;\n\npublic class Holder {\n    public String getName() { return \"\"; }\n    public void setName(String name) {}\n}\n"),
        ];
        let of = |line: &str| in_doc(&files, "src/app/Main.kt", &format!("package app\n\nimport lib.Holder\n\n/**\n * {line}\n */\nclass Main(val shade: Int) {{\n    private fun shaping() {{}}\n}}\n"));
        let (names, picked) = of("See [sha|] too");
        assert!(["shade", "shaping", "shapeOf", "shaped"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
        assert_eq!(picked, "See [shade|] too");
        // Not imported: with its package.
        assert_eq!(of("See [Shap|] too").1, "See [lib.Shape|] too");
        assert_eq!(of("See [shapeO|] too").1, "See [lib.shapeOf|] too");
        assert_eq!(of("@see Hol|").1, "@see Holder|");
        assert_eq!(of("[lib.Shape.a|]").1, "[lib.Shape.area|]");
        assert_eq!(of("[lib.Sha|]").1, "[lib.Shape|]");
        assert_eq!(of("[Main.sha|]").0, ["shade", "shaping"]);
        // As Java declares them.
        assert_eq!(of("[Holder.getN|]").0, ["getName"]);
        assert_eq!(of("[Holder.setN|]").0, ["setName"]);
        // The function itself isn't left out, nor what stands for the link.
        let (names, _) = in_doc(&[], "src/app/Main.kt", "/**\n * [j|]\n */\nfun join() {}\n");
        assert_eq!(names, ["join"]);
    }

    #[test]
    fn a_javadoc_reference() {
        let files = [
            ("src/lib/Topic.java", "package lib;\n\npublic class Topic {\n    public static class Id {}\n    public int find(String name, int... ids) { return 0; }\n    public static final int MAX = 1;\n}\n"),
            ("src/lib/Broken.java", "package lib;\n\npublic class Broken extends Exception {}\n"),
            ("src/lib/Brook.java", "package lib;\n\npublic class Brook {}\n"),
        ];
        let of = |line: &str| in_doc(&files, "src/app/Main.java", &format!("package app;\n\nimport java.util.List;\n\npublic class Main {{\n    private int count;\n\n    /**\n     * {line}\n     */\n    <T> void load(lib.Topic topic, List<String> names, T value) {{}}\n\n    void loadAll(Topic topic) {{}}\n}}\n"));
        assert_eq!(of("{@link Top|}").1, "{@link lib.Topic|}");
        assert_eq!(of("{@link lib.Topic#fi|}").1, "{@link lib.Topic#find(String, int...)}|");
        assert_eq!(of("{@link lib.Topic#fi|").1, "{@link lib.Topic#find(String, int...)} |");
        assert_eq!(of("@see #cou|").1, "@see #count|");
        assert_eq!(of("@see #load|").1, "@see #load(lib.Topic, List, Object) |");
        assert_eq!(of("@see #loadA|").1, "@see #loadAll(lib.Topic) |");
        assert_eq!(of("@param na|").1, "@param names|");
        assert_eq!(of("@param <|").1, "@param <T>|");
        assert_eq!(of("@par|").0, ["param", "param topic", "param names", "param value", "param <T>"]);
        assert_eq!(of("@par|").1, "@param |");
        assert_eq!(of("the {@li| so").1, "the {@link | so");
        // Exceptions first.
        assert_eq!(of("@throws Bro|").0, ["Broken", "Brook"]);
        assert_eq!(of("{@link Bro|}").0, ["Brook", "Broken"]);
        // Only types without a `#`.
        assert!(of("{@link cou|}").0.is_empty());
        // Plain text.
        assert_eq!(of("the Top| so").1, "the {@link lib.Topic|} so");
        assert_eq!(of("the Main#cou| so").1, "the {@link Main#count}| so");
    }

    #[test]
    fn nothing_in_a_comment() {
        let (_dir, index) = project(&[]);
        let text = "// Bad";
        let model = IndexCodeModel::new(&index, Lang::Kotlin, "Main.kt");
        assert!(complete_code::complete(&model, text, text.len(), true, None).items.is_empty());
    }
}
