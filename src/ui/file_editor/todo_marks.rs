//! TODO and FIXME comments, painted as IntelliJ's `TODO_DEFAULT_ATTRIBUTES`
//! and marked in the error stripe (`domain/todo.rs` finds them).

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Rope, TextDecoration, TextDecorationCollection};
use gpui_kit::{AppContext as _, Context, FontStyle, HighlightStyle, Task, rgb};

use super::FileEditor;
use crate::domain::todo;
use crate::index::text_search::{Region, regions};

/// As long as IntelliJ waits to highlight again after typing.
const DELAY: Duration = Duration::from_millis(300);

#[derive(Default)]
pub(super) struct TodoMarks {
    shown: Option<TextDecorationCollection>,
    /// The text and scheme the shown items are of.
    of: Option<Rope>,
    dark: bool,
    /// Each item's line and what it says, for the error stripe.
    pub(super) items: Vec<(u32, String)>,
    task: Option<Task<()>>,
}

impl FileEditor {
    /// The editor is about to be painted: finds the items again if the text
    /// or the scheme changed.
    pub(super) fn follow_todos(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text().clone();
        let dark = cx.theme().is_dark();
        if self.todos.dark == dark && self.todos.of.as_ref() == Some(&text) {
            return;
        }
        let typing = self.todos.of.as_ref().is_some_and(|of| *of != text);
        self.todos.of = Some(text.clone());
        self.todos.dark = dark;
        let path = self.path.clone();
        self.todos.task = Some(cx.spawn(async move |this, cx| {
            if typing {
                cx.background_executor().timer(DELAY).await;
            }
            let found = cx.background_spawn(async move { find(&path, &text.to_string()) }).await;
            this.update(cx, |this, cx| this.show_todos(found, cx)).ok();
        }));
    }

    fn show_todos(&mut self, found: Vec<Found>, cx: &mut Context<Self>) {
        let color = rgb(if self.todos.dark { 0x8bb33d } else { 0x008dde });
        let style = HighlightStyle { color: Some(color.into()), font_style: Some(FontStyle::Italic), ..Default::default() };
        let decorations: Vec<TextDecoration> =
            found.iter().flat_map(|f| std::iter::once(&f.item.range).chain(&f.item.more)).map(|range| TextDecoration::new(range.clone(), style)).collect();
        self.todos.items = found.into_iter().map(|f| (f.line, f.says)).collect();
        match &self.todos.shown {
            Some(shown) => shown.set(decorations, cx),
            None if !decorations.is_empty() => self.todos.shown = Some(self.state.update(cx, |e, cx| e.create_decorations_collection(decorations, cx))),
            None => {}
        }
        cx.notify();
    }
}

struct Found {
    item: todo::TodoItem,
    line: u32,
    says: String,
}

fn find(path: &str, text: &str) -> Vec<Found> {
    let comments: Vec<_> = regions(path, text).into_iter().filter(|(_, region)| *region == Region::Comment).map(|(range, _)| range).collect();
    let (mut line, mut counted) = (0, 0);
    todo::items(text, &comments)
        .into_iter()
        .map(|item| {
            line += text.as_bytes()[counted..item.range.start].iter().filter(|&&b| b == b'\n').count() as u32;
            counted = item.range.start;
            let says = std::iter::once(&item.range).chain(&item.more).map(|r| &text[r.clone()]).collect::<Vec<_>>().join("\n");
            Found { item, line, says }
        })
        .collect()
}
