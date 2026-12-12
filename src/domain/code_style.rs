//! Settings › Editor › Code Style: each language's indent (tab or
//! spaces, its size) and continuation indent, and General's "Detect and
//! use existing file indents", as IntelliJ keeps them; what Reformat Code
//! indents with, under `.editorconfig`.

use crate::domain::imports::{ImportStyle, StarImports};
use crate::domain::line_edit::LineComments;
use crate::domain::reformat::{AnnotationWrap, Braces, Force, IndentStyle, KeepBlankLines, KeepOneLine, MinBlankLines, Operations, Spaces, Wrap, Wrapping};

/// The languages with a code style page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StyleLang {
    Java,
    Kotlin,
    Groovy,
    Xml,
}

impl StyleLang {
    pub const ALL: [StyleLang; 4] = [StyleLang::Java, StyleLang::Kotlin, StyleLang::Groovy, StyleLang::Xml];

    pub fn name(self) -> &'static str {
        match self {
            StyleLang::Java => "Java",
            StyleLang::Kotlin => "Kotlin",
            StyleLang::Groovy => "Groovy",
            StyleLang::Xml => "XML",
        }
    }

    fn key(self) -> &'static str {
        match self {
            StyleLang::Java => "java",
            StyleLang::Kotlin => "kotlin",
            StyleLang::Groovy => "groovy",
            StyleLang::Xml => "xml",
        }
    }

    /// The language Reformat Code formats a file as.
    pub fn of_path(path: &str) -> Option<Self> {
        let ext = path.rsplit_once('.').map(|(_, e)| e)?;
        Some(match ext {
            "java" => StyleLang::Java,
            "kt" | "kts" => StyleLang::Kotlin,
            "gradle" => StyleLang::Groovy,
            "xml" => StyleLang::Xml,
            _ => return None,
        })
    }

    fn index(self) -> usize {
        StyleLang::ALL.iter().position(|l| *l == self).unwrap_or(0)
    }
}

/// One language's Tabs and Indents.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LangStyle {
    pub use_tab: bool,
    pub indent: usize,
    pub continuation: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CodeStyle {
    /// General › "Detect and use existing file indents for editing".
    pub detect_indents: bool,
    /// General › "Hard wrap at": where Reformat Code wraps long lines.
    pub hard_wrap: usize,
    langs: [LangStyle; 4],
    /// Blank Lines › "Keep maximum blank lines" (XML's are its own).
    blank: [KeepBlankLines; 4],
    /// Blank Lines › "Minimum blank lines" (Java's and Kotlin's).
    min_blank: [MinBlankLines; 4],
    /// Spaces (Java's and Kotlin's).
    spaces: [Spaces; 4],
    /// Code Generation › Comment Code (not XML's).
    comments: [LineComments; 4],
    /// Wrapping and Braces (Java's and Kotlin's).
    wrapping: [Wrapping; 4],
    /// Imports › when Optimize Imports uses `*` (Java's, Kotlin's).
    stars: [StarImports; 2],
    /// Java's Wrapping and Braces › Chained method calls › Builder methods.
    builders: Vec<String>,
}

impl Default for CodeStyle {
    /// IntelliJ's defaults: Java and Groovy continue by 8, Kotlin's
    /// official style by 4, Android's XML style by 4.
    fn default() -> Self {
        let style = |continuation| LangStyle { use_tab: false, indent: 4, continuation };
        Self { detect_indents: true, hard_wrap: crate::domain::reformat::RIGHT_MARGIN, langs: [style(8), style(4), style(8), style(4)], blank: Default::default(), min_blank: Default::default(), spaces: Default::default(), comments: Default::default(), wrapping: [Wrapping::JAVA, Wrapping::KOTLIN, Wrapping::JAVA, Wrapping::JAVA], stars: [StarImports::default_for(ImportStyle::Java), StarImports::default_for(ImportStyle::Kotlin)], builders: Vec::new() }
    }
}

impl CodeStyle {
    pub fn get(&self, lang: StyleLang) -> LangStyle {
        self.langs[lang.index()]
    }

    pub fn set(&mut self, lang: StyleLang, style: LangStyle) {
        self.langs[lang.index()] = LangStyle { indent: style.indent.clamp(1, 16), continuation: style.continuation.clamp(0, 32), ..style };
    }

    pub fn keep_blank(&self, lang: StyleLang) -> KeepBlankLines {
        self.blank[lang.index()]
    }

    pub fn set_keep_blank(&mut self, lang: StyleLang, keep: KeepBlankLines) {
        let clamp = |n: usize| n.min(99);
        self.blank[lang.index()] = KeepBlankLines { declarations: clamp(keep.declarations), code: clamp(keep.code), before_rbrace: clamp(keep.before_rbrace) };
    }

    pub fn min_blank(&self, lang: StyleLang) -> MinBlankLines {
        self.min_blank[lang.index()]
    }

    pub fn set_min_blank(&mut self, lang: StyleLang, min: MinBlankLines) {
        self.min_blank[lang.index()] = MinBlankLines::from_values(min.values().map(|n| n.min(99)));
    }

    pub fn spaces(&self, lang: StyleLang) -> Spaces {
        self.spaces[lang.index()]
    }

    pub fn set_spaces(&mut self, lang: StyleLang, spaces: Spaces) {
        self.spaces[lang.index()] = spaces;
    }

    pub fn comments(&self, lang: StyleLang) -> LineComments {
        self.comments[lang.index()]
    }

    pub fn set_comments(&mut self, lang: StyleLang, comments: LineComments) {
        self.comments[lang.index()] = comments;
    }

    /// Wrapping and Braces: how long lists, chains and assignments wrap.
    pub fn wrapping(&self, lang: StyleLang) -> Wrapping {
        self.wrapping[lang.index()]
    }

    pub fn set_wrapping(&mut self, lang: StyleLang, wrapping: Wrapping) {
        self.wrapping[lang.index()] = wrapping;
    }

    fn default_wrapping(lang: StyleLang) -> Wrapping {
        if lang == StyleLang::Kotlin { Wrapping::KOTLIN } else { Wrapping::JAVA }
    }

    /// Imports › "Class count to use import with '*'" and the rest, for
    /// Optimize Imports in a file of `style`.
    pub fn star_imports(&self, style: ImportStyle) -> StarImports {
        self.stars[style as usize].clone()
    }

    pub fn set_star_imports(&mut self, style: ImportStyle, stars: StarImports) {
        let packages = stars.packages.into_iter().map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect();
        self.stars[style as usize] = StarImports { names: stars.names.clamp(1, 999), members: stars.members.clamp(1, 999), packages };
    }

    /// Java's Builder methods: calls that always wrap in a chain.
    pub fn builders(&self) -> &[String] {
        &self.builders
    }

