//! A vector drawable's preview, as Android Studio's drawable editor shows
//! it: Code / Split / Design at the top right, the picture beside the XML
//! (Split, the default) or alone (Design), its size in dp, redrawn as the
//! XML is edited; zoom in / out, 1:1 and fit; `@color/…` from the
//! project's resources.

use std::hash::{Hash as _, Hasher as _};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{Selectable as _, h_flex, v_flex};
use gpui_kit::{AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px};

use super::FileEditor;
use crate::domain::android_resources::ResourceRef;
use crate::domain::android_theme;
use crate::domain::drawable::{self, Lookup};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common::tool_button;

/// The drawable editor's view mode.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum VectorMode {
    Code,
    #[default]
    Split,
    Design,
}

/// The picture is drawn this big at most, its longer side.
const PREVIEW: f32 = 256.;

pub(super) struct VectorPreview {
    hash: u64,
    /// The picture, its size in dp and the px per dp it was drawn at, or
    /// why there's none.
    result: Result<(Arc<gpui_kit::Image>, f32, f32, f32), String>,
    /// The transparency chessboard behind the picture, when shown.
    chessboard: Option<Arc<gpui_kit::Image>>,
    /// A selector's items: their states and pictures.
    states: Vec<(String, Arc<gpui_kit::Image>)>,
}

/// A selector item's picture, its longer side.
const STATE: f32 = 48.;

/// Color, value and drawable lookups in the project's resources, for
/// `drawable::Lookup`; theme attributes (`?attr/colorPrimary`) from the
/// theme in the manifest of `file`'s module.
#[allow(clippy::type_complexity)]
pub(super) fn resource_lookups(
    table: Option<std::sync::Arc<std::sync::RwLock<crate::usecase::android_resources::ResourceTable>>>,
    root: std::path::PathBuf,
    file: &str,
    libraries: Vec<std::path::PathBuf>,
    framework: Option<std::sync::Arc<crate::usecase::android_resources::ResourceTable>>,
) -> (impl Fn(&str) -> Option<u32>, impl Fn(&str) -> Option<String>, impl Fn(&str) -> Option<String>, impl Fn(&str) -> Option<drawable::Bitmap>) {
    let reference = |value: &str| -> Option<ResourceRef> {
        let (kind, name) = value.strip_prefix('@')?.split_once('/')?;
        Some(ResourceRef::new(kind, name))
    };
    let theme = Rc::new(Theme::new(table.clone(), root.clone(), file, libraries, framework));
    let (t3, t4) = (table.clone(), table);
    let root4 = root.clone();
    let (th1, th2) = (theme.clone(), theme);
    (
        move |value: &str| th1.color(value, 0),
        move |value: &str| th2.plain(value),
        move |value: &str| {
            let path = t3.as_ref()?.read().ok()?.drawable_xml(&reference(value)?)?.path.to_string();
            std::fs::read_to_string(root.join(path)).ok()
        },
        move |value: &str| t4.as_ref()?.read().ok()?.load_bitmap(&root4, &reference(value)?),
    )
}

/// The app theme's attributes, its styles read from the project's values
/// files as they're asked for.
struct Theme {
    table: Option<std::sync::Arc<std::sync::RwLock<crate::usecase::android_resources::ResourceTable>>>,
    root: std::path::PathBuf,
    name: Option<String>,
    /// Styles by file read so far.
    files: std::cell::RefCell<std::collections::HashMap<String, Vec<(String, android_theme::Style)>>>,
    /// The project's libraries' AARs, and their values once read.
    libraries: Vec<std::path::PathBuf>,
    library: std::cell::OnceCell<android_theme::LibraryValues>,
    /// The SDK platform's resources (`android:Theme.Material.Light`).
    framework: Option<std::sync::Arc<crate::usecase::android_resources::ResourceTable>>,
}

