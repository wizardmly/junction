use super::*;

fn one(svg: &str) -> VectorPath {
    let mut import = parse(svg).unwrap();
    assert_eq!(import.paths.len(), 1, "{import:?}");
    import.paths.remove(0)
}

#[test]
fn writes_a_material_icon_as_android_studio() {
    let import = parse(r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" height="24" width="24" viewBox="0 0 24 24"><path d="M0 0h24v24H0z" fill="none"/><path d="M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z"/></svg>"#).unwrap();
    assert!(import.warnings.is_empty());
    let xml = vector_xml(&import, &VectorOptions { width: 24., height: 24., alpha: 1., auto_mirrored: false });
    assert_eq!(
        xml,
        "<vector xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:width=\"24dp\"\n    android:height=\"24dp\"\n    android:viewportWidth=\"24\"\n    android:viewportHeight=\"24\">\n    <path\n        android:fillColor=\"#FF000000\"\n        android:pathData=\"M20,11L7.83,11L13.42,5.41L12,4L4,12L12,20L13.41,18.59L7.83,13L20,13L20,11Z\"/>\n</vector>\n"
    );
    let xml = vector_xml(&import, &VectorOptions { width: 48., height: 48., alpha: 0.5, auto_mirrored: true });
    assert!(xml.contains("android:width=\"48dp\"") && xml.contains("android:alpha=\"0.5\"\n    android:autoMirrored=\"true\">"), "{xml}");
}

#[test]
fn reads_path_data_that_runs_together() {
    let d = one(r#"<svg viewBox="0 0 24 24"><path d="M1 1l.5.5-1-1a2 2 0 012 2s1 1 2 2q1 0 2 1t2 2Z"/></svg>"#).data;
    // `s` with no curve before it starts at the point; `t` mirrors the control.
    assert_eq!(d, "M1,1L1.5,1.5L0.5,0.5A2,2 0 0 1 2.5,2.5C2.5,2.5 3.5,3.5 4.5,4.5Q5.5,4.5 6.5,5.5Q7.5,6.5 8.5,7.5Z");
    // Junk ends the path where it is.
    assert_eq!(one(r#"<svg viewBox="0 0 2 2"><path d="M0 0L1 1 garbage"/></svg>"#).data, "M0,0L1,1");
}

#[test]
fn works_transforms_into_the_path() {
    // The viewBox's offset.
    let path = one(r#"<svg viewBox="0 -960 960 960"><path d="M0-960h10a5 5 0 0 1 5 5"/></svg>"#);
    assert_eq!(path.data, "M0,0L10,0A5,5 0 0 1 15,5");
    // Groups nest, and the stroke grows with the scale.
    let path = one(r##"<svg viewBox="0 0 24 24"><g transform="translate(2,3)" fill="none" stroke="#f00"><g transform="scale(2)"><line x1="0" y1="0" x2="1" y2="1"/></g></g></svg>"##);
    assert_eq!((path.data.as_str(), path.stroke_width, path.fill, path.stroke), ("M2,3L4,5", 2., None, Some(0xffff0000)));
    // A rotated arc becomes curves ending where it did.
    let path = one(r#"<svg viewBox="0 0 24 24"><path transform="rotate(90 12 12)" d="M2 12A10 10 0 0 1 22 12"/></svg>"#);
    assert!(path.data.starts_with("M12,2C17.523,2 22,6.477 22,12C22,17.523 17.523,22 12,22"), "{}", path.data);
}

#[test]
fn turns_shapes_into_paths() {
    let import = parse(r##"<svg viewBox="0 0 24 24"><rect x="1" y="1" width="10" height="8"/><rect width="10" height="8" rx="2"/><circle cx="12" cy="12" r="4"/><polygon points="0,0 4,0 4,4"/></svg>"##).unwrap();
    let data: Vec<&str> = import.paths.iter().map(|p| p.data.as_str()).collect();
    assert_eq!(data[0], "M1,1L11,1L11,9L1,9Z");
    assert_eq!(data[1], "M2,0L8,0A2,2 0 0 1 10,2L10,6A2,2 0 0 1 8,8L2,8A2,2 0 0 1 0,6L0,2A2,2 0 0 1 2,0Z");
    assert_eq!(data[2], "M8,12A4,4 0 0 1 16,12A4,4 0 0 1 8,12Z");
    assert_eq!(data[3], "M0,0L4,0L4,4Z");
}

#[test]
fn computes_styles() {
    let svg = r##"<svg viewBox="0 0 24 24"><style>/* c */ .a{fill:#0f0;stroke:red} #b{fill:blue}</style>
<g opacity="0.5" fill-rule="evenodd"><path class="a" id="b" style="stroke-width:3;fill-opacity:50%" d="M0 0h1v1z"/></g>
<path class="a" fill="white" d="M0 0h2v2z"/>
<path fill="rgba(255,0,0,0.5)" d="M0 0h3v3z"/>
<g display="none"><path d="M0 0h4v4z"/></g></svg>"##;
    let import = parse(svg).unwrap();
    assert_eq!(import.paths.len(), 3);
    let first = &import.paths[0];
    assert_eq!((first.fill, first.stroke, first.stroke_width, first.even_odd), (Some(0xff0000ff), Some(0xffff0000), 3., true));
    assert_eq!((first.fill_alpha, first.stroke_alpha), (0.25, 0.5));
    // A stylesheet beats a presentation attribute.
    assert_eq!(import.paths[1].fill, Some(0xff00ff00));
    let xml = vector_xml(&import, &VectorOptions { width: 24., height: 24., alpha: 1., auto_mirrored: false });
    assert!(xml.contains("android:fillColor=\"#FF0000FF\"\n        android:fillAlpha=\"0.25\"\n        android:fillType=\"evenOdd\""), "{xml}");
    assert!(xml.contains("android:fillColor=\"#FFFF0000\"\n        android:fillAlpha=\"0.502\""), "{xml}");
}

#[test]
fn reports_what_it_leaves_out() {
    let svg = r##"<svg viewBox="0 0 24 24"><defs><linearGradient id="g"><stop offset="0" stop-color="#123456"/></linearGradient><path id="p" d="M0 0h1v1z"/></defs>
<use href="#p" x="2" y="3" fill="url(#g)"/><text>hi</text></svg>"##;
    let import = parse(svg).unwrap();
    assert_eq!((import.paths[0].data.as_str(), import.paths[0].fill), ("M2,3L3,3L3,4Z", Some(0xff123456)));
    assert_eq!(import.warnings, ["Gradients and patterns aren't converted: the first color is used", "<text> isn't supported"]);
    assert_eq!(parse("<vector/>"), Err("Not an SVG file".to_owned()));
    assert!(parse("<svg viewBox=\"0 0 1 1\"><image/></svg>").is_err_and(|e| e.contains("<image>")));
}

#[test]
fn names_and_places_the_drawable() {
    assert_eq!(default_name("Arrow Back-24px.svg"), "ic_arrow_back_24px");
    assert_eq!(default_name("ic_add.svg"), "ic_add");
    assert_eq!(name_error("ic_add"), None);
    assert!(name_error("1a").is_some() && name_error("ic-a").is_some() && name_error("").is_some());
    let files = vec!["core/ui/src/main/res/values/strings.xml".to_owned(), "app/src/main/AndroidManifest.xml".to_owned()];
    assert_eq!(res_dir("app/src/main/res/drawable", &files).as_deref(), Some("app/src/main/res"));
    assert_eq!(res_dir("core/ui/src/main/java", &files).as_deref(), Some("core/ui/src/main/res"));
    assert_eq!(res_dir("core/ui", &files).as_deref(), Some("core/ui/src/main/res"));
    assert_eq!(res_dir("", &files).as_deref(), Some("app/src/main/res"));
    assert_eq!(res_dir("", &files[..1]).as_deref(), Some("core/ui/src/main/res"));
    assert_eq!(res_dir("", &[]), None);
}
