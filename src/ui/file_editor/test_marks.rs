//! Android Studio's run icons in the editor gutter of a test file: ▶▶ on a
//! test class, ▶ on a test method, showing the last run's outcome (green
//! check, yellow or red cross). A click opens the "Run 'ExampleUnitTest'"
//! popup; Ctrl+Shift+F10 runs the test at the caret. A JVM module's `main`
//! functions (and the Java classes declaring them) have the same icons,
//! for "Run 'Main.main()'".

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Bounds, Context, DispatchPhase, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, Window, prelude::FluentBuilder as _, actions, anchored, canvas, deferred, div, point, px, size,
};

use super::{FileEditor, FileEditorEvent, GUTTER_ICON, GUTTER_ICON_GAP, GUTTER_ICON_SLOT};
use crate::domain::jvm_main::{self, MainMark};
use crate::domain::testing::{self, Outcome, TestMark};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons::{self as icons, AsIcon};
use crate::ui::test_service::TestService;

actions!(test_marks, [RunTestAtCaret]);

pub fn init(cx: &mut gpui_kit::App) {
    // Run 'ExampleUnitTest': Ctrl+Shift+F10 (⌃⇧R on macOS).
    cx.bind_keys([KeyBinding::new(if cfg!(target_os = "macos") { "ctrl-shift-r" } else { "ctrl-shift-f10" }, RunTestAtCaret, Some(super::CONTEXT))]);
}

/// An action's shortcut in the active keymap, for the popup's right side.
fn shortcut(action: &str, cx: &gpui_kit::App) -> String {
    crate::ui::keymap::first_shortcut(action, cx).flatten().unwrap_or_default()
}

/// What a run icon runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum RunMark {
    Test(TestMark),
    Main(MainMark),
}

impl RunMark {
    /// What the popup and the context menu run: `Run '…'`.
    pub(super) fn name(&self) -> String {
        match self {
            RunMark::Test(m) => m.name(),
            RunMark::Main(m) => m.label(),
        }
    }

    fn line(&self) -> u32 {
        match self {
            RunMark::Test(m) => m.line,
            RunMark::Main(m) => m.line,
        }
    }
}

/// The gutter icon of a test, by its last outcome.
fn gutter_icon(mark: &TestMark, outcome: Option<Outcome>) -> AsIcon {
    match outcome {
        Some(Outcome::Passed) => icons::GUTTER_RUN_SUCCESS,
        Some(Outcome::Failed) => icons::GUTTER_RUN_FAILED,
        Some(Outcome::Error) => icons::GUTTER_RUN_ERROR,
        _ if mark.method.is_none() => icons::GUTTER_RUN_CLASS,
        _ => icons::GUTTER_RUN,
    }
}

