//! Android Studio's New › Vector Asset for a local SVG: the file, the
//! drawable's name, size, opacity and mirroring, with a preview. Finish
//! writes `res/drawable/<name>.xml` and opens it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::component::{
    Disableable as _, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::{DialogClose, DialogFooter},
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::domain::svg_import::{self, SvgImport, VectorOptions};
use crate::domain::vector_drawable;
use crate::infra::project_writer::DiskProjectWriter;
use crate::domain::new_project::ProjectWriter as _;
use crate::theme::ActivePalette as _;
use crate::ui::dialogs;
use crate::ui::new_module_dialog::Created;

/// Larger files aren't icons.
const MAX_BYTES: u64 = 4 << 20;

struct Wizard {
    root: PathBuf,
    /// The `res` folder, relative to the project.
    res: String,
    file: Entity<InputState>,
    name: Entity<InputState>,
    width: Entity<InputState>,
    height: Entity<InputState>,
    opacity: Entity<InputState>,
    auto_mirrored: bool,
    /// The name follows the file until edited.
    name_edited: bool,
    svg: Option<Result<SvgImport, String>>,
    preview: Option<Arc<Image>>,
    /// Why the last Finish failed.
    failure: Option<String>,
    _subscriptions: Vec<Subscription>,
}

fn read_svg(path: &str) -> Result<SvgImport, String> {
    let path = match path.strip_prefix("~/") {
        Some(rest) => crate::android::sdk::home().map_or_else(|| PathBuf::from(path), |home| home.join(rest)),
        None => PathBuf::from(path),
    };
    let size = std::fs::metadata(&path).map_err(|e| format!("Cannot read '{}': {e}", path.display()))?.len();
    if size > MAX_BYTES {
        return Err("The file is too large for a vector drawable".to_owned());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Cannot read '{}': {e}", path.display()))?;
    svg_import::parse(&text)
}

impl Wizard {
    fn new(root: PathBuf, res: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let file = cx.new(|cx| InputState::new(window, cx).placeholder("SVG file"));
        let name = cx.new(|cx| InputState::new(window, cx).default_value("ic_vector"));
        let width = cx.new(|cx| InputState::new(window, cx).default_value("24"));
        let height = cx.new(|cx| InputState::new(window, cx).default_value("24"));
        let opacity = cx.new(|cx| InputState::new(window, cx).default_value("100"));
        let mut subscriptions = vec![
            cx.subscribe_in(&file, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.file_changed(window, cx);
                }
            }),
            cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_edited = true;
                    this.changed(cx);
                }
            }),
        ];
        for input in [&width, &height, &opacity] {
            subscriptions.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.changed(cx);
                }
            }));
        }
        Self { root, res, file, name, width, height, opacity, auto_mirrored: false, name_edited: false, svg: None, preview: None, failure: None, _subscriptions: subscriptions }
    }

    /// Reads the SVG anew: its size (24dp on the longer side) and name.
    fn file_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.file.read(cx).value().trim().to_owned();
        self.svg = (!path.is_empty()).then(|| read_svg(&path));
        if let Some(Ok(svg)) = &self.svg {
            let scale = 24. / svg.width.max(svg.height);
            let dp = |v: f32| ((v * scale * 10.).round() / 10.).to_string();
            let (w, h) = (dp(svg.width), dp(svg.height));
            self.width.update(cx, |s, cx| s.set_value(w, window, cx));
            self.height.update(cx, |s, cx| s.set_value(h, window, cx));
            if !self.name_edited {
                let file = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let name = svg_import::default_name(&file);
                self.name.update(cx, |s, cx| s.set_value(name, window, cx));
            }
        }
        self.changed(cx);
    }

    fn options(&self, cx: &App) -> Result<VectorOptions, String> {
        let number = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<f32>().ok().filter(|v| v.is_finite());
        let (Some(width), Some(height)) = (number(&self.width).filter(|v| *v > 0.), number(&self.height).filter(|v| *v > 0.)) else {
            return Err("The size must be a positive number of dp".to_owned());
        };
        let Some(opacity) = number(&self.opacity).filter(|v| (0. ..=100.).contains(v)) else { return Err("Opacity is a percentage from 0 to 100".to_owned()) };
        Ok(VectorOptions { width, height, alpha: opacity / 100., auto_mirrored: self.auto_mirrored })
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.failure = None;
        self.preview = match (&self.svg, self.options(cx)) {
            (Some(Ok(svg)), Ok(options)) => {
                // Drawn to fit the preview box.
                let scale = 128. / options.width.max(options.height);
                let xml = svg_import::vector_xml(svg, &options);
                vector_drawable::to_svg(&xml, scale, &|_| None).ok().map(|image| Arc::new(Image::from_bytes(ImageFormat::Svg, image.svg.into_bytes())))
            }
            _ => None,
        };
        cx.notify();
    }

    fn target(&self, cx: &App) -> String {
        format!("{}/drawable/{}.xml", self.res, self.name.read(cx).value().trim())
    }

    /// What keeps Finish from going on.
    fn problem(&self, cx: &App) -> Option<String> {
        match &self.svg {
            None => return Some("Choose an SVG file".to_owned()),
            Some(Err(error)) => return Some(error.clone()),
            Some(Ok(_)) => {}
        }
        if let Some(error) = svg_import::name_error(self.name.read(cx).value().trim()) {
            return Some(error);
        }
        let target = self.target(cx);
        if self.root.join(&target).exists() {
            return Some(format!("'{target}' already exists"));
        }
        self.options(cx).err()
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("SVG file".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| {
                this.file.update(cx, |s, cx| s.set_value(path.display().to_string(), window, cx));
                this.file_changed(window, cx);
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Wizard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let row = |label: &'static str, field: AnyElement| h_flex().gap_2().child(div().w(px(90.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(field));
        let file = h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&self.file).small()))
            .child(Button::new("vector-asset-browse").small().label("…").on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))));
        let size = h_flex()
            .gap_2()
            .child(div().w(px(70.)).child(Input::new(&self.width).small()))
            .child(div().text_sm().child("×"))
            .child(div().w(px(70.)).child(Input::new(&self.height).small()))
            .child(div().text_sm().text_color(palette.text_secondary).child("dp"));
        let opacity = h_flex().gap_2().child(div().w(px(70.)).child(Input::new(&self.opacity).small())).child(div().text_sm().text_color(palette.text_secondary).child("%"));
        let mirrored = Checkbox::new("vector-asset-mirror").label("Enable auto mirroring for RTL layout").checked(self.auto_mirrored).on_change(cx.listener(|this, value: &bool, _, cx| {
            this.auto_mirrored = *value;
            this.changed(cx);
        }));
        let problem = self.failure.clone().or_else(|| self.problem(cx));
        let warnings = self.svg.as_ref().and_then(|s| s.as_ref().ok()).map(|s| s.warnings.clone()).unwrap_or_default();
        let form = v_flex()
            .flex_1()
            .min_w_0()
            .gap_3()
            .child(row("Path", file.into_any_element()))
            .child(row("Name", Input::new(&self.name).small().into_any_element()))
            .child(row("Size", size.into_any_element()))
            .child(row("Opacity", opacity.into_any_element()))
            .child(mirrored)
            .child(div().text_xs().text_color(palette.text_secondary).child(format!("Output: {}", self.target(cx))))
            .children(warnings.into_iter().take(4).map(|w| div().text_xs().text_color(palette.text_secondary).child(w)))
            .when_some(problem, |el, problem| el.child(div().text_xs().text_color(palette.status_conflict).child(problem)));
        // A light card, so black icons show in a dark theme.
        let preview = div()
            .w(px(152.))
            .h(px(152.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .border_1()
            .border_color(palette.border)
            .bg(rgb(0xe8e8e8))
            .when_some(self.preview.clone(), |el, image| el.child(img(image).max_w(px(128.)).max_h(px(128.))));
        h_flex().h(px(300.)).items_start().gap_4().child(form).child(preview)
    }
}

