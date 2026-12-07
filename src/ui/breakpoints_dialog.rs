//! IntelliJ's Breakpoints dialog (Ctrl+Shift+F8, Run › View Breakpoints…):
//! every line breakpoint, grouped by language, each with its checkbox;
//! the selected one's properties (Enabled, Suspend execution, Condition,
//! what a hit logs) on the right; Remove, and View Source (or a double
//! click) to open its line.

use std::collections::HashMap;

use gpui_kit::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::{DialogAction, DialogFooter},
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::infra::breakpoint_store::{BreakpointRef, SavedBreakpoint, SavedExceptionBreakpoint};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons::{self as icons, AsIcon};
use crate::ui::common::tool_button;
use crate::ui::debug_service::DebugService;

/// IntelliJ's group for a file's breakpoints.
fn group(b: &SavedBreakpoint) -> &'static str {
    let java = b.file.ends_with(".java") || b.class_pattern.is_some();
    match (java, b.method.is_some(), b.field.is_some()) {
        (true, _, true) => "Java Field Watchpoints",
        (false, _, true) => "Kotlin Field Watchpoints",
        (true, true, _) => "Java Method Breakpoints",
        (false, true, _) => "Kotlin Function Breakpoints",
        (true, false, false) => "Java Line Breakpoints",
        (false, false, false) => "Kotlin Line Breakpoints",
    }
}

/// A row of the list: a type group's header, a file's (Group by File),
/// or the entry at an index.
#[derive(Debug, PartialEq, Eq)]
enum Row<'a> {
    Group(&'static str),
    File(&'a str),
    Entry(usize),
}

/// The list's rows for entries sorted by `sort_key`: IntelliJ's type
/// groups and, with Group by File, a node per file inside each (only
/// breakpoints with a source position: not a wildcard method breakpoint).
fn rows<'a>(entries: &[&'a SavedBreakpoint], by_file: bool) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    let (mut last_group, mut last_file) = ("", None);
    for (ix, b) in entries.iter().enumerate() {
        let g = group(b);
        if g != last_group {
            last_group = g;
            last_file = None;
            rows.push(Row::Group(g));
        }
        let file = (by_file && b.class_pattern.is_none()).then_some(b.file.as_str());
        if file.is_some() && file != last_file {
            rows.push(Row::File(b.file.as_str()));
        }
        last_file = file;
        rows.push(Row::Entry(ix));
    }
    rows
}

/// Groups in IntelliJ's order, then by file name (a file's breakpoints
/// together) and line.
fn sort_key(b: &SavedBreakpoint) -> (&'static str, bool, &str, &str, u32) {
    let name = b.file.rsplit(['/', '\\']).next().unwrap_or(&b.file);
    (group(b), b.class_pattern.is_none(), name, b.file.as_str(), b.line)
}

/// What kind a breakpoint is, for its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Line,
    Method,
    Field,
}

impl MarkKind {
    pub fn of(b: &SavedBreakpoint) -> Self {
        if b.field.is_some() {
            MarkKind::Field
        } else if b.method.is_some() {
            MarkKind::Method
        } else {
            MarkKind::Line
        }
    }
}

/// "CalcTest.java:34", the line 1-based; a method breakpoint's
/// "CalcTest.java:34 totals()".
pub fn title(b: &SavedBreakpoint) -> String {
    // A wildcard method breakpoint: "com.example.*Service.save()".
    if b.class_pattern.is_some() {
        return format!("{}()", b.file);
    }
    let at = format!("{}:{}", b.file.rsplit(['/', '\\']).next().unwrap_or(&b.file), b.line + 1);
    match (&b.method, &b.field) {
        (_, Some(f)) => format!("{at} {f}"),
        (Some(m), _) => format!("{at} {}()", if m == "<init>" { "constructor" } else { m }),
        _ => at,
    }
}

/// The gutter's icon for a breakpoint: red or, for a logging one, yellow;
/// hollow when disabled, checked once it stops somewhere; a diamond for a
/// method breakpoint, an eye for a field watchpoint.
pub fn mark_icon(kind: MarkKind, enabled: bool, verified: bool, suspend: bool) -> AsIcon {
    mark_icon_muted(kind, enabled, verified, suspend, false)
}