    /// From IntelliJ's comma-separated list (`;` and spaces work too).
    pub fn set_builders(&mut self, names: &str) {
        self.builders = names.split([',', ';', ' ']).map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect();
    }

    /// What a file of `lang` is indented with: `.editorconfig`'s unit
    /// first, then the file's own when detecting (XML never does), else
    /// the language's; the continuation in proportion to the indent. Long
    /// lines wrap at `.editorconfig`'s `max_line_length`, else "Hard wrap at".
    pub fn indents(&self, lang: StyleLang, editorconfig: Option<String>, max_line: Option<usize>) -> IndentStyle {
        let style = self.get(lang);
        let own = if style.use_tab { "\t".to_owned() } else { " ".repeat(style.indent) };
        let detect = self.detect_indents && lang != StyleLang::Xml;
        IndentStyle { unit: editorconfig.or_else(|| (!detect).then(|| own.clone())), fallback: Some(own), continuation: Some((style.continuation, style.indent)), right_margin: Some(max_line.unwrap_or(self.hard_wrap)), keep_blank: self.keep_blank(lang), min_blank: self.min_blank(lang), spaces: self.spaces(lang), wrapping: matches!(lang, StyleLang::Java | StyleLang::Kotlin).then(|| self.wrapping(lang)), builders: if lang == StyleLang::Java { self.builders.clone() } else { Vec::new() } }
    }

    /// The settings file's lines: `code_style_java=false,4,8` (tab,
    /// indent, continuation), `code_style_java_blank=2,2,2` (blank lines
    /// kept in declarations, in code, before `}`) and
    /// `code_style_java_min_blank=1,1,…` (`MinBlankLines::values`) and
    /// `code_style_java_spaces=1…10` (`Spaces::values`) when not
    /// the defaults.
    pub fn lines(&self) -> String {
        let mut out = format!("code_style_detect_indents={}\ncode_style_hard_wrap={}\n", self.detect_indents, self.hard_wrap);
        for lang in StyleLang::ALL {
            let s = self.get(lang);
            out.push_str(&format!("code_style_{}={},{},{}\n", lang.key(), s.use_tab, s.indent, s.continuation));
            let k = self.keep_blank(lang);
            if k != KeepBlankLines::default() {
                out.push_str(&format!("code_style_{}_blank={},{},{}\n", lang.key(), k.declarations, k.code, k.before_rbrace));
            }
            let m = self.min_blank(lang);
            if m != MinBlankLines::default() {
                let values: Vec<String> = m.values().iter().map(usize::to_string).collect();
                out.push_str(&format!("code_style_{}_min_blank={}\n", lang.key(), values.join(",")));
            }
            let c = self.comments(lang);
            if c != LineComments::default() {
                out.push_str(&format!("code_style_{}_comments={},{}\n", lang.key(), c.first_column, c.add_space));
            }
            let spaces = self.spaces(lang);
            if spaces != Spaces::default() {
                let values: String = spaces.values().iter().map(|v| if *v { '1' } else { '0' }).collect();
                out.push_str(&format!("code_style_{}_spaces={values}\n", lang.key()));
            }
        }
        for lang in [StyleLang::Java, StyleLang::Kotlin] {
            let w = self.wrapping(lang);
            if w != Self::default_wrapping(lang) {
                let mut values: Vec<String> = w.values().iter().map(|v| v.index().to_string()).collect();
                values.push(u8::from(w.keep_line_breaks).to_string());
                values.extend(w.braces.values().iter().map(|b| u8::from(*b).to_string()));
                values.extend(w.braces.force.iter().map(|f| f.index().to_string()));
                let o = w.ops;
                values.extend([o.binary.index().to_string(), u8::from(o.binary_sign_next).to_string(), o.ternary.index().to_string(), u8::from(o.ternary_signs_next).to_string()]);
                values.extend(w.annotations.iter().map(|a| a.index().to_string()));
                values.push(w.enum_constants.index().to_string());
                values.push(w.elvis.index().to_string());
                values.push(w.local_annotations.index().to_string());
                values.push(w.array_init.index().to_string());
                values.push(w.throws_list.index().to_string());
                values.push(w.throws_keyword.index().to_string());
                values.push(w.annotation_params.index().to_string());
                values.push(w.param_annotations.index().to_string());
                values.extend(w.keep_one_line.values().iter().map(|k| u8::from(*k).to_string()));
                values.extend([u8::from(w.special_else_if).to_string(), w.for_wrap.index().to_string(), u8::from(w.align_for).to_string()]);
                values.extend([u8::from(w.for_parens[0]), u8::from(w.for_parens[1])].map(|b| b.to_string()));
                values.extend([w.resource_wrap.index().to_string(), u8::from(w.align_resources).to_string(), u8::from(w.resource_parens[0]).to_string(), u8::from(w.resource_parens[1]).to_string()]);
                values.extend([w.assert_wrap.index().to_string(), u8::from(w.assert_colon_next).to_string()]);
                values.extend([w.call_parens[0], w.call_parens[1], w.param_parens[0], w.param_parens[1], w.expr_parens[0], w.expr_parens[1]].map(|b| u8::from(b).to_string()));
                values.extend([u8::from(w.align_params).to_string(), u8::from(w.align_args).to_string(), w.record_wrap.index().to_string(), u8::from(w.align_records).to_string(), u8::from(w.record_parens[0]).to_string(), u8::from(w.record_parens[1]).to_string()]);
                values.extend([w.align_binary, w.align_ternary, w.align_throws, w.align_extends, w.align_assignment, w.align_chains, w.align_arrays, w.when_align, w.when_break].map(|b| u8::from(b).to_string()));
                values.push(w.decon_wrap.index().to_string());
                values.extend([w.align_decon, w.decon_parens[0], w.decon_parens[1]].map(|b| u8::from(b).to_string()));
                values.extend(w.kotlin_cont.map(|b| u8::from(b).to_string()));
                values.extend([w.keep_first_column, w.indent_case, w.wrap_first_call, w.group_align[0], w.group_align[1], w.group_align[2], w.keep_multiple, w.modifier_wrap, w.align_simple_methods, w.assign_sign_next, w.indent_break, w.array_parens[0], w.array_parens[1], w.single_annotation[0], w.single_annotation[1], w.keep_builder_indents, w.flat_top_level, w.semicolon_after_chain].map(|b| u8::from(b).to_string()));
                values.extend([w.catch_wrap.index().to_string(), u8::from(w.align_catch).to_string(), u8::from(w.braces.lambda_next_line).to_string(), u8::from(w.align_text_blocks).to_string(), u8::from(w.case_new_line).to_string(), w.switch_wrap.index().to_string(), w.extends_keyword.index().to_string(), u8::from(w.align_brackets).to_string(), u8::from(w.align_throws_keyword).to_string(), u8::from(w.ensure_margin).to_string(), u8::from(w.align_parens).to_string(), u8::from(w.prefer_params).to_string(), u8::from(w.align_annotation_params).to_string(), u8::from(w.annotation_parens[0]).to_string(), u8::from(w.annotation_parens[1]).to_string(), u8::from(w.body_new_line).to_string(), w.enum_annotations.index().to_string(), u8::from(w.record_annotations).to_string(), u8::from(w.javadoc_asterisks).to_string()]);
                values.extend(w.javadoc_layout.map(|b| u8::from(b).to_string()));
                values.extend([w.keep_invalid_tags, w.javadoc_formatting].map(|b| u8::from(b).to_string()));
                out.push_str(&format!("code_style_{}_wrapping={}\n", lang.key(), values.join(",")));
            }
        }
        if !self.builders.is_empty() {
            out.push_str(&format!("code_style_java_builders={}\n", self.builders.join(",")));
        }
        for (style, key) in [(ImportStyle::Java, "java"), (ImportStyle::Kotlin, "kotlin")] {
            let stars = self.star_imports(style);
            if stars != StarImports::default_for(style) {
                out.push_str(&format!("code_style_{key}_imports={},{},{}\n", stars.names, stars.members, stars.packages.join(";")));
            }
        }
        out
    }

