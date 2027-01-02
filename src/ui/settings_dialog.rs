//! Settings (Ctrl+Alt+S), laid out as IntelliJ's: a search field over the
//! page tree on the left, the page on the right, and Cancel / Apply / OK.
//! Options are changed on a draft that Apply or OK puts into effect; the
//! account and directory mapping pages save as they go, as their dialogs did.


use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
    checkbox::Checkbox,
    dialog::{DialogAction, DialogClose, DialogFooter},
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    radio::RadioGroup,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::hosting::account::Service;
use crate::domain::live_templates::CustomTemplates;
use crate::index::lang::Lang;
use crate::model::RepoModel;
use crate::settings::{Settings, UpdateMethod};
use crate::theme::ActivePalette as _;
use crate::ui::accounts_dialog::AccountsView;
use crate::ui::as_icons as icons;
use crate::domain::code_style::{LangStyle, StyleLang};
use crate::domain::imports::{ImportStyle, StarImports};
use crate::domain::reformat::{AnnotationWrap, Braces, Force, KeepBlankLines, KeepOneLine, MinBlankLines, Operations, Spaces, Wrap, Wrapping};
use crate::ui::keymap;
use crate::ui::mappings_dialog::MappingsView;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Appearance,
    System,
    Keymap,
    EditorGeneral,
    EditorAppearance,
    Console,
    CodeEditing,
    AutoImport,
    CodeCompletion,
    CodeFolding,
    EditorFont,
    GutterIcons,
    SmartKeys,
    HtmlCss,
    EditorTabs,
    CodeStyle,
    LiveTemplates,
    Intentions,
    Commit,
    Confirmation,
    Mappings,
    Git,
    GitHub,
    GitLab,
    Languages,
    Compiler,
    Gradle,
    AndroidSdk,
}

/// The page tree: a group and its pages; a group with no pages is a page itself.
const TREE: &[(&str, Option<Page>, &[Page])] = &[
    ("Appearance & Behavior", None, &[Page::Appearance, Page::System]),
    ("Keymap", Some(Page::Keymap), &[]),
    // General's own pages follow it, as IntelliJ's Editor › General › …
    (
        "Editor",
        None,
        &[
            Page::EditorGeneral,
            Page::EditorAppearance,
            Page::AutoImport,
            Page::CodeCompletion,
            Page::CodeFolding,
            Page::Console,
            Page::EditorTabs,
            Page::GutterIcons,
            Page::SmartKeys,
            Page::HtmlCss,
            Page::CodeEditing,
            Page::EditorFont,
            Page::CodeStyle,
            Page::LiveTemplates,
            Page::Intentions,
        ],
    ),
    ("Version Control", None, &[Page::Commit, Page::Confirmation, Page::Mappings, Page::Git, Page::GitHub, Page::GitLab]),
    ("Build, Execution, Deployment", None, &[Page::Gradle, Page::Compiler]),
    ("Languages & Frameworks", Some(Page::Languages), &[Page::AndroidSdk]),
];

impl Page {
    fn name(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::System => "System Settings",
            Page::Keymap => "Keymap",
            Page::EditorGeneral => "General",
            Page::EditorAppearance => "Appearance",
            Page::Console => "Console",
            Page::CodeEditing => "Code Editing",
            Page::AutoImport => "Auto Import",
            Page::CodeCompletion => "Code Completion",
            Page::CodeFolding => "Code Folding",
            Page::EditorFont => "Font",
            Page::GutterIcons => "Gutter Icons",
            Page::SmartKeys => "Smart Keys",
            Page::HtmlCss => "HTML/CSS",
            Page::EditorTabs => "Editor Tabs",
            Page::CodeStyle => "Code Style",
            Page::LiveTemplates => "Live Templates",
            Page::Intentions => "Intentions",
            Page::Commit => "Commit",
            Page::Confirmation => "Confirmation",
            Page::Mappings => "Directory Mappings",
            Page::Git => "Git",
            Page::GitHub => "GitHub",
            Page::GitLab => "GitLab",
            Page::Languages => "Languages & Frameworks",
            Page::Compiler => "Compiler",
            Page::Gradle => "Gradle",
            Page::AndroidSdk => "Android SDK",
        }
    }

    /// The page this one sits under in the tree, a level deeper than it:
    /// Editor › General's Appearance, Auto Import, Code Folding, Console,
    /// Editor Tabs, Gutter Icons and Smart Keys, and Smart Keys' HTML/CSS.
    fn parent(self) -> Option<Page> {
        match self {
            Page::EditorAppearance | Page::AutoImport | Page::CodeCompletion | Page::CodeFolding | Page::Console | Page::EditorTabs | Page::GutterIcons | Page::SmartKeys => Some(Page::EditorGeneral),
            Page::HtmlCss => Some(Page::SmartKeys),
            _ => None,
        }
    }

    /// How many pages this one sits under.
    fn depth(self) -> usize {
        std::iter::successors(self.parent(), |p| p.parent()).count()
    }

    /// Whether `page` sits somewhere under this one.
    fn is_above(self, page: Page) -> bool {
        std::iter::successors(page.parent(), |p| p.parent()).any(|p| p == self)
    }

    /// The breadcrumb over the page.
    fn path(self) -> String {
        let name = match self.parent() {
            Some(parent) => format!("{} › {}", parent.path_in_group(), self.name()),
            None => self.name().to_owned(),
        };
        TREE.iter().find(|(_, _, pages)| pages.contains(&self)).map_or(name.clone(), |(group, _, _)| format!("{group} › {name}"))
    }

    /// The page's breadcrumb without its group.
    fn path_in_group(self) -> String {
        match self.parent() {
            Some(parent) => format!("{} › {}", parent.path_in_group(), self.name()),
            None => self.name().to_owned(),
        }
    }

    /// What the search finds the page by besides its name: its options.
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Page::Appearance => &["Theme", "Dark", "Light", "Sync with OS", "UI Options", "Compact mode"],
            Page::System => &["System", "Startup", "Reopen projects on startup", "Confirm before exiting", "Exit", "Sync external changes", "Synchronize", "Switching to the IDE window", "Periodically when the IDE is inactive"],
            Page::Keymap => &["Shortcut", "Keyboard"],
            Page::EditorGeneral => &["Soft Wraps", "Soft-wrap", "Highlight on Caret Movement", "Highlight usages of element at caret", "Sticky Lines", "Show sticky lines while scrolling", "Maximum number of lines:", "Languages:"],
            Page::EditorAppearance => &["Show line numbers", "Show whitespaces", "Show indent guides", "Diff", "Merge", "Code Assistance", "Show code lens on scrollbar hover"],
            Page::Console => &["Console", "Override console cycle buffer size", "Cycle buffer"],
            Page::CodeEditing => &["Code Editing", "Quick Documentation", "Show quick documentation on hover", "Editor Tooltips", "Tooltip delay", "Refactorings", "Specify refactoring options", "In modal dialogs", "In the editor"],
            Page::CodeCompletion => &["Code Completion", "Match case", "First letter only", "All letters"],
            Page::AutoImport => &["Auto Import", "Java", "Kotlin", "Optimize imports on the fly", "Imports"],
            Page::CodeFolding => &["Code Folding", "Fold", "Collapse", "Fold by default", "File header", "Imports", "Custom folding regions", "Android", "String References", "Strings"],
            Page::EditorFont => &["Font", "Size", "Line height"],
            Page::GutterIcons => &["Gutter", "Icons", "Bookmarks", "Implemented", "Overridden"],
            Page::SmartKeys => &["Smart Keys", "Home moves caret to first non-whitespace character", "End on blank line moves caret to indent position", "Insert paired brackets (), [], {}, <>", "Insert pair quote", "Surround selection on typing quote or brace", "Jump outside closing bracket/quote with Tab when typing", "Enter", "Smart indent", "Insert pair '}'", "Unindent on Backspace", "Disabled", "To nearest indent position", "To proper indent position", "Reformat on paste", "None", "Indent block", "Indent each line", "Reformat block", "Kotlin", "Auto-add val keyword to data/inline class constructor parameters"],
            Page::HtmlCss => &["HTML/CSS", "XML/HTML", "Insert closing tag on tag completion", "Add quotes for attribute value on typing '=' and attribute completion", "Auto-close tag on typing '</'", "Simultaneous '<tag></tag>' editing"],
            Page::EditorTabs => &["Tabs", "Close button", "Mark modified", "Tab limit", "Preview tab"],
            Page::CodeStyle => &["Code Style", "Enable JavaDoc formatting", "Keep invalid tags", "Tabs and Indents", "Use tab character", "Tab size", "Indent", "Continuation indent", "Detect and use existing file indents", "Hard wrap at", "Right margin", "Blank Lines", "Keep maximum blank lines", "In declarations", "In code", "Before '}'", "Minimum blank lines", "Around method", "Around field", "Around class", "After class header", "Before declaration with comment or annotation", "Before package", "Before method body", "Spaces", "Before parentheses", "Around operators", "Additive", "Multiplicative", "Lambda arrow", "Around arrow in function types", "Around arrow in 'when' clause", "Before lambda arrow", "Unary operator", "Range operator", "In simple one line methods", "Within", "Brackets", "Array initializer braces", "Grouping parentheses", "Method declaration parentheses", "Method call parentheses", "Type cast parentheses", "Annotation parentheses", "Code braces", "Angle brackets", "Record header", "Deconstruction list", "Builder methods", "Keep builder methods indents", "Do not indent top level class members", "Wrap trailing semicolon after call chain", "Multi-catch types", "In lambda declaration", "Spaces inside block braces when body is present", "Before comma", "After comma", "Before keywords", "Before colon", "After colon", "new type definition", "Comment Code", "Line comment at first column", "Add a space at line comment start", "Wrapping and Braces", "Method call arguments", "Method declaration parameters", "Chained method calls", "Extends / implements list", "Assignment statement", "Assignment and expression body", "Do not wrap", "Wrap if long", "Chop down if long", "Keep when reformatting: Line breaks", "Simple blocks in one line", "Simple methods in one line", "Simple lambdas in one line", "Simple classes in one line", "Control statement in one line", "'for()' statement", "Align when multiline", "'try-with-resources'", "New line after '('", "Place ')' on new line", "Special 'else if' treatment", "'assert' statement", "Place ':' on new line", "Parenthesized expression", "Function declaration parameters", "Function call arguments", "Record components", "Do not keep line breaks", "'else' on new line", "'while' on new line", "'catch' on new line", "'finally' on new line", "Braces placement", "In class declaration", "In method declaration", "Next line", "End of line", "Force braces", "When multiline", "Always", "Do not force", "Put left brace on new line", "Binary expressions", "Operation sign on next line", "Ternary operation", "'?' and ':' signs on next line", "Class annotations", "Method annotations", "Field annotations", "Enum constants", "Wrap always", "Elvis expressions", "Local variable annotations", "Parameter annotations", "Array initializer", "Throws list", "Throws keyword", "Annotation parameters", "'when' statements", "Align 'when' branches in columns", "Line break after multiline 'when' entry", "Use continuation indent", "Expression body functions", "Chained function calls", "Comment at first column", "'switch' statement", "Indent 'case' branches", "context parameters", "Imports", "Class count to use import with '*'", "Names count to use static import with '*'", "Packages to use import with '*'", "Top-level symbols, use import with '*' when at least", "Java statics and enum members, use import with '*' when at least", "Optimize Imports", "star import", "Java", "Kotlin", "Groovy", "XML", "Reformat"],
            Page::LiveTemplates => &["Live Templates", "Templates", "Abbreviation", "Template text", "User", "Template Group", "Import", "Export", "sout", "fori", "iter", "main", "psvm"],
            Page::Intentions => &["Intentions", "Alt+Enter", "Convert to block body", "Add braces", "Specify type explicitly", "property initializer", "getter", "Put arguments on separate lines", "string template", "Iterate over collection", "Add indices to 'for' loop", "indexed 'for' loop", "enhanced 'for'", "forEach", "indexing operator", "binary operator", "equals()", "orEmpty()", "isNullOrEmpty()", "elvis", "safe access", "Lift return", "Lift assignment", "curly braces", "lastIndex", "operator assignment", "String.valueOf()", "Kotlin analog", "substring", "range check", "associateWith", "indexOf()", "contains()", "getOrDefault", "putIfAbsent", "computeIfAbsent", "count", "append()", "deprecated", "lowercase()", "call chain", "redundant call", "indices", "isEmpty()", "isNotEmpty()", "lambda", "method reference", "reference", "scope function", "with", "filterIsInstance", "filterNotNull", "flatten", "lambda signature", "lambda parameter types", "anonymous class", "apply", "also", "let", "run"],
            Page::Commit => &[
                "Use non-modal commit interface",
                "Limit subject line length",
                "Run Git hooks",
                "Sign-off commit",
                "Clean up commit message",
                "Warn about files larger than",
            ],
            Page::Confirmation => &["Confirmation", "When files are created", "Ask", "Add silently", "Do not add", "Add to Git"],
            Page::Mappings => &["Directory", "Root", "Mappings", "VCS"],
            Page::Git => &[
                "Path to Git executable",
                "Test",
                "Enable staging area",
                "Use credential helper",
                "Add the 'cherry picked from <hash>' suffix when picking commits pushed to protected branches",
                "Warn if CRLF line separators are about to be committed",
                "Warn when committing in detached HEAD or during rebase",
                "Auto-update if push of the current branch was rejected",
                "Show Push dialog for Commit and Push",
                "Show only for commits to protected branches",
                "Protected branches",
                "Update method",
                "Merge",
                "Rebase",
                "Clean working tree using",
                "Stash",
                "Shelve",
                "Show the Update Project dialog",
                "Execute branch operations on all roots",
                "Update branch info",
                "Fetch",
            ],
            Page::GitHub => &["Account", "Token", "Log In", "Pull Request"],
            Page::GitLab => &["Account", "Token", "Log In", "Merge Request"],
            Page::Languages => &["Language server", "LSP", "Code Navigation", "Go to Declaration"],
            Page::Compiler => &["Compile on save", "Gradle", "Build", "Compiler errors"],
            Page::AndroidSdk => &["SDK Manager", "Android SDK Location", "SDK Platforms", "SDK Tools", "Build-Tools", "Platform-Tools", "NDK", "CMake", "Emulator"],
            Page::Gradle => &["Gradle JDK", "JDK", "Java", "JAVA_HOME", "GRADLE_LOCAL_JAVA_HOME", "Build Tools", "Gradle user home", "Offline work", "Distribution", "Wrapper", "Specified location", "Gradle version"],
        }
    }

    fn matches(self, query: &str) -> bool {
        query.is_empty()
            || matches(self.path().as_str(), query)
            || self.keywords().iter().any(|k| matches(k, query))
            // The keymap is searched by its actions too.
            || (self == Page::Keymap && keymap::ENTRIES.iter().any(|e| matches(e.name, query)))
    }
}

fn matches(text: &str, query: &str) -> bool {
    !query.is_empty() && text.to_lowercase().contains(query)
}

pub struct SettingsView {
    draft: Settings,
    page: Page,
    search: Entity<InputState>,
    protected: Entity<InputState>,
    margin: Entity<InputState>,
    fetch_interval: Entity<InputState>,
    git_path: Entity<InputState>,
    font_size: Entity<InputState>,
    tab_limit: Entity<InputState>,
    /// Editor › General › Sticky Lines: Maximum number of lines.
    sticky_limit: Entity<InputState>,
    tooltip_delay: Entity<InputState>,
    /// Code Style: each language's indent and continuation indent.
    indents: Vec<(StyleLang, Entity<InputState>, Entity<InputState>)>,
    /// Blank Lines: in declarations, in code, before `}` (not XML).
    keep_blank: Vec<(StyleLang, [Entity<InputState>; 3])>,
    /// Blank Lines › Minimum blank lines: Java's and Kotlin's, by `MinBlankLines::values` index.
    min_blank: Vec<(StyleLang, Vec<(usize, Entity<InputState>)>)>,
    /// Imports: names and members counts for `*`, and the packages always so (Java's, Kotlin's).
    star_imports: Vec<(ImportStyle, [Entity<InputState>; 3])>,
    /// Java's Chained method calls › Builder methods.
    builders: Entity<InputState>,
    hard_wrap: Entity<InputState>,
    large_file: Entity<InputState>,
    console_buffer: Entity<InputState>,
    /// Languages & Frameworks: a server command per language, and what
    /// runs when it is left empty.
    servers: Vec<(Lang, Entity<InputState>, Option<String>)>,
    /// The Test button's result.
    git_test: Option<Result<String, String>>,
    github: Entity<AccountsView>,
    gitlab: Entity<AccountsView>,
    mappings: Option<Entity<MappingsView>>,
    /// Settings › Keymap (`ui::keymap_page`).
    keymap_page: Entity<crate::ui::keymap_page::KeymapPage>,
    /// Build Tools › Gradle: the JDKs on this machine, and the project's
    /// Gradle builds.
    jdks: Vec<crate::domain::jdk::Jdk>,
    gradle_builds: Vec<std::path::PathBuf>,
    /// Gradle user home, and each build's Gradle installation folder
    /// ("Specified location").
    gradle_user_home: Entity<InputState>,
    gradle_homes: Vec<Entity<InputState>>,
    /// "Download JDK…" open for a build (its key).
    jdk_download: Option<(String, Entity<crate::ui::jdk_download_panel::JdkDownloadPanel>, Subscription)>,
    /// Editor › Live Templates: the draft, and the person's template being
    /// edited with its fields.
    templates: CustomTemplates,
    template: Option<(usize, TemplateFields)>,
    /// The template group selected in the list (+ adds templates there,
    /// Export writes it).
    template_group: String,
    /// Template Group…: the new group's name being typed.
    new_group: Option<Entity<InputState>>,
    /// What Import / Export did, or why it failed.
    template_note: Option<String>,
    /// Languages & Frameworks › Android SDK, made when first shown.
    sdk_manager: Option<Entity<crate::ui::sdk_manager::SdkManagerView>>,
    project_root: Option<std::path::PathBuf>,
    _subscriptions: Vec<Subscription>,
}