/// The icon, gray while Mute Breakpoints is on.
pub fn mark_icon_muted(kind: MarkKind, enabled: bool, verified: bool, suspend: bool, muted: bool) -> AsIcon {
    if muted && enabled {
        return match kind {
            MarkKind::Line => icons::BREAKPOINT_MUTED,
            MarkKind::Method => icons::BREAKPOINT_METHOD_MUTED,
            MarkKind::Field => icons::BREAKPOINT_FIELD_MUTED,
        };
    }
    if kind == MarkKind::Field {
        return match (suspend, enabled, verified) {
            (true, false, _) => icons::BREAKPOINT_FIELD_DISABLED,
            (true, true, true) => icons::BREAKPOINT_FIELD_VALID,
            (true, true, false) => icons::BREAKPOINT_FIELD,
            (false, false, _) => icons::BREAKPOINT_FIELD_UNSUSPENDENT_DISABLED,
            (false, true, true) => icons::BREAKPOINT_FIELD_UNSUSPENDENT_VALID,
            (false, true, false) => icons::BREAKPOINT_FIELD_UNSUSPENDENT,
        };
    }
    match (kind == MarkKind::Method, suspend, enabled, verified) {
        (false, true, false, _) => icons::BREAKPOINT_DISABLED,
        (false, true, true, true) => icons::BREAKPOINT_VALID,
        (false, true, true, false) => icons::BREAKPOINT,
        (false, false, false, _) => icons::BREAKPOINT_UNSUSPENDENT_DISABLED,
        (false, false, true, true) => icons::BREAKPOINT_UNSUSPENDENT_VALID,
        (false, false, true, false) => icons::BREAKPOINT_UNSUSPENDENT,
        (true, true, false, _) => icons::BREAKPOINT_METHOD_DISABLED,
        (true, true, true, true) => icons::BREAKPOINT_METHOD_VALID,
        (true, true, true, false) => icons::BREAKPOINT_METHOD,
        (true, false, false, _) => icons::BREAKPOINT_METHOD_UNSUSPENDENT_DISABLED,
        (true, false, true, true) => icons::BREAKPOINT_METHOD_UNSUSPENDENT_VALID,
        (true, false, true, false) => icons::BREAKPOINT_METHOD_UNSUSPENDENT,
    }
}

fn icon(b: &SavedBreakpoint, verified: bool) -> AsIcon {
    mark_icon(MarkKind::of(b), b.enabled, verified, b.suspend)
}

pub struct BreakpointsView {
    service: Entity<DebugService>,
    /// The breakpoints, grouped as the list shows them.
    entries: Vec<(SavedBreakpoint, bool)>,
    /// The selected breakpoint's file and line.
    selected: Option<(String, u32)>,
    condition: Entity<InputState>,
    log_expression: Entity<InputState>,
    /// An exception breakpoint's Class filters, space-separated.
    class_filters: Entity<InputState>,
    /// Its Catch class filters, the same way.
    catch_filters: Entity<InputState>,
    /// Instance filters (line or exception breakpoint): `@id`s.
    instance_filters: Entity<InputState>,
    /// "Evaluate and log" is on (its expression may still be empty).
    log_on: bool,
    /// The source lines, by file, for the list's second line.
    sources: HashMap<String, Vec<String>>,
    /// Java Exception Breakpoints, "Any exception" first.
    exceptions: Vec<SavedExceptionBreakpoint>,
    /// The selected exception breakpoint's class (instead of a line one).
    exception: Option<String>,
    /// "+": the new exception breakpoint's class field, or the new method
    /// breakpoint's "class pattern.method" one.
    adding: Option<Entity<InputState>>,
    /// Enter in the class field also reaches the dialog: it stays open.
    just_added: bool,
    _subscriptions: Vec<Subscription>,
}

/// "Any exception", or the class.
fn exception_title(e: &SavedExceptionBreakpoint) -> String {
    if e.class.is_empty() { "Any exception".into() } else { e.class.clone() }
}

impl BreakpointsView {
    fn refresh(&mut self, cx: &App) {
        let mut entries = self.service.read(cx).all_breakpoints();
        entries.sort_by(|(a, _), (b, _)| sort_key(a).cmp(&sort_key(b)));
        for (b, _) in &entries {
            self.sources.entry(b.file.clone()).or_insert_with(|| std::fs::read_to_string(&b.file).map(|t| t.lines().map(|l| l.trim().to_owned()).collect()).unwrap_or_default());
        }
        self.exceptions = self.service.read(cx).exception_breakpoints();
        if self.exception.as_ref().is_some_and(|c| !self.exceptions.iter().any(|e| &e.class == c)) {
            self.exception = None;
        }
        if self.exception.is_none() && self.selected.as_ref().is_none_or(|(f, l)| !entries.iter().any(|(b, _)| &b.file == f && b.line == *l)) {
            self.selected = entries.first().map(|(b, _)| (b.file.clone(), b.line));
            if self.selected.is_none() {
                self.exception = Some(String::new());
            }
        }
        self.entries = entries;
    }

