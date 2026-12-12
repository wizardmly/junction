//! IntelliJ's `ModifierKeyDoubleClickHandler` for the editor's multi-caret
//! gestures: press Ctrl twice quickly (Option on macOS) and keep it down
//! the second time, then ↑ / ↓ is Clone Caret Above / Below, ← / → is
//! Left / Right with Selection and Home / End selects to the line start /
//! end. The keys repeat while the modifier stays down; releasing it or
//! any other key ends the gesture. Clone Caret Above / Below have no
//! plain shortcut in the default keymap, this is how they are reached.

use std::time::{Duration, Instant};

use gpui_kit::component::input;
use gpui_kit::{Action, Context, Keystroke, Modifiers, Subscription, Window};

use super::FileEditor;

/// IntelliJ's gap between the presses and releases of the double click.
const GAP: Duration = Duration::from_millis(300);

/// The modifier of the gesture: `getMultiCaretActionModifier`.
fn modifier() -> Modifiers {
    if cfg!(target_os = "macos") { Modifiers::alt() } else { Modifiers::control() }
}

/// The press / release / press sequence of the modifier alone.
#[derive(Default)]
pub(crate) struct Gesture {
    first_pressed: bool,
    first_released: bool,
    second_pressed: bool,
    last: Option<Instant>,
    /// Whether the modifier alone was down at the last change.
    down: bool,
}

impl Gesture {
    fn reset(&mut self) {
        self.first_pressed = false;
        self.first_released = false;
        self.second_pressed = false;
    }

    fn late(&self, now: Instant) -> bool {
        self.last.is_some_and(|last| now.duration_since(last) > GAP)
    }

    /// Follows the modifier keys going down and up.
    pub(crate) fn modifiers_changed(&mut self, modifiers: Modifiers, now: Instant) {
        let alone = modifiers == modifier();
        let none = modifiers.number_of_modifiers() == 0;
        if alone && !self.down {
            if self.first_pressed && self.late(now) {
                self.reset();
            }
            if !self.first_pressed {
                self.first_pressed = true;
                self.last = Some(now);
            } else if self.first_released && !self.second_pressed {
                self.second_pressed = true;
                self.last = Some(now);
            } else {
                self.reset();
            }
        } else if none && self.down {
            if self.first_pressed && !self.first_released && !self.late(now) {
                self.first_released = true;
                self.last = Some(now);
            } else {
                self.reset();
            }
        } else if !alone {
            // Another modifier joined in.
            self.reset();
        }
        self.down = alone;
    }

    /// The action a key runs while the gesture holds; any other key ends it.
    pub(crate) fn key(&mut self, keystroke: &Keystroke) -> Option<Box<dyn Action>> {
        if matches!(keystroke.key.as_str(), "shift" | "control" | "alt" | "platform" | "function") {
            return None;
        }
        let armed = self.first_pressed && self.first_released && self.second_pressed && self.down;
        let action: Option<Box<dyn Action>> = if armed && keystroke.modifiers == modifier() {
            match keystroke.key.as_str() {
                "up" => Some(Box::new(gpui_kit::base::input::AddCursorAbove)),
                "down" => Some(Box::new(gpui_kit::base::input::AddCursorBelow)),
                "left" => Some(Box::new(gpui_kit::base::actions::SelectLeft)),
                "right" => Some(Box::new(gpui_kit::base::actions::SelectRight)),
                "home" => Some(Box::new(input::SelectToStartOfLine)),
                "end" => Some(Box::new(input::SelectToEndOfLine)),
                _ => None,
            }
        } else {
            None
        };
        if action.is_none() {
            self.reset();
        }
        action
    }
}

impl FileEditor {
    /// Takes the gesture's keys before the key bindings (Ctrl+↑ / ↓ scroll).
    pub(crate) fn watch_double_modifier(cx: &mut Context<Self>) -> Subscription {
        let weak = cx.entity().downgrade();
        cx.intercept_keystrokes(move |event, window, cx| {
            let Some(this) = weak.upgrade() else { return };
            let state = this.read(cx).state.clone();
            let focused = gpui_kit::Focusable::focus_handle(state.read(cx), cx).contains_focused(window, cx);
            let action = this.update(cx, |this, _| {
                if focused { this.double_modifier.key(&event.keystroke) } else { this.double_modifier.reset(); None }
            });
            if let Some(action) = action {
                window.dispatch_action(action, cx);
                cx.stop_propagation();
            }
        })
    }

    pub(crate) fn double_modifier_changed(&mut self, modifiers: Modifiers, _: &mut Window) {
        self.double_modifier.modifiers_changed(modifiers, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str, modifiers: Modifiers) -> Keystroke {
        Keystroke { key: k.into(), key_char: None, modifiers }
    }

    fn double_click(g: &mut Gesture, t: Instant, step: u64) {
        g.modifiers_changed(modifier(), t);
        g.modifiers_changed(Modifiers::default(), t + Duration::from_millis(step));
        g.modifiers_changed(modifier(), t + Duration::from_millis(2 * step));
    }

    #[test]
    fn double_click_and_hold_clones_carets_repeatedly() {
        let mut g = Gesture::default();
        double_click(&mut g, Instant::now(), 100);
        for _ in 0..3 {
            assert_eq!(g.key(&key("down", modifier())).map(|a| a.name()), Some("input::AddCursorBelow"));
        }
        assert_eq!(g.key(&key("up", modifier())).map(|a| a.name()), Some("input::AddCursorAbove"));
        assert_eq!(g.key(&key("home", modifier())).map(|a| a.name()), Some("input::SelectToStartOfLine"));
        // Releasing the modifier ends it: the next Ctrl+↓ scrolls.
        g.modifiers_changed(Modifiers::default(), Instant::now());
        g.modifiers_changed(modifier(), Instant::now());
        assert!(g.key(&key("down", modifier())).is_none());
    }

    #[test]
    fn single_or_slow_presses_do_nothing() {
        let mut g = Gesture::default();
        g.modifiers_changed(modifier(), Instant::now());
        assert!(g.key(&key("down", modifier())).is_none());
        let mut g = Gesture::default();
        double_click(&mut g, Instant::now(), 400);
        assert!(g.key(&key("down", modifier())).is_none());
    }

    #[test]
    fn other_keys_and_modifiers_end_the_gesture() {
        let mut g = Gesture::default();
        double_click(&mut g, Instant::now(), 50);
        assert!(g.key(&key("c", modifier())).is_none());
        assert!(g.key(&key("down", modifier())).is_none());
        let mut g = Gesture::default();
        double_click(&mut g, Instant::now(), 50);
        let mut both = modifier();
        both.shift = true;
        assert!(g.key(&key("down", both)).is_none());
        // A key between the clicks breaks the sequence too.
        let mut g = Gesture::default();
        let t = Instant::now();
        g.modifiers_changed(modifier(), t);
        g.modifiers_changed(Modifiers::default(), t);
        assert!(g.key(&key("a", Modifiers::default())).is_none());
        g.modifiers_changed(modifier(), t);
        assert!(g.key(&key("down", modifier())).is_none());
    }
}