impl Theme {
    fn new(table: Option<std::sync::Arc<std::sync::RwLock<crate::usecase::android_resources::ResourceTable>>>, root: std::path::PathBuf, file: &str, libraries: Vec<std::path::PathBuf>, framework: Option<std::sync::Arc<crate::usecase::android_resources::ResourceTable>>) -> Self {
        // The module's main manifest (`app/src/main/res/…` → `app/src/main/AndroidManifest.xml`),
        // else the app module's.
        let file = root.join(file);
        let text = file.to_string_lossy().into_owned();
        let module = text.rfind("/src/").map(|i| std::path::PathBuf::from(&text[..i]));
        let name = module
            .into_iter()
            .chain([root.join("app")])
            .find_map(|m| std::fs::read_to_string(m.join("src/main/AndroidManifest.xml")).ok().and_then(|t| android_theme::manifest_theme(&t)));
        Self { table, root, name, files: Default::default(), libraries, library: Default::default(), framework }
    }

    /// The libraries' values, read the first time they're needed.
    fn library(&self) -> &android_theme::LibraryValues {
        self.library.get_or_init(|| {
            let mut values = android_theme::LibraryValues::default();
            for aar in &self.libraries {
                if let Some(text) = crate::index::libraries::aar_values(aar) {
                    values.add(&text);
                }
                for (name, text) in crate::index::libraries::aar_color_lists(aar) {
                    values.add_color_list(&name, &text);
                }
            }
            values
        })
    }

    /// A style in the project, else in a library (the theme's parents
    /// usually go on into AppCompat's or Material's).
    fn style(&self, name: &str) -> Option<android_theme::Style> {
        match name.strip_prefix("android:") {
            Some(name) => self.framework_style(name),
            None => self.project_style(name).or_else(|| self.library().style(name)),
        }
    }

    /// A framework style, from the SDK platform's values, its names
    /// prefixed as the app sees them.
    fn framework_style(&self, name: &str) -> Option<android_theme::Style> {
        let path = self.framework.as_ref()?.declarations(&ResourceRef::new("style", name)).first()?.path.to_string();
        let mut files = self.files.borrow_mut();
        let styles = files.entry(path.clone()).or_insert_with(|| std::fs::read_to_string(&path).map(|t| android_theme::parse_styles(&t)).unwrap_or_default());
        styles.iter().find(|(n, _)| n == name).map(|(_, s)| android_theme::framework_style(s.clone()))
    }

    /// `@android:color/x`'s value in the SDK platform, references followed.
    fn framework_value(&self, value: &str) -> Option<String> {
        let (kind, name) = value.trim().strip_prefix("@android:")?.split_once('/')?;
        self.framework.as_ref()?.value(&ResourceRef::new(kind, name))
    }