    fn current_exception(&self) -> Option<&SavedExceptionBreakpoint> {
        let class = self.exception.as_ref()?;
        self.exceptions.iter().find(|e| &e.class == class)
    }

    fn select_exception(&mut self, class: String, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_fields(cx);
        self.selected = None;
        self.exception = Some(class);
        self.load_fields(window, cx);
        cx.notify();
    }

    /// The text fields into the selected breakpoint, line or exception.
    fn commit_fields(&mut self, cx: &mut Context<Self>) {
        if self.exception.is_some() {
            self.apply_exception(|_| {}, cx);
        } else {
            self.apply(|_| {}, cx);
        }
    }

    fn apply_exception(&mut self, change: impl FnOnce(&mut SavedExceptionBreakpoint), cx: &mut Context<Self>) {
        let Some(mut e) = self.current_exception().cloned() else { return };
        let condition = self.condition.read(cx).value().trim().to_owned();
        e.condition = (!condition.is_empty()).then_some(condition);
        let patterns = |input: &Entity<InputState>| input.read(cx).value().split([' ', ',', ';']).filter(|f| !f.is_empty()).map(str::to_owned).collect();
        e.filters = patterns(&self.class_filters);
        e.catch_filters = patterns(&self.catch_filters);
        e.instances = crate::domain::debugger::instance_ids(&self.instance_filters.read(cx).value());
        change(&mut e);
        self.service.update(cx, |s, cx| s.set_exception_breakpoint(e, cx));
        self.refresh(cx);
        cx.notify();
    }