    /// Takes one settings line's key and value; false when it isn't one.
    pub fn read(&mut self, key: &str, value: &str) -> bool {
        if key == "code_style_detect_indents" {
            self.detect_indents = value == "true";
            return true;
        }
        if key == "code_style_hard_wrap" {
            if let Ok(n) = value.trim().parse::<usize>() {
                self.hard_wrap = n.clamp(10, 1000);
            }
            return true;
        }
        if let Some(lang) = key.strip_prefix("code_style_").and_then(|k| k.strip_suffix("_wrapping")).and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) {
            // Five wraps, Keep line breaks, the seven `Braces`, Force braces,
            // binary and ternary wrap and sign, then class / method / field
            // annotations, enum constants, Elvis, local variable annotations,
            // array initializer, throws list, throws keyword, annotation
            // parameters (older files stop sooner).
            let parts: Vec<&str> = value.split(',').map(str::trim).collect();
            let v: Option<Vec<Wrap>> = parts.iter().take(5).map(|n| n.parse().ok().and_then(Wrap::from_index_always)).collect();
            if let Some(v) = v.and_then(|v| <[Wrap; 5]>::try_from(v).ok()) {
                let mut braces = [false; 7];
                for (i, b) in braces.iter_mut().enumerate() {
                    *b = parts.get(6 + i).is_some_and(|v| *v == "1");
                }
                let mut force = [Force::DoNotForce; 3];
                for (i, f) in force.iter_mut().enumerate() {
                    *f = parts.get(13 + i).and_then(|v| v.parse().ok()).and_then(Force::from_index).unwrap_or_default();
                }
                let wrap_at = |i: usize| parts.get(i).and_then(|v| v.parse().ok()).and_then(Wrap::from_index_always).unwrap_or(Wrap::DoNotWrap);
                let ops = Operations { binary: wrap_at(16), binary_sign_next: parts.get(17).is_some_and(|v| *v == "1"), ternary: wrap_at(18), ternary_signs_next: parts.get(19).is_some_and(|v| *v == "1") };
                let mut annotations = [AnnotationWrap::DoNotWrap; 3];
                for (i, a) in annotations.iter_mut().enumerate() {
                    *a = parts.get(20 + i).and_then(|v| v.parse().ok()).and_then(AnnotationWrap::from_index).unwrap_or_default();
                }
                self.set_wrapping(lang, Wrapping { keep_line_breaks: parts.get(5).is_none_or(|k| *k != "0"), braces: Braces { force, lambda_next_line: parts.get(100).is_some_and(|k| *k == "1"), ..Braces::from_values(braces) }, ops, annotations, enum_constants: parts.get(23).and_then(|v| v.parse().ok()).and_then(AnnotationWrap::from_index).unwrap_or_default(), elvis: parts.get(24).and_then(|v| v.parse().ok()).and_then(Wrap::from_index_always).unwrap_or(Self::default_wrapping(lang).elvis), local_annotations: parts.get(25).and_then(|v| v.parse().ok()).and_then(AnnotationWrap::from_index).unwrap_or_default(), array_init: wrap_at(26), throws_list: wrap_at(27), throws_keyword: wrap_at(28), annotation_params: wrap_at(29), param_annotations: parts.get(30).and_then(|v| v.parse().ok()).and_then(AnnotationWrap::from_index).unwrap_or_default(), keep_one_line: KeepOneLine::from_values(std::array::from_fn(|i| parts.get(31 + i).is_none_or(|k| *k != "0"))), special_else_if: parts.get(36).is_none_or(|k| *k != "0"), for_wrap: wrap_at(37), align_for: parts.get(38).is_none_or(|k| *k != "0"), for_parens: [39, 40].map(|i| parts.get(i).is_some_and(|k| *k == "1")), resource_wrap: wrap_at(41), align_resources: parts.get(42).is_none_or(|k| *k != "0"), resource_parens: [43, 44].map(|i| parts.get(i).is_some_and(|k| *k == "1")), assert_wrap: wrap_at(45), assert_colon_next: parts.get(46).is_some_and(|k| *k == "1"), call_parens: [47, 48].map(|i| parts.get(i).map_or(Self::default_wrapping(lang).call_parens[i - 47], |k| *k == "1")), param_parens: [49, 50].map(|i| parts.get(i).map_or(Self::default_wrapping(lang).param_parens[i - 49], |k| *k == "1")), expr_parens: [51, 52].map(|i| parts.get(i).is_some_and(|k| *k == "1")), align_params: parts.get(53).is_none_or(|k| *k != "0"), align_args: parts.get(54).is_some_and(|k| *k == "1"), record_wrap: parts.get(55).and_then(|v| v.parse().ok()).and_then(Wrap::from_index_always).unwrap_or(Wrap::DoNotWrap), align_records: parts.get(56).is_none_or(|k| *k != "0"), record_parens: [57, 58].map(|i| parts.get(i).is_some_and(|k| *k == "1")), align_binary: parts.get(59).is_some_and(|k| *k == "1"), align_ternary: parts.get(60).is_some_and(|k| *k == "1"), align_throws: parts.get(61).is_some_and(|k| *k == "1"), align_extends: parts.get(62).is_some_and(|k| *k == "1"), align_assignment: parts.get(63).is_some_and(|k| *k == "1"), align_chains: parts.get(64).is_some_and(|k| *k == "1"), align_arrays: parts.get(65).is_some_and(|k| *k == "1"), when_align: parts.get(66).is_some_and(|k| *k == "1"), when_break: parts.get(67).is_none_or(|k| *k != "0"), decon_wrap: wrap_at(68), align_decon: parts.get(69).is_none_or(|k| *k != "0"), decon_parens: [70, 71].map(|i| parts.get(i).is_none_or(|k| *k != "0")), kotlin_cont: std::array::from_fn(|i| parts.get(72 + i).is_some_and(|k| *k == "1")), keep_first_column: parts.get(80).is_none_or(|k| *k != "0"), indent_case: parts.get(81).is_none_or(|k| *k != "0"), wrap_first_call: parts.get(82).is_some_and(|k| *k == "1"), group_align: std::array::from_fn(|i| parts.get(83 + i).is_some_and(|k| *k == "1")), keep_multiple: parts.get(86).is_some_and(|k| *k == "1"), modifier_wrap: parts.get(87).is_some_and(|k| *k == "1"), align_simple_methods: parts.get(88).is_some_and(|k| *k == "1"), assign_sign_next: parts.get(89).is_some_and(|k| *k == "1"), indent_break: parts.get(90).is_none_or(|k| *k != "0"), array_parens: [91, 92].map(|i| parts.get(i).is_some_and(|k| *k == "1")), single_annotation: [93, 94].map(|i| parts.get(i).is_some_and(|k| *k == "1")), keep_builder_indents: parts.get(95).is_some_and(|k| *k == "1"), flat_top_level: parts.get(96).is_some_and(|k| *k == "1"), semicolon_after_chain: parts.get(97).is_some_and(|k| *k == "1"), catch_wrap: parts.get(98).and_then(|v| v.parse().ok()).and_then(Wrap::from_index_always).unwrap_or(Self::default_wrapping(lang).catch_wrap), align_catch: parts.get(99).is_none_or(|k| *k != "0"), align_text_blocks: parts.get(101).is_some_and(|k| *k == "1"), case_new_line: parts.get(102).is_none_or(|k| *k != "0"), switch_wrap: parts.get(103).and_then(|v| v.parse().ok()).and_then(Wrap::from_index).unwrap_or(Self::default_wrapping(lang).switch_wrap), extends_keyword: wrap_at(104), align_brackets: parts.get(105).is_some_and(|k| *k == "1"), align_throws_keyword: parts.get(106).is_some_and(|k| *k == "1"), ensure_margin: parts.get(107).is_some_and(|k| *k == "1"), align_parens: parts.get(108).is_some_and(|k| *k == "1"), prefer_params: parts.get(109).is_some_and(|k| *k == "1"), align_annotation_params: parts.get(110).is_some_and(|k| *k == "1"), annotation_parens: [parts.get(111).is_some_and(|k| *k == "1"), parts.get(112).is_some_and(|k| *k == "1")], body_new_line: parts.get(113).is_some_and(|k| *k == "1"), enum_annotations: parts.get(114).and_then(|v| v.parse().ok()).and_then(AnnotationWrap::from_index).unwrap_or_default(), record_annotations: parts.get(115).is_some_and(|k| *k == "1"), javadoc_asterisks: parts.get(116).map_or(Self::default_wrapping(lang).javadoc_asterisks, |k| *k == "1"), javadoc_layout: std::array::from_fn(|i| parts.get(117 + i).map_or(Self::default_wrapping(lang).javadoc_layout[i], |k| *k == "1")), keep_invalid_tags: parts.get(133) != Some(&"0"), javadoc_formatting: parts.get(134) != Some(&"0"), ..Wrapping::from_values(v) });
            }
            return true;
        }
        if key == "code_style_java_builders" {
            self.set_builders(value);
            return true;
        }
        if let Some(style) = match key {
            "code_style_java_imports" => Some(ImportStyle::Java),
            "code_style_kotlin_imports" => Some(ImportStyle::Kotlin),
            _ => None,
        } {
            let mut parts = value.trim().splitn(3, ',');
            if let (Some(Ok(names)), Some(Ok(members))) = (parts.next().map(|n| n.trim().parse()), parts.next().map(|n| n.trim().parse())) {
                let packages = parts.next().unwrap_or("").split(';').map(str::to_owned).collect();
                self.set_star_imports(style, StarImports { names, members, packages });
            }
            return true;
        }
        if let Some(lang) = key.strip_prefix("code_style_").and_then(|k| k.strip_suffix("_comments")).and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) {
            if let Some((first, space)) = value.trim().split_once(',') {
                self.set_comments(lang, LineComments { first_column: first == "true", add_space: space == "true" });
            }
            return true;
        }
        if let Some(lang) = key.strip_prefix("code_style_").and_then(|k| k.strip_suffix("_spaces")).and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) {
            let values: Vec<bool> = value.trim().chars().map(|c| c == '1').collect();
            if let Some(spaces) = Spaces::from_prefix(&values) {
                self.set_spaces(lang, spaces);
            }
            return true;
        }
        if let Some(lang) = key.strip_prefix("code_style_").and_then(|k| k.strip_suffix("_min_blank")).and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) {
            let n: Option<Vec<usize>> = value.split(',').map(|n| n.trim().parse().ok()).collect();
            if let Some(min) = n.and_then(|n| MinBlankLines::from_prefix(&n)) {
                self.set_min_blank(lang, min);
            }
            return true;
        }
        if let Some(lang) = key.strip_prefix("code_style_").and_then(|k| k.strip_suffix("_blank")).and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) {
            let n: Vec<Option<usize>> = value.split(',').map(|n| n.trim().parse().ok()).collect();
            if let [Some(declarations), Some(code), Some(before_rbrace)] = n.as_slice() {
                self.set_keep_blank(lang, KeepBlankLines { declarations: *declarations, code: *code, before_rbrace: *before_rbrace });
            }
            return true;
        }
        let Some(lang) = key.strip_prefix("code_style_").and_then(|k| StyleLang::ALL.into_iter().find(|l| l.key() == k)) else { return false };
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if let [tab, indent, continuation] = parts.as_slice() {
            if let (Ok(indent), Ok(continuation)) = (indent.parse(), continuation.parse()) {
                self.set(lang, LangStyle { use_tab: *tab == "true", indent, continuation });
            }
        }
        true
    }
}