    fn project_style(&self, name: &str) -> Option<android_theme::Style> {
        let path = {
            let table = self.table.as_ref()?.read().ok()?;
            table.declarations(&ResourceRef::new("style", name)).first()?.path.to_string()
        };
        let mut files = self.files.borrow_mut();
        let styles = files.entry(path.clone()).or_insert_with(|| std::fs::read_to_string(self.root.join(&path)).map(|t| android_theme::parse_styles(&t)).unwrap_or_default());
        styles.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone())
    }

    /// A color value's RGBA: `#…`; `?attr/…` through the theme; the
    /// project's, a library's or the SDK platform's `@color/…`, a color
    /// state list's default item with its own references resolved the same
    /// way (`?attr/colorControlNormal` → `?android:attr/textColorSecondary`
    /// → the framework's `secondary_text_material_light` list).
    fn color(&self, value: &str, depth: u8) -> Option<u32> {
        let value = value.trim();
        if depth > 16 {
            return None;
        }
        if value.starts_with('?') {
            return self.color(&self.value(value)?, depth + 1);
        }
        if value.starts_with('#') {
            return crate::domain::android_resources::parse_color(value);
        }
        let (kind, name) = value.strip_prefix('@')?.split_once('/')?;
        // A value, else a color state list file.
        let found = |table: &crate::usecase::android_resources::ResourceTable, r: &ResourceRef| {
            let declarations = table.declarations(r);
            declarations.iter().find_map(|d| d.value.clone()).map(Ok).or_else(|| declarations.iter().find(|d| d.path.ends_with(".xml")).map(|d| Err(d.path.to_string())))
        };
        if let Some(kind) = kind.strip_prefix("android:") {
            return match self.framework.as_ref().and_then(|f| found(f, &ResourceRef::new(kind, name))) {
                Some(Ok(v)) => self.color(&android_theme::framework_value(&v), depth + 1),
                Some(Err(path)) => self.color_list(&std::fs::read_to_string(path).ok()?, true, depth),
                // No SDK: the plain framework colors.
                None => crate::domain::vector_drawable::resolve(value, &|_| None),
            };
        }
        let project = self.table.as_ref().and_then(|t| found(&*t.read().ok()?, &ResourceRef::new(kind, name)));
        match project {
            Some(Ok(v)) => return self.color(&v, depth + 1),
            Some(Err(path)) => return self.color_list(&std::fs::read_to_string(self.root.join(path)).ok()?, false, depth),
            None => {}
        }
        let library = self.library();
        if let Some(v) = library.values.get(&(kind.to_owned(), name.to_owned())) {
            return self.color(v, depth + 1);
        }
        self.color_list(library.color_lists.get(name)?, false, depth)
    }

    /// A color state list's default color, its alpha multiplied in.
    fn color_list(&self, text: &str, framework: bool, depth: u8) -> Option<u32> {
        let (color, alpha) = android_theme::color_list_default(text)?;
        let app = |v: &str| if framework { android_theme::framework_value(v) } else { v.to_owned() };
        let rgba = self.color(&app(&color), depth + 1)?;
        let alpha = alpha.and_then(|a| self.plain(&app(&a))?.trim().parse::<f32>().ok()).unwrap_or(1.);
        Some(android_theme::with_alpha(rgba, alpha))
    }

    /// A plain value (a dimension, a number…): literal, through the theme,
    /// or the SDK platform's, the project's or a library's resource.
    fn plain(&self, value: &str) -> Option<String> {
        let value = if value.starts_with('?') { self.value(value)? } else { value.trim().to_owned() };
        if !value.starts_with('@') {
            return Some(value);
        }
        if let Some(v) = self.framework_value(&value) {
            return Some(v);
        }
        let (kind, name) = value.strip_prefix('@')?.split_once('/')?;
        let r = ResourceRef::new(kind, name);
        self.table.as_ref().and_then(|t| t.read().ok()?.value(&r)).or_else(|| self.library().resolve(&value).filter(|v| !v.starts_with('@')))
    }

    /// `?attr/x`'s value, following attributes that point at others.
    fn value(&self, value: &str) -> Option<String> {
        let theme = self.name.as_deref()?;
        let mut value = value.to_owned();
        for _ in 0..8 {
            let Some(attr) = android_theme::attr_name(&value) else { return Some(value) };
            value = android_theme::attr_value(theme, &attr, &|n| self.style(n))?;
        }
        None
    }
}

impl FileEditor {
    /// A drawable or mipmap XML file: the ones that may be vectors.
    fn is_drawable_xml(&self) -> bool {
        let folder = std::path::Path::new(&self.path).parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.path.ends_with(".xml") && (folder.starts_with("drawable") || folder.starts_with("mipmap")) && self.revision.is_none()
    }

