//! `kotlin.Metadata` of a class compiled from Kotlin, as IntelliJ reads it
//! for a decompiled stub: the declarations as written, with their parameter
//! names, nullable and generic types, default values, `suspend` / `inline` /
//! `operator`, extension receivers, and the `@InlineOnly` functions the class
//! file keeps private. `d1` is a protobuf message (the compiler's
//! `metadata.proto`) after a string table (`JvmProtoBuf.StringTableTypes`),
//! its strings in `d2`.
//!
//! The types without a class file (`List`, `Int`, `String`) are in the
//! standard library's `*.kotlin_builtins`, the same messages with their own
//! string table ([`builtins`]).

use super::class_stub::{Annotation, Value};

/// The annotation's values: `k` (1 class, 2 file facade, 4 multi-file
/// facade, 5 multi-file part), `d1`, `d2`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub kind: i32,
    pub d1: Vec<String>,
    pub d2: Vec<String>,
    /// `pn`: a facade's Kotlin package where it isn't its class's
    /// (`@JvmPackageName`): `kotlin.collections` of
    /// `kotlin.collections.unsigned.UArraysKt`.
    pub package: Option<String>,
}

// --- Protobuf --------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Val<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

/// A message's fields in order.
#[derive(Clone, Debug, Default)]
struct Msg<'a>(Vec<(u32, Val<'a>)>);

fn varint(data: &[u8], at: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *data.get(*at)?;
        *at += 1;
        out |= u64::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Some(out);
        }
    }
    None
}

impl<'a> Msg<'a> {
    fn parse(data: &'a [u8]) -> Option<Msg<'a>> {
        let mut at = 0;
        let mut out = Vec::new();
        while at < data.len() {
            let key = varint(data, &mut at)?;
            let (field, wire) = ((key >> 3) as u32, key & 7);
            let val = match wire {
                0 => Val::Int(varint(data, &mut at)?),
                1 => {
                    at += 8;
                    Val::Int(0)
                }
                2 => {
                    let len = varint(data, &mut at)? as usize;
                    let bytes = data.get(at..at.checked_add(len)?)?;
                    at += len;
                    Val::Bytes(bytes)
                }
                5 => {
                    at += 4;
                    Val::Int(0)
                }
                _ => return None,
            };
            out.push((field, val));
        }
        Some(Msg(out))
    }

    fn int(&self, field: u32) -> Option<u64> {
        self.0.iter().rev().find_map(|(f, v)| match v {
            Val::Int(i) if *f == field => Some(*i),
            _ => None,
        })
    }

    /// A repeated int, packed or not.
    fn ints(&self, field: u32) -> Vec<u64> {
        let mut out = Vec::new();
        for (f, v) in &self.0 {
            if *f != field {
                continue;
            }
            match v {
                Val::Int(i) => out.push(*i),
                Val::Bytes(b) => {
                    let mut at = 0;
                    while at < b.len() {
                        match varint(b, &mut at) {
                            Some(i) => out.push(i),
                            None => break,
                        }
                    }
                }
            }
        }
        out
    }

    fn msgs(&self, field: u32) -> Vec<Msg<'a>> {
        self.0
            .iter()
            .filter_map(|(f, v)| match v {
                Val::Bytes(b) if *f == field => Msg::parse(b),
                _ => None,
            })
            .collect()
    }

    fn msg(&self, field: u32) -> Option<Msg<'a>> {
        self.msgs(field).pop()
    }

    fn bytes(&self, field: u32) -> Option<&'a [u8]> {
        self.0.iter().rev().find_map(|(f, v)| match v {
            Val::Bytes(b) if *f == field => Some(*b),
            _ => None,
        })
    }
}

// --- Strings ---------------------------------------------------------------

