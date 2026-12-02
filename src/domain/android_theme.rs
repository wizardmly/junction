//! Theme attributes (`?attr/colorPrimary`, `?android:attr/textColorPrimary`)
//! as the app's theme gives them: the theme from the manifest, its items,
//! then its parents' (an explicit `parent`, or the name before the last
//! dot), as Android's `Resources.Theme` looks them up.

/// One `<style>`: its parent and items, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    /// The parent's name (`Theme.MaterialComponents.DayNight`); a framework
    /// parent keeps its `android:` prefix.
    pub parent: Option<String>,
    /// `(name, value)`: `colorPrimary`, `android:colorAccent`.
    pub items: Vec<(String, String)>,
}

/// The styles a values XML declares.
pub fn parse_styles(text: &str) -> Vec<(String, Style)> {
    let Ok(doc) = roxmltree::Document::parse(text) else { return Vec::new() };
    doc.root_element()
        .children()
        .filter(|n| n.has_tag_name("style"))
        .filter_map(|n| {
            let name = n.attribute("name")?.to_owned();
            let parent = match n.attribute("parent") {
                // `parent=""` ends the chain, even for a dotted name.
                Some(p) => {
                    let p = p.trim();
                    let p = p.strip_prefix("@style/").or_else(|| p.strip_prefix("style/")).unwrap_or(p);
                    let p = p.strip_prefix("@android:style/").map(|s| format!("android:{s}")).unwrap_or_else(|| p.to_owned());
                    (!p.is_empty()).then_some(p)
                }
                None => name.rsplit_once('.').map(|(prefix, _)| prefix.to_owned()),
            };
            let items = n
                .children()
                .filter(|c| c.has_tag_name("item"))
                .filter_map(|c| Some((c.attribute("name")?.trim().to_owned(), c.text().unwrap_or("").trim().to_owned())))
                .collect();
            Some((name, Style { parent, items }))
        })
        .collect()
}

/// `?attr/colorPrimary` → `colorPrimary`, `?android:attr/colorAccent` →
/// `android:colorAccent`; None for anything else.
pub fn attr_name(value: &str) -> Option<String> {
    let rest = value.trim().strip_prefix('?')?;
    let (framework, rest) = match rest.strip_prefix("android:") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let name = rest.strip_prefix("attr/").unwrap_or(rest);
    if name.is_empty() || name.contains('/') {
        return None;
    }
    Some(if framework { format!("android:{name}") } else { name.to_owned() })
}

/// The application's theme in a manifest (`@style/Theme.App` → `Theme.App`).
pub fn manifest_theme(manifest: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(manifest).ok()?;
    let app = doc.descendants().find(|n| n.has_tag_name("application"))?;
    let theme = app.attribute(("http://schemas.android.com/apk/res/android", "theme"))?;
    theme.strip_prefix("@style/").map(str::to_owned)
}

/// The value `theme` gives the attribute `name` (`colorPrimary`), walking
/// its parents; `style` finds a style by name (None for one not in the
/// project, such as a library's or the framework's).
pub fn attr_value(theme: &str, name: &str, style: &dyn Fn(&str) -> Option<Style>) -> Option<String> {
    let mut current = Some(theme.to_owned());
    // Against parent loops.
    for _ in 0..32 {
        let s = style(&current?)?;
        if let Some((_, value)) = s.items.iter().rev().find(|(n, _)| n == name) {
            return Some(value.clone());
        }
        current = s.parent;
    }
    None
}

/// A library's resources as its AAR ships them merged in
/// `res/values/values.xml`: its styles (the theme chain goes on into them,
/// `Theme.MaterialComponents.DayNight` and its parents) and its plain values
/// (`@color/design_default_color_primary`).
#[derive(Clone, Debug, Default)]
pub struct LibraryValues {
    pub styles: Vec<(String, Style)>,
    /// `(type, name)` → value as written.
    pub values: std::collections::HashMap<(String, String), String>,
    /// Color state lists (`res/color/name.xml`) by name, as written.
    pub color_lists: std::collections::HashMap<String, String>,
}