    /// "+": a field for the new exception breakpoint's class, or for a
    /// method breakpoint's class pattern and method name.
    fn start_adding(&mut self, method: bool, window: &mut Window, cx: &mut Context<Self>) {
        let hint = if method { "Class pattern.method, e.g. com.example.*Service.save" } else { "Exception class, e.g. java.lang.IllegalStateException" };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        self._subscriptions.push(cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, window, cx| {
            if !matches!(event, InputEvent::PressEnter { .. }) {
                return;
            }
            let class = input.read(cx).value().trim().to_owned();
            this.adding = None;
            this.just_added = true;
            // Only this Enter: cleared a moment later.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
                this.update(cx, |this, _| this.just_added = false).ok();
            })
            .detach();
            if method {
                // The method's name after the last dot; `*` in either.
                let name = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '$' | '*' | '<' | '>'));
                if let Some((pattern, method)) = class.rsplit_once('.').filter(|(p, m)| name(p) && name(m) && !m.contains('.')) {
                    this.commit_fields(cx);
                    let (file, line) = this.service.update(cx, |s, cx| s.add_wildcard_method_breakpoint(pattern, method, cx));
                    this.refresh(cx);
                    this.select(file, line, window, cx);
                }
            } else if !class.is_empty() && class.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_' || c == '$') {
                this.service.update(cx, |s, cx| s.set_exception_breakpoint(SavedExceptionBreakpoint::new(&class), cx));
                this.refresh(cx);
                this.select_exception(class, window, cx);
            }
            cx.notify();
        }));
        input.update(cx, |s, cx| s.focus(window, cx));
        self.adding = Some(input);
        cx.notify();
    }

    fn current(&self) -> Option<&SavedBreakpoint> {
        let (file, line) = self.selected.as_ref()?;
        self.entries.iter().map(|(b, _)| b).find(|b| &b.file == file && b.line == *line)
    }

    /// The fields into the selected breakpoint's text properties.
    fn load_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.current_exception() {
            let (condition, filters, catch_filters) = (e.condition.clone().unwrap_or_default(), e.filters.join(" "), e.catch_filters.join(" "));
            let instances = crate::domain::debugger::instance_text(&e.instances);
            self.log_on = false;
            self.condition.update(cx, |s, cx| s.set_value(condition, window, cx));
            self.class_filters.update(cx, |s, cx| s.set_value(filters, window, cx));
            self.catch_filters.update(cx, |s, cx| s.set_value(catch_filters, window, cx));
            self.instance_filters.update(cx, |s, cx| s.set_value(instances, window, cx));
            return;
        }
        let instances = self.current().map(|b| crate::domain::debugger::instance_text(&b.instances)).unwrap_or_default();
        self.instance_filters.update(cx, |s, cx| s.set_value(instances, window, cx));
        let (condition, log) = self.current().map(|b| (b.condition.clone().unwrap_or_default(), b.log_expression.clone().unwrap_or_default())).unwrap_or_default();
        self.log_on = self.current().is_some_and(|b| b.log_expression.is_some());
        self.condition.update(cx, |s, cx| s.set_value(condition, window, cx));
        self.log_expression.update(cx, |s, cx| s.set_value(log, window, cx));
    }

    /// Applies a change to the selected breakpoint, with the fields' text.
    fn apply(&mut self, change: impl FnOnce(&mut SavedBreakpoint), cx: &mut Context<Self>) {
        let Some(mut b) = self.current().cloned() else { return };
        let text = |input: &Entity<InputState>| Some(input.read(cx).value().to_string());
        b.condition = text(&self.condition);
        b.log_expression = if self.log_on { text(&self.log_expression) } else { None };
        b.instances = crate::domain::debugger::instance_ids(&self.instance_filters.read(cx).value());
        change(&mut b);
        self.service.update(cx, |s, cx| s.set_breakpoint_properties(b, cx));
        self.refresh(cx);
        cx.notify();
    }

    fn select(&mut self, file: String, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_fields(cx);
        self.exception = None;
        self.selected = Some((file, line));
        self.load_fields(window, cx);
        cx.notify();
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(class) = self.exception.clone() {
            self.service.update(cx, |s, cx| s.remove_exception_breakpoint(&class, cx));
            self.exception = Some(String::new());
            self.refresh(cx);
            self.load_fields(window, cx);
            cx.notify();
            return;
        }
        let Some((file, line)) = self.selected.clone() else { return };
        // The next one down is selected, as IntelliJ's.
        let ix = self.entries.iter().position(|(b, _)| b.file == file && b.line == line).unwrap_or(0);
        self.service.update(cx, |s, cx| s.remove_breakpoint(&file, line, cx));
        self.refresh(cx);
        let next = self.entries.get(ix).or(self.entries.last()).map(|(b, _)| (b.file.clone(), b.line));
        self.selected = next;
        self.load_fields(window, cx);
        cx.notify();
    }

    fn show_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(|_| {}, cx);
        let Some((file, line)) = self.selected.clone() else { return };
        // A wildcard method breakpoint has no source.
        if self.current().is_some_and(|b| b.class_pattern.is_some()) {
            return;
        }
        window.close_dialog(cx);
        self.service.update(cx, |s, cx| s.show_source(&file, line, cx));
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let mut list = v_flex().id("breakpoints-list").flex_1().min_h_0().overflow_y_scroll().py_1();
        let by_file = crate::settings::Settings::get(cx).breakpoints_group_by_file;
        let saved: Vec<&SavedBreakpoint> = self.entries.iter().map(|(b, _)| b).collect();
        for row in rows(&saved, by_file) {
            let ix = match row {
                Row::Group(g) => {
                    let first = saved.iter().find(|b| group(b) == g).expect("a group has an entry");
                    list = list.child(
                        h_flex()
                            .h(px(24.))
                            .px_2()
                            .gap_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                            .child(Icon::new(mark_icon(MarkKind::of(first), true, false, true)).xsmall())
                            .child(g),
                    );
                    continue;
                }
                Row::File(path) => {
                    let (dir, name) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
                    list = list.child(
                        h_flex()
                            .h(px(24.))
                            .pl(px(26.))
                            .pr_2()
                            .gap_1()
                            .text_sm()
                            .whitespace_nowrap()
                            .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                            .child(crate::ui::common::file_icon(path).xsmall())
                            .child(div().flex_none().child(name.to_owned()))
                            .child(div().overflow_hidden().text_ellipsis().text_color(palette.text_secondary).child(dir.to_owned())),
                    );
                    continue;
                }
                Row::Entry(ix) => ix,
            };
            let (b, verified) = &self.entries[ix];
            let nested = by_file && b.class_pattern.is_none();
            let selected = self.selected.as_ref().is_some_and(|(f, l)| f == &b.file && *l == b.line);
            let source = self.sources.get(&b.file).and_then(|lines| lines.get(b.line as usize)).cloned().unwrap_or_default();
            let (file, line, enabled) = (b.file.clone(), b.line, b.enabled);
            let (file2, line2) = (file.clone(), line);
            list = list.child(
                h_flex()
                    .id(("breakpoint-row", ix))
                    .h(px(24.))
                    .pl(px(if nested { 44. } else { 26. }))
                    .pr_2()
                    .gap_1()
                    .text_sm()
                    .whitespace_nowrap()
                    .when(selected, |el| el.bg(palette.selection))
                    .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
                    .child(Checkbox::new(("breakpoint-enabled", ix)).checked(enabled).on_click(cx.listener(move |this, checked: &bool, window, cx| {
                        let checked = *checked;
                        this.select(file2.clone(), line2, window, cx);
                        this.apply(|b| b.enabled = checked, cx);
                    })))
                    .child(Icon::new(icon(b, *verified)).xsmall())
                    .child(div().flex_none().child(title(b)))
                    .child(div().overflow_hidden().text_ellipsis().text_color(palette.text_secondary).child(source))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.select(file.clone(), line, window, cx);
                        if event.click_count() == 2 {
                            this.show_source(window, cx);
                        }
                    })),
            );
        }
        // Java Exception Breakpoints, "Any exception" first.
        list = list.child(
            h_flex()
                .h(px(24.))
                .px_2()
                .gap_1()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(Icon::new(icons::CHEVRON_DOWN).xsmall())
                .child(Icon::new(icons::BREAKPOINT_EXCEPTION).xsmall())
                .child("Java Exception Breakpoints"),
        );
        if let Some(input) = &self.adding {
            list = list.child(div().pl(px(26.)).pr_2().py_0p5().child(Input::new(input).small()));
        }
        for (ix, e) in self.exceptions.iter().enumerate() {
            let selected = self.exception.as_ref() == Some(&e.class);
            let (class, class2, enabled) = (e.class.clone(), e.class.clone(), e.enabled);
            list = list.child(
                h_flex()
                    .id(("exception-row", ix))
                    .h(px(24.))
                    .pl(px(26.))
                    .pr_2()
                    .gap_1()
                    .text_sm()
                    .whitespace_nowrap()
                    .when(selected, |el| el.bg(palette.selection))
                    .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
                    .child(Checkbox::new(("exception-enabled", ix)).checked(enabled).on_click(cx.listener(move |this, checked: &bool, window, cx| {
                        let checked = *checked;
                        this.select_exception(class2.clone(), window, cx);
                        this.apply_exception(|e| e.enabled = checked, cx);
                    })))
                    .child(Icon::new(if enabled { icons::BREAKPOINT_EXCEPTION } else { icons::BREAKPOINT_EXCEPTION_DISABLED }).xsmall())
                    .child(div().overflow_hidden().text_ellipsis().child(exception_title(e)))
                    .on_click(cx.listener(move |this, _, window, cx| this.select_exception(class.clone(), window, cx))),
            );
        }
        list
    }

    fn render_exception_properties(&self, e: SavedExceptionBreakpoint, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_3()
            .gap_2()
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(SharedString::from(exception_title(&e))))
            .child(Checkbox::new("exception-enabled-prop").label("Enabled").checked(e.enabled).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply_exception(|e| e.enabled = checked, cx);
            })))
            .child(div().text_color(palette.text_secondary).child("Notifications:"))
            .child(Checkbox::new("exception-caught").label("Caught exception").checked(e.caught).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply_exception(|e| e.caught = checked, cx);
            })))
            .child(Checkbox::new("exception-uncaught").label("Uncaught exception").checked(e.uncaught).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply_exception(|e| e.uncaught = checked, cx);
            })))
            .child(v_flex().gap_1().child(div().text_color(palette.text_secondary).child("Condition (the exception is this):")).child(Input::new(&self.condition).small()))
            .child(v_flex().gap_1().child(div().text_color(palette.text_secondary).child("Class filters (where it's thrown; - excludes):")).child(Input::new(&self.class_filters).small()))
            .child(v_flex().gap_1().child(div().text_color(palette.text_secondary).child("Catch class filters (where it's caught; - excludes):")).child(Input::new(&self.catch_filters).small()))
            .child(v_flex().gap_1().child(div().text_color(palette.text_secondary).child("Instance filters (this where it's thrown):")).child(Input::new(&self.instance_filters).small()))
            .child(self.render_master(BreakpointRef::exception(&e.class), e.master.clone(), e.leave_enabled, cx))
            .into_any_element()
    }

    /// Sets the selected breakpoint's master or After hit, line or
    /// exception one.
    fn set_master(&mut self, exception: bool, master: Option<Option<BreakpointRef>>, leave_enabled: Option<bool>, cx: &mut Context<Self>) {
        if exception {
            self.apply_exception(
                |e| {
                    if let Some(m) = master {
                        e.master = m;
                    }
                    e.leave_enabled = leave_enabled.unwrap_or(e.leave_enabled);
                },
                cx,
            );
        } else {
            self.apply(
                |b| {
                    if let Some(m) = master {
                        b.master = m;
                    }
                    b.leave_enabled = leave_enabled.unwrap_or(b.leave_enabled);
                },
                cx,
            );
        }
    }

    /// "Disable until hitting the following breakpoint:" (any other line
    /// or exception breakpoint) and, with one, After hit.
    fn render_master(&self, own: BreakpointRef, current: Option<BreakpointRef>, leave_enabled: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        let exception = own.exception.is_some();
        let lines = self.entries.iter().map(|(e, _)| (title(e), BreakpointRef::line(&e.file, e.line)));
        let exceptions = self.exceptions.iter().map(|e| (exception_title(e), BreakpointRef::exception(&e.class)));
        let others: Vec<(String, BreakpointRef)> = lines.chain(exceptions).filter(|(_, r)| *r != own).collect();
        let shown = current.as_ref().and_then(|m| others.iter().find(|(_, r)| r == m)).map_or_else(|| "<None>".to_owned(), |(t, _)| t.clone());
        let view = cx.entity();
        let label = |text: &'static str| div().text_sm().text_color(palette.text_secondary).child(text);
        let has_master = current.is_some();
        v_flex()
            .gap_2()
            .child(label("Disable until hitting the following breakpoint:"))
            .child(Button::new("breakpoints-master").small().outline().label(shown).icon(icons::CHEVRON_DOWN).dropdown_menu(move |mut menu, _, _| {
                let pick = |master: Option<BreakpointRef>| {
                    let view = view.clone();
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| view.update(cx, |this, cx| this.set_master(exception, Some(master.clone()), None, cx))
                };
                menu = menu.item(PopupMenuItem::new("<None>").checked(current.is_none()).on_click(pick(None)));
                for (t, r) in &others {
                    menu = menu.item(PopupMenuItem::new(t.clone()).checked(current.as_ref() == Some(r)).on_click(pick(Some(r.clone()))));
                }
                menu
            }))
            .when(has_master, |el| {
                el.child(
                    h_flex()
                        .gap_3()
                        .child(label("After hit:"))
                        .child(Checkbox::new("breakpoints-disable-again").label("Disable again").checked(!leave_enabled).on_click(cx.listener(move |this, _, _, cx| this.set_master(exception, None, Some(false), cx))))
                        .child(Checkbox::new("breakpoints-leave-enabled").label("Leave enabled").checked(leave_enabled).on_click(cx.listener(move |this, _, _, cx| this.set_master(exception, None, Some(true), cx)))),
                )
            })
            .into_any_element()
    }

    fn render_properties(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        if let Some(e) = self.current_exception().cloned() {
            return self.render_exception_properties(e, cx);
        }
        let Some(b) = self.current().cloned() else {
            return v_flex().flex_1().into_any_element();
        };
        let logging = self.log_on;
        let label = |text: &'static str| div().text_sm().text_color(palette.text_secondary).child(text);
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .p_3()
            .gap_2()
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(SharedString::from(title(&b))))
            .child(Checkbox::new("breakpoints-enabled").label("Enabled").checked(b.enabled).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply(|b| b.enabled = checked, cx);
            })))
            .child(Checkbox::new("breakpoints-suspend").label("Suspend execution").checked(b.suspend).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply(|b| b.suspend = checked, cx);
            })))
            .child(Checkbox::new("breakpoints-remove-once-hit").label("Remove once hit").checked(b.remove_once_hit).on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.apply(|b| b.remove_once_hit = checked, cx);
            })))
            // IntelliJ's dependent breakpoints.
            .child(self.render_master(BreakpointRef::line(&b.file, b.line), b.master.clone(), b.leave_enabled, cx))
            // IntelliJ's watchpoint options: what stops it.
            .when(b.field.is_some(), |el| {
                el.child(label("Watch:"))
                    .child(Checkbox::new("breakpoints-field-access").label("Field access").checked(b.field_access).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.field_access = checked, cx);
                    })))
                    .child(Checkbox::new("breakpoints-field-modification").label("Field modification").checked(b.field_modification).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.field_modification = checked, cx);
                    })))
            })
            // IntelliJ's method breakpoint options.
            .when(b.method.is_some(), |el| {
                el.child(label("Watch:"))
                    .child(Checkbox::new("breakpoints-method-entry").label("Method entry").checked(b.method_entry).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.method_entry = checked, cx);
                    })))
                    .child(Checkbox::new("breakpoints-method-exit").label("Method exit").checked(b.method_exit).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.method_exit = checked, cx);
                    })))
            })
            .child(v_flex().gap_1().child(label("Condition:")).child(Input::new(&self.condition).small()))
            .child(v_flex().gap_1().child(label("Instance filters (this is one of):")).child(Input::new(&self.instance_filters).small()))
            .child(
                v_flex()
                    .gap_1()
                    .child(label("Log:"))
                    .child(Checkbox::new("breakpoints-log-message").label("\"Breakpoint hit\" message").checked(b.log_message).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.log_message = checked, cx);
                    })))
                    .child(Checkbox::new("breakpoints-log-stack").label("Stack trace").checked(b.log_stack).on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.apply(|b| b.log_stack = checked, cx);
                    })))
                    .child(Checkbox::new("breakpoints-log-expression").label("Evaluate and log:").checked(logging).on_click(cx.listener(|this, checked: &bool, window, cx| {
                        let checked = *checked;
                        this.log_on = checked;
                        this.apply(|_| {}, cx);
                        if checked {
                            this.log_expression.update(cx, |s, cx| s.focus(window, cx));
                        }
                    })))
                    .child(Input::new(&self.log_expression).small().disabled(!logging)),
            )
            .into_any_element()
    }
}