/// What typing indents with in an editor: tabs, or so many spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditingIndent {
    pub tab: bool,
    /// Columns per level (a tab's width when `tab`).
    pub size: usize,
}

impl Default for EditingIndent {
    fn default() -> Self {
        Self { tab: false, size: 4 }
    }
}

impl EditingIndent {
    /// The status bar's "4 spaces" or "Tab".
    pub fn label(self) -> String {
        match (self.tab, self.size) {
            (true, _) => "Tab".to_owned(),
            (false, 1) => "1 space".to_owned(),
            (false, n) => format!("{n} spaces"),
        }
    }

    /// One level, as typed.
    pub fn unit(self) -> String {
        if self.tab { "\t".to_owned() } else { " ".repeat(self.size) }
    }

    /// The popup's "4 Spaces" (IntelliJ capitalizes the words).
    pub fn title(self) -> String {
        self.label().replace("space", "Space")
    }

    /// From `.editorconfig`'s unit ("\t" or spaces).
    fn of_unit(unit: &str) -> Self {
        if unit.contains('\t') { Self { tab: true, size: 4 } } else { Self { tab: false, size: unit.len().max(1) } }
    }
}

/// How a file is indented, as IntelliJ's `IndentOptionsDetectorImpl` and
/// `IndentOptionsAdjusterImpl` find it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectedIndent {
    Tabs,
    /// Spaces, by so many columns a level when that's clear.
    Spaces(Option<usize>),
}

