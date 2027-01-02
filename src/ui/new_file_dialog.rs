//! The Project window's New dialogs for templates: a name, and below it
//! the kinds to pick from with Up / Down, as IntelliJ's "New Kotlin
//! Class/File" popup.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::domain::line_edit::{with_separators, SYSTEM_CRLF};
use crate::domain::new_file::{new_file, NewFile, NewKind};
use crate::ui::dialogs;
use crate::theme::ActivePalette as _;

/// The choice picked in the list, and the error under the name.
struct Picker {
    kind: NewKind,
    selected: usize,
    error: Option<String>,
}

impl Picker {
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.kind.choices().len() as isize;
        if n > 0 {
            self.selected = (self.selected as isize + by).rem_euclid(n) as usize;
            cx.notify();
        }
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        v_flex()
            .when_some(self.error.clone(), |el, error| el.child(div().text_xs().text_color(palette.status_conflict).child(error)))
            .children(self.kind.choices().iter().enumerate().map(|(ix, choice)| {
                div()
                    .id(("new-kind", ix))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .text_sm()
                    .when(ix == self.selected, |el| el.bg(palette.selection))
                    .child(*choice)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = ix;
                        cx.notify();
                    }))
            }))
    }
}

/// New › `kind` in `folder` (`dir`: relative to the project); `created` gets
/// the file written.
pub fn open(kind: NewKind, folder: PathBuf, dir: String, created: impl Fn(PathBuf, usize, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let name = cx.new(|cx| InputState::new(window, cx).placeholder(if kind == NewKind::Kotlin || kind == NewKind::Java { "Name" } else { "File name" }));
    let picker = cx.new(|_| Picker { kind, selected: 0, error: None });
    let focus = name.clone();
    let created = Rc::new(created);
    window.open_dialog(cx, move |dialog, _, _| {
        let (input, picked, created) = (name.clone(), picker.clone(), created.clone());
        let (up, down) = (picker.clone(), picker.clone());
        let (folder, dir) = (folder.clone(), dir.clone());
        dialog
            .title(kind.title())
            .w(px(400.))
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .capture_action(move |_: &gpui_kit::component::input::MoveUp, _, cx| {
                                cx.stop_propagation();
                                up.update(cx, |p, cx| p.step(-1, cx));
                            })
                            .capture_action(move |_: &gpui_kit::component::input::MoveDown, _, cx| {
                                cx.stop_propagation();
                                down.update(cx, |p, cx| p.step(1, cx));
                            })
                            .child(Input::new(&name)),
                    )
                    .child(picker.clone()),
            )
            .footer(dialogs::footer("OK"))
            .on_ok(move |_, window, cx| {
                let typed = input.read(cx).value().to_string();
                let choice = picked.read(cx).selected;
                let written = new_file(kind, choice, &typed, &dir).and_then(|file| write(&folder, &file));
                match written {
                    Ok((path, caret)) => {
                        let created = created.clone();
                        // Once this dialog is closed.
                        window.defer(cx, move |window, cx| created(path, caret, window, cx));
                        true
                    }
                    Err(error) => {
                        picked.update(cx, |p, cx| {
                            p.error = Some(error);
                            cx.notify();
                        });
                        false
                    }
                }
            })
    });
    dialogs::focus_input(&focus, window, cx);
}

fn write(folder: &std::path::Path, file: &NewFile) -> Result<(PathBuf, usize), String> {
    let path = folder.join(&file.path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if path.exists() {
        return Err(format!("File '{name}' already exists"));
    }
    let failed = |e: std::io::Error| format!("Cannot create '{name}': {e}");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    std::fs::write(&path, with_separators(&file.text, SYSTEM_CRLF).as_bytes()).map_err(failed)?;
    Ok((path, file.caret))
}