impl Render for BreakpointsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let has_selection = self.current().is_some() || self.current_exception().is_some_and(|e| !e.class.is_empty());
        h_flex()
            .items_start()
            .h(px(420.))
            .border_1()
            .border_color(palette.border)
            .rounded_md()
            .child(
                v_flex()
                    .w(px(340.))
                    .flex_none()
                    .h_full()
                    .border_r_1()
                    .border_color(palette.border)
                    .child(
                        h_flex()
                            .h(px(28.))
                            .px_1()
                            .flex_none()
                            .border_b_1()
                            .border_color(palette.border)
                            .child({
                                // IntelliJ's "+": the kinds that need no source line.
                                let view = cx.entity();
                                tool_button("breakpoints-add", icons::ADD, "Add Breakpoint").dropdown_menu(move |menu, _, _| {
                                    let add = |method: bool| {
                                        let view = view.clone();
                                        move |_: &ClickEvent, window: &mut Window, cx: &mut App| view.update(cx, |this, cx| this.start_adding(method, window, cx))
                                    };
                                    menu.item(PopupMenuItem::new("Java Method Breakpoints").icon(Icon::new(mark_icon(MarkKind::Method, true, false, true))).on_click(add(true)))
                                        .item(PopupMenuItem::new("Java Exception Breakpoints").icon(Icon::new(icons::BREAKPOINT_EXCEPTION)).on_click(add(false)))
                                })
                            })
                            .child(
                                tool_button("breakpoints-remove", icons::REMOVE, "Remove")
                                    .disabled(!has_selection)
                                    .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx))),
                            )
                            .child(div().flex_1())
                            .child({
                                // IntelliJ's "Group by File" (XBreakpointFileGroupingRule).
                                let on = crate::settings::Settings::get(cx).breakpoints_group_by_file;
                                tool_button("breakpoints-group-by-file", icons::GROUP_BY_FILE, "Group by File")
                                    .selected(on)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        crate::settings::Settings::update(cx, |s| s.breakpoints_group_by_file = !on);
                                        cx.notify();
                                    }))
                            }),
                    )
                    .child(self.render_list(cx)),
            )
            .child(self.render_properties(cx))
    }
}

