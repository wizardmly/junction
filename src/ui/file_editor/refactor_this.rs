//! Refactor This (Ctrl+Alt+Shift+T, macOS ⌃T), IntelliJ's
//! `RefactoringQuickListPopupAction`: the Refactor menu's items for the
//! caret in one numbered popup, Extract/Introduce's under its name.

use gpui_kit::{Action, Context, Window};

use super::FileEditor;
use crate::index::lang::Lang;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Refactoring {
    Rename,
    ChangeSignature,
    Variable,
    Constant,
    Field,
    Parameter,
    Method,
    Inline,
    Move,
    Copy,
    SafeDelete,
}

impl Refactoring {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Rename => "Rename…",
            Self::ChangeSignature => "Change Signature…",
            Self::Variable => "Introduce Variable…",
            Self::Constant => "Introduce Constant…",
            Self::Field => "Introduce Field…",
            Self::Parameter => "Introduce Parameter…",
            Self::Method => "Extract Method…",
            Self::Inline => "Inline…",
            Self::Move => "Move…",
            Self::Copy => "Copy…",
            Self::SafeDelete => "Safe Delete…",
        }
    }

    pub(super) fn action(self) -> Box<dyn Action> {
        match self {
            Self::Rename => Box::new(super::RenameElement),
            Self::ChangeSignature => Box::new(super::ChangeSignature),
            Self::Variable => Box::new(super::IntroduceVariable),
            Self::Constant => Box::new(super::IntroduceConstant),
            Self::Field => Box::new(super::IntroduceField),
            Self::Parameter => Box::new(super::IntroduceParameter),
            Self::Method => Box::new(super::ExtractMethod),
            Self::Inline => Box::new(super::editing::Inline),
            Self::Move => Box::new(super::MoveElement),
            Self::Copy => Box::new(super::CopyElement),
            Self::SafeDelete => Box::new(super::editing::SafeDelete),
        }
    }
}

/// The separator above the `ix`th item of `shown`, with its caption: the
/// Extract/Introduce group is set apart under its name.
pub(super) fn separator(shown: &[Refactoring], ix: usize) -> Option<Option<&'static str>> {
    use Refactoring::*;
    let group = |r: &Refactoring| match r {
        Rename | ChangeSignature => 0,
        Variable | Constant | Field | Parameter => 1,
        Method => 2,
        Inline => 3,
        Move | Copy | SafeDelete => 4,
    };
    let here = group(shown.get(ix)?);
    let before = group(shown.get(ix.checked_sub(1)?)?);
    if here == before {
        return None;
    }
    let introduces = matches!(here, 1 | 2) && !matches!(before, 1 | 2);
    Some(introduces.then_some("Extract/Introduce"))
}

/// Whether the word at `offset` names a function: a `(` follows it (its
/// declaration or a call).
fn names_a_function(text: &str, offset: usize) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let offset = offset.min(text.len());
    let rest = text[offset..].trim_start_matches(word);
    let on_word = rest.len() < text.len() - offset || text[..offset].ends_with(word);
    let rest = rest.trim_start_matches([' ', '\t']);
    // `listOf<String>(…)`.
    let rest = rest.strip_prefix('<').and_then(|r| r.split_once('>')).map_or(rest, |(_, after)| after);
    on_word && rest.starts_with('(')
}

/// The refactorings offered in a file of `path` with the caret at `offset`.
pub(super) fn available(path: &str, text: &str, offset: usize) -> Vec<Refactoring> {
    use Refactoring::*;
    match Lang::from_path(path) {
        Some(Lang::Java | Lang::Kotlin) => {
            let mut all = vec![Rename, ChangeSignature, Variable, Constant, Field, Parameter, Method, Inline, Move, Copy, SafeDelete];
            if !names_a_function(text, offset) {
                all.retain(|r| *r != ChangeSignature);
            }
            all
        }
        // A language server's refactorings.
        Some(_) => vec![Rename, Variable, Constant, Method, Inline],
        None => vec![Rename],
    }
}

impl FileEditor {
    /// Opens the popup at the caret.
    pub fn refactor_this(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.text(cx);
        let items = available(&self.path, &text, self.state.read(cx).cursor());
        self.choose_refactoring(items, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Refactoring::*;

    #[test]
    fn change_signature_only_on_a_function() {
        let text = "fun load(id: Int) = listOf<Int>(id)";
        for at in ["load", "oad(", "listOf"] {
            assert!(available("a/A.kt", text, text.find(at).unwrap()).contains(&ChangeSignature), "{at}");
        }
        for at in ["id: Int", " = ", "fun"] {
            assert!(!available("a/A.kt", text, text.find(at).unwrap()).contains(&ChangeSignature), "{at}");
        }
        assert_eq!(available("res/values/strings.xml", "<resources/>", 0), [Rename]);
    }

    #[test]
    fn introductions_sit_under_their_name() {
        let shown = [Rename, Variable, Constant, Method, Inline, Move, Copy, SafeDelete];
        let separators: Vec<_> = (0..shown.len()).map(|ix| separator(&shown, ix)).collect();
        assert_eq!(separators, [None, Some(Some("Extract/Introduce")), None, Some(None), Some(None), Some(None), None, None]);
    }
}