/// The file's indent, from how its lines step in over their parents
/// (IntelliJ's `IndentUsageStatisticsImpl`): tabs when more lines start
/// with one than with spaces; spaces when 80% of the indented lines do, by
/// the step 80% of them take. IntelliJ asks the formatter which lines carry
/// a normal indent; here a line that steps in counts only after a line
/// ending with an opener (`{`, `[`, `:`, `>`), so continuation lines
/// (wrapped arguments and parameters, XML attributes) don't. Comments don't
/// count; files under three lines or over a megabyte aren't looked at, and
/// only the first 500 lines that count are.
pub fn detect_indent(text: &str) -> Option<DetectedIndent> {
    if text.len() > 1024 * 1024 || text.lines().take(3).count() < 3 {
        return None;
    }
    let (mut tab_lines, mut space_lines) = (0usize, 0usize);
    let mut usages: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let (mut previous, mut previous_relative) = (0usize, 0usize);
    let mut parents: Vec<(usize, usize)> = vec![(0, 0)];
    let mut opened = false;
    let mut counted = 0;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let comment = ["*", "//", "/*", "#", "<!--", "--"].iter().any(|c| trimmed.starts_with(c));
        if comment {
            continue;
        }
        let after_opener = std::mem::replace(&mut opened, trimmed.ends_with(['{', '[', ':', '>']));
        if counted == 500 {
            break;
        }
        let lead = &line[..line.len() - line.trim_start().len()];
        if lead.contains('\t') {
            tab_lines += 1;
            counted += 1;
            continue;
        }
        let indent = lead.len();
        if indent > previous && !after_opener {
            // A continuation line.
            continue;
        }
        counted += 1;
        let mut relative = indent as isize - previous as isize;
        if relative < 0 {
            while parents.len() > 1 && parents.last().is_some_and(|p| p.0 > indent) {
                parents.pop();
            }
            let parent = parents.last().copied().unwrap_or((0, 0));
            previous = parent.0;
            previous_relative = parent.1;
            relative = indent as isize - previous as isize;
        }
        let relative = if relative == 0 {
            previous_relative
        } else {
            parents.push((indent, relative as usize));
            relative as usize
        };
        *usages.entry(relative).or_default() += 1;
        previous_relative = relative;
        previous = indent;
        if indent > 0 {
            space_lines += 1;
        }
    }
    if tab_lines > space_lines {
        return Some(DetectedIndent::Tabs);
    }
    let total = space_lines + tab_lines;
    if total == 0 || space_lines as f64 / total as f64 <= 0.8 {
        return None;
    }
    // The most used step, the larger on a tie; a step of 0 gives way.
    let mut ranked: Vec<(usize, usize)> = usages.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let best = match ranked.first() {
        Some(&(0, _)) => ranked.get(1).copied(),
        other => other.copied(),
    };
    let size = best.filter(|&(size, used)| size <= 8 && used as f64 / space_lines as f64 > 0.8).map(|(size, _)| size);
    Some(DetectedIndent::Spaces(size))
}

impl CodeStyle {
    /// What an editor for `language` indents with (IntelliJ's
    /// `CodeStyle.getIndentOptions` for a file): the detected indent
    /// ([`Self::detected_indent`]) when there is one, else the configured.
    /// `FileEditor::apply_indent` puts the two together itself, to tell
    /// which it is.
    #[cfg(test)]
    pub fn editing_indent(&self, language: &str, path: &str, editorconfig: Option<&str>, text: &str) -> EditingIndent {
        self.detected_indent(language, path, editorconfig, text).unwrap_or_else(|| self.configured_indent(language, path, editorconfig))
    }

    /// The indent settings give a file: `.editorconfig`'s unit first, else
    /// the language's Tabs and Indents, or IntelliJ's default for languages
    /// the settings don't list.
    pub fn configured_indent(&self, language: &str, path: &str, editorconfig: Option<&str>) -> EditingIndent {
        if let Some(unit) = editorconfig {
            return EditingIndent::of_unit(unit);
        }
        match StyleLang::of_path(path) {
            Some(lang) => {
                let style = self.get(lang);
                EditingIndent { tab: style.use_tab, size: if style.use_tab { 4 } else { style.indent.max(1) } }
            }
            None => match language {
                "json" | "yaml" | "dart" | "ruby" => EditingIndent { tab: false, size: 2 },
                "go" | "make" => EditingIndent { tab: true, size: 4 },
                _ => EditingIndent { tab: false, size: 4 },
            },
        }
    }

    /// What Enter adds for another attribute of an XML start tag spanning
    /// lines: XML's Continuation indent, as IntelliJ's formatter; with
    /// tabs, as many tabs as the continuation has indents
    /// (`IndentOptionsAdjusterImpl`). `None` for other files.
    pub fn markup_continuation(&self, path: &str, used: EditingIndent) -> Option<String> {
        if StyleLang::of_path(path) != Some(StyleLang::Xml) {
            return None;
        }
        let style = self.get(StyleLang::Xml);
        Some(if used.tab { "\t".repeat(style.continuation / style.indent.max(1)) } else { " ".repeat(style.continuation) })
    }

    /// What Enter adds after a Java or Kotlin line that leaves its
    /// statement going (`foo(1,`, `int x =`, `a &&`): the language's
    /// Continuation indent, counted as `markup_continuation`. `None` for
    /// other files.
    pub fn code_continuation(&self, path: &str, used: EditingIndent) -> Option<String> {
        let lang = StyleLang::of_path(path).filter(|l| matches!(l, StyleLang::Java | StyleLang::Kotlin))?;
        let style = self.get(lang);
        Some(if used.tab { "\t".repeat(style.continuation / style.indent.max(1)) } else { " ".repeat(style.continuation) })
    }