/// Opens the Breakpoints dialog, the breakpoint on `at` (file, 0-based
/// line) selected when given.
pub fn open(at: Option<(String, u32)>, window: &mut Window, cx: &mut App) {
    let service = DebugService::global(cx);
    let view = cx.new(|cx| {
        let condition = cx.new(|cx| InputState::new(window, cx).placeholder("Condition, e.g. i > 10"));
        let log_expression = cx.new(|cx| InputState::new(window, cx).placeholder("Expression, e.g. \"x = \" + x"));
        // Text applies when the field is left or Enter is pressed.
        let class_filters = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. com.example.* -com.example.Internal"));
        fn commit(this: &mut BreakpointsView, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<BreakpointsView>) {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.commit_fields(cx);
            }
        }
        let catch_filters = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. com.example.* -com.example.Retry"));
        let instance_filters = cx.new(|cx| InputState::new(window, cx).placeholder("Object ids, e.g. @447 @452"));
        let _subscriptions = vec![cx.subscribe(&condition, commit), cx.subscribe(&log_expression, commit), cx.subscribe(&class_filters, commit), cx.subscribe(&catch_filters, commit), cx.subscribe(&instance_filters, commit)];
        let mut view = BreakpointsView { service, entries: Vec::new(), selected: at, condition, log_expression, class_filters, catch_filters, instance_filters, log_on: false, sources: HashMap::new(), exceptions: Vec::new(), exception: None, adding: None, just_added: false, _subscriptions };
        view.refresh(cx);
        view.load_fields(window, cx);
        view
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let (view_ok, view_source) = (view.clone(), view.clone());
        let footer = DialogFooter::new()
            .gap_2()
            .child(div().min_w(px(72.)).flex().flex_col().child(Button::new("breakpoints-view-source").label("View Source").outline().on_click(move |_, window, cx| view_source.update(cx, |v, cx| v.show_source(window, cx)))))
            .child(DialogAction::new().child(Button::new("breakpoints-done").label("Done").primary()));
        dialog.title("Breakpoints").w(px(860.)).child(view.clone()).footer(footer).on_ok(move |_, _, cx| {
            view_ok.update(cx, |v, cx| {
                if v.adding.is_some() || std::mem::take(&mut v.just_added) {
                    return false;
                }
                v.commit_fields(cx);
                true
            })
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp(json: &str) -> SavedBreakpoint {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn group_by_file_nests_each_files_breakpoints_inside_its_type_group() {
        let mut all = vec![
            bp(r#"{"file":"/p/b/Calc.java","line":9}"#),
            bp(r#"{"file":"/p/a/Calc.java","line":3}"#),
            bp(r#"{"file":"/p/b/Calc.java","line":2}"#),
            bp(r#"{"file":"/p/Main.kt","line":1}"#),
            bp(r#"{"file":"/p/b/Calc.java","line":4,"method":"add"}"#),
            bp(r#"{"file":"com.example.*Service.save","line":0,"method":"save","class_pattern":"com.example.*Service"}"#),
        ];
        all.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
        let entries: Vec<&SavedBreakpoint> = all.iter().collect();
        let titles: Vec<String> = entries.iter().map(|b| format!("{}:{}", b.file, b.line)).collect();
        assert_eq!(titles, ["/p/a/Calc.java:3", "/p/b/Calc.java:2", "/p/b/Calc.java:9", "com.example.*Service.save:0", "/p/b/Calc.java:4", "/p/Main.kt:1"]);
        // Off: only the type groups.
        assert_eq!(
            rows(&entries, false),
            [Row::Group("Java Line Breakpoints"), Row::Entry(0), Row::Entry(1), Row::Entry(2), Row::Group("Java Method Breakpoints"), Row::Entry(3), Row::Entry(4), Row::Group("Kotlin Line Breakpoints"), Row::Entry(5)]
        );
        // On: a node per file; the wildcard breakpoint has no file.
        assert_eq!(
            rows(&entries, true),
            [
                Row::Group("Java Line Breakpoints"),
                Row::File("/p/a/Calc.java"),
                Row::Entry(0),
                Row::File("/p/b/Calc.java"),
                Row::Entry(1),
                Row::Entry(2),
                Row::Group("Java Method Breakpoints"),
                Row::Entry(3),
                Row::File("/p/b/Calc.java"),
                Row::Entry(4),
                Row::Group("Kotlin Line Breakpoints"),
                Row::File("/p/Main.kt"),
                Row::Entry(5),
            ]
        );
    }
}
