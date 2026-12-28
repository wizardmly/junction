use std::{
    cell::RefCell,
    ops::Range,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui::{HighlightStyle, SharedString, Task};
use gpui_base::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit as BaseInputEdit, InputHighlighter,
    InputHighlighterFactory,
};
use ropey::Rope;
use tree_sitter::{InputEdit, ParseOptions, Point};

use super::{LanguageRegistry, SyntaxHighlighter, highlighter::{mask_source, parse_input_bytes}};

pub(crate) fn input_highlighter_factory() -> InputHighlighterFactory {
    Rc::new(|language| {
        LanguageRegistry::singleton().has_parser(language).then(|| {
            Box::new(TreeSitterInputHighlighter::new(language)) as Box<dyn InputHighlighter>
        })
    })
}

const SYNC_PARSE_TIMEOUT: Duration = Duration::from_millis(2);
const SYNC_PARSE_MAX_BYTES: usize = 256 * 1024;
const PARSE_DEBOUNCE: Duration = Duration::from_millis(150);
/// Junction: how long an editing-context query may spend reparsing a tree
/// that only followed the edits; the provider it replaces had as long.
const CONTEXT_REPARSE_BUDGET: Duration = Duration::from_millis(5);

struct TreeSitterInputHighlighter {
    inner: Rc<RefCell<SyntaxHighlighter>>,
    parse_task: Rc<RefCell<Option<Task<()>>>>,
}

impl TreeSitterInputHighlighter {
    fn new(language: &str) -> Self {
        Self {
            inner: Rc::new(RefCell::new(SyntaxHighlighter::new(language))),
            parse_task: Rc::new(RefCell::new(None)),
        }
    }

    /// Settle after the edits reached the tree: drop a pending background
    /// parse when the synchronous one `completed`, or schedule one for `text`.
    fn finish_update(
        &mut self,
        completed: bool,
        text: &Rope,
        folding: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        if completed {
            self.parse_task.borrow_mut().take();
            return;
        }

        let highlighter = self.inner.clone();
        let parse_task = self.parse_task.clone();
        let language = highlighter.borrow().language().clone();
        let old_tree = highlighter.borrow().tree().cloned();
        let injection_data = highlighter.borrow().injection_parse_data();
        let mask_data = highlighter.borrow().mask_data();
        let text = text.clone();
        let text_for_apply = text.clone();
        let cancel = Arc::new(AtomicBool::new(false));

        let task = cx.spawn_in(window, async move |entity, cx| {
            struct CancelOnDrop(Arc<AtomicBool>);
            impl Drop for CancelOnDrop {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Relaxed);
                }
            }
            let _cancel_guard = CancelOnDrop(cancel.clone());
            cx.background_executor().timer(PARSE_DEBOUNCE).await;

            let parse_cancel = cancel.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (mut parser, grammar) =
                        LanguageRegistry::singleton().parser(&language).ok()?;
                    parser.set_language(&grammar).ok()?;
                    let mut progress = |_: &tree_sitter::ParseState| {
                        if parse_cancel.load(Ordering::Relaxed) {
                            std::ops::ControlFlow::Break(())
                        } else {
                            std::ops::ControlFlow::Continue(())
                        }
                    };
                    let options = ParseOptions::new().progress_callback(&mut progress);
                    let mut old_tree = old_tree;
                    let (source, masked) = match mask_data {
                        Some((mask, previous)) => mask_source(mask, &text, &previous, old_tree.as_mut()),
                        None => (text.clone(), Vec::new()),
                    };
                    let tree = parser.parse_with_options(
                        &mut |offset, _| parse_input_bytes(&source, offset),
                        old_tree.as_ref(),
                        Some(options),
                    )?;
                    if parse_cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    let injections = injection_data.map_or_else(Default::default, |data| {
                        SyntaxHighlighter::compute_injection_layers(data, &tree, &text)
                    });
                    let folds = if folding {
                        extract_fold_ranges(&tree, &language)
                    } else {
                        Vec::new()
                    };
                    Some((tree, injections, folds, masked))
                })
                .await;

            if let Some((tree, injections, folds, masked)) = result {
                {
                    let mut highlighter = highlighter.borrow_mut();
                    highlighter.apply_background_tree(tree, &text_for_apply, injections);
                    highlighter.set_masked(masked);
                }
                let _ = entity.update(cx, |state, cx| {
                    state.apply_highlighter_fold_candidates(folds, cx);
                });
            }
        });
        parse_task.borrow_mut().replace(task);
    }
}

impl SyntaxHighlighter {
    pub(crate) fn update_input(
        &mut self,
        edit: Option<BaseInputEdit>,
        text: &Rope,
        timeout: Option<Duration>,
    ) -> bool {
        self.update(edit.map(to_tree_sitter_edit), text, timeout)
    }
}

impl InputHighlighter for TreeSitterInputHighlighter {
    fn language(&self) -> SharedString {
        self.inner.borrow().language().clone()
    }