/// The fields of the person's template being edited.
struct TemplateFields {
    abbreviation: Entity<InputState>,
    description: Entity<InputState>,
    text: Entity<TextareaState>,
    /// An expression and a default value per variable, in the text's order.
    defaults: Vec<(String, Entity<InputState>, Entity<InputState>)>,
    _subscriptions: Vec<Subscription>,
}

impl TemplateFields {
    /// What the fields hold, into the template.
    fn write(&self, t: &mut crate::domain::live_templates::UserTemplate, cx: &App) {
        t.abbreviation = self.abbreviation.read(cx).value().trim().to_owned();
        t.description = self.description.read(cx).value().trim().to_owned();
        t.text = self.text.read(cx).value().to_string();
        t.defaults = self
            .defaults
            .iter()
            .map(|(n, _, i)| (n.clone(), i.read(cx).value().to_string()))
            .filter(|(_, v)| !v.is_empty())
            .collect();
        t.expressions = self
            .defaults
            .iter()
            .map(|(n, e, _)| (n.clone(), e.read(cx).value().trim().to_owned()))
            .filter(|(_, v)| !v.is_empty())
            .collect();
    }
}

impl SettingsView {
    fn new(model: Option<Entity<RepoModel>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial = Settings::get(cx).clone();
        let input = |value: String, window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).default_value(value));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        let protected = input(initial.protected_branches.clone(), window, cx);
        let margin = input(initial.commit_subject_limit.to_string(), window, cx);
        let fetch_interval = input(initial.fetch_interval_minutes.max(1).to_string(), window, cx);
        let font_size = input(format!("{}", initial.editor_font_size()), window, cx);
        let tab_limit = input(initial.diff.tab_limit.to_string(), window, cx);
        let tooltip_delay = input(initial.diff.tooltip_delay_ms.to_string(), window, cx);
        let sticky_limit = input(initial.diff.sticky_lines_limit.to_string(), window, cx);
        let indents = StyleLang::ALL
            .into_iter()
            .map(|lang| {
                let style = initial.code_style.get(lang);
                (lang, input(style.indent.to_string(), window, cx), input(style.continuation.to_string(), window, cx))
            })
            .collect();
        let hard_wrap = input(initial.code_style.hard_wrap.to_string(), window, cx);
        let keep_blank = [StyleLang::Java, StyleLang::Kotlin, StyleLang::Groovy]
            .into_iter()
            .map(|lang| {
                let k = initial.code_style.keep_blank(lang);
                (lang, [k.declarations, k.code, k.before_rbrace].map(|n| input(n.to_string(), window, cx)))
            })
            .collect();
        let min_blank = [(StyleLang::Java, &MinBlankLines::JAVA[..]), (StyleLang::Kotlin, &MinBlankLines::KOTLIN[..])]
            .into_iter()
            .map(|(lang, shown)| {
                let values = initial.code_style.min_blank(lang).values();
                (lang, shown.iter().map(|&i| (i, input(values[i].to_string(), window, cx))).collect())
            })
            .collect();
        let star_imports = [ImportStyle::Java, ImportStyle::Kotlin]
            .into_iter()
            .map(|style| {
                let stars = initial.code_style.star_imports(style);
                (style, [stars.names.to_string(), stars.members.to_string(), stars.packages.join("; ")].map(|v| input(v, window, cx)))
            })
            .collect();
        let builders = input(initial.code_style.builders().join(","), window, cx);
        let large_file = input(if initial.large_file_mb > 0 { initial.large_file_mb } else { 50 }.to_string(), window, cx);
        let console_buffer = input(if initial.console_buffer_kb > 0 { initial.console_buffer_kb } else { 1024 }.to_string(), window, cx);
        let git_path = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(match crate::git::detected_executable() {
                    Some(git) => format!("Auto-detected: {}", git.display()),
                    None => "Git not found: install Git or enter its path".to_owned(),
                })
                .default_value(initial.git_executable.clone())
        });
        let servers = Lang::ALL
            .into_iter()
            .filter(|l| *l != Lang::Tsx)
            .map(|lang| {
                let detected = crate::index::lsp::detected(lang);
                let placeholder = match &detected {
                    Some(command) => format!("Auto: {command}"),
                    None => format!("Not found: {}", lang.default_servers().join(" / ")),
                };
                let value = initial.language_servers.get(lang.key()).cloned().unwrap_or_default();
                (lang, cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value)), detected)
            })
            .collect::<Vec<_>>();
        let github = cx.new(|cx| AccountsView::new_for(Some(Service::GitHub), window, cx));
        let gitlab = cx.new(|cx| AccountsView::new_for(Some(Service::GitLab), window, cx));
        let project_root = model.as_ref().and_then(|m| m.read(cx).project_root().map(std::path::Path::to_path_buf));
        let sdk_project = project_root.clone();
        let mut gradle_builds: Vec<std::path::PathBuf> = crate::ui::sync_service::SyncService::try_global(cx).map(|s| s.read(cx).builds().iter().map(|(b, _)| b.clone()).collect()).unwrap_or_default();
        if gradle_builds.is_empty() {
            let gradle_file = |root: &std::path::Path| ["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts"].iter().any(|f| root.join(f).is_file());
            gradle_builds.extend(project_root.filter(|r| gradle_file(r)));
        }
        let jdks = crate::infra::jdk_discovery::discover(&crate::infra::jdk_discovery::Env::current(), None);
        let gradle_user_home = cx.new(|cx| {
            let default = std::env::var("GRADLE_USER_HOME").ok().filter(|v| !v.is_empty()).map(std::path::PathBuf::from).or_else(|| crate::android::sdk::home().map(|h| h.join(".gradle")));
            let mut state = InputState::new(window, cx).default_value(initial.gradle_user_home.clone());
            if let Some(default) = default {
                state = state.placeholder(default.display().to_string());
            }
            state
        });
        let gradle_homes: Vec<Entity<InputState>> = gradle_builds
            .iter()
            .map(|build| {
                let value = initial.gradle_distribution.get(&crate::domain::diagnostics::file_key(build)).cloned().unwrap_or_default();
                cx.new(|cx| InputState::new(window, cx).placeholder("Gradle installation folder (has bin/gradle)").default_value(value))
            })
            .collect();
        let mappings = model.and_then(|model| MappingsView::new(model, cx)).map(|view| cx.new(|_| view));
        let mut subscriptions = vec![cx.subscribe(&search, |this: &mut Self, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                // Keep a page the search still finds, else show the first one it does.
                let query = search.read(cx).value().trim().to_lowercase();
                if !this.page.matches(&query) {
                    if let Some(page) = all_pages().find(|p| p.matches(&query)) {
                        this.page = page;
                    }
                }
                cx.notify();
            }
        })];
        for input in &gradle_homes {
            subscriptions.push(cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        for (_, input, _) in &servers {
            subscriptions.push(cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        Self {
            draft: initial.clone(),
            // The page last shown.
            page: all_pages().find(|p| format!("{p:?}") == initial.settings_page).unwrap_or(Page::Appearance),
            search,
            protected,
            margin,
            fetch_interval,
            git_path,
            font_size,
            tab_limit,
            sticky_limit,
            tooltip_delay,
            indents,
            keep_blank,
            min_blank,
            star_imports,
            builders,
            hard_wrap,
            large_file,
            console_buffer,
            servers,
            git_test: None,
            github,
            gitlab,
            mappings,
            keymap_page: cx.new(|cx| crate::ui::keymap_page::KeymapPage::new(window, cx)),
            jdks,
            gradle_builds,
            gradle_user_home,
            gradle_homes,
            jdk_download: None,
            templates: crate::domain::live_templates::custom(),
            template: None,
            template_group: crate::domain::live_templates::USER_GROUP.to_owned(),
            new_group: None,
            template_note: None,
            sdk_manager: None,
            project_root: sdk_project,
            _subscriptions: subscriptions,
        }
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    /// The draft with what the fields hold.
    fn edited(&self, cx: &App) -> Settings {
        let mut next = self.draft.clone();
        next.protected_branches = self.protected.read(cx).value().trim().to_owned();
        next.git_executable = self.git_path.read(cx).value().trim().to_owned();
        next.gradle_user_home = self.gradle_user_home.read(cx).value().trim().to_owned();
        for (build, input) in self.gradle_builds.iter().zip(&self.gradle_homes) {
            let key = crate::domain::diagnostics::file_key(build);
            let home = input.read(cx).value().trim().to_owned();
            // A specified location left empty is the wrapper.
            if next.gradle_distribution.contains_key(&key) && !home.is_empty() {
                next.gradle_distribution.insert(key, home);
            } else {
                next.gradle_distribution.remove(&key);
            }
        }
        next.language_servers = self
            .servers
            .iter()
            .filter_map(|(lang, input, _)| {
                let command = input.read(cx).value().trim().to_owned();
                (!command.is_empty()).then(|| (lang.key().to_owned(), command))
            })
            .collect();
        if let Ok(limit) = self.margin.read(cx).value().trim().parse::<usize>() {
            next.commit_subject_limit = limit.clamp(20, 200);
        }
        if next.fetch_interval_minutes > 0 {
            next.fetch_interval_minutes = self.fetch_interval.read(cx).value().trim().parse::<u32>().unwrap_or(10).clamp(1, 1440);
        }
        if next.large_file_mb > 0 {
            next.large_file_mb = self.large_file.read(cx).value().trim().parse::<u32>().unwrap_or(50).clamp(1, 100_000);
        }
        if next.console_buffer_kb > 0 {
            next.console_buffer_kb = self.console_buffer.read(cx).value().trim().parse::<u32>().unwrap_or(1024).clamp(1, 1_000_000);
        }
        if let Ok(limit) = self.tab_limit.read(cx).value().trim().parse::<usize>() {
            next.diff.tab_limit = limit.clamp(1, 100);
        }
        if let Ok(delay) = self.tooltip_delay.read(cx).value().trim().parse::<u32>() {
            next.diff.tooltip_delay_ms = delay.clamp(1, 5000);
        }
        if let Ok(limit) = self.sticky_limit.read(cx).value().trim().parse::<usize>() {
            next.diff.sticky_lines_limit = limit.clamp(1, 20);
        }
        if let Ok(column) = self.hard_wrap.read(cx).value().trim().parse::<usize>() {
            next.code_style.hard_wrap = column.clamp(10, 1000);
        }
        for (lang, indent, continuation) in &self.indents {
            let style = next.code_style.get(*lang);
            let number = |input: &Entity<InputState>, or: usize| input.read(cx).value().trim().parse::<usize>().unwrap_or(or);
            next.code_style.set(*lang, LangStyle { indent: number(indent, style.indent), continuation: number(continuation, style.continuation), ..style });
        }
        for (lang, [declarations, code, before_rbrace]) in &self.keep_blank {
            let k = next.code_style.keep_blank(*lang);
            let number = |input: &Entity<InputState>, or: usize| input.read(cx).value().trim().parse::<usize>().unwrap_or(or);
            next.code_style.set_keep_blank(*lang, KeepBlankLines { declarations: number(declarations, k.declarations), code: number(code, k.code), before_rbrace: number(before_rbrace, k.before_rbrace) });
        }
        for (lang, inputs) in &self.min_blank {
            let mut values = next.code_style.min_blank(*lang).values();
            for (i, input) in inputs {
                if let Ok(n) = input.read(cx).value().trim().parse::<usize>() {
                    values[*i] = n;
                }
            }
            next.code_style.set_min_blank(*lang, MinBlankLines::from_values(values));
        }
        for (style, [names, members, packages]) in &self.star_imports {
            let stars = next.code_style.star_imports(*style);
            let number = |input: &Entity<InputState>, or: usize| input.read(cx).value().trim().parse::<usize>().unwrap_or(or);
            let packages = packages.read(cx).value().split([';', ',', ' ']).map(str::to_owned).collect();
            next.code_style.set_star_imports(*style, StarImports { names: number(names, stars.names), members: number(members, stars.members), packages });
        }
        next.code_style.set_builders(&self.builders.read(cx).value());
        if let Ok(size) = self.font_size.read(cx).value().trim().parse::<f32>() {
            let tenths = (size.clamp(8., 32.) * 10.).round() as u32;
            // A size set here is the one Reset Font Size goes back to.
            if tenths != Settings::get(cx).editor_font_tenths {
                next.editor_font_reset_tenths = None;
            }
            next.editor_font_tenths = tenths;
        }
        next
    }

    /// Whether Apply has anything to do (IntelliJ's `isModified`).
    fn modified(&self, cx: &App) -> bool {
        let mut applied = Settings::get(cx).clone();
        copy_options(&self.edited(cx), &mut applied);
        let mut templates = self.templates.clone();
        if let Some((ix, fields)) = &self.template
            && let Some(template) = templates.user.get_mut(*ix)
        {
            fields.write(template, cx);
        }
        applied != *Settings::get(cx)
            || templates != crate::domain::live_templates::custom()
            || self.keymap_page.read(cx).modified(cx)
            || self.sdk_manager.as_ref().is_some_and(|sdk| sdk.read(cx).modified())
    }

    /// Apply / OK: the draft and the fields into effect.
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.edited(cx);
        // Keep what changed elsewhere meanwhile (tool window sizes, View Options).
        let mut current = Settings::get(cx).clone();
        copy_options(&next, &mut current);
        Settings::update(cx, |s| *s = current.clone());
        self.draft = current;
        crate::theme::refresh(cx);
        self.sync_template(window, cx);
        crate::infra::template_store::save(self.templates.clone());
        self.keymap_page.update(cx, |page, cx| page.apply(cx));
        if let Some(sdk) = &self.sdk_manager {
            sdk.update(cx, |sdk, cx| sdk.apply(window, cx));
        }
        window.refresh();
        cx.notify();
    }

    fn set(&mut self, f: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        f(&mut self.draft);
        cx.notify();
    }
}

/// The options this dialog edits, from the draft onto the live settings.
fn copy_options(from: &Settings, to: &mut Settings) {
    to.dark = from.dark;
    to.theme_follows_system = from.theme_follows_system;
    to.compact = from.compact;
    to.reopen_projects = from.reopen_projects;
    to.confirm_exit = from.confirm_exit;
    to.add_new_files = from.add_new_files;
    to.sync_on_activation = from.sync_on_activation;
    to.sync_in_background = from.sync_in_background;
    to.staging_area = from.staging_area;
    to.update_method = from.update_method;
    to.update_shelve = from.update_shelve;
    to.sync_branches = from.sync_branches;
    to.update_dialog = from.update_dialog;
    to.auto_update_on_push_rejected = from.auto_update_on_push_rejected;
    to.warn_crlf = from.warn_crlf;
    to.commit_subject_limit = from.commit_subject_limit;
    to.warn_detached_head = from.warn_detached_head;
    to.non_modal_commit = from.non_modal_commit;
    to.large_file_mb = from.large_file_mb;
    to.console_buffer_kb = from.console_buffer_kb;
    to.cherry_pick_suffix = from.cherry_pick_suffix;
    to.commit_push_dialog = from.commit_push_dialog;
    to.commit_push_dialog_protected_only = from.commit_push_dialog_protected_only;
    to.editor_font_tenths = from.editor_font_tenths;
    to.editor_font_reset_tenths = from.editor_font_reset_tenths;
    to.protected_branches = from.protected_branches.clone();
    to.sign_off = from.sign_off;
    to.run_hooks = from.run_hooks;
    to.cleanup_message = from.cleanup_message;
    to.fetch_interval_minutes = from.fetch_interval_minutes;
    to.git_executable = from.git_executable.clone();
    to.use_credential_helper = from.use_credential_helper;
    to.use_language_servers = from.use_language_servers;
    to.compile_on_save = from.compile_on_save;
    to.gradle_jdk = from.gradle_jdk.clone();
    to.gradle_distribution = from.gradle_distribution.clone();
    to.gradle_user_home = from.gradle_user_home.clone();
    to.gradle_offline = from.gradle_offline;
    to.language_servers = from.language_servers.clone();
    to.diff.soft_wrap = from.diff.soft_wrap;
    to.diff.show_line_numbers = from.diff.show_line_numbers;
    to.diff.show_whitespaces = from.diff.show_whitespaces;
    to.diff.show_indent_guides = from.diff.show_indent_guides;
    to.diff.show_gutter_icons = from.diff.show_gutter_icons;
    to.diff.tab_close_button = from.diff.tab_close_button;
    to.diff.tab_mark_modified = from.diff.tab_mark_modified;
    to.diff.tab_multiple_rows = from.diff.tab_multiple_rows;
    to.diff.tab_limit = from.diff.tab_limit;
    to.code_style = from.code_style.clone();
    to.diff.optimize_imports_java = from.diff.optimize_imports_java;
    to.diff.optimize_imports_kotlin = from.diff.optimize_imports_kotlin;
    to.diff.refactor_in_editor = from.diff.refactor_in_editor;
    to.diff.quick_doc_on_hover = from.diff.quick_doc_on_hover;
    to.diff.fold_android_strings = from.diff.fold_android_strings;
    to.diff.smart_home = from.diff.smart_home;
    to.diff.pair_brackets = from.diff.pair_brackets;
    to.diff.pair_quotes = from.diff.pair_quotes;
    to.diff.smart_indent = from.diff.smart_indent;
    to.diff.surround_selection = from.diff.surround_selection;
    to.diff.tab_out = from.diff.tab_out;
    to.diff.insert_pair_brace = from.diff.insert_pair_brace;
    to.diff.kotlin_data_class_val = from.diff.kotlin_data_class_val;
    to.diff.smart_end = from.diff.smart_end;
    to.diff.completion_match_case = from.diff.completion_match_case;
    to.diff.completion_match_all_letters = from.diff.completion_match_all_letters;
    to.diff.unindent_on_backspace = from.diff.unindent_on_backspace;
    to.diff.reformat_on_paste = from.diff.reformat_on_paste;
    to.diff.xml_closing_tag = from.diff.xml_closing_tag;
    to.diff.xml_auto_close_tag = from.diff.xml_auto_close_tag;
    to.diff.xml_attribute_quotes = from.diff.xml_attribute_quotes;
    to.diff.xml_sync_tags = from.diff.xml_sync_tags;
    to.diff.sticky_lines = from.diff.sticky_lines;
    to.diff.sticky_lines_limit = from.diff.sticky_lines_limit;
    to.diff.tooltip_delay_ms = from.diff.tooltip_delay_ms;
    to.diff.sticky_lines_off = from.diff.sticky_lines_off.clone();
    to.disabled_intentions = from.disabled_intentions.clone();
    to.project.preview_tab = from.project.preview_tab;
}

/// A row of the page tree: a group (a page itself or not) or an indented page.
fn tree_row(id: SharedString, label: &str, indent: f32, selected: bool, page: bool, palette: &crate::theme::Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(24.))
        .flex()
        .items_center()
        .pl(px(6. + indent))
        .rounded(px(3.))
        .text_sm()
        .text_color(if page { palette.text } else { palette.text_secondary })
        .cursor_pointer()
        .when(selected, |el| el.bg(palette.selection))
        .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
        .child(label.to_owned())
}

fn all_pages() -> impl Iterator<Item = Page> {
    TREE.iter().flat_map(|(_, page, pages)| page.iter().copied().chain(pages.iter().copied()))
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let query = self.query(cx);
        let entity = cx.entity();
        let mut tree = v_flex().gap_px();
        for (ix, (group, page, pages)) in TREE.iter().enumerate() {
            let shown: Vec<Page> = pages.iter().copied().filter(|p| p.matches(&query)).collect();
            let own = page.filter(|p| p.matches(&query));
            if own.is_none() && shown.is_empty() {
                continue;
            }
            let target = own.or(shown.first().copied());
            let selected = own.is_some_and(|p| p == self.page);
            let entity_group = entity.clone();
            tree = tree.child(
                tree_row(SharedString::from(format!("settings-group-{ix}")), group, 0., selected, own.is_some(), &palette).on_click(move |_, _, cx| {
                    if let Some(page) = target {
                        entity_group.update(cx, |this, cx| {
                            this.page = page;
                            cx.notify();
                        })
                    }
                }),
            );
            for page in pages.iter().copied() {
                let found = shown.contains(&page);
                // A page whose own pages match stays, grayed, over them.
                let over_found = shown.iter().any(|p| page.is_above(*p));
                if !found && !over_found {
                    continue;
                }
                let entity = entity.clone();
                let indent = 16. * (1 + page.depth()) as f32;
                tree = tree.child(
                    tree_row(SharedString::from(format!("settings-page-{page:?}")), page.name(), indent, page == self.page, found, &palette).on_click(move |_, _, cx| {
                        if found {
                            entity.update(cx, |this, cx| {
                                this.page = page;
                                cx.notify();
                            })
                        }
                    }),
                );
            }
        }
        let nothing = !all_pages().any(|p| p.matches(&query));
        let content: AnyElement = if nothing {
            div().text_sm().text_color(palette.text_secondary).child("Nothing found").into_any_element()
        } else {
            match self.page {
                Page::Appearance => self.appearance(&query, cx).into_any_element(),
                Page::System => self.system(&query, cx).into_any_element(),
                Page::Keymap => self.keymap_page.clone().into_any_element(),
                Page::EditorGeneral => self.editor_general(&query, cx).into_any_element(),
                Page::EditorAppearance => self.editor_appearance(&query, cx).into_any_element(),
                Page::Console => self.console_page(&query, cx).into_any_element(),
                Page::CodeEditing => self.code_editing(&query, cx).into_any_element(),
                Page::AutoImport => self.auto_import(&query, cx).into_any_element(),
                Page::CodeCompletion => self.code_completion(&query, cx).into_any_element(),
                Page::CodeFolding => self.code_folding(&query, cx).into_any_element(),
                Page::EditorFont => self.editor_font(&query, cx).into_any_element(),
                Page::GutterIcons => self.gutter_icons(&query, cx).into_any_element(),
                Page::SmartKeys => self.smart_keys(&query, cx).into_any_element(),
                Page::HtmlCss => self.html_css(&query, cx).into_any_element(),
                Page::EditorTabs => self.editor_tabs(&query, cx).into_any_element(),
                Page::CodeStyle => self.code_style_page(&query, cx).into_any_element(),
                Page::Commit => self.commit_page(&query, cx).into_any_element(),
                Page::Confirmation => self.confirmation_page(&query, cx).into_any_element(),
                Page::Mappings => match &self.mappings {
                    Some(view) => view.clone().into_any_element(),
                    None => div().text_sm().text_color(palette.text_secondary).child("Open a project to map its directories").into_any_element(),
                },
                Page::Git => self.git_page(&query, window, cx).into_any_element(),
                Page::GitHub => self.github.clone().into_any_element(),
                Page::GitLab => self.gitlab.clone().into_any_element(),
                Page::Languages => self.languages(&query, cx).into_any_element(),
                Page::Gradle => self.gradle_page(&query, cx).into_any_element(),
                Page::AndroidSdk => {
                    let project = self.project_root.clone();
                    self.sdk_manager.get_or_insert_with(|| cx.new(|cx| crate::ui::sdk_manager::SdkManagerView::new(project, window, cx))).clone().into_any_element()
                }
                Page::LiveTemplates => self.live_templates_page(&query, cx).into_any_element(),
                Page::Intentions => self.intentions_page(&query, cx).into_any_element(),
                Page::Compiler => v_flex()
                    .gap_2()
                    .child(self.check(
                        "settings-compile-on-save",
                        "Compile on save (Kotlin and Java files: the Gradle module compiles in the background and its errors show in the editor)",
                        self.draft.compile_on_save,
                        &query,
                        |s, v| s.compile_on_save = v,
                        cx,
                    ))
                    .into_any_element(),
            }
        };
        h_flex()
            // Esc with a filter typed clears it first, as IntelliJ's
            // `SettingsEditor.cancel`; the next one closes.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Escape, window, cx| {
                if !this.search.read(cx).value().is_empty() {
                    this.search.update(cx, |search, cx| search.set_value("", window, cx));
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .h(px(560.))
            .items_start()
            .gap_3()
            .child(
                v_flex()
                    .w(px(210.))
                    .h_full()
                    .gap_2()
                    .pr_2()
                    .border_r_1()
                    .border_color(palette.border)
                    .child(Input::new(&self.search).small().cleanable(true))
                    .child(div().id("settings-tree").flex_1().min_h_0().overflow_y_scrollbar().child(tree)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap_2()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(palette.text).child(if nothing { String::new() } else { self.page.path() }))
                    .child(div().id("settings-content").flex_1().min_h_0().overflow_y_scrollbar().pr_2().child(content)),
            )
    }
}

// The pages.
impl SettingsView {
    /// The Gradle JDK dropdown's "Download JDK…": the panel under the
    /// build's row; the JDK it installs becomes the build's Gradle JDK.
    fn open_jdk_download(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::jdk_download_panel::{JdkDownloadEvent, JdkDownloadPanel};
        let panel = cx.new(|cx| JdkDownloadPanel::new(window, cx));
        let build_key = key.clone();
        let subscription = cx.subscribe(&panel, move |this, _, event: &JdkDownloadEvent, cx| {
            if let JdkDownloadEvent::Installed(home) = event {
                if let Ok(jdk) = crate::infra::jdk_discovery::check(home) {
                    this.draft.gradle_jdk.insert(build_key.clone(), jdk.home.to_string_lossy().into_owned());
                    if !this.jdks.iter().any(|j| j.home == jdk.home) {
                        this.jdks.push(jdk);
                    }
                }
            }
            this.jdk_download = None;
            cx.notify();
        });
        self.jdk_download = Some((key, panel, subscription));
        cx.notify();
    }

    /// Build Tools › Gradle: each build's Gradle JDK, as Android Studio's
    /// dropdown offers them.
    fn gradle_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::domain::jdk::{pick, GradleJdk, Jdk, JdkSource};
        let palette = cx.palette().clone();
        let mut page = v_flex().gap_3().text_sm().child(
            v_flex()
                .gap_1()
                .child(self.section("General Settings", cx))
                .child(self.row("Gradle user home:", query, div().w(px(420.)).child(Input::new(&self.gradle_user_home).small()), cx))
                .child(self.check("settings-gradle-offline", "Offline work (builds and syncs run with --offline: only what is in the Gradle caches)", self.draft.gradle_offline, query, |s, v| s.gradle_offline = v, cx)),
        );
        if self.gradle_builds.is_empty() {
            return page.child(div().text_color(palette.text_secondary).child("The project has no Gradle build."));
        }
        let env = crate::infra::jdk_discovery::Env::current();
        for (ix, build) in self.gradle_builds.iter().enumerate() {
            let key = crate::domain::diagnostics::file_key(build);
            let setting = self.draft.gradle_jdk.get(&key).map(|k| GradleJdk::from_key(k)).unwrap_or_default();
            // This build's choices: its own GRADLE_LOCAL_JAVA_HOME, then the machine's.
            let found: Vec<Jdk> = crate::infra::jdk_discovery::discover(&env, Some(build));
            let mut choices: Vec<Jdk> = found.clone();
            for jdk in &self.jdks {
                if !choices.iter().any(|c| c.home == jdk.home) {
                    choices.push(jdk.clone());
                }
            }
            let picked = pick(&setting, &choices).cloned();
            let current = match (&setting, &picked) {
                (GradleJdk::Auto, Some(jdk)) => format!("Detect automatically: {}", jdk.short_label()),
                (GradleJdk::Auto, None) => "Detect automatically".into(),
                (_, Some(jdk)) => jdk.short_label(),
                (GradleJdk::Path(p), None) => format!("{}  (not found)", p.display()),
                (other, None) => format!("{}  (not set)", other.key().trim_start_matches('#')),
            };
            let view = cx.entity();
            let (menu_choices, menu_key, menu_setting) = (choices.clone(), key.clone(), setting.clone());
            let picker = Button::new(("gradle-jdk", ix))
                .outline()
                .small()
                .label(current)
                .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                .dropdown_menu(move |mut menu, _, _| {
                    let set = |value: GradleJdk| {
                        let (view, key) = (view.clone(), menu_key.clone());
                        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            view.update(cx, |this, cx| {
                                match &value {
                                    GradleJdk::Auto => this.draft.gradle_jdk.remove(&key),
                                    other => this.draft.gradle_jdk.insert(key.clone(), other.key()),
                                };
                                cx.notify();
                            })
                        }
                    };
                    menu = menu.item(PopupMenuItem::new("Detect automatically").checked(menu_setting == GradleJdk::Auto).on_click(set(GradleJdk::Auto)));
                    for jdk in &menu_choices {
                        let value = match jdk.source {
                            JdkSource::ProjectLocal => GradleJdk::ProjectLocal,
                            JdkSource::JavaHome => GradleJdk::JavaHome,
                            _ => GradleJdk::Path(jdk.home.clone()),
                        };
                        let checked = value == menu_setting;
                        menu = menu.item(PopupMenuItem::new(jdk.label()).checked(checked).on_click(set(value)));
                    }
                    let (download_view, download_key) = (view.clone(), menu_key.clone());
                    menu = menu.separator().item(PopupMenuItem::new("Download JDK…").on_click(move |_, window, cx| {
                        let key = download_key.clone();
                        download_view.update(cx, |this, cx| this.open_jdk_download(key, window, cx));
                    }));
                    let (view, key) = (view.clone(), menu_key.clone());
                    menu.item(PopupMenuItem::new("Add JDK…").on_click(move |_, window, cx| {
                        let paths = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Select JDK Home".into()) });
                        let (view, key) = (view.clone(), key.clone());
                        window
                            .spawn(cx, async move |cx| {
                                let Ok(Ok(Some(paths))) = paths.await else { return };
                                let Some(home) = paths.into_iter().next() else { return };
                                let checked = crate::infra::jdk_discovery::check(&home);
                                let _ = view.update(cx, |this, cx| {
                                    match checked {
                                        Ok(jdk) => {
                                            this.draft.gradle_jdk.insert(key, jdk.home.to_string_lossy().into_owned());
                                            if !this.jdks.iter().any(|j| j.home == jdk.home) {
                                                this.jdks.push(jdk);
                                            }
                                        }
                                        Err(e) => this.git_test = Some(Err(e)),
                                    }
                                    cx.notify();
                                });
                            })
                            .detach();
                    }))
                });
            let name = build.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| build.display().to_string());
            page = page.child(
                v_flex()
                    .gap_1()
                    .child(self.section("Gradle Projects", cx).when(ix > 0, |el| el.invisible()))
                    .child(h_flex().gap_2().child(div().font_weight(FontWeight::SEMIBOLD).child(name)).child(div().text_color(palette.text_secondary).child(build.display().to_string())))
                    .child(self.distribution_row(ix, build, query, cx))
                    .child(self.row("Gradle JDK:", query, picker, cx))
                    .children(self.jdk_download.as_ref().filter(|(k, ..)| *k == key).map(|(_, panel, _)| panel.clone()))
                    .children(picked.as_ref().map(|jdk| div().text_xs().text_color(palette.text_secondary).child(jdk.home.display().to_string())))
                    .when(picked.is_none(), |el| {
                        el.child(div().text_color(palette.status_conflict).child("No JDK found. Install Android Studio or a JDK 17 or newer, set JAVA_HOME, or choose Add JDK…"))
                    }),
            );
        }
        if let Some(Err(e)) = &self.git_test {
            page = page.child(div().text_color(palette.status_conflict).child(e.clone()));
        }
        page
    }

    /// A build's "Distribution": its wrapper (with the Gradle version it
    /// downloads) or a Gradle installed in a folder.
    fn distribution_row(&self, ix: usize, build: &std::path::Path, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let key = crate::domain::diagnostics::file_key(build);
        let local = self.draft.gradle_distribution.contains_key(&key);
        let wrapper = match crate::infra::gradle::wrapper_version(build) {
            Some(version) => format!("Wrapper (Gradle {version})"),
            None => "Wrapper (no gradle-wrapper.properties: gradle on the PATH)".to_owned(),
        };
        let view = cx.entity();
        let (menu_key, menu_wrapper) = (key.clone(), wrapper.clone());
        let picker = Button::new(("gradle-distribution", ix))
            .outline()
            .small()
            .label(if local { "Specified location".to_owned() } else { wrapper })
            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
            .dropdown_menu(move |menu, _, _| {
                let (a, b) = ((view.clone(), menu_key.clone()), (view.clone(), menu_key.clone()));
                menu.item(PopupMenuItem::new(menu_wrapper.clone()).checked(!local).on_click(move |_, _, cx| {
                    a.0.update(cx, |this, cx| this.set(|s| drop(s.gradle_distribution.remove(&a.1)), cx));
                }))
                .item(PopupMenuItem::new("Specified location").checked(local).on_click(move |_, _, cx| {
                    b.0.update(cx, |this, cx| this.set(|s| { s.gradle_distribution.entry(b.1.clone()).or_default(); }, cx));
                }))
            });
        let input = self.gradle_homes.get(ix).cloned();
        let home = input.as_ref().map(|i| i.read(cx).value().trim().to_owned()).unwrap_or_default();
        let missing = local && !home.is_empty() && !crate::infra::gradle::local_gradle(std::path::Path::new(&home)).is_file();
        v_flex()
            .gap_1()
            .child(self.row("Distribution:", query, picker, cx))
            .when_some(input.filter(|_| local), |el, input| el.child(div().pl_6().w(px(480.)).child(Input::new(&input).small())))
            .when(missing, |el| el.child(div().pl_6().text_color(cx.palette().status_conflict).child("No bin/gradle in this folder.")))
    }

    /// Settings › Editor › Live Templates, as Android Studio's page: the
    /// person's templates ("User", + and −) and the built-in ones by group
    /// (Kotlin, Java), each with a checkbox that turns it on or off; the
    /// selected template of the person's is edited below the list.
    fn live_templates_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::domain::live_templates::builtin_groups;
        let palette = cx.palette().clone();
        let view = cx.entity();
        let selected = self.template.as_ref().map(|(ix, _)| *ix);
        let mut page = v_flex().gap_1().text_sm().child(
            div().text_color(palette.text_secondary).child("Type an abbreviation in a Kotlin or Java file and press Tab; Tab and Enter then move through the template's variables."),
        );
        let (add, add_group, remove, import, export) = (view.clone(), view.clone(), view.clone(), view.clone(), view.clone());
        let group_selected = self.templates.group_names().contains(&self.template_group);
        page = page.child(
            h_flex()
                .gap_1()
                .child(Button::new("live-template-add").icon(Icon::new(icons::ADD).xsmall()).ghost().xsmall().tooltip("Add").dropdown_menu(move |menu, _, _| {
                    let (template, group) = (add.clone(), add_group.clone());
                    menu.item(PopupMenuItem::new("1. Live Template").on_click(move |_, window, cx| template.update(cx, |this, cx| this.add_template(window, cx))))
                        .item(PopupMenuItem::new("2. Template Group…").on_click(move |_, window, cx| group.update(cx, |this, cx| this.start_new_group(window, cx))))
                }))
                .child(Button::new("live-template-remove").icon(Icon::new(icons::REMOVE).xsmall()).ghost().xsmall().tooltip("Remove").disabled(selected.is_none() && !group_selected).on_click(
                    move |_, window, cx| remove.update(cx, |this, cx| this.remove_template(window, cx)),
                ))
                .child(div().flex_1())
                .child(Button::new("live-template-import").label("Import…").ghost().xsmall().tooltip("Import IntelliJ / Android Studio template files (.xml)").on_click(move |_, window, cx| {
                    import.update(cx, |this, cx| this.import_templates(window, cx))
                }))
                .child(Button::new("live-template-export").label("Export…").ghost().xsmall().tooltip("Export the selected group as an IntelliJ template file").disabled(!group_selected).on_click(move |_, window, cx| {
                    export.update(cx, |this, cx| this.export_templates(window, cx))
                })),
        );
        if let Some(note) = &self.template_note {
            page = page.child(div().pl_1().text_xs().text_color(palette.text_secondary).child(note.clone()));
        }
        if let Some(name) = &self.new_group {
            let (ok, cancel) = (view.clone(), view.clone());
            page = page.child(
                h_flex()
                    .gap_2()
                    .child("Template group name:")
                    .child(div().w(px(200.)).child(Input::new(name).small()))
                    .child(Button::new("live-template-group-ok").label("OK").primary().xsmall().on_click(move |_, window, cx| ok.update(cx, |this, cx| this.create_group(window, cx))))
                    .child(Button::new("live-template-group-cancel").label("Cancel").outline().xsmall().on_click(move |_, _, cx| {
                        cancel.update(cx, |this, cx| {
                            this.new_group = None;
                            cx.notify();
                        })
                    })),
            );
        }
        for (g, group) in self.templates.group_names().into_iter().enumerate() {
            let select_group = view.clone();
            let name = group.clone();
            let count = self.templates.user.iter().filter(|t| t.group_name() == group).count();
            page = page.child(
                h_flex()
                    .id(("live-template-group", g))
                    .gap_2()
                    .px_1()
                    .rounded(px(3.))
                    .when(selected.is_none() && self.template_group == group, |el| el.bg(palette.selection))
                    .on_click(move |_, window, cx| {
                        let name = name.clone();
                        select_group.update(cx, |this, cx| {
                            this.select_template(None, window, cx);
                            this.template_group = name;
                            cx.notify();
                        })
                    })
                    .child(self.section_owned(group.clone(), cx))
                    .child(div().pt_2().text_xs().text_color(palette.text_secondary).child(if count == 0 { "empty: + adds a template".to_owned() } else { count.to_string() })),
            );
            for (ix, t) in self.templates.user.iter().enumerate().filter(|(_, t)| t.group_name() == group) {
                let (toggle, select) = (view.clone(), view.clone());
                page = page.child(
                    h_flex()
                        .id(("live-template-user", ix))
                        .gap_3()
                        .px_1()
                        .rounded(px(3.))
                        .when(selected == Some(ix), |el| el.bg(palette.selection))
                        .on_click(move |_, window, cx| select.update(cx, |this, cx| this.select_template(Some(ix), window, cx)))
                        .child(Checkbox::new(("live-template-on", ix)).checked(t.enabled).on_change(move |v, _, cx| {
                            let v = *v;
                            toggle.update(cx, |this, cx| {
                                if let Some(t) = this.templates.user.get_mut(ix) {
                                    t.enabled = v;
                                }
                                cx.notify();
                            })
                        }))
                        .child(self.found(&t.abbreviation, query, cx).w(px(90.)).font_family(gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone()).child(t.abbreviation.clone()))
                        .child(self.found(&t.description, query, cx).text_color(palette.text_secondary).child(t.description.clone())),
                );
                if selected == Some(ix) {
                    if let Some((_, fields)) = &self.template {
                        page = page.child(self.template_editor(fields, cx));
                    }
                }
            }
        }
        for (kotlin, (group, templates)) in builtin_groups(true).map(|g| (true, g)).chain(builtin_groups(false).map(|g| (false, g))) {
            page = page.child(self.section(group, cx));
            for (ix, t) in templates.iter().enumerate() {
                let on = self.templates.is_enabled(kotlin, &t.name);
                let (toggle, name) = (view.clone(), t.name.to_string());
                page = page.child(
                    h_flex()
                        .gap_3()
                        .px_1()
                        .child(Checkbox::new((SharedString::from(format!("live-template-{group}")), ix)).checked(on).on_change(move |v, _, cx| {
                            let (v, key) = (*v, CustomTemplates::key(kotlin, &name));
                            toggle.update(cx, |this, cx| {
                                this.templates.disabled.retain(|k| *k != key);
                                if !v {
                                    this.templates.disabled.push(key);
                                }
                                cx.notify();
                            })
                        }))
                        .child(self.found(&t.name, query, cx).w(px(90.)).font_family(gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone()).child(t.name.to_string()))
                        .child(self.found(&t.description, query, cx).text_color(palette.text_secondary).child(t.description.to_string())),
                );
            }
        }
        page
    }

    /// The selected template's Abbreviation, Description, Template text,
    /// its variables' default values, and where it applies.
    fn template_editor(&self, fields: &TemplateFields, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::domain::live_templates::Context as Where;
        let palette = cx.palette().clone();
        let Some((ix, _)) = &self.template else { return div().into_any_element() };
        let Some(t) = self.templates.user.get(*ix) else { return div().into_any_element() };
        let label = |text: &'static str| div().w(px(110.)).child(text);
        let mut contexts = v_flex().gap_1().child(div().text_color(palette.text_secondary).child("Applicable in:"));
        let groups: [(&'static str, bool, &[(Where, &'static str)]); 2] = [
            ("Kotlin", true, &[(Where::Statement, "Statement"), (Where::Expression, "Expression"), (Where::Class, "Class"), (Where::TopLevel, "Top-level"), (Where::Object, "Object declaration"), (Where::Comment, "Comment")]),
            ("Java", false, &[(Where::Statement, "Statement"), (Where::Expression, "Expression"), (Where::Class, "Declaration"), (Where::Comment, "Comment")]),
        ];
        for (group, kotlin, places) in groups {
            let ticked = if kotlin { &t.kotlin } else { &t.java };
            let mut row = h_flex().gap_3().child(div().w(px(60.)).child(group));
            for (n, (place, name)) in places.iter().enumerate() {
                let (view, place) = (cx.entity(), *place);
                let id = (if kotlin { "live-template-ctx-kotlin" } else { "live-template-ctx-java" }, n);
                row = row.child(Checkbox::new(id).label(*name).checked(ticked.contains(&place)).on_change(move |v, _, cx| {
                    let v = *v;
                    view.update(cx, |this, cx| {
                        let ix = this.template.as_ref().map(|(ix, _)| *ix);
                        if let Some(t) = ix.and_then(|ix| this.templates.user.get_mut(ix)) {
                            let list = if kotlin { &mut t.kotlin } else { &mut t.java };
                            list.retain(|c| *c != place);
                            if v {
                                list.push(place);
                            }
                        }
                        cx.notify();
                    })
                }));
            }
            contexts = contexts.child(row);
        }
        let mut variables = v_flex().gap_1();
        if !fields.defaults.is_empty() {
            let head = |w: f32, t: &'static str| div().w(px(w)).text_color(palette.text_secondary).child(t);
            variables = variables.child(h_flex().gap_2().child(head(110., "Name")).child(head(260., "Expression")).child(head(200., "Default value")).child(head(110., "Skip if defined")));
        }
        for (n, (name, expression, input)) in fields.defaults.iter().enumerate() {
            // An expression the editor can't work out is marked.
            let text = expression.read(cx).value().to_string();
            let unknown = !text.trim().is_empty() && crate::domain::live_templates::parse_expression(&text).is_none();
            variables = variables.child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(110.)).font_family(gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone()).child(format!("${name}$")))
                    .child(div().w(px(260.)).child(Input::new(expression).small()))
                    .child(div().w(px(200.)).child(Input::new(input).small()))
                    .child(div().w(px(110.)).child({
                        let (view, ix, name) = (cx.entity(), *ix, name.clone());
                        Checkbox::new(("live-template-skip", n)).checked(t.skip.contains(&name)).on_change(move |v, _, cx| {
                            let v = *v;
                            view.update(cx, |this, cx| {
                                if let Some(t) = this.templates.user.get_mut(ix) {
                                    t.skip.retain(|s| *s != name);
                                    if v {
                                        t.skip.push(name.clone());
                                    }
                                }
                                cx.notify();
                            })
                        })
                    }))
                    .when(unknown, |el| el.child(div().text_xs().text_color(palette.status_deleted).child("Not supported"))),
            );
        }
        if !fields.defaults.is_empty() {
            variables = variables.child(div().text_xs().text_color(palette.text_secondary).child(
                "Expressions: className(), methodName(), methodParameters(), suggestIndexName(), variableOfType(\"Type\"), arrayVariable(), componentTypeOf(V), typeParameterOf(V, n), subtypes(typeOfVariable(V)), suggestVariableName(T), date(\"yyyy-MM-dd\"), time(), user(), fileName(), fileNameWithoutExtension(), currentPackage(), lineNumber(), clipboard(), enum(\"a\", \"b\"), camelCase(V), capitalize(V), decapitalize(V), snakeCase(V), lowercaseAndDash(V), capitalizeAndUnderscore(V), spaceSeparated(V), concat(…), substringBefore(S, \".\"), regularExpression(S, \"pattern\", \"replacement\"), firstWord(S), spacesToUnderscores(S), underscoresToSpaces(S), underscoresToCamelCase(S), qualifiedClassName(), expectedType(), lineCommentStart(), blockCommentStart(), blockCommentEnd(), \"text\", or another variable's NAME; calls nest (capitalize(fileNameWithoutExtension())). The default value is used when the expression gives nothing; Skip if defined doesn't stop at a variable whose expression gives a value.",
            ));
        }
        v_flex()
            .gap_2()
            .my_2()
            .p_2()
            .border_1()
            .border_color(palette.border)
            .rounded(px(4.))
            .child(h_flex().gap_2().child(label("Abbreviation:")).child(div().w(px(160.)).child(Input::new(&fields.abbreviation).small())).child(div().w(px(20.))).child("Group:").child({
                let (view, ix, groups) = (cx.entity(), *ix, self.templates.group_names());
                Button::new("live-template-group-pick").outline().xsmall().label(t.group_name().to_owned()).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu(move |mut menu, _, _| {
                    for group in &groups {
                        let (view, group) = (view.clone(), group.clone());
                        menu = menu.item(PopupMenuItem::new(group.clone()).on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                if let Some(t) = this.templates.user.get_mut(ix) {
                                    t.group = if group == crate::domain::live_templates::USER_GROUP { String::new() } else { group.clone() };
                                    this.template_group = group.clone();
                                }
                                cx.notify();
                            })
                        }));
                    }
                    menu
                })
            }))
            .child(h_flex().gap_2().child(label("Description:")).child(div().flex_1().child(Input::new(&fields.description).small())))
            .child(v_flex().gap_1().child("Template text:").child(Textarea::new(&fields.text).font_family(gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone())))
            .child(div().text_xs().text_color(palette.text_secondary).child("$NAME$ is a variable Tab moves through; $END$ is where the caret ends; $SELECTION$ is the selected text (Surround With)."))
            .child(variables)
            .child(contexts)
            .into_any_element()
    }

    fn add_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::live_templates::{Context as Where, UserTemplate};
        self.sync_template(window, cx);
        let n = (1..).find(|n| !self.templates.user.iter().any(|t| t.abbreviation == format!("abbr{n}"))).unwrap_or(1);
        self.templates.user.push(UserTemplate {
            abbreviation: format!("abbr{n}"),
            text: "$END$".into(),
            kotlin: vec![Where::Statement],
            java: vec![Where::Statement],
            enabled: true,
            group: if self.template_group == crate::domain::live_templates::USER_GROUP { String::new() } else { self.template_group.clone() },
            ..Default::default()
        });
        self.select_template(Some(self.templates.user.len() - 1), window, cx);
    }

    fn remove_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, _)) = self.template.take() else {
            // A group selected: it goes with its templates.
            let group = std::mem::replace(&mut self.template_group, crate::domain::live_templates::USER_GROUP.to_owned());
            self.templates.user.retain(|t| t.group_name() != group);
            self.templates.groups.retain(|g| *g != group);
            cx.notify();
            return;
        };
        if ix < self.templates.user.len() {
            self.templates.user.remove(ix);
        }
        let next = (!self.templates.user.is_empty()).then(|| ix.min(self.templates.user.len() - 1));
        self.select_template(next, window, cx);
    }

    /// + › Template Group…: asks for the name in the page.
    fn start_new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |s, cx| s.focus(window, cx));
        self.new_group = Some(input);
        cx.notify();
    }

    fn create_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = &self.new_group else { return };
        let name = input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        if !self.templates.group_names().contains(&name) {
            self.templates.groups.push(name.clone());
        }
        self.new_group = None;
        self.select_template(None, window, cx);
        self.template_group = name;
        cx.notify();
    }

    /// Import…: IntelliJ template files (`templates/*.xml` of an Android
    /// Studio settings folder), each into its group.
    fn import_templates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Import Live Templates".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let picked = match paths.await {
                Ok(Ok(Some(picked))) => picked,
                Ok(Err(e)) => {
                    this.update(cx, |this, cx| {
                        this.template_note = Some(format!("Cannot open the file chooser: {e}"));
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                _ => return,
            };
            this.update_in(cx, |this, window, cx| {
                this.sync_template(window, cx);
                let mut notes = Vec::new();
                for path in picked {
                    let read = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| crate::domain::template_xml::import(&text));
                    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    match read {
                        Ok(templates) => {
                            notes.push(format!("{file}: {} template{}", templates.len(), if templates.len() == 1 { "" } else { "s" }));
                            this.templates.user.extend(templates);
                        }
                        Err(e) => notes.push(format!("{file}: {e}")),
                    }
                }
                this.template_note = Some(format!("Imported {}", notes.join("; ")));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Export…: the selected group as an IntelliJ template file.
    fn export_templates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_template(window, cx);
        let group = match &self.template {
            Some((ix, _)) => self.templates.user.get(*ix).map(|t| t.group_name().to_owned()).unwrap_or_else(|| self.template_group.clone()),
            None => self.template_group.clone(),
        };
        let templates: Vec<_> = self.templates.user.iter().filter(|t| t.group_name() == group).cloned().collect();
        let xml = crate::domain::template_xml::export(&group, &templates);
        let name = format!("{group}.xml");
        let target = cx.prompt_for_new_path(&crate::ui::running_devices::default_save_dir(), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = crate::ui::running_devices::chosen_path(target.await, &name) else { return };
            let note = match std::fs::write(&path, xml) {
                Ok(()) => format!("Exported {} template{} of {group} to {}", templates.len(), if templates.len() == 1 { "" } else { "s" }, path.display()),
                Err(e) => format!("Cannot export to {}: {e}", path.display()),
            };
            this.update(cx, |this, cx| {
                this.template_note = Some(note);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Edits one of the person's templates below the list.
    fn select_template(&mut self, ix: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_template(window, cx);
        if let Some(t) = ix.and_then(|ix| self.templates.user.get(ix)) {
            self.template_group = t.group_name().to_owned();
        }
        self.template = ix.and_then(|ix| {
            let t = self.templates.user.get(ix)?.clone();
            let abbreviation = cx.new(|cx| InputState::new(window, cx).default_value(t.abbreviation.clone()));
            let description = cx.new(|cx| InputState::new(window, cx).default_value(t.description.clone()));
            let text = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(t.text.clone()));
            let subscriptions = vec![
                cx.subscribe_in(&abbreviation, window, Self::template_changed),
                cx.subscribe_in(&description, window, Self::template_changed),
                cx.subscribe_in(&text, window, Self::template_changed),
            ];
            let mut fields = TemplateFields { abbreviation, description, text, defaults: Vec::new(), _subscriptions: subscriptions };
            self.default_fields(&mut fields, &t, window, cx);
            Some((ix, fields))
        });
        cx.notify();
    }

    fn template_changed<E>(&mut self, _: &Entity<E>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            self.sync_template(window, cx);
            cx.notify();
        }
    }

    /// A default value field per variable of the text, keeping the ones
    /// already there.
    fn default_fields(&self, fields: &mut TemplateFields, t: &crate::domain::live_templates::UserTemplate, window: &mut Window, cx: &mut Context<Self>) {
        let names = crate::domain::live_templates::variables(&t.text);
        if fields.defaults.iter().map(|(n, _, _)| n).eq(names.iter()) {
            return;
        }
        let mut old = std::mem::take(&mut fields.defaults);
        for name in names {
            let (expression, input) = match old.iter().position(|(n, _, _)| *n == name) {
                Some(at) => {
                    let (_, e, i) = old.remove(at);
                    (e, i)
                }
                None => {
                    let value = |list: &[(String, String)]| list.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone()).unwrap_or_default();
                    let (expression, default) = (value(&t.expressions), value(&t.defaults));
                    let expression = cx.new(|cx| InputState::new(window, cx).placeholder("None").default_value(expression));
                    let input = cx.new(|cx| InputState::new(window, cx).placeholder("None").default_value(default));
                    fields._subscriptions.push(cx.subscribe_in(&expression, window, Self::template_changed));
                    fields._subscriptions.push(cx.subscribe_in(&input, window, Self::template_changed));
                    (expression, input)
                }
            };
            fields.defaults.push((name, expression, input));
        }
    }

    /// The edited template's fields into the draft.
    fn sync_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, mut fields)) = self.template.take() else { return };
        if let Some(t) = self.templates.user.get_mut(ix) {
            fields.write(t, cx);
            let t = t.clone();
            self.default_fields(&mut fields, &t, window, cx);
        }
        self.template = Some((ix, fields));
    }

    fn section_owned(&self, title: String, cx: &App) -> gpui_kit::Div {
        div().pt_2().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(cx.palette().text).child(title)
    }

    fn section(&self, title: &'static str, cx: &App) -> gpui_kit::Div {
        div().pt_2().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(cx.palette().text).child(title)
    }

    /// A label the search found gets the find highlight, as IntelliJ marks it.
    fn found(&self, label: &str, query: &str, cx: &App) -> gpui_kit::Div {
        div().rounded(px(3.)).when(matches(label, query), |el| el.bg(cx.palette().search_match))
    }

    fn check(&self, id: &'static str, label: &'static str, value: bool, query: &str, set: fn(&mut Settings, bool), cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        self.found(label, query, cx).child(Checkbox::new(id).label(label).checked(value).on_change(move |v, _, cx| {
            let v = *v;
            entity.update(cx, |this, cx| this.set(|s| set(s, v), cx))
        }))
    }

    /// Class / Method / Field / Local variable annotations; Java's Enum
    /// constants and Parameter annotations too.
    fn annotation_options(&self, mut page: gpui_kit::Div, query: &str, lang: StyleLang, w: Wrapping, cx: &mut Context<Self>) -> gpui_kit::Div {
        // Three annotations, Enum constants (index 3, Java's), Local variable (4), Parameter (5) and Enum field (6, Java's) annotations.
        let wraps = [w.annotations[0], w.annotations[1], w.annotations[2], w.enum_constants, w.local_annotations, w.param_annotations, w.enum_annotations];
        for (i, label) in ["Class annotations:", "Method annotations:", "Field annotations:", "Enum constants:", "Local variable annotations:", "Parameter annotations:", "Enum field annotations:"].into_iter().enumerate() {
            if lang != StyleLang::Java && (i == 3 || i == 6) {
                continue;
            }
            let view = cx.entity();
            let picker = Button::new(SharedString::from(format!("settings-annotations-{}-{i}", lang.name())))
                .outline()
                .small()
                .label(AnnotationWrap::LABELS[wraps[i].index()])
                .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                .dropdown_menu(move |mut menu, _, _| {
                    for (n, name) in AnnotationWrap::LABELS.into_iter().enumerate() {
                        let view = view.clone();
                        menu = menu.item(PopupMenuItem::new(name).checked(wraps[i].index() == n).on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let mut w = s.code_style.wrapping(lang);
                                        let wrap = AnnotationWrap::from_index(n).unwrap_or_default();
                                        match i {
                                            3 => w.enum_constants = wrap,
                                            4 => w.local_annotations = wrap,
                                            5 => w.param_annotations = wrap,
                                            6 => w.enum_annotations = wrap,
                                            _ => w.annotations[i] = wrap,
                                        }
                                        s.code_style.set_wrapping(lang, w)
                                    },
                                    cx,
                                )
                            })
                        }));
                    }
                    menu
                });
            page = page.child(self.row(label, query, picker, cx));
        }
        page
    }

    /// One Wrap dropdown of `lang`'s Wrapping and Braces: Kotlin's Elvis
    /// expressions, Java's Array initializer, Throws list and the like.
    fn wrap_option(&self, page: gpui_kit::Div, query: &str, label: &'static str, lang: StyleLang, value: Wrap, apply: fn(&mut Wrapping, Wrap), cx: &mut Context<Self>) -> gpui_kit::Div {
        let view = cx.entity();
        // These offer Wrap always too (IntelliJ's WRAP_VALUES).
        let labels: &'static [&'static str] = if matches!(label, "Record components:" | "Throws list:" | "Throws keyword:" | "Deconstruction list:" | "Annotation parameters:" | "Array initializer:" | "'for()' statement:" | "'try-with-resources':" | "Multi-catch types:" | "Extends keyword:" | "'assert' statement:" | "Elvis expressions:") { &Wrap::LABELS_ALWAYS } else { &Wrap::LABELS };
        let picker = Button::new(SharedString::from(format!("settings-wrap-{label}")))
            .outline()
            .small()
            .label(labels[value.index().min(labels.len() - 1)])
            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
            .dropdown_menu(move |mut menu, _, _| {
                for (n, name) in labels.iter().copied().enumerate() {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(name).checked(value.index() == n).on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    let mut w = s.code_style.wrapping(lang);
                                    apply(&mut w, Wrap::from_index_always(n).unwrap_or(Wrap::DoNotWrap));
                                    s.code_style.set_wrapping(lang, w)
                                },
                                cx,
                            )
                        })
                    }));
                }
                menu
            });
        page.child(self.row(label, query, picker, cx))
    }

    /// Java's Binary expressions and Ternary operation: a wrap each, and where the sign goes.
    fn operation_options(&self, mut page: gpui_kit::Div, query: &str, ops: Operations, cx: &mut Context<Self>) -> gpui_kit::Div {
        let lang = StyleLang::Java;
        for (i, label) in ["Binary expressions:", "Ternary operation:"].into_iter().enumerate() {
            let value = if i == 0 { ops.binary } else { ops.ternary };
            let view = cx.entity();
            let picker = Button::new(SharedString::from(format!("settings-ops-wrap-{i}")))
                .outline()
                .small()
                .label(Wrap::LABELS_ALWAYS[value.index()])
                .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                .dropdown_menu(move |mut menu, _, _| {
                    for (n, name) in Wrap::LABELS_ALWAYS.into_iter().enumerate() {
                        let view = view.clone();
                        menu = menu.item(PopupMenuItem::new(name).checked(value.index() == n).on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let mut w = s.code_style.wrapping(lang);
                                        let wrap = Wrap::from_index_always(n).unwrap_or(Wrap::DoNotWrap);
                                        if i == 0 { w.ops.binary = wrap } else { w.ops.ternary = wrap }
                                        s.code_style.set_wrapping(lang, w)
                                    },
                                    cx,
                                )
                            })
                        }));
                    }
                    menu
                });
            page = page.child(self.row(label, query, picker, cx));
            let label = if i == 0 { "Binary expressions: Operation sign on next line" } else { "Ternary operation: '?' and ':' signs on next line" };
            let checked = if i == 0 { ops.binary_sign_next } else { ops.ternary_signs_next };
            let entity = cx.entity();
            page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-ops-sign-{i}"))).label(label).checked(checked).on_change(move |v, _, cx| {
                let v = *v;
                entity.update(cx, |this, cx| {
                    this.set(
                        |s| {
                            let mut w = s.code_style.wrapping(lang);
                            if i == 0 { w.ops.binary_sign_next = v } else { w.ops.ternary_signs_next = v }
                            s.code_style.set_wrapping(lang, w)
                        },
                        cx,
                    )
                })
            })));
        }
        page
    }

    fn row(&self, label: &'static str, query: &str, field: impl IntoElement, cx: &App) -> impl IntoElement {
        h_flex().gap_2().text_sm().child(self.found(label, query, cx).child(label)).child(field)
    }

    fn note(&self, text: &'static str, cx: &App) -> impl IntoElement {
        div().pl_6().text_xs().text_color(cx.palette().text_secondary).child(text)
    }

    /// IntelliJ's Appearance page: a Theme combo with "Sync with OS" beside
    /// it, then the UI Options group.
    fn appearance(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft;
        let (menu_view, sync_view) = (cx.entity(), cx.entity());
        let dark = d.dark;
        let theme = Button::new("settings-theme")
            .outline()
            .small()
            .w(px(180.))
            // As a combo box: the value at the left, the arrow at the right.
            .child(
                h_flex()
                    .flex_1()
                    .justify_between()
                    .child(if dark { "Dark" } else { "Light" })
                    .child(Icon::new(icons::CHEVRON_DOWN).xsmall()),
            )
            .dropdown_menu(move |menu, _, _| {
                let pick = |to_dark: bool| {
                    let view = menu_view.clone();
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        // Choosing a theme stops following the system.
                        view.update(cx, |this, cx| this.set(|s| { s.dark = to_dark; s.theme_follows_system = false; }, cx));
                    }
                };
                // A combo box's popup is at least as wide as it.
                menu.min_w(px(180.))
                    .item(PopupMenuItem::new("Dark").checked(dark).on_click(pick(true)))
                    .item(PopupMenuItem::new("Light").checked(!dark).on_click(pick(false)))
            });
        let sync = Checkbox::new("settings-theme-sync")
            .label("Sync with OS")
            .checked(d.theme_follows_system)
            .on_change(move |v, _, cx| {
                let v = *v;
                sync_view.update(cx, |this, cx| this.set(|s| s.theme_follows_system = v, cx));
            });
        v_flex()
            .gap_2()
            .child(self.row("Theme:", query, h_flex().gap_3().items_center().child(theme).child(sync), cx))
            .child(self.section("UI Options", cx))
            .child(self.check("settings-compact", "Compact mode", d.compact, query, |s, v| s.compact = v, cx))
            .child(self.note("UI elements take up less screen space", cx))
    }

    /// Appearance & Behavior › System Settings: Startup.
    fn system(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft;
        let sync = self.check(
            "settings-sync-on-activation",
            "When switching to the IDE window or opening an editor tab",
            d.sync_on_activation,
            query,
            |s, v| s.sync_on_activation = v,
            cx,
        )
        .into_any_element();
        let background =
            self.check("settings-sync-in-background", "Periodically when the IDE is inactive (experimental)", d.sync_in_background, query, |s, v| s.sync_in_background = v, cx).into_any_element();
        let label = "Sync external changes:";
        let sync_group = v_flex().gap_2().child(self.found(label, query, cx).text_sm().child(label)).child(v_flex().pl_4().gap_2().child(sync).child(background)).into_any_element();
        v_flex()
            .gap_2()
            .child(self.check("settings-reopen-projects", "Reopen projects on startup", d.reopen_projects, query, |s, v| s.reopen_projects = v, cx))
            .child(self.note("Started without a folder, opens the last project and its editor tabs", cx))
            .child(self.check("settings-confirm-exit", "Confirm before exiting the IDE", d.confirm_exit, query, |s, v| s.confirm_exit = v, cx))
            .child(sync_group)
    }

    /// Editor › General: what IntelliJ's own page has of ours; the rest
    /// is on its Appearance and Console pages.
    fn editor_general(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.section("Soft Wraps", cx))
            .child(self.check("settings-soft-wrap", "Soft-wrap", d.soft_wrap, query, |s, v| s.diff.soft_wrap = v, cx))
            .child(self.note("The editor, and the diff and merge viewers", cx))
            .child(self.section("Highlight on Caret Movement", cx))
            .child(self.check("settings-caret-usages", "Highlight usages of element at caret", d.highlight_usages_at_caret, query, |s, v| s.diff.highlight_usages_at_caret = v, cx))
            .child(self.section("Sticky Lines", cx))
            .child(self.check("settings-sticky-lines", "Show sticky lines while scrolling", d.sticky_lines, query, |s, v| s.diff.sticky_lines = v, cx))
            .child(self.sticky_lines_options(query, cx))
    }

    /// Sticky Lines' Maximum number of lines and Languages, as IntelliJ's
    /// `StickyLinesConfigurableUI`: indented, grayed while sticky lines are
    /// off, the languages in three columns by name.
    fn sticky_lines_options(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        let off = !d.sticky_lines;
        let mut langs: Vec<_> = crate::index::lang::Lang::ALL.to_vec();
        langs.sort_by_key(|l| l.name());
        let per_column = langs.len().div_ceil(3);
        let columns = langs.chunks(per_column).map(|column| {
            v_flex().gap_1().w(px(150.)).children(column.iter().map(|&lang| {
                let entity = cx.entity();
                let on = !d.sticky_lines_off.iter().any(|k| k == lang.key());
                self.found(lang.name(), query, cx).child(
                    Checkbox::new(("settings-sticky-lang", lang as usize)).label(lang.name()).checked(on).disabled(off).on_change(move |v, _, cx| {
                        let v = *v;
                        entity.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    s.diff.sticky_lines_off.retain(|k| k != lang.key());
                                    if !v {
                                        s.diff.sticky_lines_off.push(lang.key().to_owned());
                                    }
                                },
                                cx,
                            )
                        })
                    }),
                )
            }))
        });
        v_flex()
            .pl_6()
            .gap_2()
            .when(off, |el| el.opacity(0.5))
            .child(self.row("Maximum number of lines:", query, div().w(px(50.)).child(Input::new(&self.sticky_limit).small().disabled(off)), cx))
            .child(div().text_sm().child("Languages:"))
            .child(h_flex().items_start().gap_4().children(columns))
    }

    /// Editor › General › Appearance.
    fn editor_appearance(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.note("The editor, and the diff and merge viewers", cx))
            .child(self.check("settings-line-numbers", "Show line numbers", d.show_line_numbers, query, |s, v| s.diff.show_line_numbers = v, cx))
            .child(self.check("settings-whitespaces", "Show whitespaces", d.show_whitespaces, query, |s, v| s.diff.show_whitespaces = v, cx))
            .child(self.check("settings-indent-guides", "Show indent guides", d.show_indent_guides, query, |s, v| s.diff.show_indent_guides = v, cx))
            .child(self.section("Code Assistance", cx))
            .child(self.check("settings-code-lens", "Show code lens on scrollbar hover", d.show_code_lens, query, |s, v| s.diff.show_code_lens = v, cx))
    }

    /// Editor › General › Console.
    fn console_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(self.found("Override console cycle buffer size", query, cx).child(
                        Checkbox::new("settings-console-buffer").label("Override console cycle buffer size (1024 KB)").checked(self.draft.console_buffer_kb > 0).on_change({
                            let entity = cx.entity();
                            // The size comes from the field on Apply; 1 marks "on".
                            move |v, _, cx| {
                                let on = *v as u32;
                                entity.update(cx, |this, cx| this.set(|s| s.console_buffer_kb = on, cx))
                            }
                        }),
                    ))
                    .child(div().w(px(80.)).child(Input::new(&self.console_buffer).small().disabled(self.draft.console_buffer_kb == 0)))
                    .child("KB"),
            )
            .child(self.note("How much output the Build, Run and Debug consoles keep; the oldest lines go first", cx))
    }

    fn code_editing(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        v_flex()
            .gap_2()
            .child(self.section("Quick Documentation", cx))
            .child(self.check("settings-quick-doc-hover", "Show quick documentation on hover", self.draft.diff.quick_doc_on_hover, query, |s, v| s.diff.quick_doc_on_hover = v, cx))
            .child(self.section("Refactorings", cx))
            .child(self.row(
                "Specify refactoring options:",
                query,
                RadioGroup::horizontal("settings-refactor-options")
                    .children(["In modal dialogs", "In the editor"])
                    .selected_index(Some(usize::from(self.draft.diff.refactor_in_editor)))
                    .on_change(move |ix, _, cx| {
                        let in_editor = *ix == 1;
                        entity.update(cx, |this, cx| this.set(|s| s.diff.refactor_in_editor = in_editor, cx))
                    }),
                cx,
            ))
            .child(self.note("In the editor, Introduce Variable names the variable where it is declared, every use following", cx))
            .child(self.section("Editor Tooltips", cx))
            .child(self.row("Tooltip delay:", query, h_flex().gap_1().child(div().w(px(60.)).child(Input::new(&self.tooltip_delay).small())).child("ms"), cx))
    }

    /// Editor › Intentions: each intention Alt+Enter offers, by language,
    /// with a checkbox to turn it off.
    fn intentions_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let palette = cx.palette().clone();
        let mut page = v_flex().gap_2().child(self.note("Intentions Alt+Enter offers; unchecked ones aren't listed", cx));
        for language in ["Kotlin", "Java"] {
            page = page.child(self.section(if language == "Kotlin" { "Kotlin" } else { "Java" }, cx));
            for (ix, (_, family, description)) in crate::domain::intentions::FAMILIES.iter().enumerate().filter(|(_, (l, _, _))| *l == language) {
                let key = crate::domain::intentions::family_key(language == "Kotlin", family);
                let on = !self.draft.disabled_intentions.contains(&key);
                let entity = entity.clone();
                page = page.child(
                    h_flex()
                        .gap_3()
                        .child(self.found(family, query, cx).child(Checkbox::new(("settings-intention", ix)).label(*family).checked(on).on_change(move |v, _, cx| {
                            let (v, key) = (*v, key.clone());
                            entity.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        s.disabled_intentions.retain(|k| *k != key);
                                        if !v {
                                            s.disabled_intentions.push(key);
                                        }
                                    },
                                    cx,
                                )
                            })
                        })))
                        .child(div().text_xs().text_color(palette.text_secondary).child(*description)),
                );
            }
        }
        page
    }

    fn auto_import(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.section("Java", cx))
            .child(self.check("settings-optimize-java", "Optimize imports on the fly", d.optimize_imports_java, query, |s, v| s.diff.optimize_imports_java = v, cx))
            .child(self.section("Kotlin", cx))
            .child(self.check("settings-optimize-kotlin", "Optimize imports on the fly", d.optimize_imports_kotlin, query, |s, v| s.diff.optimize_imports_kotlin = v, cx))
            .child(self.note("Unused imports are removed and the rest sorted when the file is saved, unless the caret is in the import list", cx))
    }

    /// Editor › General › Code Completion: Match case.
    fn code_completion(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        let entity = cx.entity();
        v_flex()
            .gap_2()
            .child(self.check("settings-completion-match-case", "Match case", d.completion_match_case, query, |s, v| s.diff.completion_match_case = v, cx))
            .child(
                div().pl_6().child(
                    RadioGroup::horizontal("settings-completion-match-letters")
                        .children(["First letter only", "All letters"])
                        .selected_index(Some(usize::from(d.completion_match_all_letters)))
                        .disabled(!d.completion_match_case)
                        .on_change(move |ix, _, cx| {
                            let all = *ix == 1;
                            entity.update(cx, |this, cx| this.set(|s| s.diff.completion_match_all_letters = all, cx))
                        }),
                ),
            )
    }

    /// Editor › General › Code Folding: AS's Android section.
    fn code_folding(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.section("Fold by default", cx))
            .child(self.check("settings-fold-file-header", "File header", d.fold_file_header, query, |s, v| s.diff.fold_file_header = v, cx))
            .child(self.check("settings-fold-imports", "Imports", d.fold_imports, query, |s, v| s.diff.fold_imports = v, cx))
            .child(self.check("settings-fold-custom-regions", "Custom folding regions", d.fold_custom_regions, query, |s, v| s.diff.fold_custom_regions = v, cx))
            .child(self.section("Android", cx))
            .child(self.check("settings-fold-android-strings", "String References", d.fold_android_strings, query, |s, v| s.diff.fold_android_strings = v, cx))
            .child(self.note("R.string.x, getString(R.string.x, …) and @string/x are shown as their values; the caret's line shows the code", cx))
    }

    /// Editor › General › Smart Keys: the options whose behaviour Junction
    /// has, with IntelliJ's labels (`EditorSmartKeysConfigurable`).
    fn smart_keys(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.check("settings-smart-home", "Home moves caret to first non-whitespace character", d.smart_home, query, |s, v| s.diff.smart_home = v, cx))
            .child(self.check("settings-smart-end", "End on blank line moves caret to indent position", d.smart_end, query, |s, v| s.diff.smart_end = v, cx))
            .child(self.check("settings-pair-brackets", "Insert paired brackets (), [], {}, <>", d.pair_brackets, query, |s, v| s.diff.pair_brackets = v, cx))
            .child(self.check("settings-pair-quotes", "Insert pair quote", d.pair_quotes, query, |s, v| s.diff.pair_quotes = v, cx))
            .child(self.check("settings-surround-selection", "Surround selection on typing quote or brace", d.surround_selection, query, |s, v| s.diff.surround_selection = v, cx))
            .child(self.check("settings-tab-out", "Jump outside closing bracket/quote with Tab when typing", d.tab_out, query, |s, v| s.diff.tab_out = v, cx))
            .child(self.section("Enter", cx))
            .child(self.check("settings-smart-indent", "Smart indent", d.smart_indent, query, |s, v| s.diff.smart_indent = v, cx))
            .child(self.note("One more indent after an opening brace, and Enter between braces puts the closing one on its own line", cx))
            .child(self.check("settings-insert-pair-brace", "Insert pair '}'", d.insert_pair_brace, query, |s, v| s.diff.insert_pair_brace = v, cx))
            .child(self.backspace_picker(query, cx))
            .child(self.paste_picker(query, cx))
            .child(self.section("Kotlin", cx))
            .child(self.check("settings-kotlin-data-class-val", "Auto-add val keyword to data/inline class constructor parameters", d.kotlin_data_class_val, query, |s, v| s.diff.kotlin_data_class_val = v, cx))
    }

    /// Smart Keys' "Reformat on paste:" combo box.
    fn paste_picker(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.draft.diff.reformat_on_paste;
        let view = cx.entity();
        let picker = Button::new("settings-reformat-on-paste")
            .outline()
            .small()
            .label(value.label())
            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
            .dropdown_menu(move |mut menu, _, _| {
                for mode in crate::domain::reformat::PasteReformat::ALL {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(mode.label()).checked(mode == value).on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.set(|s| s.diff.reformat_on_paste = mode, cx))
                    }));
                }
                menu
            });
        self.row("Reformat on paste:", query, picker, cx)
    }

    /// Smart Keys' "Unindent on Backspace:" combo box.
    fn backspace_picker(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.draft.diff.unindent_on_backspace;
        let view = cx.entity();
        let picker = Button::new("settings-unindent-backspace")
            .outline()
            .small()
            .label(value.label())
            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
            .dropdown_menu(move |mut menu, _, _| {
                for mode in crate::settings::BackspaceUnindent::ALL {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(mode.label()).checked(mode == value).on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.set(|s| s.diff.unindent_on_backspace = mode, cx))
                    }));
                }
                menu
            });
        self.row("Unindent on Backspace:", query, picker, cx)
    }

    /// Smart Keys › HTML/CSS: the XML/HTML group (`WebSmartKeysConfigurable`).
    fn html_css(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.section("XML/HTML", cx))
            .child(self.check("settings-xml-closing-tag", "Insert closing tag on tag completion", d.xml_closing_tag, query, |s, v| s.diff.xml_closing_tag = v, cx))
            .child(self.check("settings-xml-attribute-quotes", "Add quotes for attribute value on typing '=' and attribute completion", d.xml_attribute_quotes, query, |s, v| s.diff.xml_attribute_quotes = v, cx))
            .child(self.check("settings-xml-auto-close", "Auto-close tag on typing '</'", d.xml_auto_close_tag, query, |s, v| s.diff.xml_auto_close_tag = v, cx))
            .child(self.check("settings-xml-sync-tags", "Simultaneous '<tag></tag>' editing", d.xml_sync_tags, query, |s, v| s.diff.xml_sync_tags = v, cx))
            .child(self.note("In XML files: > adds the end tag, </ completes it, / at the end of a start tag adds >, = after an attribute name adds quotes, a start tag's name and its end tag's change together", cx))
    }

    fn gutter_icons(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.check("settings-gutter-icons", "Show gutter icons", d.show_gutter_icons, query, |s, v| s.diff.show_gutter_icons = v, cx))
            .child(self.note("Implementing / implemented and overriding / overridden markers, and bookmarks", cx))
    }

    fn editor_tabs(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.diff;
        v_flex()
            .gap_2()
            .child(self.section("Appearance", cx))
            .child(self.check("settings-tab-rows", "Multiple rows", d.tab_multiple_rows, query, |s, v| s.diff.tab_multiple_rows = v, cx))
            .child(self.note("Otherwise one row that scrolls, as by default", cx))
            .child(self.check("settings-tab-close", "Show close button", d.tab_close_button, query, |s, v| s.diff.tab_close_button = v, cx))
            .child(self.check("settings-tab-modified", "Mark modified (*)", d.tab_mark_modified, query, |s, v| s.diff.tab_mark_modified = v, cx))
            .child(self.section("Opening Policy", cx))
            .child(self.check("settings-preview-tab", "Enable preview tab", self.draft.project.preview_tab, query, |s, v| s.project.preview_tab = v, cx))
            .child(self.section("Closing Policy", cx))
            .child(self.row("Tab limit:", query, div().w(px(70.)).child(Input::new(&self.tab_limit).small()), cx))
            .child(self.note("Past the limit the least recently used unpinned, unmodified tab closes", cx))
    }

    /// Editor › Code Style: General's indent detection, and each
    /// language's Tabs and Indents, what Reformat Code indents with.
    fn code_style_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft.code_style;
        let mut page = v_flex()
            .gap_2()
            .child(self.section("General", cx))
            .child(self.check("settings-detect-indents", "Detect and use existing file indents for editing", d.detect_indents, query, |s, v| s.code_style.detect_indents = v, cx))
            .child(self.note("Typing and Reformat keep a file's own indent unit; .editorconfig's indent wins over both", cx))
            .child(self.row("Hard wrap at:", query, h_flex().gap_2().items_center().child(div().w(px(70.)).child(Input::new(&self.hard_wrap).small())).child(div().text_xs().text_color(cx.palette().text_secondary).child("columns")), cx))
            .child(self.note("Where Reformat Code wraps long lines (Wrapping and Braces); .editorconfig's max_line_length wins", cx));
        for (lang, indent, continuation) in &self.indents {
            let lang = *lang;
            let entity = cx.entity();
            page = page
                .child(self.section(lang.name(), cx))
                .child(self.found("Use tab character", query, cx).child(
                    Checkbox::new(SharedString::from(format!("settings-tab-{}", lang.name()))).label("Use tab character").checked(d.get(lang).use_tab).on_change(move |v, _, cx| {
                        let v = *v;
                        entity.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    let style = s.code_style.get(lang);
                                    s.code_style.set(lang, LangStyle { use_tab: v, ..style })
                                },
                                cx,
                            )
                        })
                    }),
                ))
                .child(self.row("Indent:", query, div().w(px(70.)).child(Input::new(indent).small()), cx))
                .child(self.row("Continuation indent:", query, div().w(px(70.)).child(Input::new(continuation).small()), cx));
            if let Some((_, [declarations, code, before_rbrace])) = self.keep_blank.iter().find(|(l, _)| *l == lang) {
                page = page
                    .child(h_flex().text_sm().child(self.found("Keep maximum blank lines", query, cx).child("Blank Lines › Keep maximum blank lines:")))
                    .child(self.row("In declarations:", query, div().w(px(70.)).child(Input::new(declarations).small()), cx))
                    .child(self.row("In code:", query, div().w(px(70.)).child(Input::new(code).small()), cx))
                    .child(self.row("Before '}':", query, div().w(px(70.)).child(Input::new(before_rbrace).small()), cx));
            }
            if let Some((_, inputs)) = self.min_blank.iter().find(|(l, _)| *l == lang) {
                page = page.child(h_flex().text_sm().child(self.found("Minimum blank lines", query, cx).child("Blank Lines › Minimum blank lines:")));
                for (i, input) in inputs {
                    page = page.child(self.row(MinBlankLines::LABELS[*i], query, div().w(px(70.)).child(Input::new(input).small()), cx));
                }
            }
            if lang != StyleLang::Xml {
                page = page.child(h_flex().text_sm().child(self.found("Comment Code", query, cx).child("Code Generation › Comment Code:")));
                let comments = d.comments(lang);
                for (i, label) in ["Line comment at first column", "Add a space at line comment start"].into_iter().enumerate() {
                    let entity = cx.entity();
                    let checked = if i == 0 { comments.first_column } else { comments.add_space };
                    page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-comments-{}-{i}", lang.name()))).label(label).checked(checked).on_change(move |v, _, cx| {
                        let v = *v;
                        entity.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    let mut c = s.code_style.comments(lang);
                                    if i == 0 { c.first_column = v } else { c.add_space = v }
                                    s.code_style.set_comments(lang, c)
                                },
                                cx,
                            )
                        })
                    })));
                }
            }
            if matches!(lang, StyleLang::Java | StyleLang::Kotlin) {
                page = page.child(h_flex().text_sm().child(self.found("Wrapping and Braces", query, cx).child("Wrapping and Braces:")));
                let values = d.wrapping(lang).values();
                let labels = ["Method call arguments:", "Method declaration parameters:", "Chained method calls:", "Extends / implements list:", if lang == StyleLang::Kotlin { "Assignment and expression body:" } else { "Assignment statement:" }];
                for (i, label) in labels.into_iter().enumerate() {
                    let view = cx.entity();
                    // Java's and Kotlin's dropdowns here offer Wrap always too.
                    let names: &'static [&'static str] = if lang == StyleLang::Java || lang == StyleLang::Kotlin { &Wrap::LABELS_ALWAYS } else { &Wrap::LABELS };
                    let picker = Button::new(SharedString::from(format!("settings-wrap-{}-{i}", lang.name())))
                        .outline()
                        .small()
                        .label(names[values[i].index().min(names.len() - 1)])
                        .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                        .dropdown_menu(move |mut menu, _, _| {
                            for (n, name) in names.iter().copied().enumerate() {
                                let view = view.clone();
                                menu = menu.item(PopupMenuItem::new(name).checked(values[i].index() == n).on_click(move |_, _, cx| {
                                    view.update(cx, |this, cx| {
                                        this.set(
                                            |s| {
                                                let w = s.code_style.wrapping(lang);
                                                let mut v = w.values();
                                                v[i] = Wrap::from_index_always(n).unwrap_or(Wrap::DoNotWrap);
                                                // The other options stay.
                                                s.code_style.set_wrapping(lang, w.with_values(v))
                                            },
                                            cx,
                                        )
                                    })
                                }));
                            }
                            menu
                        });
                    page = page.child(self.row(label, query, picker, cx));
                }
                let shown: &[usize] = if lang == StyleLang::Java { &[0, 1, 2, 3, 4, 5, 6] } else { &[0, 2, 3, 6] };
                let values = d.wrapping(lang).braces.values();
                for &i in shown {
                    let entity = cx.entity();
                    let label = if lang == StyleLang::Kotlin && i == 6 { "Put left brace on new line" } else { Braces::LABELS[i] };
                    page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-braces-{}-{i}", lang.name()))).label(label).checked(values[i]).on_change(move |v, _, cx| {
                        let v = *v;
                        entity.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    let w = s.code_style.wrapping(lang);
                                    let mut b = w.braces.values();
                                    b[i] = v;
                                    s.code_style.set_wrapping(lang, Wrapping { braces: w.braces.with_values(b), ..w })
                                },
                                cx,
                            )
                        })
                    })));
                }
                if lang == StyleLang::Java {
                    let force = d.wrapping(lang).braces.force;
                    for (i, label) in ["Force braces: 'if' ('else'):", "Force braces: 'for':", "Force braces: 'while':"].into_iter().enumerate() {
                        let view = cx.entity();
                        let picker = Button::new(SharedString::from(format!("settings-force-{i}")))
                            .outline()
                            .small()
                            .label(Force::LABELS[force[i].index()])
                            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                            .dropdown_menu(move |mut menu, _, _| {
                                for (n, name) in Force::LABELS.into_iter().enumerate() {
                                    let view = view.clone();
                                    menu = menu.item(PopupMenuItem::new(name).checked(force[i].index() == n).on_click(move |_, _, cx| {
                                        view.update(cx, |this, cx| {
                                            this.set(
                                                |s| {
                                                    let mut w = s.code_style.wrapping(lang);
                                                    w.braces.force[i] = Force::from_index(n).unwrap_or_default();
                                                    s.code_style.set_wrapping(lang, w)
                                                },
                                                cx,
                                            )
                                        })
                                    }));
                                }
                                menu
                            });
                        page = page.child(self.row(label, query, picker, cx));
                    }
                    page = self.operation_options(page, query, d.wrapping(lang).ops, cx);
                    page = self.annotation_options(page, query, lang, d.wrapping(lang), cx);
                    page = self.wrap_option(page, query, "Array initializer:", lang, d.wrapping(lang).array_init, |w, v| w.array_init = v, cx);
                    page = self.wrap_option(page, query, "Throws list:", lang, d.wrapping(lang).throws_list, |w, v| w.throws_list = v, cx);
                    page = self.wrap_option(page, query, "Throws keyword:", lang, d.wrapping(lang).throws_keyword, |w, v| w.throws_keyword = v, cx);
                    page = self.wrap_option(page, query, "Annotation parameters:", lang, d.wrapping(lang).annotation_params, |w, v| w.annotation_params = v, cx);
                    page = self.wrap_option(page, query, "'for()' statement:", lang, d.wrapping(lang).for_wrap, |w, v| w.for_wrap = v, cx);
                    page = self.wrap_option(page, query, "'try-with-resources':", lang, d.wrapping(lang).resource_wrap, |w, v| w.resource_wrap = v, cx);
                    page = self.wrap_option(page, query, "'assert' statement:", lang, d.wrapping(lang).assert_wrap, |w, v| w.assert_wrap = v, cx);
                    page = self.wrap_option(page, query, "Record components:", lang, d.wrapping(lang).record_wrap, |w, v| w.record_wrap = v, cx);
                    page = self.wrap_option(page, query, "Deconstruction list:", lang, d.wrapping(lang).decon_wrap, |w, v| w.decon_wrap = v, cx);
                    page = self.wrap_option(page, query, "Multi-catch types:", lang, d.wrapping(lang).catch_wrap, |w, v| w.catch_wrap = v, cx);
                    page = self.wrap_option(page, query, "Switch expressions:", lang, d.wrapping(lang).switch_wrap, |w, v| w.switch_wrap = v, cx);
                    page = self.wrap_option(page, query, "Extends keyword:", lang, d.wrapping(lang).extends_keyword, |w, v| w.extends_keyword = v, cx);
                    page = page
                        .child(self.row("Chained method calls: Builder methods:", query, div().w(px(320.)).child(Input::new(&self.builders).small()), cx))
                        .child(self.note("Method names separated by ','; these calls always start a line in a chain", cx));
                    let w = d.wrapping(lang);
                    let flags: [(&'static str, bool, fn(&mut Wrapping, bool)); 80] = [
                        ("Method parentheses: New line when body is presented", w.body_new_line, |w, v| w.body_new_line = v),
                        ("Annotation parameters: Align when multiline", w.align_annotation_params, |w, v| w.align_annotation_params = v),
                        ("Annotation parameters: New line after '('", w.annotation_parens[0], |w, v| w.annotation_parens[0] = v),
                        ("Annotation parameters: Place ')' on new line", w.annotation_parens[1], |w, v| w.annotation_parens[1] = v),
                        ("Method call arguments: Take priority over call chain wrapping", w.prefer_params, |w, v| w.prefer_params = v),
                        ("Parenthesized expression: Align when multiline", w.align_parens, |w, v| w.align_parens = v),
                        ("Ensure right margin is not exceeded", w.ensure_margin, |w, v| w.ensure_margin = v),
                        ("Method declaration parameters: Align parenthesised when multiline", w.align_brackets, |w, v| w.align_brackets = v),
                        ("Throws keyword: Align when multiline", w.align_throws_keyword, |w, v| w.align_throws_keyword = v),
                        ("Text blocks: Align when multiline", w.align_text_blocks, |w, v| w.align_text_blocks = v),
                        ("'switch' statement: 'case' statement on new line", w.case_new_line, |w, v| w.case_new_line = v),
                        ("Braces placement: In lambda declaration: Next line", w.braces.lambda_next_line, |w, v| w.braces.lambda_next_line = v),
                        ("Multi-catch types: Align when multiline", w.align_catch, |w, v| w.align_catch = v),
                        ("Braces placement: Do not indent top level class members", w.flat_top_level, |w, v| w.flat_top_level = v),
                        ("Chained method calls: Wrap trailing semicolon after call chain", w.semicolon_after_chain, |w, v| w.semicolon_after_chain = v),
                        ("Chained method calls: Keep builder methods indents", w.keep_builder_indents, |w, v| w.keep_builder_indents = v),
                        ("Keep when reformatting: Comment at first column", w.keep_first_column, |w, v| w.keep_first_column = v),
                        ("Array initializer: New line after '{'", w.array_parens[0], |w, v| w.array_parens[0] = v),
                        ("Array initializer: Place '}' on new line", w.array_parens[1], |w, v| w.array_parens[1] = v),
                        ("Field annotations: Do not wrap after single annotation", w.single_annotation[0], |w, v| w.single_annotation[0] = v),
                        ("Parameter annotations: Do not wrap after single annotation", w.single_annotation[1], |w, v| w.single_annotation[1] = v),
                        ("Group declarations: Align simple methods in columns", w.align_simple_methods, |w, v| w.align_simple_methods = v),
                        ("Assignment statement: Assignment sign on next line", w.assign_sign_next, |w, v| w.assign_sign_next = v),
                        ("'switch' statement: Indent 'break' from 'case'", w.indent_break, |w, v| w.indent_break = v),
                        ("Keep when reformatting: Multiple expressions in one line", w.keep_multiple, |w, v| w.keep_multiple = v),
                        ("Modifier list: Wrap after modifier list", w.modifier_wrap, |w, v| w.modifier_wrap = v),
                        ("Chained method calls: Wrap first call", w.wrap_first_call, |w, v| w.wrap_first_call = v),
                        ("Group declarations: Align fields in columns", w.group_align[0], |w, v| w.group_align[0] = v),
                        ("Group declarations: Align variables in columns", w.group_align[1], |w, v| w.group_align[1] = v),
                        ("Group declarations: Align assignments in columns", w.group_align[2], |w, v| w.group_align[2] = v),
                        ("'switch' statement: Indent 'case' branches", w.indent_case, |w, v| w.indent_case = v),
                        ("Deconstruction list: Align when multiline", w.align_decon, |w, v| w.align_decon = v),
                        ("Deconstruction list: New line after '('", w.decon_parens[0], |w, v| w.decon_parens[0] = v),
                        ("Deconstruction list: Place ')' on new line", w.decon_parens[1], |w, v| w.decon_parens[1] = v),
                        ("Assignment statement: Align when multiline", w.align_assignment, |w, v| w.align_assignment = v),
                        ("Chained method calls: Align when multiline", w.align_chains, |w, v| w.align_chains = v),
                        ("Array initializer: Align when multiline", w.align_arrays, |w, v| w.align_arrays = v),
                        ("Binary expressions: Align when multiline", w.align_binary, |w, v| w.align_binary = v),
                        ("Ternary operation: Align when multiline", w.align_ternary, |w, v| w.align_ternary = v),
                        ("Throws list: Align when multiline", w.align_throws, |w, v| w.align_throws = v),
                        ("Extends / implements list: Align when multiline", w.align_extends, |w, v| w.align_extends = v),
                        ("Method declaration parameters: Align when multiline", w.align_params, |w, v| w.align_params = v),
                        ("Method call arguments: Align when multiline", w.align_args, |w, v| w.align_args = v),
                        ("Record components: Align when multiline", w.align_records, |w, v| w.align_records = v),
                        ("Record components: New line after '('", w.record_parens[0], |w, v| w.record_parens[0] = v),
                        ("Record components: Place ')' on new line", w.record_parens[1], |w, v| w.record_parens[1] = v),
                        ("Record components: Annotations new line", w.record_annotations, |w, v| w.record_annotations = v),
                        ("Enable JavaDoc formatting", w.javadoc_formatting, |w, v| w.javadoc_formatting = v),
                        ("JavaDoc: Keep invalid tags", w.keep_invalid_tags, |w, v| w.keep_invalid_tags = v),
                        ("JavaDoc: Enable leading asterisks", w.javadoc_asterisks, |w, v| w.javadoc_asterisks = v),
                        ("JavaDoc: Blank lines: After description", w.javadoc_layout[0], |w, v| w.javadoc_layout[0] = v),
                        ("JavaDoc: Blank lines: After parameter descriptions", w.javadoc_layout[3], |w, v| w.javadoc_layout[3] = v),
                        ("JavaDoc: Blank lines: After return tag", w.javadoc_layout[4], |w, v| w.javadoc_layout[4] = v),
                        ("JavaDoc: Use @throws rather than @exception", w.javadoc_layout[5], |w, v| w.javadoc_layout[5] = v),
                        ("JavaDoc: Keep empty @param tags", w.javadoc_layout[6], |w, v| w.javadoc_layout[6] = v),
                        ("JavaDoc: Keep empty @return tags", w.javadoc_layout[7], |w, v| w.javadoc_layout[7] = v),
                        ("JavaDoc: Keep empty @throws tags", w.javadoc_layout[8], |w, v| w.javadoc_layout[8] = v),
                        ("JavaDoc: Generate \"<p>\" on empty lines", w.javadoc_layout[9], |w, v| w.javadoc_layout[9] = v),
                        ("JavaDoc: Keep empty lines", w.javadoc_layout[10], |w, v| w.javadoc_layout[10] = v),
                        ("JavaDoc: Do not wrap one line comments", w.javadoc_layout[11], |w, v| w.javadoc_layout[11] = v),
                        ("JavaDoc: Wrap at right margin", w.javadoc_layout[12], |w, v| w.javadoc_layout[12] = v),
                        ("JavaDoc: Preserve line feeds", w.javadoc_layout[13], |w, v| w.javadoc_layout[13] = v),
                        ("JavaDoc: Align parameter descriptions", w.javadoc_layout[1], |w, v| w.javadoc_layout[1] = v),
                        ("JavaDoc: Align thrown exception descriptions", w.javadoc_layout[2], |w, v| w.javadoc_layout[2] = v),
                        ("JavaDoc: Param description on new line", w.javadoc_layout[14], |w, v| w.javadoc_layout[14] = v),
                        ("JavaDoc: Indent continuation lines", w.javadoc_layout[15], |w, v| w.javadoc_layout[15] = v),
                        ("Method declaration parameters: New line after '('", w.param_parens[0], |w, v| w.param_parens[0] = v),
                        ("Method declaration parameters: Place ')' on new line", w.param_parens[1], |w, v| w.param_parens[1] = v),
                        ("Method call arguments: New line after '('", w.call_parens[0], |w, v| w.call_parens[0] = v),
                        ("Method call arguments: Place ')' on new line", w.call_parens[1], |w, v| w.call_parens[1] = v),
                        ("'for()' statement: Align when multiline", w.align_for, |w, v| w.align_for = v),
                        ("'for()' statement: New line after '('", w.for_parens[0], |w, v| w.for_parens[0] = v),
                        ("'for()' statement: Place ')' on new line", w.for_parens[1], |w, v| w.for_parens[1] = v),
                        ("'try-with-resources': Align when multiline", w.align_resources, |w, v| w.align_resources = v),
                        ("'try-with-resources': New line after '('", w.resource_parens[0], |w, v| w.resource_parens[0] = v),
                        ("'try-with-resources': Place ')' on new line", w.resource_parens[1], |w, v| w.resource_parens[1] = v),
                        ("'if()' statement: Special 'else if' treatment", w.special_else_if, |w, v| w.special_else_if = v),
                        ("'assert' statement: Place ':' on new line", w.assert_colon_next, |w, v| w.assert_colon_next = v),
                        ("Parenthesized expression: New line after '('", w.expr_parens[0], |w, v| w.expr_parens[0] = v),
                        ("Parenthesized expression: Place ')' on new line", w.expr_parens[1], |w, v| w.expr_parens[1] = v),
                    ];
                    for (i, (label, value, apply)) in flags.into_iter().enumerate() {
                        let entity = cx.entity();
                        let disabled = !w.javadoc_formatting && label.starts_with("JavaDoc:");
                        page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-java-statement-{i}"))).label(label).checked(value).disabled(disabled).on_change(move |v, _, cx| {
                            let v = *v;
                            entity.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let mut w = s.code_style.wrapping(lang);
                                        apply(&mut w, v);
                                        s.code_style.set_wrapping(lang, w)
                                    },
                                    cx,
                                )
                            })
                        })));
                    }
                } else {
                    page = self.wrap_option(page, query, "Elvis expressions:", lang, d.wrapping(lang).elvis, |w, v| w.elvis = v, cx);
                    page = self.annotation_options(page, query, lang, d.wrapping(lang), cx);
                    let w = d.wrapping(lang);
                    let flags: [(&'static str, bool, fn(&mut Wrapping, bool)); 8] = [
                        ("Keep when reformatting: Comment at first column", w.keep_first_column, |w, v| w.keep_first_column = v),
                        ("Chained function calls: Wrap first call", w.wrap_first_call, |w, v| w.wrap_first_call = v),
                        ("'when' statements: Align 'when' branches in columns", w.when_align, |w, v| w.when_align = v),
                        ("'when' statements: Line break after multiline 'when' entry", w.when_break, |w, v| w.when_break = v),
                        ("Function declaration parameters: New line after '('", w.param_parens[0], |w, v| w.param_parens[0] = v),
                        ("Function declaration parameters: Place ')' on new line", w.param_parens[1], |w, v| w.param_parens[1] = v),
                        ("Function call arguments: New line after '('", w.call_parens[0], |w, v| w.call_parens[0] = v),
                        ("Function call arguments: Place ')' on new line", w.call_parens[1], |w, v| w.call_parens[1] = v),
                    ];
                    // Use continuation indent, one per place (`Wrapping::kotlin_cont`).
                    const CONTINUATION: [&str; 8] = ["Function declaration parameters: Use continuation indent", "Function call arguments: Use continuation indent", "Expression body functions: Use continuation indent", "Chained function calls: Use continuation indent", "Extends / implements list: Use continuation indent", "'if()' statement: Use continuation indent in conditions", "Elvis expressions: Use continuation indent", "Function declaration parameters: Use continuation indent in context parameters"];
                    for (i, label) in CONTINUATION.into_iter().enumerate() {
                        let entity = cx.entity();
                        page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-kotlin-cont-{i}"))).label(label).checked(w.kotlin_cont[i]).on_change(move |v, _, cx| {
                            let v = *v;
                            entity.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let mut w = s.code_style.wrapping(lang);
                                        w.kotlin_cont[i] = v;
                                        s.code_style.set_wrapping(lang, w)
                                    },
                                    cx,
                                )
                            })
                        })));
                    }
                    for (i, (label, value, apply)) in flags.into_iter().enumerate() {
                        let entity = cx.entity();
                        page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-kotlin-parens-{i}"))).label(label).checked(value).on_change(move |v, _, cx| {
                            let v = *v;
                            entity.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let mut w = s.code_style.wrapping(lang);
                                        apply(&mut w, v);
                                        s.code_style.set_wrapping(lang, w)
                                    },
                                    cx,
                                )
                            })
                        })));
                    }
                }
                let entity = cx.entity();
                let label = "Keep when reformatting: Line breaks";
                page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-keep-breaks-{}", lang.name()))).label(label).checked(d.wrapping(lang).keep_line_breaks).on_change(move |v, _, cx| {
                    let v = *v;
                    entity.update(cx, |this, cx| this.set(|s| s.code_style.set_wrapping(lang, Wrapping { keep_line_breaks: v, ..s.code_style.wrapping(lang) }), cx))
                })));
                if lang == StyleLang::Java {
                    // Java's other Keep when reformatting options.
                    let keep = d.wrapping(lang).keep_one_line.values();
                    for (i, name) in KeepOneLine::LABELS.into_iter().enumerate() {
                        let entity = cx.entity();
                        let label = SharedString::from(format!("Keep when reformatting: {name}"));
                        page = page.child(self.found(&label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-keep-one-line-{i}"))).label(label.clone()).checked(keep[i]).on_change(move |v, _, cx| {
                            let v = *v;
                            entity.update(cx, |this, cx| {
                                this.set(
                                    |s| {
                                        let w = s.code_style.wrapping(lang);
                                        let mut values = w.keep_one_line.values();
                                        values[i] = v;
                                        s.code_style.set_wrapping(lang, Wrapping { keep_one_line: KeepOneLine::from_values(values), ..w })
                                    },
                                    cx,
                                )
                            })
                        })));
                    }
                }
            }
            let import_style = match lang {
                StyleLang::Java => Some(ImportStyle::Java),
                StyleLang::Kotlin => Some(ImportStyle::Kotlin),
                _ => None,
            };
            if let Some((style, [names, members, packages])) = import_style.and_then(|st| self.star_imports.iter().find(|(s, _)| *s == st)) {
                let labels = match style {
                    ImportStyle::Java => ["Class count to use import with '*':", "Names count to use static import with '*':"],
                    ImportStyle::Kotlin => ["Top-level symbols, use import with '*' when at least:", "Java statics and enum members, use import with '*' when at least:"],
                };
                let count = |input: &Entity<InputState>| h_flex().gap_2().items_center().child(div().w(px(70.)).child(Input::new(input).small())).child(div().text_xs().text_color(cx.palette().text_secondary).child(if *style == ImportStyle::Kotlin { "names used" } else { "" }));
                page = page
                    .child(h_flex().text_sm().child(self.found("Imports", query, cx).child("Imports:")))
                    .child(self.row(labels[0], query, count(names), cx))
                    .child(self.row(labels[1], query, count(members), cx))
                    .child(self.row("Packages to use import with '*':", query, div().w(px(320.)).child(Input::new(packages).small()), cx))
                    .child(self.note("Separated by ';'; 'pkg.**' takes its subpackages too. Optimize Imports applies these", cx));
            }
            let shown: &[usize] = match lang {
                StyleLang::Java => &Spaces::JAVA,
                StyleLang::Kotlin => &Spaces::KOTLIN,
                _ => &[],
            };
            if !shown.is_empty() {
                page = page.child(h_flex().text_sm().child(self.found("Spaces", query, cx).child("Spaces:")));
                let values = d.spaces(lang).values();
                for &i in shown {
                    let entity = cx.entity();
                    let label = Spaces::LABELS[i];
                    page = page.child(self.found(label, query, cx).child(Checkbox::new(SharedString::from(format!("settings-spaces-{}-{i}", lang.name()))).label(label).checked(values[i]).on_change(move |v, _, cx| {
                        let v = *v;
                        entity.update(cx, |this, cx| {
                            this.set(
                                |s| {
                                    let mut values = s.code_style.spaces(lang).values();
                                    values[i] = v;
                                    s.code_style.set_spaces(lang, Spaces::from_values(values))
                                },
                                cx,
                            )
                        })
                    })));
                }
            }
        }
        page
    }

    fn editor_font(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let size = self.font_size.read(cx).value().trim().parse::<f32>().unwrap_or(self.draft.editor_font_size()).clamp(8., 32.);
        let mono = gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone();
        v_flex()
            .gap_2()
            .child(self.row("Size:", query, div().w(px(70.)).child(Input::new(&self.font_size).small()), cx))
            .child(self.note("The editor, diff and merge viewers; lines are 1.6 times as tall", cx))
            .child(
                div()
                    .id("font-preview")
                    .mt_2()
                    .h(px(400.))
                    .p_2()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(palette.border)
                    .bg(gpui_kit::component::ActiveTheme::theme(&**cx).highlight_theme.style.editor_background.unwrap_or(palette.panel))
                    .text_color(palette.editor_text)
                    .font_family(mono)
                    .text_size(px(size))
                    .line_height(px((size * 1.6).round()))
                    .whitespace_nowrap()
                    .overflow_scroll()
                    .child(crate::ui::font_preview::preview(crate::ui::workspace::APP_NAME)),
            )
    }

    fn commit_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.draft;
        v_flex()
            .gap_2()
            .child(self.check(
                "settings-non-modal",
                "Use non-modal commit interface",
                d.non_modal_commit,
                query,
                |s, v| s.non_modal_commit = v,
                cx,
            ))
            .child(self.note("Commit from the Commit tool window; off, Commit (Ctrl+K) opens the Commit Changes dialog", cx))
            .child(self.section("Commit Message Inspections", cx))
            .child(self.row("Limit subject line length:", query, div().w(px(70.)).child(Input::new(&self.margin).small()), cx))
            .child(self.section("Before Commit", cx))
            .child(self.check("settings-hooks", "Run Git hooks", d.run_hooks, query, |s, v| s.run_hooks = v, cx))
            .child(self.check("settings-signoff", "Sign-off commit", d.sign_off, query, |s, v| s.sign_off = v, cx))
            .child(self.check("settings-cleanup", "Clean up commit message", d.cleanup_message, query, |s, v| s.cleanup_message = v, cx))
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(self.found("Warn about files larger than", query, cx).child(
                        Checkbox::new("settings-large-files").label("Warn about files larger than").checked(d.large_file_mb > 0).on_change({
                            let entity = cx.entity();
                            // The size comes from the field on Apply; 1 marks "on".
                            move |v, _, cx| {
                                let on = *v as u32;
                                entity.update(cx, |this, cx| this.set(|s| s.large_file_mb = on, cx))
                            }
                        }),
                    ))
                    .child(div().w(px(60.)).child(Input::new(&self.large_file).small().disabled(d.large_file_mb == 0)))
                    .child("MB"),
            )
    }

    fn confirmation_page(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::settings::AddNewFiles;
        const OPTIONS: [AddNewFiles; 3] = [AddNewFiles::Ask, AddNewFiles::Add, AddNewFiles::Never];
        let selected = OPTIONS.iter().position(|o| *o == self.draft.add_new_files);
        let entity = cx.entity();
        v_flex().gap_2().child(self.row(
            "When files are created:",
            query,
            RadioGroup::horizontal("settings-add-new-files")
                .children(["Ask", "Add silently", "Do not add"])
                .selected_index(selected)
                .on_change(move |ix, _, cx| {
                    let option = OPTIONS[(*ix).min(2)];
                    entity.update(cx, |this, cx| this.set(|s| s.add_new_files = option, cx))
                }),
            cx,
        ))
    }

    fn git_page(&self, query: &str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        let palette = cx.palette().clone();
        let d = self.draft.clone();
        let entity = cx.entity();
        let test_path = self.git_path.clone();
        let test = {
            let entity = entity.clone();
            Button::new("settings-git-test").small().label("Test").on_click(move |_, _, cx| {
                let path = test_path.read(cx).value().to_string();
                let result = crate::git::executable_version(&path).map_err(|e| e.to_string());
                entity.update(cx, |this, cx| {
                    this.git_test = Some(result);
                    cx.notify();
                })
            })
        };
        let (update_entity, clean_entity, fetch_entity) = (entity.clone(), entity.clone(), entity.clone());
        v_flex()
            .gap_2()
            .child(self.row("Path to Git executable:", query, h_flex().flex_1().gap_2().child(div().flex_1().child(Input::new(&self.git_path).small())).child(test), cx))
            .children(self.git_test.clone().map(|result| {
                let (text, color) = match result {
                    Ok(version) => (version, palette.status_added),
                    Err(error) => (error, palette.status_conflict),
                };
                div().pl_6().text_xs().text_color(color).child(text)
            }))
            .child(self.check("settings-staging", "Enable staging area", d.staging_area, query, |s, v| s.staging_area = v, cx))
            .child(self.note("Show Staged and Unstaged changes in the Commit tool window instead of changelists", cx))
            .child(self.check("settings-credential-helper", "Use credential helper", d.use_credential_helper, query, |s, v| s.use_credential_helper = v, cx))
            .child(self.section("Commit", cx))
            .child(self.check(
                "settings-cherry-pick",
                "Add the 'cherry picked from <hash>' suffix when picking commits pushed to protected branches",
                d.cherry_pick_suffix,
                query,
                |s, v| s.cherry_pick_suffix = v,
                cx,
            ))
            .child(self.check("settings-crlf", "Warn if CRLF line separators are about to be committed", d.warn_crlf, query, |s, v| s.warn_crlf = v, cx))
            .child(self.check(
                "settings-detached",
                "Warn when committing in detached HEAD or during rebase",
                d.warn_detached_head,
                query,
                |s, v| s.warn_detached_head = v,
                cx,
            ))
            .child(self.section("Push", cx))
            .child(self.check(
                "settings-auto-update",
                "Auto-update if push of the current branch was rejected",
                d.auto_update_on_push_rejected,
                query,
                |s, v| s.auto_update_on_push_rejected = v,
                cx,
            ))
            .child(self.check("settings-push-dialog", "Show Push dialog for Commit and Push", d.commit_push_dialog, query, |s, v| s.commit_push_dialog = v, cx))
            .child(
                div().pl_6().child(
                    self.found("Show only for commits to protected branches", query, cx).child(
                        Checkbox::new("settings-push-protected")
                            .label("Show only for commits to protected branches")
                            .checked(d.commit_push_dialog_protected_only)
                            .disabled(!d.commit_push_dialog)
                            .on_change({
                                let entity = entity.clone();
                                move |v, _, cx| {
                                    let v = *v;
                                    entity.update(cx, |this, cx| this.set(|s| s.commit_push_dialog_protected_only = v, cx))
                                }
                            }),
                    ),
                ),
            )
            .child(self.row("Protected branches:", query, div().flex_1().child(Input::new(&self.protected).small()), cx))
            .child(self.section("Update", cx))
            .child(self.row(
                "Update method:",
                query,
                RadioGroup::horizontal("settings-update-method")
                    .children(["Merge", "Rebase"])
                    .selected_index(Some(if d.update_method == UpdateMethod::Rebase { 1 } else { 0 }))
                    .on_change(move |ix, _, cx| {
                        let rebase = *ix == 1;
                        update_entity.update(cx, |this, cx| this.set(|s| s.update_method = if rebase { UpdateMethod::Rebase } else { UpdateMethod::Merge }, cx))
                    }),
                cx,
            ))
            .child(self.row(
                "Clean working tree using:",
                query,
                RadioGroup::horizontal("settings-update-clean")
                    .children(["Stash", "Shelve"])
                    .selected_index(Some(if d.update_shelve { 1 } else { 0 }))
                    .on_change(move |ix, _, cx| {
                        let shelve = *ix == 1;
                        clean_entity.update(cx, |this, cx| this.set(|s| s.update_shelve = shelve, cx))
                    }),
                cx,
            ))
            .child(self.check("settings-update-dialog", "Show the Update Project dialog (Ctrl+T)", d.update_dialog, query, |s, v| s.update_dialog = v, cx))
            .child(self.section("Branches", cx))
            .child(self.check(
                "settings-sync-branches",
                "Execute branch operations on all roots",
                d.sync_branches,
                query,
                |s, v| s.sync_branches = v,
                cx,
            ))
            .child(self.note("Projects with several Git roots: checkout, new branch and the other branch actions act on every root", cx))
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(self.found("Update branch info", query, cx).child(
                        Checkbox::new("settings-fetch").label("Update branch info: fetch every").checked(d.fetch_interval_minutes > 0).on_change(move |v, _, cx| {
                            // The minutes come from the field on Apply; 1 marks "on".
                            let on = *v as u32;
                            fetch_entity.update(cx, |this, cx| this.set(|s| s.fetch_interval_minutes = on, cx))
                        }),
                    ))
                    .child(div().w(px(50.)).child(Input::new(&self.fetch_interval).small().disabled(d.fetch_interval_minutes == 0)))
                    .child("minutes"),
            )
    }

    fn languages(&self, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let enabled = self.draft.use_language_servers;
        let rows: Vec<_> = self
            .servers
            .iter()
            .map(|(lang, input, detected)| {
                let status = match (input.read(cx).value().trim(), detected) {
                    ("off", _) => ("Off", palette.text_secondary),
                    (custom, _) if !custom.is_empty() => {
                        let found = custom.split_whitespace().next().and_then(crate::index::lsp::find_program).is_some();
                        if found { ("Custom", palette.status_added) } else { ("Not found", palette.status_conflict) }
                    }
                    (_, Some(_)) => ("Installed", palette.status_added),
                    (_, None) => ("Index only", palette.text_secondary),
                };
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().w(px(90.)).child(lang.name()))
                    .child(div().flex_1().child(Input::new(input).small().disabled(!enabled)))
                    .child(div().w(px(70.)).text_xs().text_color(status.1).child(status.0))
            })
            .collect();
        v_flex()
            .gap_2()
            .child(self.section("Code Navigation", cx))
            .child(self.check(
                "settings-lsp",
                "Use language servers for Go to Declaration, Quick Documentation and Find Usages",
                enabled,
                query,
                |s, v| s.use_language_servers = v,
                cx,
            ))
            .child(div().pl_6().text_xs().text_color(palette.text_secondary).child(
                "The built-in index always answers, and resolves calls across JNI, Dart FFI, extern \"C\" and Swift/Objective-C bridges. \
                 Leave a command empty to use the detected server, or type off to disable one.",
            ))
            .children(rows)
    }

}