    /// How Enter lays out a declaration's next parameter (`void g(int a,`)
    /// in a Java or Kotlin file, as IntelliJ's formatter: whether the
    /// parameters and a record's components line up with the first one
    /// (Wrapping and Braces › Align when multiline, on by default in both
    /// languages), and what goes in when they don't: Java's continuation
    /// indent, Kotlin's indent (its continuation with Use continuation
    /// indent on). `None` for other files.
    pub fn parameter_layout(&self, path: &str, used: EditingIndent) -> Option<(bool, bool, String)> {
        let lang = StyleLang::of_path(path).filter(|l| matches!(l, StyleLang::Java | StyleLang::Kotlin))?;
        let wrapping = self.wrapping(lang);
        let continuation = self.code_continuation(path, used)?;
        Some(match lang {
            StyleLang::Kotlin => {
                let unit = if used.tab { "\t".to_owned() } else { " ".repeat(used.size) };
                (wrapping.align_params, wrapping.align_params, if wrapping.kotlin_cont[0] { continuation } else { unit })
            }
            _ => (wrapping.align_params, wrapping.align_records, continuation),
        })
    }

    /// Whether Enter lines up a call's next argument (`foo(a,`) with the
    /// first one: Java's Method call arguments › Align when multiline
    /// (ALIGN_MULTILINE_PARAMETERS_IN_CALLS, off by default).
    pub fn align_call_arguments(&self, path: &str) -> bool {
        StyleLang::of_path(path) == Some(StyleLang::Java) && self.wrapping(StyleLang::Java).align_args
    }

    /// The file's own indent when "Detect and use existing file indents
    /// for editing" is on and it differs from the configured one (IntelliJ
    /// marks only those detected). `.editorconfig` wins over detection, and
    /// plain text has no formatter, so it isn't detected.
    pub fn detected_indent(&self, language: &str, path: &str, editorconfig: Option<&str>, text: &str) -> Option<EditingIndent> {
        if editorconfig.is_some() || !self.detect_indents || language == "plaintext" {
            return None;
        }
        let configured = self.configured_indent(language, path, editorconfig);
        let detected = match detect_indent(text)? {
            DetectedIndent::Tabs => EditingIndent { tab: true, size: 4 },
            DetectedIndent::Spaces(size) => EditingIndent {
                tab: false,
                size: size.filter(|&n| n > 0).unwrap_or(if configured.tab { 4 } else { configured.size }),
            },
        };
        (detected != configured).then_some(detected)
    }
}