    fn update(
        &mut self,
        edit: Option<BaseInputEdit>,
        text: &Rope,
        folding: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        let edit = edit.map(to_tree_sitter_edit);
        let completed = {
            let mut highlighter = self.inner.borrow_mut();
            if text.len() > SYNC_PARSE_MAX_BYTES {
                highlighter.edit_tree(edit, text);
                false
            } else {
                highlighter.update(edit, text, Some(SYNC_PARSE_TIMEOUT))
            }
        };
        self.finish_update(completed, text, folding, window, cx);
    }

    fn update_batch(
        &mut self,
        edits: &[(BaseInputEdit, Rope)],
        folding: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        let Some((_, text)) = edits.last() else {
            return;
        };
        let edits: Vec<InputEdit> = edits
            .iter()
            .map(|(edit, _)| to_tree_sitter_edit(*edit))
            .collect();
        let completed = {
            let mut highlighter = self.inner.borrow_mut();
            if text.len() > SYNC_PARSE_MAX_BYTES {
                for edit in edits {
                    highlighter.edit_tree(Some(edit), text);
                }
                false
            } else {
                highlighter.update_edits(&edits, text, Some(SYNC_PARSE_TIMEOUT))
            }
        };
        self.finish_update(completed, text, folding, window, cx);
    }

    fn syntax_contexts(
        &self,
        text: &Rope,
        offsets: &[usize],
    ) -> Option<Vec<gpui_base::input::SyntaxContext>> {
        self.inner
            .try_borrow_mut()
            .ok()?
            .syntax_contexts(text, offsets, CONTEXT_REPARSE_BUDGET)
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        self.inner.borrow().styles(range, resolver)
    }
    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        let inner = self.inner.borrow();
        let language = inner.language().clone();
        inner
            .tree()
            .map(|tree| extract_fold_ranges(tree, &language))
            .unwrap_or_default()
    }

    fn fold_ranges_for_edit(&self, range: Range<usize>, _: &Rope) -> Vec<FoldRange> {
        let inner = self.inner.borrow();
        let language = inner.language().clone();
        inner
            .tree()
            .map(|tree| extract_fold_ranges_in_range(tree, range, &language))
            .unwrap_or_default()
    }
}

fn to_tree_sitter_edit(edit: BaseInputEdit) -> InputEdit {
    InputEdit {
        start_byte: edit.start_byte,
        old_end_byte: edit.old_end_byte,
        new_end_byte: edit.new_end_byte,
        start_position: Point::new(edit.start_position.row, edit.start_position.column),
        old_end_position: Point::new(edit.old_end_position.row, edit.old_end_position.column),
        new_end_position: Point::new(edit.new_end_position.row, edit.new_end_position.column),
    }
}

use super::fold_rules::last_row;

/// Junction: the folds the editor takes from `tree`, for the app's tests.
pub fn syntax_folds(tree: &tree_sitter::Tree, language: &str) -> Vec<FoldRange> {
    extract_fold_ranges(tree, language)
}

fn extract_fold_ranges(tree: &tree_sitter::Tree, language: &str) -> Vec<FoldRange> {
    extract_fold_ranges_in_range(tree, 0..usize::MAX, language)
}

fn extract_fold_ranges_in_range(
    tree: &tree_sitter::Tree,
    byte_range: Range<usize>,
    language: &str,
) -> Vec<FoldRange> {
    fn collect(node: tree_sitter::Node, bytes: &Range<usize>, language: &str, ranges: &mut Vec<FoldRange>) {
        if node.end_byte() <= bytes.start || node.start_byte() >= bytes.end {
            return;
        }
        let start = node.start_position().row;
        let end = last_row(node);
        let min = super::fold_rules::min_extra_rows(language);
        if end.saturating_sub(start) < min {
            return;
        }
        // Junction: Kotlin, Java and XML fold what IntelliJ folds (fold_rules).
        if !super::fold_rules::has_rules(language) {
            ranges.push(FoldRange::new(start, end));
        } else if let Some((start, end)) = super::fold_rules::fold_rows(language, node)
            && end.saturating_sub(start) >= min
        {
            ranges.push(FoldRange::new(start, end));
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            collect(child, bytes, language, ranges);
        }
    }

    let root = tree.root_node();
    let mut ranges = Vec::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        collect(child, &byte_range, language, &mut ranges);
    }
    // Junction: a run of top-level imports folds as one, like IntelliJ's
    // import list. Java has a node per import, nothing around them
    // (Kotlin's `import_list` is already a node).
    let mut run: Option<(tree_sitter::Node, tree_sitter::Node)> = None;
    let flush = |run: Option<(tree_sitter::Node, tree_sitter::Node)>, ranges: &mut Vec<FoldRange>| {
        if let Some((first, last)) = run {
            let (start, end) = (first.start_position().row, last_row(last));
            if end.saturating_sub(start) >= 2 && last.end_byte() > byte_range.start && first.start_byte() < byte_range.end {
                ranges.push(FoldRange::new(start, end));
            }
        }
    };
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() == "import_declaration" {
            run = Some((run.map_or(child, |(first, _)| first), child));
        } else {
            flush(run.take(), &mut ranges);
        }
    }
    flush(run, &mut ranges);
    ranges.sort_by_key(|range| range.start_line);
    ranges.dedup_by_key(|range| range.start_line);
    ranges
}
