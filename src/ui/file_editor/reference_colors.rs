//! The colors of Kotlin's and Java's names by what they refer to: extension
//! functions, `@Composable` calls, inherited fields…
//! (`index/kotlin_reference_colors.rs`, `index/java_reference_colors.rs`).
//! IntelliJ finds them once typing pauses; until then the colors found
//! before stay on their names. Then what they refer to that is
//! `@Deprecated` (`index/deprecated_uses.rs`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{TextDecoration, TextDecorationCollection};
use gpui_kit::{Context, Task};

use super::FileEditor;
use crate::index::kotlin_reference_colors::Colored;
use crate::index::service::IndexEvent;

/// IntelliJ's autoreparse delay.
pub(super) const DELAY: Duration = Duration::from_millis(300);
/// Bigger files are only colored by how they are written.
const MAX_TEXT: usize = 256 * 1024;

#[derive(Default)]
pub(super) struct ReferenceColors {
    shown: Option<TextDecorationCollection>,
    /// The scheme the shown colors are of.
    dark: bool,
    /// Something the names may refer to changed since: they are found again
    /// when the editor is next on screen.
    stale: bool,
    /// Dropped with its search.
    wanted: Option<Arc<()>>,
    task: Option<Task<()>>,
}

impl FileEditor {
    /// The index told of a change.
    pub(super) fn reference_colors_changed(&mut self, event: &IndexEvent, cx: &mut Context<Self>) {
        let changed = match event {
            IndexEvent::Changed => true,
            IndexEvent::Edited(path) => *path != self.path,
            _ => false,
        };
        if changed && self.has_reference_colors() {
            self.reference_colors.stale = true;
            cx.notify();
        }
    }

    /// The editor is about to be painted.
    pub(super) fn follow_reference_colors(&mut self, cx: &mut Context<Self>) {
        let colors = &self.reference_colors;
        if colors.stale || (colors.shown.is_some() && colors.dark != cx.theme().is_dark()) {
            self.update_reference_colors(false, cx);
        }
    }

    fn has_reference_colors(&self) -> bool {
        [".kt", ".kts", ".java"].iter().any(|extension| self.path.ends_with(extension))
    }

    /// Finds the colors of the text as it is now.
    pub(super) fn update_reference_colors(&mut self, typing: bool, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone().filter(|_| self.has_reference_colors()) else { return };
        // Before the colors, so that an unused import's gray wins over them.
        self.update_unused_imports(typing, cx);
        let text = self.state.read(cx).text().clone();
        let colors = &mut self.reference_colors;
        colors.dark = cx.theme().is_dark();
        colors.stale = false;
        let wanted = Arc::new(());
        let while_wanted = Arc::downgrade(&wanted);
        colors.wanted = Some(wanted);
        if text.len() > MAX_TEXT {
            colors.task = None;
            if let Some(shown) = &colors.shown {
                shown.clear(cx);
            }
            self.show_deprecated(Vec::new(), cx);
            return;
        }
        let path = self.path.clone();
        // Not another revision's text: the index is of the file as it is.
        let live = self.revision.is_none() && !self.read_only();
        let colors = &mut self.reference_colors;
        colors.task = Some(cx.spawn(async move |this, cx| {
            if typing {
                cx.background_executor().timer(DELAY).await;
            }
            if live {
                let (of, edited) = (path.clone(), text.clone());
                let Ok(synced) = this.update(cx, |_, cx| index.update(cx, |index, cx| index.follow_text(of, move || edited.to_string(), cx))) else { return };
                synced.await;
            }
            let (of, colored, wanted) = (path.clone(), text.clone(), while_wanted.clone());
            let Ok(found) = this.update(cx, |_, cx| index.read(cx).reference_colors(of, move || colored.to_string(), wanted, cx)) else { return };
            let Some(found) = found.await else { return };
            let Ok(deprecated) = this.update(cx, |this, cx| {
                this.show_reference_colors(found, cx);
                index.read(cx).deprecated_uses(path, move || text.to_string(), while_wanted, cx)
            }) else {
                return;
            };
            if let Some(uses) = deprecated.await {
                this.update(cx, |this, cx| this.show_deprecated(uses, cx)).ok();
            }
        }));
    }

    fn show_reference_colors(&mut self, found: Vec<Colored>, cx: &mut Context<Self>) {
        let theme = cx.theme().highlight_theme.clone();
        let decorations: Vec<TextDecoration> = found.into_iter().map(|(range, style)| TextDecoration::new(range, theme.style(style).unwrap_or_default())).collect();
        match &self.reference_colors.shown {
            Some(shown) => shown.set(decorations, cx),
            None => self.reference_colors.shown = Some(self.state.update(cx, |e, cx| e.create_decorations_collection(decorations, cx))),
        }
    }
}