/// The text with each line's leading indent changed from `from` levels to
/// `to` levels, what's left over (an alignment, a comment's ` *`) kept as
/// spaces: the Indents Detection popup's "Reindent File with…" (IntelliJ
/// re-indents with the formatter; lines inside strings change here too).
pub fn reindent(text: &str, from: EditingIndent, to: EditingIndent) -> String {
    let from_size = from.size.max(1);
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let body = line.trim_start_matches([' ', '\t']);
        if body.is_empty() || body == "\r" {
            out.push_str(line);
            continue;
        }
        let lead = &line[..line.len() - body.len()];
        let width = lead.chars().fold(0, |w, c| if c == '\t' { w + from_size - w % from_size } else { w + 1 });
        for _ in 0..width / from_size {
            out.push_str(&to.unit());
        }
        out.push_str(&" ".repeat(width % from_size));
        out.push_str(body);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_by_editorconfig_file_then_settings() {
        let mut style = CodeStyle::default();
        // Detecting: the file's unit, 4 spaces when it has none.
        let java = style.indents(StyleLang::Java, None, None);
        assert_eq!((java.unit, java.fallback.as_deref(), java.continuation), (None, Some("    "), Some((8, 4))));
        // `.editorconfig` wins.
        assert_eq!(style.indents(StyleLang::Kotlin, Some("  ".into()), None).unit.as_deref(), Some("  "));
        // XML never detects.
        assert_eq!(style.indents(StyleLang::Xml, None, None).unit.as_deref(), Some("    "));
        style.detect_indents = false;
        style.set(StyleLang::Kotlin, LangStyle { use_tab: true, indent: 4, continuation: 4 });
        assert_eq!(style.indents(StyleLang::Kotlin, None, None).unit.as_deref(), Some("\t"));
        // `max_line_length` wins over "Hard wrap at".
        style.hard_wrap = 100;
        assert_eq!(style.indents(StyleLang::Java, None, None).right_margin, Some(100));
        assert_eq!(style.indents(StyleLang::Java, None, Some(80)).right_margin, Some(80));
    }

    #[test]
    fn round_trips_settings_lines() {
        let mut style = CodeStyle::default();
        style.detect_indents = false;
        style.hard_wrap = 80;
        style.set(StyleLang::Groovy, LangStyle { use_tab: false, indent: 2, continuation: 4 });
        style.set_keep_blank(StyleLang::Kotlin, KeepBlankLines { declarations: 1, code: 0, before_rbrace: 0 });
        assert!(style.lines().contains("code_style_kotlin_blank=1,0,0\n") && !style.lines().contains("java_blank"));
        assert_eq!(style.indents(StyleLang::Kotlin, None, None).keep_blank.code, 0);
        style.set_min_blank(StyleLang::Java, MinBlankLines { around_field: 1, ..Default::default() });
        assert!(style.lines().contains("code_style_java_min_blank=1,1,1,1,0,0,1,1,1,1,0,1,0,0,0,0\n") && !style.lines().contains("kotlin_min_blank"));
        assert_eq!(style.indents(StyleLang::Java, None, None).min_blank.around_field, 1);
        style.set_comments(StyleLang::Java, LineComments { first_column: false, add_space: true });
        assert!(style.lines().contains("code_style_java_comments=false,true\n") && !style.lines().contains("kotlin_comments"));
        style.set_spaces(StyleLang::Kotlin, Spaces { after_comma: false, ..Default::default() });
        assert!(style.lines().contains("code_style_kotlin_spaces=111111111111001111011111111111111111111111110010000000000000000000000\n"));
        assert!(!style.indents(StyleLang::Kotlin, None, None).spaces.after_comma);
        style.set_wrapping(StyleLang::Java, Wrapping { call_args: Wrap::ChopIfLong, braces: Braces { else_new_line: true, lambda_next_line: true, force: [Force::Always, Force::DoNotForce, Force::WhenMultiline], ..Default::default() }, ops: Operations { binary: Wrap::WrapIfLong, binary_sign_next: true, ternary: Wrap::ChopIfLong, ternary_signs_next: false }, annotations: [AnnotationWrap::WrapAlways, AnnotationWrap::DoNotWrap, AnnotationWrap::WrapIfLong], enum_constants: AnnotationWrap::ChopIfLong, local_annotations: AnnotationWrap::WrapAlways, array_init: Wrap::ChopIfLong, throws_list: Wrap::WrapIfLong, throws_keyword: Wrap::WrapIfLong, annotation_params: Wrap::ChopIfLong, param_annotations: AnnotationWrap::WrapIfLong, keep_one_line: KeepOneLine { methods: false, lambdas: false, ..KeepOneLine::ALL }, special_else_if: false, for_wrap: Wrap::ChopIfLong, for_parens: [false, true], resource_wrap: Wrap::WrapIfLong, align_resources: false, resource_parens: [true, false], assert_wrap: Wrap::ChopIfLong, assert_colon_next: true, call_parens: [true, false], param_parens: [false, true], expr_parens: [false, true], align_params: false, align_args: true, record_wrap: Wrap::WrapAlways, record_annotations: true, record_parens: [true, false], align_binary: true, align_ternary: true, align_extends: true, align_chains: true, decon_wrap: Wrap::ChopIfLong, decon_parens: [false, true], indent_case: false, wrap_first_call: true, group_align: [true, false, true], keep_multiple: true, modifier_wrap: true, align_simple_methods: true, assign_sign_next: true, indent_break: false, array_parens: [true, false], single_annotation: [false, true], keep_builder_indents: true, semicolon_after_chain: true, catch_wrap: Wrap::ChopIfLong, align_catch: false, ..Wrapping::JAVA });
        style.set_wrapping(StyleLang::Kotlin, Wrapping { keep_line_breaks: false, annotations: [AnnotationWrap::WrapAlways, AnnotationWrap::DoNotWrap, AnnotationWrap::ChopIfLong], local_annotations: AnnotationWrap::WrapIfLong, param_annotations: AnnotationWrap::WrapAlways, ..Wrapping::KOTLIN });
        assert!(style.lines().contains("code_style_kotlin_wrapping=2,2,1,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,3,0,2,0,1,1,0,0,0,0,3,1,1,1,1,1,1,0,1,0,0,0,1,0,0,0,0,1,1,1,1,0,0,1,0,0,1,0,0,0,0,0,0,0,0,0,0,1,0,1,1,1,0,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,1,1,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,0,1,1,0,0,0,0,1,1\n"));
        assert!(style.lines().contains("code_style_java_wrapping=2,0,0,0,0,1,1,0,0,0,0,0,0,2,0,1,1,1,2,0,3,0,1,2,0,3,2,1,1,2,1,1,0,0,1,1,0,2,1,0,1,1,0,1,0,2,1,1,0,0,1,0,1,0,1,3,1,1,0,1,1,0,1,0,1,0,0,1,2,1,0,1,0,0,0,0,0,0,0,0,1,0,1,1,0,1,1,1,1,1,0,1,0,0,1,1,0,1,2,0,1,0,1,1,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,1,0,0,1,1,1,1,1,1,0,0,0,0,0,1,1\n"));
        style.set_star_imports(ImportStyle::Java, StarImports { names: 99, members: 0, packages: vec!["a.b.*".into(), " ".into(), "c.**".into()] });
        assert!(style.lines().contains("code_style_java_imports=99,1,a.b.*;c.**\n") && !style.lines().contains("kotlin_imports"));
        assert!(!style.lines().contains("builders"));
        style.set_builders(" add, put;; build ");
        assert!(style.lines().contains("code_style_java_builders=add,put,build\n"));
        assert_eq!(style.indents(StyleLang::Java, None, None).builders, ["add", "put", "build"]);
        assert!(style.indents(StyleLang::Kotlin, None, None).builders.is_empty());
        let mut read = CodeStyle::default();
        for line in style.lines().lines() {
            let (k, v) = line.split_once('=').unwrap();
            assert!(read.read(k, v));
        }
        assert_eq!(read, style);
        assert!(read.read("code_style_kotlin_wrapping", "0,0,0,0,0"));
        assert_eq!(read.wrapping(StyleLang::Kotlin).elvis, Wrap::WrapIfLong);
        assert!(!read.read("code_subject", "1"));
        // An older file's twelve values: the rest the defaults.
        assert!(read.read("code_style_kotlin_min_blank", "1,1,1,1,2,0,0,1,1,1,0,1"));
        assert!(read.read("code_style_kotlin_wrapping", "2,2,1,1,1"));
        assert_eq!(read.wrapping(StyleLang::Kotlin), Wrapping::KOTLIN);
        assert_eq!(read.min_blank(StyleLang::Kotlin), MinBlankLines { after_class_header: 2, ..Default::default() });
        assert_eq!(StyleLang::of_path("app/build.gradle.kts"), Some(StyleLang::Kotlin));
        assert_eq!(StyleLang::of_path("build.gradle"), Some(StyleLang::Groovy));
    }

    #[test]
    fn javadoc_switches_round_trip_and_default_to_on_for_older_settings() {
        let mut style = CodeStyle::default();
        let key = "code_style_java_wrapping";
        for (keep_invalid_tags, javadoc_formatting) in [(false, true), (true, false), (false, false)] {
            let w = Wrapping { keep_invalid_tags, javadoc_formatting, ..Wrapping::JAVA };
            style.set_wrapping(StyleLang::Java, w);
            let lines = style.lines();
            let values = lines.lines().find_map(|l| l.strip_prefix("code_style_java_wrapping=")).unwrap();
            let mut read = CodeStyle::default();
            assert!(read.read(key, values));
            assert_eq!(read.wrapping(StyleLang::Java), w);
            assert_eq!(w.with_values(w.values()), w);
            let old = values.split(',').take(133).collect::<Vec<_>>().join(",");
            assert!(read.read(key, &old));
            assert_eq!(read.wrapping(StyleLang::Java), Wrapping::JAVA);
        }
    }

    #[test]
    fn detects_the_files_own_indent() {
        let four = "class A {\n    fun f(\n            x: Int,\n            y: Int,\n    ) {\n        if (x > y) {\n            g()\n        }\n    }\n}\n";
        assert_eq!(detect_indent(four), Some(DetectedIndent::Spaces(Some(4))));
        let two = "fn main() {\n  let a = 1;\n  if a > 0 {\n    b();\n  }\n}\n";
        assert_eq!(detect_indent(two), Some(DetectedIndent::Spaces(Some(2))));
        let tabs = "func f() {\n\tif x {\n\t\ty()\n\t}\n}\n";
        assert_eq!(detect_indent(tabs), Some(DetectedIndent::Tabs));
        // Attributes on their own lines are continuation, the children a level in.
        let xml = "<LinearLayout\n        android:id=\"@+id/a\"\n        android:orientation=\"vertical\">\n    <Button\n            android:id=\"@+id/b\" />\n    <TextView\n            android:id=\"@+id/c\" />\n</LinearLayout>\n";
        assert_eq!(detect_indent(xml), Some(DetectedIndent::Spaces(Some(4))));
        // Comments don't count; nothing indented, nothing detected.
        assert_eq!(detect_indent("a\n/**\n * doc\n */\nb\n"), None);
        assert_eq!(detect_indent("a {\n  b\n}"), Some(DetectedIndent::Spaces(Some(2))));
        assert_eq!(detect_indent("a {\n  b"), None);
    }

    #[test]
    fn editing_indent_follows_editorconfig_the_file_then_code_style() {
        let mut style = CodeStyle::default();
        let two = "fun main() {\n  val a = 1\n  if (a > 0) {\n    b()\n  }\n}\n";
        let flat = "val a = 1\nval b = 2\nval c = 3\n";
        let four = EditingIndent { tab: false, size: 4 };
        assert_eq!(style.editing_indent("kotlin", "A.kt", None, flat), four);
        assert_eq!(style.editing_indent("kotlin", "A.kt", None, two), EditingIndent { tab: false, size: 2 });
        assert_eq!(style.editing_indent("kotlin", "A.kt", Some("\t"), two), EditingIndent { tab: true, size: 4 });
        assert_eq!(style.editing_indent("kotlin", "A.kt", Some("   "), two).label(), "3 spaces");
        // Plain text isn't detected; languages the settings don't list get IntelliJ's default.
        assert_eq!(style.editing_indent("plaintext", "a.txt", None, two), four);
        assert_eq!(style.editing_indent("json", "a.json", None, flat), EditingIndent { tab: false, size: 2 });
        assert_eq!(style.editing_indent("go", "a.go", None, flat).label(), "Tab");
        style.detect_indents = false;
        assert_eq!(style.editing_indent("kotlin", "A.kt", None, two), four);
        style.set(StyleLang::Kotlin, LangStyle { use_tab: true, ..style.get(StyleLang::Kotlin) });
        assert!(style.editing_indent("kotlin", "A.kt", None, two).tab);
    }

    #[test]
    fn detected_only_when_it_differs_and_reindents() {
        let style = CodeStyle::default();
        let two = "fun main() {\n  val a = 1\n  if (a > 0) {\n    b()\n  }\n}\n";
        let four = "fun main() {\n    val a = 1\n}\n";
        assert_eq!(style.detected_indent("kotlin", "A.kt", None, two), Some(EditingIndent { tab: false, size: 2 }));
        assert_eq!(style.detected_indent("kotlin", "A.kt", None, four), None);
        assert_eq!(style.detected_indent("kotlin", "A.kt", Some("  "), two), None);
        assert_eq!(EditingIndent { tab: false, size: 4 }.title(), "4 Spaces");
        let (from, to) = (EditingIndent { tab: false, size: 2 }, EditingIndent { tab: false, size: 4 });
        assert_eq!(reindent(two, from, to), "fun main() {\n    val a = 1\n    if (a > 0) {\n        b()\n    }\n}\n");
        assert_eq!(reindent("/**\n * a\n */\n  x\n   y", from, to), "/**\n * a\n */\n    x\n     y");
        assert_eq!(reindent("a\n\tb\n", EditingIndent { tab: true, size: 4 }, to), "a\n    b\n");
    }

    #[test]
    fn xml_attributes_take_the_continuation_indent() {
        let mut style = CodeStyle::default();
        let spaces = EditingIndent { tab: false, size: 4 };
        assert_eq!(style.markup_continuation("res/layout/a.xml", spaces).as_deref(), Some("    "));
        style.set(StyleLang::Xml, LangStyle { use_tab: false, indent: 4, continuation: 8 });
        assert_eq!(style.markup_continuation("a.xml", spaces).as_deref(), Some("        "));
        // A detected 2-space indent keeps the continuation; tabs count indents.
        assert_eq!(style.markup_continuation("a.xml", EditingIndent { tab: false, size: 2 }).as_deref(), Some("        "));
        assert_eq!(style.markup_continuation("a.xml", EditingIndent { tab: true, size: 4 }).as_deref(), Some("\t\t"));
        assert_eq!(style.markup_continuation("a.html", spaces), None);
        assert_eq!(style.markup_continuation("A.kt", spaces), None);
    }

    #[test]
    fn java_and_kotlin_statements_take_the_continuation_indent() {
        let style = CodeStyle::default();
        let spaces = EditingIndent { tab: false, size: 4 };
        assert_eq!(style.code_continuation("A.java", spaces).as_deref(), Some("        "));
        assert_eq!(style.code_continuation("A.kt", spaces).as_deref(), Some("    "));
        assert_eq!(style.code_continuation("build.gradle.kts", spaces).as_deref(), Some("    "));
        assert_eq!(style.code_continuation("A.java", EditingIndent { tab: true, size: 4 }).as_deref(), Some("\t\t"));
        assert_eq!(style.code_continuation("a.xml", spaces), None);
        assert_eq!(style.code_continuation("a.js", spaces), None);
    }

    #[test]
    fn declaration_parameters_follow_align_when_multiline() {
        let mut style = CodeStyle::default();
        let spaces = EditingIndent { tab: false, size: 4 };
        assert_eq!(style.parameter_layout("A.java", spaces), Some((true, true, " ".repeat(8))));
        assert_eq!(style.parameter_layout("A.kt", spaces), Some((true, true, " ".repeat(4))));
        assert_eq!(style.parameter_layout("a.xml", spaces), None);
        let mut java = style.wrapping(StyleLang::Java);
        java.align_params = false;
        style.set_wrapping(StyleLang::Java, java);
        assert_eq!(style.parameter_layout("A.java", spaces), Some((false, true, " ".repeat(8))));
        let mut kotlin = style.wrapping(StyleLang::Kotlin);
        kotlin.align_params = false;
        kotlin.kotlin_cont[0] = true;
        style.set_wrapping(StyleLang::Kotlin, kotlin);
        let mut indents = style.get(StyleLang::Kotlin);
        indents.continuation = 8;
        style.set(StyleLang::Kotlin, indents);
        assert_eq!(style.parameter_layout("A.kt", spaces), Some((false, false, " ".repeat(8))));
    }

    #[test]
    fn java_call_arguments_follow_align_when_multiline() {
        let mut style = CodeStyle::default();
        assert!(!style.align_call_arguments("A.java"));
        let mut java = style.wrapping(StyleLang::Java);
        java.align_args = true;
        style.set_wrapping(StyleLang::Java, java);
        assert!(style.align_call_arguments("A.java"));
        assert!(!style.align_call_arguments("A.kt"));
    }
}
