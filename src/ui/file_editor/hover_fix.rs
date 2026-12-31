//! The quick fix under a problem in the hover popup, as IntelliJ's
//! `DaemonTooltipWithActionRenderer`: a link with the problem's first fix
//! (Alt+Shift+Enter) and "More actions…" (Alt+Enter's popup there).

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::input::{DiagnosticActions, DiagnosticEntry};
use gpui_kit::{App, Context, KeyBinding, Task, WeakEntity, Window, actions};

use super::FileEditor;
use super::fixes::{Choice, ShowContextActions};
use crate::domain::diagnostics::{Origin, Pos, Problem};
use crate::ui::file_menus::shortcut_label;

actions!(file_editor, [ApplyHoverFix]);

pub fn bindings(context: &'static str) -> [KeyBinding; 1] {
    [KeyBinding::new("alt-shift-enter", ApplyHoverFix, Some(context))]
}

/// Whether a compiler or a language server says a name can't be found,
/// which an import may fix.
fn is_unresolved(message: &str) -> bool {
    let message = message.to_lowercase();
    ["unresolved reference", "cannot find symbol", "cannot be resolved", "cannot resolve"].iter().any(|m| message.contains(m))
}

impl FileEditor {
    /// The links for the `entries` the popup shows at `offset`: the first
    /// fix one of them has; a language server is asked when the editor has
    /// none for its problem.
    pub(super) fn hover_actions(&self, editor: WeakEntity<Self>, text: &str, offset: usize, entries: &[DiagnosticEntry], cx: &App) -> Task<Option<DiagnosticActions>> {
        let Some(whole) = entries.first().map(|e| e.range.clone()).filter(|_| !self.read_only()) else { return Task::ready(None) };
        let problems = self.problems();
        let shown = |p: &&Problem| entries.iter().any(|e| e.message.as_ref() == p.message && Pos::of(text, e.range.start) == p.start);
        let shown: Vec<_> = problems.iter().filter(shown).collect();
        if let Some(fix) = shown.iter().find_map(|p| self.problem_fix(text, p, offset, cx)) {
            return Task::ready(Some(links(editor, whole, fix)));
        }
        let Some(index) = self.code_index.as_ref().filter(|_| shown.iter().any(|p| p.origin == Origin::Server)) else { return Task::ready(None) };
        let task = index.read(cx).code_actions(self.path.clone(), text.to_owned(), offset..offset, cx);
        cx.spawn(async move |_| {
            let mut fixes: Vec<_> = task.await.into_iter().filter(|a| a.preferred || a.kind.as_deref().is_some_and(|k| k.starts_with("quickfix"))).collect();
            fixes.sort_by_key(|a| !a.preferred);
            let fix = fixes.into_iter().next()?;
            Some(links(editor, whole, (offset..offset, Choice::Server(fix))))
        })
    }

    /// The fix registered for a problem: its own, a layout inspection's,
    /// an import of the name that isn't found, or the replacement of a
    /// deprecated call.
    fn problem_fix(&self, text: &str, problem: &Problem, offset: usize, cx: &App) -> Option<(Range<usize>, Choice)> {
        if let Some(fix) = &problem.fix {
            return Some((super::fixes::offset_of(text, problem.start)..super::fixes::offset_of(text, problem.end), Choice::Fix(fix.clone())));
        }
        match problem.origin {
            Origin::UnusedImport => Some((offset..offset, Choice::OptimizeImports)),
            Origin::UnusedDeclaration => self.safe_delete_unused(text, problem),
            Origin::Inspection => self.layout_fixes(text, offset, cx).into_iter().next().map(|fix| (fix.edit.range.clone(), Choice::LayoutFix(fix))),
            Origin::Deprecated => {
                let classes = |n: &str| self.class_texts(n, false, cx);
                let fix = crate::index::intentions::deprecated_call(text, offset, &classes)?;
                crate::settings::Settings::get(cx).intention_on(true, &fix.title).then(|| (fix.range.clone(), Choice::Intention(fix)))
            }
            Origin::Syntax | Origin::Compiler | Origin::Server if is_unresolved(&problem.message) => self.import_choices(text, offset, cx).into_iter().chain(self.create_choices(text, offset, cx)).next(),
            _ => None,
        }
    }

    /// The caret to the problem, unless it is in it already
    /// (`wrapIntentionToTooltipAction`).
    fn caret_to_problem(&mut self, problem: &Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let caret = state.cursor();
            let caret = if problem.start <= caret && caret <= problem.end { caret } else { problem.start };
            state.set_selected_range(caret..caret, cx);
        });
        self.focus(window, cx);
    }

    /// Alt+Shift+Enter: the popup's fix; whether there was one.
    pub(super) fn apply_hover_fix(&mut self, _: &ApplyHoverFix, window: &mut Window, cx: &mut Context<Self>) {
        match self.take_hover_actions(cx) {
            Some(actions) => window.defer(cx, move |window, cx| (actions.run_fix)(window, cx)),
            None => cx.propagate(),
        }
    }

    /// Alt+Enter while the popup shows a fix is its "More actions…".
    pub(super) fn show_hover_fixes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(actions) = self.take_hover_actions(cx) else { return false };
        window.defer(cx, move |window, cx| (actions.show_more)(window, cx));
        true
    }

    fn take_hover_actions(&mut self, cx: &mut Context<Self>) -> Option<DiagnosticActions> {
        self.state.update(cx, |state, cx| {
            let actions = state.diagnostic_popover()?.actions.clone()?;
            state.close_hover_popup(cx);
            Some(actions)
        })
    }
}

fn links(editor: WeakEntity<FileEditor>, problem: Range<usize>, fix: (Range<usize>, Choice)) -> DiagnosticActions {
    let title = super::fixes::choice_label(&fix.1, crate::domain::imports::ImportStyle::Kotlin).1;
    let (more, whole) = (editor.clone(), problem.clone());
    DiagnosticActions {
        fix: title.into(),
        fix_shortcut: shortcut_label("Alt+Shift+Enter").into(),
        more_shortcut: shortcut_label("Alt+Enter").into(),
        run_fix: Rc::new(move |window, cx| {
            editor
                .update(cx, |this, cx| {
                    this.caret_to_problem(&problem, window, cx);
                    this.apply_choice(fix.clone(), window, cx);
                })
                .ok();
        }),
        show_more: Rc::new(move |window, cx| {
            more.update(cx, |this, cx| {
                this.caret_to_problem(&whole, window, cx);
                this.show_context_actions(&ShowContextActions, window, cx);
            })
            .ok();
        }),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_that_are_not_found() {
        for message in ["Unresolved reference 'foo'.", "cannot find symbol\nsymbol: class Foo", "Foo cannot be resolved to a type", "Cannot resolve symbol 'Foo'"] {
            assert!(super::is_unresolved(message), "{message}");
        }
        assert!(!super::is_unresolved("Type mismatch: inferred type is Int but String was expected"));
    }
}