/// Writes the drawable; false (with the reason shown) if it couldn't.
fn finish(wizard: &Entity<Wizard>, created: &Created, window: &mut Window, cx: &mut App) -> bool {
    let w = wizard.read(cx);
    if w.problem(cx).is_some() {
        return false;
    }
    let (Some(Ok(svg)), Ok(options)) = (&w.svg, w.options(cx)) else { return false };
    let target = w.target(cx);
    match DiskProjectWriter.write(&w.root.join(&target), &svg_import::vector_xml(svg, &options)) {
        Ok(()) => {
            let created = created.clone();
            // Once this dialog is closed.
            window.defer(cx, move |window, cx| created(vec![target.clone()], target, window, cx));
            true
        }
        Err(error) => {
            wizard.update(cx, |w, cx| {
                w.failure = Some(error);
                cx.notify();
            });
            false
        }
    }
}

pub fn open(root: PathBuf, res: String, created: Created, window: &mut Window, cx: &mut App) {
    let wizard = cx.new(|cx| Wizard::new(root, res, window, cx));
    dialogs::focus_input(&wizard.read(cx).file.clone(), window, cx);
    window.open_dialog(cx, move |dialog, _, cx| {
        let (enter, done) = (wizard.clone(), wizard.clone());
        let (on_ok, on_finish) = (created.clone(), created.clone());
        let valid = wizard.read(cx).problem(cx).is_none();
        dialog
            .title("Vector Asset")
            .w(px(680.))
            .child(wizard.clone())
            .footer(
                DialogFooter::new().gap_2().child(DialogClose::new().child(Button::new("vector-asset-cancel").label("Cancel").outline())).child(Button::new("vector-asset-finish").label("Finish").primary().disabled(!valid).on_click(move |_, window, cx| {
                    if finish(&done, &on_finish, window, cx) {
                        window.close_dialog(cx);
                    }
                })),
            )
            .on_ok(move |_, window, cx| finish(&enter, &on_ok, window, cx))
    });
}