/// Opens Settings; `model` gives the Directory Mappings page its project.
pub fn open(model: Option<Entity<RepoModel>>, window: &mut Window, cx: &mut App) {
    open_page(model, "", window, cx);
}

/// Opens Settings at the page named `page` (the editor's Configure Soft
/// Wraps… / Configure Gutter Icons…).
pub fn open_page(model: Option<Entity<RepoModel>>, page: &str, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let mut view = SettingsView::new(model, window, cx);
        if let Some(found) = all_pages().find(|p| p.name() == page) {
            view.page = found;
        }
        view
    });
    let focus = view.read(cx).search.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let modified = view.read(cx).modified(cx);
        let (apply_view, ok_view, closed_view) = (view.clone(), view.clone(), view.clone());
        dialog
            // However it closes, the next one opens at this page.
            .on_close(move |_, _, cx| {
                let page = format!("{:?}", closed_view.read(cx).page);
                if Settings::get(cx).settings_page != page {
                    Settings::update(cx, |s| s.settings_page = page);
                }
            })
            .title("Settings")
            .w(px(980.))
            .child(view.clone())
            .footer({
                let cancel = DialogClose::new().child(Button::new("settings-cancel").label("Cancel").outline());
                let apply = gpui_kit::div().min_w(px(72.)).flex().flex_col().child(Button::new("settings-apply").label("Apply").outline().disabled(!modified).on_click(move |_, window, cx| {
                    apply_view.update(cx, |this, cx| this.apply(window, cx))
                }));
                let ok = DialogAction::new().child(Button::new("settings-ok").label("OK").primary());
                // IntelliJ: OK, Cancel, Apply; macOS: Cancel, Apply, OK.
                if crate::ui::dialogs::CANCEL_LAST {
                    DialogFooter::new().gap_2().child(ok).child(cancel).child(apply)
                } else {
                    DialogFooter::new().gap_2().child(cancel).child(apply).child(ok)
                }
            })
            .on_ok(move |_, window, cx| {
                // Enter in a new template group's name makes the group
                // rather than closing Settings.
                let naming = ok_view.read(cx).new_group.as_ref().is_some_and(|g| gpui_kit::Focusable::focus_handle(g, cx).is_focused(window));
                if naming {
                    ok_view.update(cx, |this, cx| this.create_group(window, cx));
                    return false;
                }
                // Enter in the Keymap page's Duplicate / Rename field names the keymap.
                let keymap_page = ok_view.read(cx).keymap_page.clone();
                if keymap_page.update(cx, |page, cx| page.take_enter(window, cx)) {
                    return false;
                }
                ok_view.update(cx, |this, cx| this.apply(window, cx));
                true
            })
    });
    crate::ui::dialogs::focus_input(&focus, window, cx);
}