/// `d1` as bytes: each char a byte after a `\0` marker (Kotlin 1.3+), else
/// the old 7-bit encoding.
fn decode_bytes(d1: &[String]) -> Vec<u8> {
    let mut strings: Vec<&str> = d1.iter().map(String::as_str).collect();
    if let Some(first) = strings.first().copied() {
        if let Some(rest) = first.strip_prefix('\0') {
            strings[0] = rest;
            return strings.iter().flat_map(|s| s.chars().map(|c| c as u32 as u8)).collect();
        }
        if let Some(rest) = first.strip_prefix('\u{FFFF}') {
            strings[0] = rest;
        }
    }
    let mut data: Vec<u8> = strings.iter().flat_map(|s| s.chars().map(|c| (c as u32 as u8).wrapping_add(0x7F) & 0x7F)).collect();
    data.push(0);
    let len = 7 * (data.len() - 1) / 8;
    let mut out = Vec::with_capacity(len);
    let (mut at, mut bit) = (0usize, 0u32);
    for _ in 0..len {
        let first = u32::from(data[at]) >> bit;
        at += 1;
        let second = (u32::from(data[at]) & ((1 << (bit + 1)) - 1)) << (7 - bit);
        out.push((first + second) as u8);
        if bit == 6 {
            at += 1;
            bit = 0;
        } else {
            bit += 1;
        }
    }
    out
}

const PREDEFINED: &[&str] = &[
    "kotlin/Any", "kotlin/Nothing", "kotlin/Unit", "kotlin/Throwable", "kotlin/Number", "kotlin/Byte", "kotlin/Double", "kotlin/Float", "kotlin/Int", "kotlin/Long",
    "kotlin/Short", "kotlin/Boolean", "kotlin/Char", "kotlin/CharSequence", "kotlin/String", "kotlin/Comparable", "kotlin/Enum", "kotlin/Array", "kotlin/ByteArray",
    "kotlin/DoubleArray", "kotlin/FloatArray", "kotlin/IntArray", "kotlin/LongArray", "kotlin/ShortArray", "kotlin/BooleanArray", "kotlin/CharArray", "kotlin/Cloneable",
    "kotlin/Annotation", "kotlin/collections/Iterable", "kotlin/collections/MutableIterable", "kotlin/collections/Collection", "kotlin/collections/MutableCollection",
    "kotlin/collections/List", "kotlin/collections/MutableList", "kotlin/collections/Set", "kotlin/collections/MutableSet", "kotlin/collections/Map",
    "kotlin/collections/MutableMap", "kotlin/collections/Map.Entry", "kotlin/collections/MutableMap.MutableEntry", "kotlin/collections/Iterator",
    "kotlin/collections/MutableIterator", "kotlin/collections/ListIterator", "kotlin/collections/MutableListIterator",
];

/// The string table (`JvmNameResolver`): `d2` with the records' predefined
/// strings, substrings, char replacements and class-id conversions.
fn string_table(types: &Msg, d2: &[String]) -> Vec<String> {
    let mut records: Vec<Msg> = Vec::new();
    for r in types.msgs(1) {
        let range = r.int(1).unwrap_or(1).min(1 << 16) as usize;
        records.extend(std::iter::repeat_n(r, range));
    }
    (0..records.len().max(d2.len()))
        .map(|i| {
            let plain = d2.get(i).cloned().unwrap_or_default();
            let Some(r) = records.get(i) else { return plain };
            let mut s = if let Some(b) = r.bytes(6) {
                String::from_utf8_lossy(b).into_owned()
            } else if let Some(p) = r.int(2) {
                PREDEFINED.get(p as usize).map_or(plain, |s| (*s).to_owned())
            } else {
                plain
            };
            let sub = r.ints(4);
            if sub.len() >= 2 {
                let chars: Vec<char> = s.chars().collect();
                let (b, e) = (sub[0] as usize, sub[1] as usize);
                if b <= e && e <= chars.len() {
                    s = chars[b..e].iter().collect();
                }
            }
            let rep = r.ints(5);
            if rep.len() >= 2 {
                if let (Some(from), Some(to)) = (char::from_u32(rep[0] as u32), char::from_u32(rep[1] as u32)) {
                    s = s.replace(from, &to.to_string());
                }
            }
            match r.int(3).unwrap_or(0) {
                1 => s = s.replace('$', "."),
                2 => {
                    if s.len() >= 2 {
                        s = s[1..s.len() - 1].to_owned();
                    }
                    s = s.replace('$', ".");
                }
                _ => {}
            }
            s
        })
        .collect()
}

// --- Declarations ----------------------------------------------------------

/// What a stub needs of a declaration list: functions, properties,
/// constructors, enum entries, as Kotlin source lines.
pub struct Decoded<'a> {
    names: Vec<String>,
    /// The class names of a `.kotlin_builtins`, which numbers them apart.
    classes: Option<Vec<String>>,
    kind: i32,
    root: Msg<'a>,
    table: Vec<Msg<'a>>,
    first_nullable: Option<usize>,
}

