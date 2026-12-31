//! Add Mnemonic Bookmark (Ctrl+F11): IntelliJ's chooser of 1–9, 0 and A–Z
//! (`BookmarkTypeChooser`). Typing a mnemonic sets it at once; a click picks
//! it and a second one saves, as does Enter, with the description written
//! below. A mnemonic another bookmark has is marked; picking it moves it here.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, ElementId, InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::bookmarks::{Bookmarks, MNEMONICS};
use crate::theme::ActivePalette as _;

/// `line`: `None` for a file bookmark.
pub fn choose_mnemonic(file: String, line: Option<u32>, text: String, window: &mut Window, cx: &mut App) {
    let current = Bookmarks::get(cx).at(&file, line).cloned();
    let title = match &current {
        None => "Add Mnemonic Bookmark",
        Some(b) if b.mnemonic.is_none() => "Assign Mnemonic",
        Some(_) => "Change Mnemonic",
    };
    let picked = Rc::new(Cell::new(current.as_ref().and_then(|b| b.mnemonic)));
    let written = current.map(|b| b.description).unwrap_or_default();
    let description = cx.new(|cx| InputState::new(window, cx).default_value(written).placeholder("Description (Optional)"));
    let grid = cx.focus_handle();
    let save = {
        let (file, description) = (file.clone(), description.clone());
        Rc::new(move |mnemonic: char, cx: &mut App| {
            let description = description.read(cx).value().trim().to_owned();
            Bookmarks::update(cx, |b| {
                b.set(&file, line, &text, Some(mnemonic));
                b.describe(&file, line, description);
            });
        })
    };
    let focus = grid.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = cx.palette().clone();
        let used: Vec<char> = Bookmarks::get(cx).list.iter().filter(|b| !(b.file == file && b.place() == line)).filter_map(|b| b.mnemonic).collect();
        let cell = |c: char| {
            let selected = picked.get() == Some(c);
            let taken = used.contains(&c);
            let (pick, save) = (picked.clone(), save.clone());
            div()
                .id(ElementId::NamedInteger("mnemonic".into(), c as u64))
                .w(px(28.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if selected { palette.accent } else { palette.border })
                .when(selected, |el| el.bg(palette.selection))
                .when(taken && !selected, |el| el.bg(palette.hover))
                .text_color(if taken && !selected { palette.text_secondary } else { palette.text })
                .cursor_pointer()
                .child(c.to_string())
                .on_click(move |_, window, cx| {
                    if pick.get() == Some(c) {
                        save(c, cx);
                        window.close_dialog(cx);
                    } else {
                        pick.set(Some(c));
                        window.refresh();
                    }
                })
        };
        let row = |chars: &str| h_flex().gap_1().children(chars.chars().map(&cell));
        let typed = save.clone();
        let keys = v_flex()
            .gap_1()
            .track_focus(&focus)
            .on_key_down(move |event, window, cx| {
                let key = &event.keystroke;
                let mut chars = key.key.chars().map(|c| c.to_ascii_uppercase());
                let (Some(c), None) = (chars.next(), chars.next()) else { return };
                if key.modifiers.modified() || !MNEMONICS.contains(c) {
                    return;
                }
                cx.stop_propagation();
                typed(c, cx);
                window.close_dialog(cx);
            })
            .child(row(&MNEMONICS[..10]))
            .child(row(&MNEMONICS[10..20]))
            .child(row(&MNEMONICS[20..30]))
            .child(row(&MNEMONICS[30..]));
        let legend = |color, label: &'static str| h_flex().gap_1().child(div().size(px(8.)).rounded_full().bg(color)).child(label);
        let note = div().text_xs().text_color(palette.text_secondary);
        let body = v_flex()
            .gap_2()
            .child(note.child(v_flex().child("Quickly set: type or double-click mnemonic").child("Provide note: select mnemonic, add description, and press Enter")))
            .child(keys)
            .child(Input::new(&description).small())
            .child(h_flex().gap_4().text_xs().text_color(palette.text_secondary).child(legend(palette.text_secondary, "Already used")).child(legend(palette.accent, "Current")));
        let (pick, save) = (picked.clone(), save.clone());
        dialog
            .title(title)
            .w(px(360.))
            .child(body)
            .on_ok(move |_, _, cx| match pick.get() {
                Some(c) => {
                    save(c, cx);
                    true
                }
                None => false,
            })
    });
    window.defer(cx, move |window, cx| window.focus(&grid, cx));
}
