//! Go to Parent (→) / Child (←) Commit, as IntelliJ's Log: straight there
//! when there is one, else a numbered list to pick from.

use super::*;

impl LogView {
    pub(super) fn on_go_to_parent(&mut self, _: &GoToParent, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_linked(true, window, cx);
    }

    pub(super) fn on_go_to_child(&mut self, _: &GoToChild, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_linked(false, window, cx);
    }

    fn go_to_linked(&mut self, parents: bool, window: &mut Window, cx: &mut Context<Self>) {
        // IntelliJ does nothing with several commits selected.
        if !self.extra_selection.is_empty() {
            return;
        }
        let model = self.model.read(cx);
        let Some(row) = model.selected_index() else { return };
        let mut targets: Vec<(usize, String)> = model
            .linked_rows(row, parents)
            .into_iter()
            .map(|ix| {
                let c = &model.commits()[ix];
                // IntelliJ's `shortenTextWithEllipsis(subject, 40, 0, "...")`.
                let subject = match c.subject.char_indices().nth(40) {
                    Some(_) => format!("{}...", c.subject.chars().take(37).collect::<String>()),
                    None => c.subject.clone(),
                };
                let text = format!("{} \u{201c}{subject}\u{201d} by {} on {}", c.short_hash(), c.author_name, crate::ui::common::format_date(c.author_time));
                (ix, text)
            })
            .collect();
        match targets.len() {
            0 => {}
            1 => self.move_selection(targets.remove(0).0 as isize - row as isize, cx),
            _ => self.pick_linked(parents, row, targets, window, cx),
        }
    }

    /// 1–9 go to an entry at once, ↑ ↓ and Enter pick one.
    fn pick_linked(&mut self, parents: bool, row: usize, targets: Vec<(usize, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let title = if parents { "Select Parent to Navigate" } else { "Select Child to Navigate" };
        let targets = Rc::new(targets);
        let selected = Rc::new(std::cell::Cell::new(0usize));
        let log = cx.entity();
        let focus = cx.focus_handle();
        let dialog_focus = focus.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let palette = cx.palette().clone();
            let pick = {
                let (targets, log) = (targets.clone(), log.clone());
                Rc::new(move |n: usize, window: &mut Window, cx: &mut App| {
                    let Some(&(ix, _)) = targets.get(n) else { return };
                    window.close_dialog(cx);
                    log.update(cx, |this, cx| {
                        this.move_selection(ix as isize - row as isize, cx);
                        window.focus(&this.focus, cx);
                    });
                })
            };
            let list = v_flex()
                .id("linked-commits")
                .track_focus(&dialog_focus)
                .on_key_down({
                    let (pick, selected, count) = (pick.clone(), selected.clone(), targets.len());
                    move |e: &gpui_kit::KeyDownEvent, window, cx| {
                        let key = e.keystroke.key.as_str();
                        match key {
                            "up" => selected.set((selected.get() + count - 1) % count),
                            "down" => selected.set((selected.get() + 1) % count),
                            "enter" => pick(selected.get(), window, cx),
                            _ => match key.parse::<usize>() {
                                Ok(n @ 1..=9) if !e.keystroke.modifiers.modified() => pick(n - 1, window, cx),
                                _ => return,
                            },
                        }
                        cx.stop_propagation();
                        window.refresh();
                    }
                })
                .children(targets.iter().enumerate().map(|(n, (_, text))| {
                    let pick = pick.clone();
                    h_flex()
                        .id(("linked-commit", n))
                        .h(px(26.))
                        .px_2()
                        .gap_2()
                        .rounded(px(4.))
                        .text_sm()
                        .cursor_pointer()
                        .when(n == selected.get(), |el| el.bg(palette.selection))
                        .hover(|s| s.bg(palette.hover))
                        .on_click(move |_, window, cx| pick(n, window, cx))
                        .child(div().w(px(16.)).text_color(palette.text_secondary).child(if n < 9 { (n + 1).to_string() } else { String::new() }))
                        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(text.clone()))
                }));
            dialog.title(title).w(px(560.)).child(list)
        });
        window.focus(&focus, cx);
    }
}