/// The kinds of class (`Flags.CLASS_KIND`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    EnumClass,
    AnnotationClass,
    Object,
    CompanionObject,
}

const PUBLIC: u64 = 3;
const PROTECTED: u64 = 2;

fn visibility(flags: u64) -> u64 {
    (flags >> 1) & 7
}

fn shown(flags: u64) -> bool {
    matches!(visibility(flags), PUBLIC | PROTECTED)
}

fn bit(flags: u64, n: u32) -> bool {
    flags >> n & 1 == 1
}

struct Scope<'s> {
    names: &'s [String],
    classes: &'s [String],
    params: Vec<(u64, String)>,
    table: &'s [Msg<'s>],
    first_nullable: Option<usize>,
}

impl<'s> Scope<'s> {
    fn name(&self, ix: u64) -> String {
        self.names.get(ix as usize).cloned().unwrap_or_default()
    }

    /// `kotlin/collections/Map.Entry`.
    fn class_name(&self, ix: u64) -> String {
        self.classes.get(ix as usize).cloned().unwrap_or_default()
    }

    /// A class name as written: `kotlin/collections/Map.Entry` → `Map.Entry`.
    fn class(&self, ix: u64) -> String {
        let full = self.class_name(ix);
        full.rsplit('/').next().unwrap_or(&full).trim_start_matches('.').to_owned()
    }