impl LibraryValues {
    /// Adds a library's values.xml; what's there already wins (the
    /// libraries in the order the project lists them).
    pub fn add(&mut self, text: &str) {
        self.styles.extend(parse_styles(text));
        let Ok(doc) = roxmltree::Document::parse(text) else { return };
        for n in doc.root_element().children().filter(|n| n.is_element()) {
            let kind = match n.tag_name().name() {
                "item" => n.attribute("type"),
                k @ ("color" | "dimen" | "integer" | "bool" | "fraction" | "string") => Some(k),
                _ => None,
            };
            if let (Some(kind), Some(name)) = (kind, n.attribute("name")) {
                self.values.entry((kind.to_owned(), name.to_owned())).or_insert_with(|| n.text().unwrap_or("").trim().to_owned());
            }
        }
    }

    /// Adds a library's color state list `res/color/{name}.xml`.
    pub fn add_color_list(&mut self, name: &str, text: &str) {
        self.color_lists.entry(name.to_owned()).or_insert_with(|| text.to_owned());
    }

    pub fn style(&self, name: &str) -> Option<Style> {
        self.styles.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone())
    }

    /// `@color/x`'s value, following references to the library's other
    /// values; the reference itself when the library doesn't have it.
    pub fn resolve(&self, value: &str) -> Option<String> {
        let mut value = value.trim().to_owned();
        for _ in 0..8 {
            let Some((kind, name)) = value.strip_prefix('@').and_then(|r| r.split_once('/')) else { return Some(value) };
            if kind.starts_with("android:") {
                return Some(value);
            }
            value = match self.values.get(&(kind.to_owned(), name.to_owned())) {
                Some(v) => v.clone(),
                // A color state list: its default color.
                None if kind == "color" => return self.default_color(self.color_lists.get(name)?),
                None => return None,
            };
        }
        None
    }

    /// A color state list's default color (see [`color_list_default`]),
    /// its references followed into the library's values. `#AARRGGBB`.
    fn default_color(&self, list: &str) -> Option<String> {
        let (color, alpha) = color_list_default(list)?;
        let color = crate::domain::android_resources::parse_color(&self.resolve(&color)?)?;
        let alpha = match alpha {
            Some(a) => self.resolve(&a)?.trim().parse::<f32>().ok()?,
            None => 1.,
        };
        let rgba = with_alpha(color, alpha);
        Some(format!("#{:02X}{:06X}", rgba & 0xFF, rgba >> 8))
    }
}

/// A color state list's default item as `ColorStateList.getDefaultColor`
/// picks it: the first item without states, else the first. Its
/// `android:color` and `android:alpha` (or `app:alpha`) as written.
pub fn color_list_default(list: &str) -> Option<(String, Option<String>)> {
    const ANDROID: &str = "http://schemas.android.com/apk/res/android";
    let doc = roxmltree::Document::parse(list).ok()?;
    let items: Vec<_> = doc.root_element().children().filter(|n| n.has_tag_name("item")).collect();
    let stateless = |n: &roxmltree::Node| !n.attributes().any(|a| a.name().starts_with("state_"));
    let item = items.iter().find(|n| stateless(n)).or(items.first())?;
    let alpha = item.attribute((ANDROID, "alpha")).or_else(|| item.attributes().find(|a| a.name() == "alpha").map(|a| a.value()));
    Some((item.attribute((ANDROID, "color"))?.trim().to_owned(), alpha.map(|a| a.trim().to_owned())))
}

/// An RGBA color with its alpha multiplied by `alpha` (0–1).
pub fn with_alpha(rgba: u32, alpha: f32) -> u32 {
    let a = ((rgba & 0xFF) as f32 * alpha.clamp(0., 1.)).round() as u32;
    (rgba & !0xFF) | a
}