impl FileEditor {
    /// The file's test classes and methods and its mains, recomputed from
    /// the text (a moment after typing). Only files in test source sets
    /// have tests, only those of JVM modules runnable mains.
    pub(super) fn update_test_marks(&mut self, debounce: bool, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        if !(file.ends_with(".kt") || file.ends_with(".java")) {
            return;
        }
        let test = testing::test_kind(&file).is_some();
        let jvm = self.jvm_module;
        if !test && !jvm && self.main_marks.is_empty() {
            return;
        }
        let text = self.state.read(cx).text().clone();
        self.test_marks_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            }
            let (tests, mains) = cx
                .background_spawn(async move {
                    let text = text.to_string();
                    let tests = if test { testing::find_tests(&text) } else { Vec::new() };
                    let mut mains = if jvm { jvm_main::find_mains(&file, &text) } else { Vec::new() };
                    // A test's icon wins the line.
                    mains.retain(|m| !tests.iter().any(|t| t.line == m.line));
                    (tests, mains)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.test_marks != tests || this.main_marks != mains {
                    this.test_marks = tests;
                    this.main_marks = mains;
                    this.apply_gutter_extra(cx);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// Whether the file's module is a JVM one, whose mains can run: known
    /// once Gradle sync has said what the modules are.
    pub(super) fn update_jvm_module(&mut self, cx: &mut Context<Self>) {
        let jvm = self.bookmark_file().filter(|f| f.ends_with(".kt") || f.ends_with(".java")).is_some_and(|f| {
            let sync = crate::ui::sync_service::SyncService::global(cx);
            testing::module_of(std::path::Path::new(&f), sync.read(cx).builds()).is_some_and(|(_, m)| !m.kind.is_android())
        });
        if jvm != self.jvm_module {
            self.jvm_module = jvm;
            if !jvm {
                self.main_marks.clear();
                self.apply_gutter_extra(cx);
            }
            self.update_test_marks(false, cx);
        }
    }

    /// The test or main at a line: the test first.
    pub(super) fn run_mark_at(&self, line: u32) -> Option<RunMark> {
        testing::test_at(&self.test_marks, line)
            .map(|m| RunMark::Test(m.clone()))
            .or_else(|| jvm_main::main_at(&self.main_marks, line).map(|m| RunMark::Main(m.clone())))
    }

    /// Ctrl+Shift+F10: the test method at the caret, else its class, else
    /// the file's main.
    pub(super) fn run_test_at_caret(&mut self, _: &RunTestAtCaret, _: &mut Window, cx: &mut Context<Self>) {
        let line = self.state.read(cx).cursor_position().line;
        let Some(mark) = self.run_mark_at(line) else { return };
        self.run_mark(mark, cx);
    }

    /// Debug: the test (or main) with its JVM waiting for the debugger.
    pub(super) fn debug_mark(&mut self, mark: RunMark, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        self.test_menu = None;
        match mark {
            RunMark::Test(mark) => {
                let marks = self.test_marks.clone();
                crate::ui::debug_service::DebugService::global(cx).update(cx, |s, cx| s.debug_test(file.into(), marks, &mark, cx));
            }
            RunMark::Main(mark) => cx.emit(FileEditorEvent::RunMain { path: file, class: mark.class, debug: true }),
        }
    }

    /// Run '…' with Coverage.
    fn cover_test(&mut self, mark: TestMark, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        let marks = self.test_marks.clone();
        self.test_menu = None;
        TestService::global(cx).update(cx, |s, cx| s.cover_mark(file.into(), marks, &mark, cx));
    }

    fn run_mark(&mut self, mark: RunMark, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        self.test_menu = None;
        match mark {
            RunMark::Test(mark) => {
                let marks = self.test_marks.clone();
                TestService::global(cx).update(cx, |s, cx| s.run_mark(file.into(), marks, &mark, None, cx));
            }
            RunMark::Main(mark) => cx.emit(FileEditorEvent::RunMain { path: file, class: mark.class, debug: false }),
        }
    }

    /// The run icons' column, the gutter's last.
    pub(super) fn test_strip(&self, slot: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.test_marks.is_empty() && self.main_marks.is_empty() {
            return None;
        }
        let service = TestService::try_global(cx);
        let mut marks: Vec<(RunMark, AsIcon)> = self
            .test_marks
            .iter()
            .map(|m| {
                let outcome = service.as_ref().and_then(|s| s.read(cx).outcome_of(&m.class, m.method.as_deref()));
                (RunMark::Test(m.clone()), gutter_icon(m, outcome))
            })
            .collect();
        marks.extend(self.main_marks.iter().map(|m| (RunMark::Main(m.clone()), if m.of_class { icons::GUTTER_RUN_CLASS } else { icons::GUTTER_RUN })));
        let state = self.state.clone();
        let this = cx.entity().downgrade();
        let dark = cx.palette().dark;
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let placed: Vec<(Bounds<Pixels>, RunMark, AsIcon)> = {
                        let state = state.read(cx);
                        let (Some(line_height), Some(visible), Some(left)) = (state.line_height(), state.visible_row_range(), state.gutter_extra_left()) else { return };
                        let rope = state.text();
                        let lines = rope.lines_len().max(1);
                        marks
                            .iter()
                            .filter(|(m, _)| (m.line() as usize) >= visible.start && (m.line() as usize) <= visible.end && (m.line() as usize) < lines)
                            .filter(|(m, _)| !state.is_line_folded_away(m.line() as usize))
                            .filter_map(|(mark, icon)| {
                                let at = rope.line_start_offset(mark.line() as usize);
                                let top = state.range_to_bounds(&(at..at))?.top();
                                let size_px = px(GUTTER_ICON);
                                let rect = Bounds::new(point(left + px(GUTTER_ICON_GAP + 1. + GUTTER_ICON_SLOT * slot as f32), top + (line_height - size_px) / 2.), size(size_px, size_px));
                                bounds.contains(&rect.center()).then(|| (rect, mark.clone(), *icon))
                            })
                            .collect()
                    };
                    let mut hits: Vec<(Bounds<Pixels>, RunMark)> = Vec::new();
                    for (rect, mark, icon) in placed {
                        for (path, rgba) in if dark { icon.dark } else { icon.light } {
                            let color: gpui_kit::Hsla = gpui_kit::rgba(*rgba).into();
                            window.paint_svg(rect, (*path).into(), None, gpui_kit::TransformationMatrix::unit(), color, cx).ok();
                        }
                        hits.push((rect, mark));
                    }
                    let this = this.clone();
                    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble || e.button != MouseButton::Left {
                            return;
                        }
                        let Some((rect, mark)) = hits.iter().find(|(r, _)| r.dilate(px(2.)).contains(&e.position)) else { return };
                        cx.stop_propagation();
                        // The popup under the icon, as IntelliJ's.
                        let (mark, at) = (mark.clone(), rect.bottom_left() + point(px(0.), px(2.)));
                        this.update(cx, |this, cx| {
                            this.test_menu = Some((mark, at));
                            cx.notify();
                        })
                        .ok();
                        window.refresh();
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    /// The run icon's popup: "Run 'ExampleUnitTest.addition_isCorrect'".
    pub(super) fn render_test_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (mark, at) = self.test_menu.clone()?;
        let palette = cx.palette().clone();
        let (run, debug) = (mark.clone(), mark.clone());
        // Coverage is measured for unit tests.
        let coverage = match &mark {
            RunMark::Test(m) if self.bookmark_file().is_some_and(|f| testing::test_kind(&f) == Some(testing::TestKind::Unit)) => Some(m.clone()),
            _ => None,
        };
        Some(
            deferred(
                anchored().position(at).snap_to_window_with_margin(px(8.)).child(
                    v_flex()
                        .id("test-run-menu")
                        // Its clicks don't reach the text underneath.
                        .occlude()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.test_menu = None;
                            cx.notify();
                        }))
                        .min_w(px(220.))
                        .p_1()
                        .text_sm()
                        .bg(gpui_kit::component::ActiveTheme::theme(&**cx).popover)
                        .border_1()
                        .border_color(palette.border)
                        .rounded_md()
                        .shadow_lg()
                        .child(
                            h_flex()
                                .id("test-run-item")
                                .gap_1p5()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|el| el.bg(palette.hover))
                                .child(Icon::new(icons::RUN).xsmall())
                                .child(div().flex_1().child(format!("Run '{}'", mark.name())))
                                .child(div().pl_4().text_xs().text_color(palette.text_secondary).child(shortcut("test_marks::RunTestAtCaret", cx)))
                                .on_click(cx.listener(move |this, _, _, cx| this.run_mark(run.clone(), cx))),
                        )
                        .child(
                            h_flex()
                                .id("test-debug-item")
                                .gap_1p5()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|el| el.bg(palette.hover))
                                .child(Icon::new(icons::DEBUG).xsmall())
                                .child(div().flex_1().child(format!("Debug '{}'", mark.name())))
                                .child(div().pl_4().text_xs().text_color(palette.text_secondary).child(shortcut("breakpoints::DebugTestAtCaret", cx)))
                                .on_click(cx.listener(move |this, _, _, cx| this.debug_mark(debug.clone(), cx))),
                        )
                        .when_some(coverage, |el, cover| {
                            el.child(
                                h_flex()
                                    .id("test-coverage-item")
                                    .gap_1p5()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .hover(|el| el.bg(palette.hover))
                                    .child(Icon::new(icons::RUN_WITH_COVERAGE).xsmall())
                                    .child(div().flex_1().child(format!("Run '{}' with Coverage", mark.name())))
                                    .on_click(cx.listener(move |this, _, _, cx| this.cover_test(cover.clone(), cx))),
                            )
                        }),
                ),
            )
            .with_priority(2),
        )
    }
}