    fn with_params(&self, params: &[Msg<'s>]) -> Scope<'s> {
        let mut out = Scope { names: self.names, classes: self.classes, params: self.params.clone(), table: self.table, first_nullable: self.first_nullable };
        out.params.extend(params.iter().map(|p| (p.int(1).unwrap_or(0), self.name(p.int(2).unwrap_or(0)))));
        out
    }

    /// A type given inline (`field`) or as a type table index (`id_field`).
    fn ty_of(&self, m: &Msg<'s>, field: u32, id_field: u32) -> Option<String> {
        if let Some(t) = m.msg(field) {
            return Some(self.ty(&t, false));
        }
        let id = m.int(id_field)? as usize;
        let t = self.table.get(id)?;
        Some(self.ty(t, self.first_nullable.is_some_and(|f| id >= f)))
    }

    fn ty(&self, t: &Msg<'s>, table_nullable: bool) -> String {
        if let Some(abbreviated) = t.msg(13) {
            let mut text = self.ty(&abbreviated, false);
            if (t.int(3) == Some(1) || table_nullable) && !text.ends_with('?') {
                text.push('?');
            }
            return text;
        }
        let nullable = t.int(3) == Some(1) || table_nullable;
        let args: Vec<String> = t
            .msgs(2)
            .iter()
            .map(|a| match a.int(1).unwrap_or(2) {
                3 => "*".to_owned(),
                p => {
                    let inner = self.ty_of(a, 2, 3).unwrap_or_else(|| "*".into());
                    match p {
                        0 => format!("in {inner}"),
                        1 => format!("out {inner}"),
                        _ => inner,
                    }
                }
            })
            .collect();
        let text = if let Some(ix) = t.int(6) {
            let full = self.class_name(ix);
            let function = full.strip_prefix("kotlin/Function").or_else(|| full.strip_prefix("kotlin/jvm/functions/Function")).is_some_and(|n| n.parse::<u32>().is_ok());
            if function && !args.is_empty() {
                // `(A) -> R`, `T.() -> Unit`, `suspend () -> R`.
                let suspend = t.int(1).is_some_and(|f| f & 1 == 1);
                let (mut params, mut ret) = (&args[..args.len() - 1], args[args.len() - 1].clone());
                // A suspend function type's last parameter is its
                // continuation, `Continuation<R>`, and it returns `Any?`.
                if let Some(r) = params.last().and_then(|c| c.strip_prefix("Continuation<")).and_then(|c| c.strip_suffix('>')).filter(|_| suspend) {
                    ret = r.to_owned();
                    params = &params[..params.len() - 1];
                }
                let extension = [100, 150].iter().flat_map(|field| t.msgs(*field)).any(|a| a.int(1).is_some_and(|id| self.class_name(id) == "kotlin/ExtensionFunctionType"));
                let (receiver, params) = match (extension, params.split_first()) {
                    (true, Some((r, rest))) => (format!("{}.", if r.contains("->") { format!("({r})") } else { r.clone() }), rest),
                    _ => (String::new(), params),
                };
                let suspend = if suspend { "suspend " } else { "" };
                let text = format!("{suspend}{receiver}({}) -> {ret}", params.join(", "));
                return if nullable { format!("({text})?") } else { text };
            }
            let name = self.class(ix);
            if args.is_empty() { name } else { format!("{name}<{}>", args.join(", ")) }
        } else if let Some(id) = t.int(7) {
            self.params.iter().rev().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).unwrap_or_else(|| "Any".into())
        } else if let Some(ix) = t.int(9) {
            self.name(ix)
        } else if let Some(ix) = t.int(12) {
            let name = self.class(ix);
            if args.is_empty() { name } else { format!("{name}<{}>", args.join(", ")) }
        } else {
            "Any".to_owned()
        };
        if nullable { format!("{text}?") } else { text }
    }

    /// `<reified T : Comparable<T>, out R>`.
    fn type_params(&self, params: &[Msg<'s>]) -> String {
        if params.is_empty() {
            return String::new();
        }
        let items: Vec<String> = params
            .iter()
            .map(|p| {
                let mut s = String::new();
                if p.int(3) == Some(1) {
                    s.push_str("reified ");
                }
                match p.int(4) {
                    Some(0) => s.push_str("in "),
                    Some(1) => s.push_str("out "),
                    _ => {}
                }
                s.push_str(&self.name(p.int(2).unwrap_or(0)));
                if let [bound] = &self.bounds(p)[..] {
                    s.push_str(&format!(" : {bound}"));
                }
                s
            })
            .collect();
        format!("<{}> ", items.join(", "))
    }

    /// A type parameter's bounds, without the `Any?` every one has.
    fn bounds(&self, param: &Msg<'s>) -> Vec<String> {
        let inline = param.msgs(5).iter().map(|t| self.ty(t, false)).collect::<Vec<_>>();
        let listed = param.ints(6).into_iter().filter_map(|id| Some(self.ty(self.table.get(id as usize)?, self.first_nullable.is_some_and(|f| id as usize >= f))));
        inline.into_iter().chain(listed).filter(|b| b != "Any?").collect()
    }

    /// ` where C : Collection<*>, C : R`: the type parameters with more than
    /// one bound.
    fn constraints(&self, params: &[Msg<'s>]) -> String {
        let mut out = Vec::new();
        for p in params {
            let bounds = self.bounds(p);
            if bounds.len() > 1 {
                let name = self.name(p.int(2).unwrap_or(0));
                out.extend(bounds.into_iter().map(|b| format!("{name} : {b}")));
            }
        }
        if out.is_empty() { String::new() } else { format!(" where {}", out.join(", ")) }
    }

    /// The JVM descriptor of a type that is a class (`JvmProtoBufUtil
    /// .mapTypeDefault`); a declaration with any other states its own.
    fn descriptor(&self, m: &Msg<'s>, field: u32, id_field: u32) -> Option<String> {
        let inline = m.msg(field);
        let t = match &inline {
            Some(t) => t,
            None => self.table.get(m.int(id_field)? as usize)?,
        };
        Some(jvm_class(&self.class_name(t.int(6)?)))
    }

    /// The JVM name and descriptor of a function or constructor `m`
    /// (`JvmProtoBufUtil.getJvmMethodSignature`), whose annotations the
    /// class file keeps on its method.
    fn jvm_signature(&self, m: &Msg<'s>, constructor: bool) -> Option<(String, String)> {
        let own = m.msg(100);
        let stated = |field: u32| own.as_ref().and_then(|s| s.int(field)).map(|ix| self.name(ix));
        let name = stated(1).unwrap_or_else(|| if constructor { "<init>".to_owned() } else { self.name(m.int(2).unwrap_or(0)) });
        if let Some(desc) = stated(2) {
            return Some((name, desc));
        }
        let mut desc = String::from("(");
        if !constructor && (m.msg(5).is_some() || m.int(8).is_some()) {
            desc.push_str(&self.descriptor(m, 5, 8)?);
        }
        for p in m.msgs(if constructor { 2 } else { 6 }) {
            desc.push_str(&self.descriptor(&p, 3, 5)?);
        }
        desc.push(')');
        desc.push_str(&if constructor { "V".to_owned() } else { self.descriptor(m, 3, 7)? });
        Some((name, desc))
    }

    /// The annotations a `.kotlin_builtins` writes on `m` itself.
    fn annotations(&self, m: &Msg<'s>, field: u32) -> Vec<Annotation> {
        m.msgs(field).iter().map(|a| self.annotation(a, 0)).collect()
    }

    fn annotation(&self, a: &Msg<'s>, depth: usize) -> Annotation {
        let args = a.msgs(2);
        let args = args.iter().filter_map(|arg| Some((self.name(arg.int(1)?), self.value(&arg.msg(2)?, depth)?)));
        Annotation { class: self.class_name(a.int(1).unwrap_or(0)).replace('.', "$"), args: args.collect() }
    }

    fn value(&self, v: &Msg<'s>, depth: usize) -> Option<Value> {
        // Zigzag.
        let int = || v.int(2).map_or(0, |i| (i >> 1) as i64 ^ -((i & 1) as i64));
        let class = |field: u32| v.int(field).map(|ix| self.class_name(ix).replace('.', "$"));
        Some(match v.int(1)? {
            1 => Value::Char(char::from_u32(int() as u32)?),
            0 | 2..=4 => Value::Number(int().to_string()),
            7 => Value::Bool(int() != 0),
            8 => Value::Text(self.name(v.int(5)?)),
            9 => Value::Class(class(6)?),
            10 => Value::Enum(class(6)?, self.name(v.int(7)?)),
            11 if depth < 8 => Value::Annotation(self.annotation(&v.msg(8)?, depth + 1)),
            12 if depth < 8 => Value::Array(v.msgs(9).iter().filter_map(|e| self.value(e, depth + 1)).collect()),
            _ => return None,
        })
    }

    fn value_params(&self, params: &[Msg<'s>]) -> String {
        params
            .iter()
            .map(|p| {
                let flags = p.int(1).unwrap_or(0);
                let name = self.name(p.int(2).unwrap_or(0));
                let mut s = String::new();
                if bit(flags, 2) {
                    s.push_str("crossinline ");
                }
                if bit(flags, 3) {
                    s.push_str("noinline ");
                }
                match self.ty_of(p, 4, 6) {
                    Some(element) => s.push_str(&format!("vararg {name}: {element}")),
                    None => s.push_str(&format!("{name}: {}", self.ty_of(p, 3, 5).unwrap_or_else(|| "Any".into()))),
                }
                if bit(flags, 1) {
                    s.push_str(" = COMPILED_CODE");
                }
                s
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// A Kotlin class's JVM descriptor (`ClassMapperLite`).
fn jvm_class(name: &str) -> String {
    let primitive = |name: &str| {
        Some(match name {
            "Boolean" => "Z",
            "Char" => "C",
            "Byte" => "B",
            "Short" => "S",
            "Int" => "I",
            "Float" => "F",
            "Long" => "J",
            "Double" => "D",
            _ => return None,
        })
    };
    let class = |name: &str| format!("L{};", name.replace('.', "$"));
    let Some(short) = name.strip_prefix("kotlin/") else { return class(name) };
    if let Some(p) = primitive(short) {
        return p.to_owned();
    }
    if let Some(p) = short.strip_suffix("Array").and_then(primitive) {
        return format!("[{p}");
    }
    if let Some(n) = short.strip_prefix("Function").filter(|n| n.parse::<u32>().is_ok()) {
        return format!("Lkotlin/jvm/functions/Function{n};");
    }
    match short {
        "Unit" => "V".to_owned(),
        "Any" => "Ljava/lang/Object;".to_owned(),
        "Nothing" => "Ljava/lang/Void;".to_owned(),
        "Annotation" => "Ljava/lang/annotation/Annotation;".to_owned(),
        "String" | "CharSequence" | "Throwable" | "Cloneable" | "Number" | "Comparable" | "Enum" => format!("Ljava/lang/{short};"),
        "collections/Iterable" | "collections/MutableIterable" => "Ljava/lang/Iterable;".to_owned(),
        "collections/Map.Entry" | "collections/MutableMap.MutableEntry" => "Ljava/util/Map$Entry;".to_owned(),
        _ => match short.strip_prefix("collections/").map(|c| c.strip_prefix("Mutable").unwrap_or(c)) {
            Some(c @ ("Iterator" | "Collection" | "List" | "Set" | "Map" | "ListIterator")) => format!("Ljava/util/{c};"),
            _ => class(name),
        },
    }
}

const BODY: &str = "{ /* compiled code */ }";

fn modality(flags: u64, interface: bool) -> &'static str {
    match ((flags >> 4) & 3, interface) {
        (_, true) => "",
        (1, _) => "open ",
        (2, _) => "abstract ",
        (3, _) => "sealed ",
        _ => "",
    }
}

fn vis(flags: u64) -> &'static str {
    if visibility(flags) == PROTECTED { "protected " } else { "" }
}

impl<'a> Decoded<'a> {
    fn scope(&self) -> Scope<'_> {
        Scope { names: &self.names, classes: self.classes.as_ref().unwrap_or(&self.names), params: Vec::new(), table: &self.table, first_nullable: self.first_nullable }
    }

    /// The class's kind (a class's metadata only).
    pub fn class_kind(&self) -> ClassKind {
        match (self.root.int(1).unwrap_or(6) >> 6) & 7 {
            1 => ClassKind::Interface,
            2 => ClassKind::EnumClass,
            4 => ClassKind::AnnotationClass,
            5 => ClassKind::Object,
            6 => ClassKind::CompanionObject,
            _ => ClassKind::Class,
        }
    }

    /// The class header: `data class Pair<out A, out B> : Serializable`
    /// (the JVM superclass, `super_class`, gets `()`).
    pub fn header(&self, simple_name: &str, super_class: Option<&str>) -> String {
        let flags = self.root.int(1).unwrap_or(6);
        let scope = self.scope();
        let params = self.root.msgs(5);
        let scope = scope.with_params(&params);
        let kind = self.class_kind();
        let mut s = String::from(vis(flags));
        if kind == ClassKind::Class {
            s.push_str(modality(flags, false));
        }
        if kind == ClassKind::Interface && bit(flags, 14) {
            s.push_str("fun ");
        }
        if bit(flags, 9) {
            s.push_str("inner ");
        }
        if bit(flags, 10) {
            s.push_str("data ");
        }
        if bit(flags, 13) {
            s.push_str("value ");
        }
        s.push_str(match kind {
            ClassKind::Class => "class",
            ClassKind::Interface => "interface",
            ClassKind::EnumClass => "enum class",
            ClassKind::AnnotationClass => "annotation class",
            ClassKind::Object => "object",
            ClassKind::CompanionObject => "companion object",
        });
        if kind != ClassKind::CompanionObject || simple_name != "Companion" {
            s.push(' ');
            s.push_str(simple_name);
        }
        let generics = scope.type_params(&params);
        s.push_str(generics.trim_end());
        let mut supers = Vec::new();
        for t in self.root.msgs(6).iter().map(|t| (t, false)).chain(self.root.ints(2).iter().filter_map(|id| scope.table.get(*id as usize).map(|t| (t, true)))) {
            let text = scope.ty(t.0, false);
            let full = t.0.int(6).map(|ix| scope.class_name(ix)).unwrap_or_default();
            if matches!(full.as_str(), "kotlin/Any" | "kotlin/Enum" | "kotlin/Annotation") {
                continue;
            }
            let is_super = super_class.is_some_and(|s| s == full.replace('.', "$"));
            supers.push(if is_super { format!("{text}()") } else { text });
        }
        if !supers.is_empty() {
            s.push_str(&format!(" : {}", supers.join(", ")));
        }
        s.push_str(&scope.constraints(&params));
        s
    }

    /// The members as Kotlin lines (no indent): enum entries, constructors,
    /// properties, functions, type aliases. `annotations` gives those the
    /// class file has on a method (its name and descriptor).
    pub fn members(&self, annotations: &dyn Fn(&str, &str) -> Vec<Annotation>) -> Vec<String> {
        let written = |own: Vec<Annotation>, jvm: Option<(String, String)>| {
            let jvm = jvm.map(|(name, desc)| annotations(&name, &desc)).unwrap_or_default();
            own.iter().chain(&jvm).map(|a| format!("{a} ")).collect::<String>()
        };
        let mut out = Vec::new();
        let class = self.kind == 1;
        let kind = if class { self.class_kind() } else { ClassKind::Class };
        let interface = kind == ClassKind::Interface;
        let mut scope = self.scope();
        if class {
            scope = scope.with_params(&self.root.msgs(5));
            let entries: Vec<String> = self.root.msgs(13).iter().filter_map(|e| e.int(1)).map(|ix| scope.name(ix)).collect();
            if !entries.is_empty() {
                out.push(format!("{};", entries.join(", ")));
            }
            if !matches!(kind, ClassKind::Object | ClassKind::CompanionObject | ClassKind::Interface) {
                for c in self.root.msgs(8) {
                    let flags = c.int(1).unwrap_or(6);
                    if shown(flags) && kind != ClassKind::EnumClass {
                        let annotated = written(scope.annotations(&c, 150), scope.jvm_signature(&c, true));
                        out.push(format!("{annotated}{}constructor({}) {BODY}", vis(flags), scope.value_params(&c.msgs(2))));
                    }
                }
            }
        }
        let (functions, properties) = if class { (9, 10) } else { (3, 4) };
        for p in self.root.msgs(properties) {
            let flags = p.int(11).unwrap_or(518);
            // Fake overrides are inherited, not declared here.
            if !shown(flags) || (flags >> 6) & 3 == 1 {
                continue;
            }
            let params = p.msgs(4);
            let scope = scope.with_params(&params);
            let keyword = if bit(flags, 11) {
                "const val"
            } else if bit(flags, 12) {
                "lateinit var"
            } else if bit(flags, 8) {
                "var"
            } else {
                "val"
            };
            let receiver = scope.ty_of(&p, 5, 10).map(|r| format!("{r}.")).unwrap_or_default();
            let ty = scope.ty_of(&p, 3, 9).unwrap_or_else(|| "Any".into());
            // Its annotations are on a synthetic method, `getX$annotations`.
            let synthetic = p.msg(100).and_then(|s| s.msg(2)).and_then(|m| Some((scope.name(m.int(1)?), scope.name(m.int(2)?))));
            let annotated = written(scope.annotations(&p, 150), synthetic);
            let constraints = scope.constraints(&params);
            out.push(format!("{annotated}{}{}{keyword} {}{receiver}{}: {ty}{constraints}", vis(flags), modality(flags, interface || !class), scope.type_params(&params), scope.name(p.int(2).unwrap_or(0))));
        }
        for f in self.root.msgs(functions) {
            let flags = f.int(9).unwrap_or(6);
            if !shown(flags) || (flags >> 6) & 3 == 1 {
                continue;
            }
            let params = f.msgs(4);
            let scope = scope.with_params(&params);
            let mut s = written(scope.annotations(&f, 150), scope.jvm_signature(&f, false));
            s.push_str(&format!("{}{}", vis(flags), modality(flags, interface || !class)));
            for (n, word) in [(10, "inline "), (9, "infix "), (8, "operator "), (13, "suspend "), (11, "tailrec "), (12, "external ")] {
                if bit(flags, n) {
                    s.push_str(word);
                }
            }
            let receiver = scope.ty_of(&f, 5, 8).map(|r| format!("{}.", if r.contains("->") { format!("({r})") } else { r })).unwrap_or_default();
            let ret = scope.ty_of(&f, 3, 7).unwrap_or_else(|| "Unit".into());
            let returns = if ret == "Unit" { String::new() } else { format!(": {ret}") };
            let abstract_ = (flags >> 4) & 3 == 2;
            let body = if abstract_ { String::new() } else { format!(" {BODY}") };
            s.push_str(&format!("fun {}{receiver}{}({}){returns}{}{body}", scope.type_params(&params), scope.name(f.int(2).unwrap_or(0)), scope.value_params(&f.msgs(6)), scope.constraints(&params)));
            out.push(s);
        }
        for a in if class { Vec::new() } else { self.root.msgs(5) } {
            if !shown(a.int(1).unwrap_or(6)) {
                continue;
            }
            let params = a.msgs(3);
            let scope = scope.with_params(&params);
            // `typealias ArrayList<E> = java.util.ArrayList<E>`: qualified,
            // or it would name itself.
            let inline = a.msg(4);
            let Some(ty) = inline.as_ref().or_else(|| scope.table.get(a.int(5)? as usize)) else { continue };
            let mut text = scope.ty(ty, false);
            if let Some(full) = ty.int(6).map(|ix| scope.class_name(ix))
                && let Some((package, class)) = full.rsplit_once('/')
                && text.starts_with(class)
            {
                text = format!("{}.{text}", package.replace('/', "."));
            }
            let annotated = written(scope.annotations(&a, 8), None);
            out.push(format!("{annotated}typealias {}{} = {text}", scope.name(a.int(2).unwrap_or(0)), scope.type_params(&params).trim_end()));
        }
        out
    }

    /// The annotations a `.kotlin_builtins` has on the class.
    pub fn class_annotations(&self) -> Vec<Annotation> {
        self.scope().annotations(&self.root, 150)
    }
}

/// The declarations of a `.kotlin_builtins`: its package's, and each class's
/// with its name (`kotlin/collections/Map.Entry`). None for what can't be
/// read.
pub fn builtins<'a>(data: &'a [u8]) -> Option<(Option<Decoded<'a>>, Vec<(String, Decoded<'a>)>)> {
    // The format's version: a count and that many numbers.
    let count = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as usize;
    let root = Msg::parse(data.get(count.checked_mul(4)?.checked_add(4)?..)?)?;
    let strings = root.msg(1)?;
    let strings = strings.0.iter().filter_map(|(field, v)| match v {
        Val::Bytes(b) if *field == 1 => Some(String::from_utf8_lossy(b).into_owned()),
        _ => None,
    });
    let names: Vec<String> = strings.collect();
    // A qualified name: its parent, its last word, whether it's a class (0).
    let parts: Vec<(Option<usize>, String, u64)> = root
        .msg(2)?
        .msgs(1)
        .iter()
        .map(|q| (q.int(1).map(|p| p as usize), names.get(q.int(2).unwrap_or(0) as usize).cloned().unwrap_or_default(), q.int(3).unwrap_or(1)))
        .collect();
    let classes: Vec<String> = (0..parts.len())
        .map(|i| {
            let mut out = parts[i].1.clone();
            let mut parent = parts[i].0;
            for _ in 0..32 {
                let Some((up, name, kind)) = parent.and_then(|p| parts.get(p)) else { break };
                out = format!("{name}{}{out}", if *kind == 1 { '/' } else { '.' });
                parent = *up;
            }
            out
        })
        .collect();
    let decoded = |kind: i32, root: Msg<'a>| -> Decoded<'a> {
        let table = root.msg(30);
        let first_nullable = table.as_ref().and_then(|t| t.int(2)).map(|n| n as usize);
        let table = table.map(|t| t.msgs(1)).unwrap_or_default();
        Decoded { names: names.clone(), classes: Some(classes.clone()), kind, root, table, first_nullable }
    };
    let package = root.msg(3).map(|p| decoded(2, p));
    let types = root.msgs(4).into_iter().filter_map(|c| Some((classes.get(c.int(3)? as usize)?.clone(), decoded(1, c)))).collect();
    Some((package, types))
}

/// `d1`'s bytes, for [`decode`].
pub fn bytes(meta: &Metadata) -> Vec<u8> {
    decode_bytes(&meta.d1)
}

/// Decodes a class's or file's metadata from its [`bytes`]; none for a
/// multi-file facade (its `d1` names the parts) or what can't be read.
pub fn decode<'a>(meta: &Metadata, bytes: &'a [u8]) -> Option<Decoded<'a>> {
    if !matches!(meta.kind, 1 | 2 | 5) {
        return None;
    }
    let mut at = 0;
    let len = varint(bytes, &mut at)? as usize;
    let types = Msg::parse(bytes.get(at..at.checked_add(len)?)?)?;
    let root = Msg::parse(&bytes[at + len..])?;
    let names = string_table(&types, &meta.d2);
    let table = root.msg(30);
    let first_nullable = table.as_ref().and_then(|t| t.int(2)).map(|n| n as usize);
    let table = table.map(|t| t.msgs(1)).unwrap_or_default();
    Some(Decoded { names, classes: None, kind: meta.kind, root, table, first_nullable })
}

/// A multi-file facade's parts (`kotlin/collections/CollectionsKt___CollectionsKt`).
pub fn parts(meta: &Metadata, package: &str) -> Vec<String> {
    if meta.kind != 4 {
        return Vec::new();
    }
    meta.d1.iter().map(|p| if p.contains('/') || package.is_empty() { p.clone() } else { format!("{package}/{p}") }).collect()
}