/// A value written in a framework resource as the app sees it:
/// `@color/x` → `@android:color/x`, `?attr/x` → `?android:attr/x`.
pub fn framework_value(value: &str) -> String {
    let v = value.trim();
    if let Some(rest) = v.strip_prefix('@').filter(|r| !r.starts_with("android:") && r.contains('/')) {
        format!("@android:{rest}")
    } else if let Some(rest) = v.strip_prefix('?').filter(|r| !r.starts_with("android:")) {
        format!("?android:{rest}")
    } else {
        v.to_owned()
    }
}

/// A framework style (`data/res/values/themes_material.xml`) as seen from
/// an app: its names are the framework's own, so its parent, item names
/// and references take the `android:` prefix (`colorAccent` →
/// `android:colorAccent`, `@color/accent_material_light` →
/// `@android:color/accent_material_light`).
pub fn framework_style(style: Style) -> Style {
    let prefixed = |n: &str| if n.starts_with("android:") { n.to_owned() } else { format!("android:{n}") };
    Style { parent: style.parent.as_deref().map(prefixed), items: style.items.iter().map(|(n, v)| (prefixed(n), framework_value(v))).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_theme_attributes() {
        let xml = r#"<resources>
            <style name="Theme.App" parent="Theme.Base"><item name="colorPrimary">@color/brand</item></style>
            <style name="Theme.Base" parent="@style/Theme.MaterialComponents"><item name="colorPrimary">#111111</item><item name="colorAccent">#222222</item><item name="android:colorAccent">#333333</item></style>
            <style name="Theme.App.Dark"><item name="colorSurface">#000000</item></style>
            <style name="Loop" parent="Loop"/>
        </resources>"#;
        let styles = parse_styles(xml);
        assert_eq!(styles[1].1.parent.as_deref(), Some("Theme.MaterialComponents"));
        assert_eq!(styles[2].1.parent.as_deref(), Some("Theme.App"));
        let find = |n: &str| styles.iter().find(|(s, _)| s == n).map(|(_, s)| s.clone());
        assert_eq!(attr_value("Theme.App", "colorPrimary", &find).as_deref(), Some("@color/brand"));
        assert_eq!(attr_value("Theme.App.Dark", "colorAccent", &find).as_deref(), Some("#222222"));
        assert_eq!(attr_value("Theme.App", "android:colorAccent", &find).as_deref(), Some("#333333"));
        assert_eq!(attr_value("Theme.App", "colorError", &find), None);
        assert_eq!(attr_value("Loop", "x", &find), None);
        assert_eq!(attr_name("?attr/colorPrimary").as_deref(), Some("colorPrimary"));
        assert_eq!(attr_name("?colorPrimary").as_deref(), Some("colorPrimary"));
        assert_eq!(attr_name("?android:attr/colorAccent").as_deref(), Some("android:colorAccent"));
        assert_eq!(attr_name("@color/x"), None);
        let manifest = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"><application android:theme="@style/Theme.App"/></manifest>"#;
        assert_eq!(manifest_theme(manifest).as_deref(), Some("Theme.App"));
    }

    #[test]
    fn goes_on_into_a_library_theme() {
        let mut library = LibraryValues::default();
        library.add(r#"<resources>
            <color name="design_default_color_primary">#6200EE</color>
            <color name="brand_alias">@color/design_default_color_primary</color>
            <item type="dimen" name="corner">4dp</item>
            <style name="Theme.MaterialComponents.Light" parent="Base.Theme.MaterialComponents.Light"/>
            <style name="Base.Theme.MaterialComponents.Light" parent="Theme.AppCompat.Light"><item name="colorPrimary">@color/design_default_color_primary</item></style>
        </resources>"#);
        library.add(r#"<resources><color name="design_default_color_primary">#000000</color></resources>"#);
        let app = parse_styles(r#"<resources><style name="Theme.App" parent="Theme.MaterialComponents.Light"/></resources>"#);
        let find = |n: &str| app.iter().find(|(s, _)| s == n).map(|(_, s)| s.clone()).or_else(|| library.style(n));
        let value = attr_value("Theme.App", "colorPrimary", &find).unwrap();
        assert_eq!(value, "@color/design_default_color_primary");
        // The first library's value wins; references are followed.
        assert_eq!(library.resolve(&value).as_deref(), Some("#6200EE"));
        assert_eq!(library.resolve("@color/brand_alias").as_deref(), Some("#6200EE"));
        assert_eq!(library.resolve("@dimen/corner").as_deref(), Some("4dp"));
        assert_eq!(library.resolve("@color/missing"), None);
        // A color state list: the item without states, its alpha applied.
        library.add(r#"<resources><item type="dimen" format="float" name="emphasis">0.5</item><color name="on_variant">#FF49454F</color></resources>"#);
        let ns = r#"xmlns:android="http://schemas.android.com/apk/res/android""#;
        library.add_color_list("secondary_text", &format!(r#"<selector {ns}><item android:state_enabled="false" android:color="@color/brand_alias"/><item android:alpha="@dimen/emphasis" android:color="@color/on_variant"/></selector>"#));
        assert_eq!(library.resolve("@color/secondary_text").as_deref(), Some("#8049454F"));
        library.add_color_list("states_only", &format!(r##"<selector {ns}><item android:state_checked="true" android:color="#123456"/></selector>"##));
        assert_eq!(library.resolve("@color/states_only").as_deref(), Some("#FF123456"));
    }

    #[test]
    fn picks_a_color_lists_default_item() {
        let list = r#"<selector xmlns:android="http://schemas.android.com/apk/res/android">
            <item android:state_enabled="false" android:alpha="@dimen/disabled_alpha_material_light" android:color="@color/secondary_text_default_material_light"/>
            <item android:alpha="?android:attr/disabledAlpha" android:color="?attr/colorControlNormal"/>
        </selector>"#;
        assert_eq!(color_list_default(list), Some(("?attr/colorControlNormal".into(), Some("?android:attr/disabledAlpha".into()))));
        let first = r#"<selector xmlns:android="http://schemas.android.com/apk/res/android"><item android:state_checked="true" android:color="@color/a"/></selector>"#;
        assert_eq!(color_list_default(first), Some(("@color/a".into(), None)));
        assert_eq!(with_alpha(0x112233FF, 0.5), 0x11223380);
        assert_eq!(framework_value("?attr/textColorSecondary"), "?android:attr/textColorSecondary");
        assert_eq!(framework_value("@color/x"), "@android:color/x");
        assert_eq!(framework_value("#fff"), "#fff");
    }

    #[test]
    fn goes_on_into_a_framework_theme() {
        let framework = parse_styles(r#"<resources>
            <style name="Theme.Material.Light" parent="Theme.Light"><item name="colorAccent">@color/accent_material_light</item><item name="colorControlActivated">?attr/colorAccent</item></style>
            <style name="Theme.Light" parent="Theme"/>
        </resources>"#);
        let app = parse_styles(r#"<resources><style name="Theme.App" parent="@android:style/Theme.Material.Light"/></resources>"#);
        let find = |n: &str| match n.strip_prefix("android:") {
            Some(n) => framework.iter().find(|(s, _)| s == n).map(|(_, s)| framework_style(s.clone())),
            None => app.iter().find(|(s, _)| s == n).map(|(_, s)| s.clone()),
        };
        assert_eq!(attr_value("Theme.App", "android:colorAccent", &find).as_deref(), Some("@android:color/accent_material_light"));
        assert_eq!(attr_value("Theme.App", "android:colorControlActivated", &find).as_deref(), Some("?android:attr/colorAccent"));
        assert_eq!(find("android:Theme.Material.Light").unwrap().parent.as_deref(), Some("android:Theme.Light"));
        assert_eq!(attr_value("Theme.App", "colorAccent", &find), None);
    }
}