    /// The preview for the current text, redrawn when it changed; none for
    /// files that aren't vectors.
    fn vector_preview(&mut self, cx: &mut Context<Self>) -> Option<&VectorPreview> {
        if !self.is_drawable_xml() {
            return None;
        }
        let text = self.state.read(cx).value().to_string();
        let mut hasher = std::hash::DefaultHasher::new();
        text.hash(&mut hasher);
        self.vector_zoom.map(f32::to_bits).hash(&mut hasher);
        self.vector_chessboard.hash(&mut hasher);
        let hash = hasher.finish();
        if self.vector.as_ref().map(|v| v.hash) != Some(hash) {
            if !drawable::is_previewable(&text) {
                self.vector = None;
                return None;
            }
            let index = self.code_index.as_ref().map(|i| i.read(cx));
            let table = index.as_ref().map(|i| i.resources.clone());
            let root = index.and_then(|i| i.root().map(|r| r.to_path_buf())).unwrap_or_default();
            // The libraries' AARs: their themes and values.
            let libraries: Vec<std::path::PathBuf> = index.as_ref().and_then(|i| i.index.read().ok().map(|x| x.external.libraries.iter().filter_map(|l| l.aar.clone()).collect())).unwrap_or_default();
            let framework = index.as_ref().and_then(|i| i.framework_table());
            let lookups = resource_lookups(table, root, &self.path, libraries, framework);
            let lookup = Lookup { color: &lookups.0, value: &lookups.1, drawable: &lookups.2, bitmap: &lookups.3 };
            // Measure first, then draw at the zoom (or the preview's size).
            let zoom = self.vector_zoom;
            let result = drawable::render(&text, 1., &lookup).and_then(|first| {
                let scale = zoom.unwrap_or_else(|| fit(first.width, first.height));
                let image = drawable::render(&text, scale, &lookup)?;
                Ok((Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Svg, image.svg.into_bytes())), image.width, image.height, scale))
            });
            let states = drawable::states(&text, STATE, &lookup)
                .into_iter()
                .map(|(label, svg)| (label, Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Svg, svg.into_bytes()))))
                .collect();
            let chessboard = match (&result, self.vector_chessboard) {
                (Ok((_, w, h, scale)), true) => Some(Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Svg, chessboard_svg(w * scale, h * scale).into_bytes()))),
                _ => None,
            };
            self.vector = Some(VectorPreview { hash, result, chessboard, states });
        }
        self.vector.as_ref()
    }

    /// Code / Split / Design, for the editor's header.
    pub(super) fn vector_mode_buttons(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.vector_preview(cx)?;
        let mode = self.vector_mode;
        let button = |id: &'static str, icon, tip: &'static str, m: VectorMode, cx: &mut Context<Self>| {
            tool_button(id, icon, tip).selected(mode == m).on_click(cx.listener(move |this, _, _, cx| {
                this.vector_mode = m;
                cx.notify();
            }))
        };
        Some(
            h_flex()
                .gap_0p5()
                .child(button("vector-code", icons::LIST_FILES, "Code", VectorMode::Code, cx))
                .child(button("vector-split", icons::SPLIT_VERTICALLY, "Split", VectorMode::Split, cx))
                .child(button("vector-design", icons::PREVIEW, "Design", VectorMode::Design, cx))
                .into_any_element(),
        )
    }

    /// Whether the XML is hidden behind the preview (Design).
    pub(super) fn vector_design_only(&self) -> bool {
        self.vector.is_some() && self.is_drawable_xml() && self.vector_mode == VectorMode::Design
    }

    /// The preview pane beside the XML (Split) or instead of it (Design).
    pub(super) fn vector_pane(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.vector_mode == VectorMode::Code {
            return None;
        }
        let palette = cx.palette().clone();
        let design = self.vector_mode == VectorMode::Design;
        let zoomed = self.vector_zoom.is_some();
        let chessboard = self.vector_chessboard;
        let preview = self.vector_preview(cx)?;
        let body = match &preview.result {
            Ok((image, w, h, scale)) => {
                let scale = *scale;
                let label = if zoomed { format!("{} × {} dp · {}%", trim(*w), trim(*h), (scale * 100.).round()) } else { format!("{} × {} dp", trim(*w), trim(*h)) };
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .relative()
                            .w(px(w * scale))
                            .h(px(h * scale))
                            .flex_none()
                            .border_1()
                            .border_color(palette.border)
                            .children(preview.chessboard.clone().map(|c| gpui_kit::img(c).absolute().top_0().left_0().size_full()))
                            .child(gpui_kit::img(image.clone()).absolute().top_0().left_0().size_full()),
                    )
                    .child(div().text_xs().text_color(palette.text_secondary).child(label))
                    .into_any_element()
            }
            Err(e) => div().text_sm().text_color(palette.status_conflict).child(format!("Cannot render the drawable: {e}")).into_any_element(),
        };
        // A selector's state list under its default state.
        let states = (!preview.states.is_empty()).then(|| {
            h_flex().flex_wrap().justify_center().gap_3().pt_4().children(preview.states.iter().map(|(label, image)| {
                v_flex()
                    .items_center()
                    .gap_1()
                    .child(gpui_kit::img(image.clone()).max_w(px(STATE)).max_h(px(STATE)).flex_none())
                    .child(div().text_xs().text_color(palette.text_secondary).child(label.clone()))
            }))
        });
        let body = v_flex().items_center().child(body).children(states).into_any_element();
        // Zoom: out, in, 1:1 (a px per dp), fit.
        let current = match &preview.result {
            Ok((_, _, _, scale)) => *scale,
            Err(_) => 1.,
        };
        let zoom_button = |id: &'static str, icon, tip: &'static str, to: Option<f32>, cx: &mut Context<Self>| {
            tool_button(id, icon, tip).on_click(cx.listener(move |this, _, _, cx| {
                this.vector_zoom = to;
                cx.notify();
            }))
        };
        let zoom_bar = h_flex()
            .gap_0p5()
            .flex_none()
            .child(zoom_button("vector-zoom-out", icons::ZOOM_OUT, "Zoom Out", Some(step(current, false)), cx))
            .child(zoom_button("vector-zoom-in", icons::ZOOM_IN, "Zoom In", Some(step(current, true)), cx))
            .child(zoom_button("vector-zoom-actual", icons::ACTUAL_ZOOM, "Zoom to Actual Size (100%)", Some(1.), cx))
            .child(zoom_button("vector-zoom-fit", icons::FIT_CONTENT, "Zoom to Fit Screen", None, cx).selected(!zoomed))
            .child(tool_button("vector-chessboard", icons::GRID, "Toggle Transparency Chessboard").selected(chessboard).on_click(cx.listener(|this, _, _, cx| {
                this.vector_chessboard = !this.vector_chessboard;
                cx.notify();
            })));
        Some(
            v_flex()
                .when(design, |el| el.flex_1())
                .when(!design, |el| el.w(px(PREVIEW + 80.)).flex_none().border_l_1().border_color(palette.border))
                .h_full()
                .bg(palette.panel)
                .child(h_flex().justify_end().p_1().child(zoom_bar))
                .child(
                    div()
                        .id("vector-preview-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_scroll()
                        .child(div().min_w_full().min_h_full().flex().items_center().justify_center().p_4().child(body)),
                )
                .into_any_element(),
        )
    }
}

/// IntelliJ's transparency chessboard: 5 px cells, white and light gray.
fn chessboard_svg(width: f32, height: f32) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs><pattern id="c" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="10" height="10" fill="#ffffff"/><rect width="5" height="5" fill="#c0c0c0"/><rect x="5" y="5" width="5" height="5" fill="#c0c0c0"/></pattern></defs><rect width="{width}" height="{height}" fill="url(#c)"/></svg>"##
    )
}

/// The preview's own size: the longer side `PREVIEW` px.
fn fit(width: f32, height: f32) -> f32 {
    PREVIEW / width.max(height).max(1.)
}

/// The next zoom in (or out) from `scale`, in IntelliJ's image viewer
/// steps: doubling and halving, from 1/16 to 64.
fn step(scale: f32, zoom_in: bool) -> f32 {
    let next = if zoom_in { scale * 2. } else { scale / 2. };
    // Snap to a power of two so 1:1 stays reachable.
    let snapped = 2f32.powf(next.log2().round());
    snapped.clamp(1. / 16., 64.)
}

/// `24` rather than `24.0`.
fn trim(v: f32) -> String {
    if v.fract() == 0. { format!("{}", v as i64) } else { format!("{v}") }
}
