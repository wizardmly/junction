//! Libraries without sources, as IntelliJ shows them ("Decompiled .class
//! file"): a class file read for its name, supertypes and public members,
//! and written back as a stub source whose bodies are
//! `{ /* compiled code */ }`, so they are indexed and navigated like any
//! source. A class compiled from Kotlin (it carries `kotlin.Metadata`)
//! becomes Kotlin: a file facade (`BoxKt`) its top-level functions, `getX()`
//! a property, an `INSTANCE` an object, `$Companion` a companion object;
//! any other Java. Parameter names aren't kept in class files: `p0`, `p1`…,
//! except in Kotlin's metadata, which writes the declarations as declared
//! when it can be read (`kotlin_metadata`).

use std::collections::BTreeMap;

use super::kotlin_metadata::{self, Metadata};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_PRIVATE: u16 = 0x0002;
const ACC_PROTECTED: u16 = 0x0004;
const ACC_STATIC: u16 = 0x0008;
const ACC_FINAL: u16 = 0x0010;
const ACC_BRIDGE: u16 = 0x0040;
const ACC_VARARGS: u16 = 0x0080;
const ACC_INTERFACE: u16 = 0x0200;
const ACC_ABSTRACT: u16 = 0x0400;
const ACC_SYNTHETIC: u16 = 0x1000;
const ACC_ANNOTATION: u16 = 0x2000;
const ACC_ENUM: u16 = 0x4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    /// The generic signature (`Signature` attribute), when it has one.
    pub signature: Option<String>,
    /// A Kotlin class's method's, without the compiler's own.
    pub annotations: Vec<Annotation>,
    /// A method's parameters' names, when the class file keeps them.
    pub parameters: Vec<String>,
    /// The exceptions it declares: `java/io/IOException`.
    pub throws: Vec<String>,
    /// `@Deprecated ` as Java's stub writes it, empty when it isn't.
    pub deprecated: String,
}

/// An annotation as a class file or a `.kotlin_builtins` keeps it, written
/// `@Deprecated(message = "…", level = DeprecationLevel.HIDDEN)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    /// `kotlin/Deprecated`.
    pub class: String,
    pub args: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Number(String),
    Bool(bool),
    Char(char),
    /// The enum's class, its entry.
    Enum(String, String),
    Class(String),
    Annotation(Annotation),
    Array(Vec<Value>),
}

/// `kotlin/collections/Map$Entry` → `Map.Entry`.
fn written_class(name: &str) -> String {
    name.rsplit('/').next().unwrap_or(name).replace('$', ".")
}

impl std::fmt::Display for Annotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "@{}", written_class(&self.class))?;
        if self.args.is_empty() { Ok(()) } else { write_args(f, &self.args) }
    }
}

fn write_args(f: &mut std::fmt::Formatter<'_>, args: &[(String, Value)]) -> std::fmt::Result {
    f.write_str("(")?;
    for (i, (name, value)) in args.iter().enumerate() {
        write!(f, "{}{name} = {value}", if i > 0 { ", " } else { "" })?;
    }
    f.write_str(")")
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Text(text) => write!(f, "\"{}\"", text.escape_debug().to_string().replace("\\'", "'").replace('$', "\\$")),
            Value::Number(n) => f.write_str(n),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Char(c) => write!(f, "'{}'", c.escape_debug()),
            Value::Enum(class, entry) => write!(f, "{}.{entry}", written_class(class)),
            Value::Class(class) => write!(f, "{}::class", written_class(class)),
            // Inside another, an annotation has no `@`.
            Value::Annotation(a) => {
                f.write_str(&written_class(&a.class))?;
                write_args(f, &a.args)
            }
            Value::Array(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    write!(f, "{}{item}", if i > 0 { ", " } else { "" })?;
                }
                f.write_str("]")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassInfo {
    /// `kotlin/text/Regex$Companion`.
    pub name: String,
    pub access: u16,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<Member>,
    pub methods: Vec<Member>,
    /// Compiled from Kotlin.
    pub kotlin: bool,
    /// Its `kotlin.Metadata`.
    pub metadata: Option<Metadata>,
    /// A Kotlin class's others, without the compiler's own.
    pub annotations: Vec<Annotation>,
    pub deprecated: String,
    /// The generic signature: `<T:Ljava/lang/Object;>Ljava/util/AbstractList<TT;>;`.
    pub signature: Option<String>,
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.data.get(self.at..self.at + n)?;
        self.at += n;
        Some(out)
    }
    fn u8(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.bytes(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.bytes(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// Reads a class file; none when it isn't one.
pub fn parse(data: &[u8]) -> Option<ClassInfo> {
    let mut r = Reader { data, at: 0 };
    if r.u32()? != 0xCAFE_BABE {
        return None;
    }
    r.bytes(4)?;
    // The constant pool: its UTF-8 entries and class references.
    let count = r.u16()? as usize;
    let mut utf8: Vec<Option<String>> = vec![None; count];
    let mut numbers: Vec<Option<String>> = vec![None; count];
    let mut class_name: Vec<Option<u16>> = vec![None; count];
    let mut i = 1;
    while i < count {
        match r.u8()? {
            1 => {
                let len = r.u16()? as usize;
                utf8[i] = Some(modified_utf8(r.bytes(len)?));
            }
            7 => class_name[i] = Some(r.u16()?),
            8 | 16 | 19 | 20 => {
                r.bytes(2)?;
            }
            15 => {
                r.bytes(3)?;
            }
            3 => numbers[i] = Some((r.u32()? as i32).to_string()),
            4 => numbers[i] = Some(format!("{:?}f", f32::from_bits(r.u32()?))),
            9 | 10 | 11 | 12 | 17 | 18 => {
                r.bytes(4)?;
            }
            wide @ (5 | 6) => {
                let bits = u64::from(r.u32()?) << 32 | u64::from(r.u32()?);
                numbers[i] = Some(if wide == 5 { (bits as i64).to_string() } else { format!("{:?}", f64::from_bits(bits)) });
                i += 1;
            }
            _ => return None,
        }
        i += 1;
    }
    let text = |ix: u16| utf8.get(ix as usize).cloned().flatten();
    let class = |ix: u16| class_name.get(ix as usize).copied().flatten().and_then(text);
    let number = |ix: u16| numbers.get(ix as usize).cloned().flatten();
    let kotlin = utf8.iter().flatten().any(|s| s == "Lkotlin/Metadata;");
    let access = r.u16()?;
    let name = class(r.u16()?)?;
    let super_name = class(r.u16()?);
    let interfaces = (0..r.u16()?).filter_map(|_| r.u16().and_then(class)).collect();
    let members = |r: &mut Reader| -> Option<Vec<Member>> {
        let n = r.u16()?;
        let mut out = Vec::new();
        for _ in 0..n {
            let access = r.u16()?;
            let name = text(r.u16()?)?;
            let descriptor = text(r.u16()?)?;
            let mut signature = None;
            let mut annotated = Vec::new();
            let (mut parameters, mut throws, mut deprecated) = (Vec::new(), Vec::new(), String::new());
            for _ in 0..r.u16()? {
                let attr = r.u16()?;
                let len = r.u32()? as usize;
                let body = r.bytes(len)?;
                match text(attr).as_deref() {
                    Some("Signature") if len == 2 => signature = text(u16::from_be_bytes([body[0], body[1]])),
                    Some("RuntimeVisibleAnnotations" | "RuntimeInvisibleAnnotations") if kotlin => {
                        annotated.extend(annotations(&mut Reader { data: body, at: 0 }, &text, &number).unwrap_or_default());
                    }
                    Some("RuntimeVisibleAnnotations") => deprecated = written_deprecated(body, &text, &number).unwrap_or(deprecated),
                    Some("Deprecated") if deprecated.is_empty() => deprecated = "@Deprecated ".to_owned(),
                    Some("Exceptions") => {
                        let mut r = Reader { data: body, at: 0 };
                        throws = (0..r.u16()?).filter_map(|_| r.u16().and_then(class)).collect();
                    }
                    Some("MethodParameters") => parameters = method_parameters(body, &text).unwrap_or_default(),
                    Some("Code") if parameters.is_empty() && !kotlin => parameters = local_parameters(body, &text, &descriptor, access & ACC_STATIC != 0).unwrap_or_default(),
                    _ => {}
                }
            }
            annotated.retain(shown_annotation);
            out.push(Member { name, descriptor, access, signature, annotations: annotated, parameters, throws, deprecated });
        }
        Some(out)
    };
    let fields = members(&mut r)?;
    let methods = members(&mut r)?;
    // The class's annotations: `kotlin.Metadata` and its own.
    let (mut metadata, mut signature, mut annotated, mut deprecated) = (None, None, Vec::new(), String::new());
    for _ in 0..r.u16().unwrap_or(0) {
        let (Some(attr), Some(len)) = (r.u16(), r.u32()) else { break };
        let Some(body) = r.bytes(len as usize) else { break };
        match text(attr).as_deref() {
            Some("RuntimeVisibleAnnotations" | "RuntimeInvisibleAnnotations") if kotlin => {
                for a in annotations(&mut Reader { data: body, at: 0 }, &text, &number).unwrap_or_default() {
                    if a.class == "kotlin/Metadata" {
                        metadata = Some(kotlin_metadata_of(a));
                    } else if shown_annotation(&a) {
                        annotated.push(a);
                    }
                }
            }
            Some("Signature") if body.len() == 2 => signature = text(u16::from_be_bytes([body[0], body[1]])),
            Some("RuntimeVisibleAnnotations") => deprecated = written_deprecated(body, &text, &number).unwrap_or(deprecated),
            Some("Deprecated") if deprecated.is_empty() => deprecated = "@Deprecated ".to_owned(),
            _ => {}
        }
    }
    Some(ClassInfo { name, access, super_name, interfaces, fields, methods, kotlin, metadata, annotations: annotated, signature, deprecated })
}

/// A `MethodParameters` attribute's names (`javac -parameters`).
fn method_parameters(body: &[u8], text: &dyn Fn(u16) -> Option<String>) -> Option<Vec<String>> {
    let mut r = Reader { data: body, at: 0 };
    (0..r.u8()?)
        .map(|_| {
            let name = text(r.u16()?)?;
            r.u16()?;
            Some(name)
        })
        .collect()
}

/// The parameters' names among a `Code` attribute's local variables
/// (`javac -g`): those in the slots the arguments are in.
fn local_parameters(body: &[u8], text: &dyn Fn(u16) -> Option<String>, descriptor: &str, is_static: bool) -> Option<Vec<String>> {
    let mut r = Reader { data: body, at: 0 };
    r.bytes(4)?;
    let code = r.u32()? as usize;
    r.bytes(code)?;
    let handlers = r.u16()? as usize;
    r.bytes(handlers * 8)?;
    let mut locals: BTreeMap<u16, String> = BTreeMap::new();
    for _ in 0..r.u16()? {
        let attr = r.u16()?;
        let len = r.u32()? as usize;
        let body = r.bytes(len)?;
        if text(attr).as_deref() == Some("LocalVariableTable") {
            let mut r = Reader { data: body, at: 0 };
            for _ in 0..r.u16()? {
                // From the method's start: a later one may take the slot over.
                let start = r.u16()?;
                r.u16()?;
                let name = text(r.u16()?)?;
                r.u16()?;
                let slot = r.u16()?;
                if start == 0 {
                    locals.insert(slot, name);
                }
            }
        }
    }
    let mut slot = u16::from(!is_static);
    signature(descriptor)?
        .0
        .iter()
        .map(|ty| {
            let name = locals.remove(&slot);
            slot += if matches!(*ty, "J" | "D") { 2 } else { 1 };
            name
        })
        .collect()
}

/// The class file's "modified UTF-8": `\0` as two bytes, supplementary
/// characters as surrogate pairs.
fn modified_utf8(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let (unit, n) = if b & 0x80 == 0 {
            (u16::from(b), 1)
        } else if b & 0xE0 == 0xC0 && i + 1 < bytes.len() {
            ((u16::from(b & 0x1F) << 6) | u16::from(bytes[i + 1] & 0x3F), 2)
        } else if b & 0xF0 == 0xE0 && i + 2 < bytes.len() {
            ((u16::from(b & 0x0F) << 12) | (u16::from(bytes[i + 1] & 0x3F) << 6) | u16::from(bytes[i + 2] & 0x3F), 3)
        } else {
            (0xFFFD, 1)
        };
        units.push(unit);
        i += n;
    }
    String::from_utf16_lossy(&units)
}

/// Whether a Kotlin class's annotation was in its source: the compiler adds
/// the nullability ones, and Java's for an annotation class
/// (`SpecialJvmAnnotations`).
fn shown_annotation(a: &Annotation) -> bool {
    !matches!(a.class.as_str(), "org/jetbrains/annotations/NotNull" | "org/jetbrains/annotations/Nullable" | "java/lang/Deprecated" | "kotlin/jvm/internal/SourceDebugExtension" | "kotlin/coroutines/jvm/internal/DebugMetadata")
        && !a.class.starts_with("java/lang/annotation/")
}

/// Java's `@Deprecated(since="9", forRemoval=true) ` among the annotations
/// in `body`, as IntelliJ's decompiled classes have it.
fn written_deprecated(body: &[u8], text: &dyn Fn(u16) -> Option<String>, number: &dyn Fn(u16) -> Option<String>) -> Option<String> {
    let found = annotations(&mut Reader { data: body, at: 0 }, text, number)?.into_iter().find(|a| a.class == "java/lang/Deprecated")?;
    let args: Vec<String> = found
        .args
        .iter()
        .filter_map(|(name, value)| match value {
            Value::Text(text) => Some(format!("{name}={text:?}")),
            Value::Bool(yes) => Some(format!("{name}={yes}")),
            _ => None,
        })
        .collect();
    Some(if args.is_empty() { "@Deprecated ".to_owned() } else { format!("@Deprecated({}) ", args.join(", ")) })
}

/// A `Runtime(In)visibleAnnotations` attribute's.
fn annotations(r: &mut Reader, text: &dyn Fn(u16) -> Option<String>, number: &dyn Fn(u16) -> Option<String>) -> Option<Vec<Annotation>> {
    (0..r.u16()?).map(|_| annotation(r, text, number, 0)).collect()
}

fn annotation(r: &mut Reader, text: &dyn Fn(u16) -> Option<String>, number: &dyn Fn(u16) -> Option<String>, depth: usize) -> Option<Annotation> {
    let class = class_of(&text(r.u16()?)?);
    let mut args = Vec::new();
    for _ in 0..r.u16()? {
        let name = text(r.u16()?)?;
        args.push((name, value(r, text, number, depth)?));
    }
    Some(Annotation { class, args })
}

fn value(r: &mut Reader, text: &dyn Fn(u16) -> Option<String>, number: &dyn Fn(u16) -> Option<String>, depth: usize) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    Some(match r.u8()? {
        b's' => Value::Text(text(r.u16()?)?),
        b'Z' => Value::Bool(number(r.u16()?)? != "0"),
        b'C' => Value::Char(number(r.u16()?)?.parse().ok().and_then(char::from_u32).unwrap_or('\u{FFFD}')),
        b'B' | b'D' | b'F' | b'I' | b'J' | b'S' => Value::Number(number(r.u16()?)?),
        b'c' => Value::Class(class_of(&text(r.u16()?)?)),
        b'e' => Value::Enum(class_of(&text(r.u16()?)?), text(r.u16()?)?),
        b'@' => Value::Annotation(annotation(r, text, number, depth + 1)?),
        b'[' => Value::Array((0..r.u16()?).map(|_| value(r, text, number, depth + 1)).collect::<Option<_>>()?),
        _ => return None,
    })
}

/// `Lkotlin/Deprecated;` → `kotlin/Deprecated`.
fn class_of(descriptor: &str) -> String {
    descriptor.strip_prefix('L').and_then(|d| d.strip_suffix(';')).unwrap_or(descriptor).to_owned()
}

/// `@kotlin.Metadata(k = …, d1 = […], d2 = […])`.
fn kotlin_metadata_of(a: Annotation) -> Metadata {
    let mut meta = Metadata::default();
    let strings = |value: Value| match value {
        Value::Array(items) => items.into_iter().filter_map(|v| if let Value::Text(s) = v { Some(s) } else { None }).collect(),
        _ => Vec::new(),
    };
    for (name, value) in a.args {
        match (name.as_str(), value) {
            ("k", Value::Number(n)) => meta.kind = n.parse().unwrap_or(0),
            ("d1", value) => meta.d1 = strings(value),
            ("d2", value) => meta.d2 = strings(value),
            ("pn", Value::Text(package)) => meta.package = Some(package).filter(|p| !p.is_empty()),
            _ => {}
        }
    }
    meta
}

// --- Types -----------------------------------------------------------------

/// `Ljava/util/List;` → its simple name; `$` nesting → `.`.
fn simple(internal: &str) -> String {
    internal.rsplit('/').next().unwrap_or(internal).replace('$', ".")
}

fn kotlin_object(internal: &str) -> String {
    match internal {
        "java/lang/Object" => "Any".into(),
        "java/lang/String" => "String".into(),
        "java/lang/CharSequence" => "CharSequence".into(),
        "java/lang/Throwable" => "Throwable".into(),
        "java/lang/Integer" => "Int".into(),
        "java/lang/Boolean" => "Boolean".into(),
        "java/lang/Long" => "Long".into(),
        "java/lang/Double" => "Double".into(),
        "java/lang/Float" => "Float".into(),
        "java/lang/Character" => "Char".into(),
        "java/util/List" => "List<*>".into(),
        "java/util/Map" => "Map<*, *>".into(),
        "java/util/Set" => "Set<*>".into(),
        "java/util/Collection" => "Collection<*>".into(),
        "java/lang/Iterable" => "Iterable<*>".into(),
        "java/lang/Comparable" => "Comparable<*>".into(),
        s if s.starts_with("kotlin/jvm/functions/Function") => format!("{}<*>", simple(s)),
        s => simple(s),
    }
}

/// One type of a descriptor, and the rest.
fn split_type(d: &str) -> Option<(&str, &str)> {
    let end = match d.as_bytes().first()? {
        b'L' => d.find(';')? + 1,
        b'[' => d.len() - split_type(&d[1..])?.1.len(),
        _ => 1,
    };
    Some((&d[..end], &d[end..]))
}

fn type_name(d: &str, kotlin: bool) -> String {
    let prim = |c: u8| -> Option<(&str, &str)> {
        Some(match c {
            b'B' => ("Byte", "byte"),
            b'C' => ("Char", "char"),
            b'D' => ("Double", "double"),
            b'F' => ("Float", "float"),
            b'I' => ("Int", "int"),
            b'J' => ("Long", "long"),
            b'S' => ("Short", "short"),
            b'Z' => ("Boolean", "boolean"),
            b'V' => ("Unit", "void"),
            _ => return None,
        })
    };
    match d.as_bytes().first() {
        Some(b'L') => {
            let internal = &d[1..d.len() - 1];
            if kotlin { kotlin_object(internal) } else { simple(internal) }
        }
        Some(b'[') => {
            let inner = &d[1..];
            match (kotlin, prim(inner.as_bytes()[0]).filter(|_| inner.len() == 1)) {
                (true, Some((k, _))) => format!("{k}Array"),
                (true, None) => format!("Array<{}>", type_name(inner, true)),
                (false, _) => format!("{}[]", type_name(inner, false)),
            }
        }
        Some(&c) => prim(c).map(|(k, j)| if kotlin { k } else { j }.to_owned()).unwrap_or_default(),
        None => String::new(),
    }
}

/// A method descriptor's parameter types and return type.
fn signature(descriptor: &str) -> Option<(Vec<&str>, &str)> {
    let inner = descriptor.strip_prefix('(')?;
    let close = inner.find(')')?;
    let (mut params, ret) = (&inner[..close], &inner[close + 1..]);
    let mut out = Vec::new();
    while !params.is_empty() {
        let (t, rest) = split_type(params)?;
        out.push(t);
        params = rest;
    }
    Some((out, ret))
}

// --- Generic signatures (Java) ---------------------------------------------

/// A `Signature` attribute read as Java source: `Ljava/util/List<+TT;>;` →
/// `List<? extends T>`.
struct Generic<'a> {
    s: &'a [u8],
    at: usize,
}

impl Generic<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        let yes = self.peek() == Some(c);
        if yes {
            self.at += 1;
        }
        yes
    }

    fn until(&mut self, stops: &[u8]) -> Option<String> {
        let start = self.at;
        while !stops.contains(&self.peek()?) {
            self.at += 1;
        }
        Some(String::from_utf8_lossy(&self.s[start..self.at]).into_owned())
    }

    fn ty(&mut self) -> Option<String> {
        let c = self.peek()?;
        self.at += 1;
        Some(match c {
            b'L' => {
                let mut text = simple(&self.until(b"<.;")?);
                loop {
                    if self.peek() == Some(b'<') {
                        text.push_str(&self.args()?);
                    }
                    if !self.eat(b'.') {
                        break;
                    }
                    text.push('.');
                    text.push_str(&self.until(b"<.;")?);
                }
                self.eat(b';').then_some(())?;
                text
            }
            b'T' => {
                let name = self.until(b";")?;
                self.at += 1;
                name
            }
            b'[' => format!("{}[]", self.ty()?),
            _ => type_name(&(c as char).to_string(), false),
        })
    }

    fn args(&mut self) -> Option<String> {
        self.eat(b'<').then_some(())?;
        let mut args = Vec::new();
        while !self.eat(b'>') {
            args.push(match self.peek()? {
                b'*' => {
                    self.at += 1;
                    "?".to_owned()
                }
                b'+' => {
                    self.at += 1;
                    format!("? extends {}", self.ty()?)
                }
                b'-' => {
                    self.at += 1;
                    format!("? super {}", self.ty()?)
                }
                _ => self.ty()?,
            });
        }
        Some(format!("<{}>", args.join(", ")))
    }

    /// `<T:Ljava/lang/Object;U::Ljava/lang/Comparable<TU;>;>` → `<T, U extends Comparable<U>>`.
    fn type_params(&mut self) -> Option<String> {
        if !self.eat(b'<') {
            return Some(String::new());
        }
        let mut params = Vec::new();
        while !self.eat(b'>') {
            let name = self.until(b":")?;
            let mut bounds = Vec::new();
            while self.eat(b':') {
                // An interface-only bound leaves the class bound empty (`T::Lx;`).
                if matches!(self.peek()?, b'L' | b'T' | b'[') {
                    bounds.push(self.ty()?);
                }
            }
            bounds.retain(|b| b != "Object");
            params.push(if bounds.is_empty() { name } else { format!("{name} extends {}", bounds.join(" & ")) });
        }
        Some(format!("<{}>", params.join(", ")))
    }
}

/// A class's type parameters, superclass and interfaces.
fn class_generics(sig: &str) -> Option<(String, String, Vec<String>)> {
    let mut g = Generic { s: sig.as_bytes(), at: 0 };
    let params = g.type_params()?;
    let super_class = g.ty()?;
    let mut interfaces = Vec::new();
    while g.peek().is_some() {
        interfaces.push(g.ty()?);
    }
    Some((params, super_class, interfaces))
}

/// A method's type parameters, parameter types and return type.
fn method_generics(sig: &str) -> Option<(String, Vec<String>, String)> {
    let mut g = Generic { s: sig.as_bytes(), at: 0 };
    let params = g.type_params()?;
    g.eat(b'(').then_some(())?;
    let mut types = Vec::new();
    while !g.eat(b')') {
        types.push(g.ty()?);
    }
    Some((params, types, g.ty()?))
}

fn field_generic(sig: &str) -> Option<String> {
    Generic { s: sig.as_bytes(), at: 0 }.ty()
}

// --- Stubs -----------------------------------------------------------------

fn visible(access: u16) -> bool {
    access & (ACC_PUBLIC | ACC_PROTECTED) != 0 && access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0
}

/// Kotlin's compiler-made members: `$default` bridges, `access$…`,
/// `component1()`, `copy$default`.
fn generated(name: &str) -> bool {
    name.contains('$') || name == "<clinit>"
}

fn modifier(access: u16, kotlin: bool) -> &'static str {
    match (access & ACC_PROTECTED != 0, kotlin) {
        (true, _) => "protected ",
        (false, true) => "",
        (false, false) => "public ",
    }
}

const BODY: &str = "{ /* compiled code */ }";

fn params(types: &[&str], varargs: bool) -> String {
    let param = |(i, t): (usize, &&str)| match t.strip_prefix('[').filter(|_| varargs && i + 1 == types.len()) {
        Some(element) => format!("vararg p{i}: {}", type_name(element, true)),
        None => format!("p{i}: {}", type_name(t, true)),
    };
    types.iter().enumerate().map(param).collect::<Vec<_>>().join(", ")
}

/// `getColorScheme` → `colorScheme`, `isEmpty` → `isEmpty`.
fn property_of(method: &str) -> Option<String> {
    if method.starts_with("is") && method.len() > 2 && method.as_bytes()[2].is_ascii_uppercase() {
        return Some(method.to_owned());
    }
    let rest = method.strip_prefix("get").filter(|r| r.as_bytes().first().is_some_and(u8::is_ascii_uppercase))?;
    let mut chars = rest.chars();
    Some(chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default())
}

fn render_kotlin(class: &ClassInfo, all: &BTreeMap<String, ClassInfo>, indent: &str, out: &mut String) {
    let simple_name = class.name.rsplit(['/', '$']).next().unwrap_or(&class.name).to_owned();
    let own = format!("L{};", class.name);
    let facade = simple_name.ends_with("Kt") && class.access & ACC_INTERFACE == 0 && class.methods.iter().filter(|m| m.name != "<init>").all(|m| m.access & ACC_STATIC != 0);
    let is_object = class.fields.iter().any(|f| f.name == "INSTANCE" && f.descriptor == own && f.access & ACC_STATIC != 0);
    let inner = format!("{indent}    ");
    let (body_indent, statics_only) = if facade { (indent.to_owned(), true) } else { (inner.clone(), false) };
    if !facade {
        let keyword = if class.access & ACC_ANNOTATION != 0 {
            "annotation class"
        } else if class.access & ACC_INTERFACE != 0 {
            "interface"
        } else if class.access & ACC_ENUM != 0 {
            "enum class"
        } else if class.name.ends_with("$Companion") {
            "companion object"
        } else if is_object {
            "object"
        } else if class.access & ACC_ABSTRACT != 0 {
            "abstract class"
        } else if class.access & ACC_FINAL == 0 {
            "open class"
        } else {
            "class"
        };
        let mut supers: Vec<String> = Vec::new();
        if let Some(s) = class.super_name.as_deref().filter(|s| !matches!(*s, "java/lang/Object" | "java/lang/Enum" | "java/lang/Record")) {
            supers.push(format!("{}()", kotlin_object(s)));
        }
        supers.extend(class.interfaces.iter().filter(|i| *i != "java/lang/annotation/Annotation").map(|i| kotlin_object(i)));
        let name = if keyword == "companion object" { String::new() } else { format!(" {simple_name}") };
        let colon = if supers.is_empty() { String::new() } else { format!(" : {}", supers.join(", ")) };
        out.push_str(&format!("{indent}{keyword}{name}{colon} {{\n"));
    }
    // Enum constants first.
    if class.access & ACC_ENUM != 0 {
        let constants: Vec<String> = class.fields.iter().filter(|f| f.access & ACC_ENUM != 0).map(|f| format!("{}{}", f.deprecated, f.name)).collect();
        if !constants.is_empty() {
            out.push_str(&format!("{body_indent}{};\n", constants.join(", ")));
        }
    }
    // Properties: fields and getters.
    let mut properties: Vec<String> = Vec::new();
    let setters: Vec<&str> = class.methods.iter().filter(|m| m.name.starts_with("set")).map(|m| m.name.as_str()).collect();
    for m in class.methods.iter().filter(|m| visible(m.access) && !generated(&m.name) && (!statics_only || m.access & ACC_STATIC != 0)) {
        let Some((ps, ret)) = signature(&m.descriptor) else { continue };
        if m.name == "<init>" {
            if !facade && !is_object && class.access & (ACC_INTERFACE | ACC_ENUM) == 0 {
                out.push_str(&format!("{body_indent}{}constructor({}) {BODY}\n", modifier(m.access, true), params(&ps, m.access & ACC_VARARGS != 0)));
            }
            continue;
        }
        if let Some(prop) = property_of(&m.name).filter(|_| ps.is_empty() && ret != "V") {
            let mutable = setters.iter().any(|s| s[3..] == m.name[if m.name.starts_with("is") { 2 } else { 3 }..]);
            properties.push(prop.clone());
            out.push_str(&format!("{body_indent}{}{} {prop}: {}\n", modifier(m.access, true), if mutable { "var" } else { "val" }, type_name(ret, true)));
            continue;
        }
        if m.name.starts_with("set") && ps.len() == 1 && property_of(&format!("get{}", &m.name[3..])).is_some_and(|p| properties.contains(&p)) {
            continue;
        }
        let abstract_ = if m.access & ACC_ABSTRACT != 0 && class.access & ACC_INTERFACE == 0 { "abstract " } else { "" };
        let body = if m.access & ACC_ABSTRACT != 0 { String::new() } else { format!(" {BODY}") };
        let returns = if ret == "V" { String::new() } else { format!(": {}", type_name(ret, true)) };
        out.push_str(&format!("{body_indent}{}{abstract_}fun {}({}){returns}{body}\n", modifier(m.access, true), m.name, params(&ps, m.access & ACC_VARARGS != 0)));
    }
    for f in class.fields.iter().filter(|f| visible(f.access) && f.access & ACC_ENUM == 0 && f.name != "INSTANCE" && f.name != "Companion" && !generated(&f.name)) {
        if properties.contains(&f.name) {
            continue;
        }
        let kind = if f.access & ACC_FINAL != 0 { if f.access & ACC_STATIC != 0 { "const val" } else { "val" } } else { "var" };
        out.push_str(&format!("{body_indent}{}{kind} {}: {}\n", modifier(f.access, true), f.name, type_name(&f.descriptor, true)));
    }
    for nested in nested_of(class, all) {
        if !render_metadata(nested, all, &body_indent, out) {
            render_kotlin(nested, all, &body_indent, out);
        }
    }
    if !facade {
        out.push_str(&format!("{indent}}}\n"));
    }
}

/// Java parameters as `types` has them, named as the class file does, else
/// by their types: `int i, Collection<? extends E> collection`.
fn java_params(types: &[String], names: &[String], varargs: bool) -> String {
    let known = names.len() == types.len() && names.iter().all(|n| super::rename::check_name("java", n).is_ok());
    let mut used: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (i, ty) in types.iter().enumerate() {
        let base = if known { names[i].clone() } else { super::name_suggestions::compiled_parameter(ty) };
        let mut name = base.clone();
        let mut n = 0;
        while used.contains(&name) {
            n += 1;
            name = format!("{base}{n}");
        }
        out.push(match ty.strip_suffix("[]").filter(|_| varargs && i + 1 == types.len()) {
            Some(element) => format!("{element}... {name}"),
            None => format!("{ty} {name}"),
        });
        used.push(name);
    }
    out.join(", ")
}

fn render_java(class: &ClassInfo, all: &BTreeMap<String, ClassInfo>, indent: &str, out: &mut String) {
    let simple_name = class.name.rsplit(['/', '$']).next().unwrap_or(&class.name).to_owned();
    let keyword = if class.access & ACC_ANNOTATION != 0 {
        "@interface"
    } else if class.access & ACC_INTERFACE != 0 {
        "interface"
    } else if class.access & ACC_ENUM != 0 {
        "enum"
    } else {
        "class"
    };
    let mods = format!(
        "{}{}{}{}",
        class.deprecated,
        // A private nested class's file says no more than a package's own.
        if class.access & ACC_PUBLIC != 0 { "public " } else { "" },
        if class.access & ACC_ABSTRACT != 0 && class.access & ACC_INTERFACE == 0 { "abstract " } else { "" },
        if class.access & ACC_FINAL != 0 && class.access & ACC_ENUM == 0 { "final " } else { "" }
    );
    let generics = class.signature.as_deref().and_then(class_generics);
    let plain_super = class.super_name.as_deref().filter(|s| !matches!(*s, "java/lang/Object" | "java/lang/Enum" | "java/lang/Record"));
    let extends = match (&generics, plain_super) {
        (Some((_, s, _)), Some(_)) => format!(" extends {s}"),
        (None, Some(s)) => format!(" extends {}", simple(s)),
        _ => String::new(),
    };
    let ifaces: Vec<String> = match &generics {
        Some((_, _, ifaces)) => ifaces.iter().filter(|i| *i != "Annotation").cloned().collect(),
        None => class.interfaces.iter().filter(|i| *i != "java/lang/annotation/Annotation").map(|i| simple(i)).collect(),
    };
    let implements = if ifaces.is_empty() { String::new() } else { format!(" {} {}", if class.access & ACC_INTERFACE != 0 { "extends" } else { "implements" }, ifaces.join(", ")) };
    let type_params = generics.as_ref().map(|g| g.0.as_str()).unwrap_or_default();
    out.push_str(&format!("{indent}{mods}{keyword} {simple_name}{type_params}{extends}{implements} {{\n"));
    let inner = format!("{indent}    ");
    if class.access & ACC_ENUM != 0 {
        let constants: Vec<String> = class.fields.iter().filter(|f| f.access & ACC_ENUM != 0).map(|f| format!("{}{}", f.deprecated, f.name)).collect();
        out.push_str(&format!("{inner}{};\n", constants.join(", ")));
    }
    for f in class.fields.iter().filter(|f| visible(f.access) && f.access & ACC_ENUM == 0) {
        let stat = if f.access & ACC_STATIC != 0 { "static " } else { "" };
        let fin = if f.access & ACC_FINAL != 0 { "final " } else { "" };
        let ty = f.signature.as_deref().and_then(field_generic).unwrap_or_else(|| type_name(&f.descriptor, false));
        out.push_str(&format!("{inner}{}{}{stat}{fin}{ty} {};\n", f.deprecated, modifier(f.access, false), f.name));
    }
    for m in class.methods.iter().filter(|m| visible(m.access) && m.name != "<clinit>" && !m.name.contains("lambda$")) {
        let Some((descriptor_params, ret)) = signature(&m.descriptor) else { continue };
        let varargs = m.access & ACC_VARARGS != 0;
        // The generic signature when it lists the same parameters (an inner
        // class's or enum's constructor has hidden ones).
        let generic = m.signature.as_deref().and_then(method_generics).filter(|(_, ps, _)| ps.len() == descriptor_params.len());
        let (type_params, types, ret) = match generic {
            Some((type_params, types, ret)) => (if type_params.is_empty() { type_params } else { format!("{type_params} ") }, types, ret),
            None => (String::new(), descriptor_params.iter().map(|t| type_name(t, false)).collect(), type_name(ret, false)),
        };
        let ps = java_params(&types, &m.parameters, varargs);
        let throws: Vec<String> = m.throws.iter().map(|t| simple(t)).collect();
        let throws = if throws.is_empty() { String::new() } else { format!(" throws {}", throws.join(", ")) };
        let old = &m.deprecated;
        if m.name == "<init>" {
            out.push_str(&format!("{inner}{old}{}{type_params}{simple_name}({ps}){throws} {BODY}\n", modifier(m.access, false)));
            continue;
        }
        let stat = if m.access & ACC_STATIC != 0 {
            "static "
        } else if class.access & ACC_INTERFACE != 0 && m.access & ACC_ABSTRACT == 0 {
            "default "
        } else {
            ""
        };
        let body = if m.access & ACC_ABSTRACT != 0 { ";".to_owned() } else { format!(" {BODY}") };
        out.push_str(&format!("{inner}{old}{}{stat}{type_params}{ret} {}({ps}){throws}{body}\n", modifier(m.access, false), m.name));
    }
    for nested in nested_of(class, all) {
        render_java(nested, all, &inner, out);
    }
    out.push_str(&format!("{indent}}}\n"));
}

/// A Kotlin class or file from its `kotlin.Metadata`, as declared: real
/// parameter names, nullable and generic types, `@InlineOnly` functions.
/// False (nothing written) when it has none or it can't be read.
fn render_metadata(class: &ClassInfo, all: &BTreeMap<String, ClassInfo>, indent: &str, out: &mut String) -> bool {
    let Some(meta) = &class.metadata else { return false };
    let package = class.name.rsplit_once('/').map_or("", |(p, _)| p);
    // A function's or property's annotations are on its method; an
    // interface's property has them in `DefaultImpls`.
    let annotated = |class: &ClassInfo, name: &str, desc: &str| {
        let of = |c: &ClassInfo| c.methods.iter().find(|m| m.name == name && m.descriptor == desc).map(|m| m.annotations.clone());
        let defaults = || (class.access & ACC_INTERFACE != 0 && name.ends_with("$annotations")).then(|| all.get(&format!("{}$DefaultImpls", class.name))).flatten();
        of(class).or_else(|| of(defaults()?)).unwrap_or_default()
    };
    let lines = |class: &ClassInfo, meta: &Metadata, indent: &str, out: &mut String| -> bool {
        let bytes = kotlin_metadata::bytes(meta);
        let Some(decoded) = kotlin_metadata::decode(meta, &bytes) else { return false };
        for line in decoded.members(&|name, desc| annotated(class, name, desc)) {
            out.push_str(&format!("{indent}{line}\n"));
        }
        true
    };
    match meta.kind {
        // A multi-file facade (`CollectionsKt`): its parts' declarations.
        4 => {
            let mut any = false;
            for part in kotlin_metadata::parts(meta, package) {
                if let Some((part, meta)) = all.get(&part).and_then(|c| Some((c, c.metadata.as_ref()?))) {
                    any |= lines(part, meta, indent, out);
                }
            }
            any
        }
        2 | 5 => lines(class, meta, indent, out),
        1 => {
            let bytes = kotlin_metadata::bytes(meta);
            let Some(decoded) = kotlin_metadata::decode(meta, &bytes) else { return false };
            let simple_name = class.name.rsplit(['/', '$']).next().unwrap_or(&class.name);
            for a in &class.annotations {
                out.push_str(&format!("{indent}{a}\n"));
            }
            out.push_str(&format!("{indent}{} {{\n", decoded.header(simple_name, class.super_name.as_deref())));
            let inner = format!("{indent}    ");
            for line in decoded.members(&|name, desc| annotated(class, name, desc)) {
                out.push_str(&format!("{inner}{line}\n"));
            }
            // Compiler-made nested classes (`DefaultImpls`, `WhenMappings`) aren't shown.
            for nested in nested_of(class, all).into_iter().filter(|n| n.metadata.as_ref().is_none_or(|m| m.kind == 1)) {
                if !render_metadata(nested, all, &inner, out) {
                    render_kotlin(nested, all, &inner, out);
                }
            }
            out.push_str(&format!("{indent}}}\n"));
            true
        }
        _ => false,
    }
}

/// A `.kotlin_builtins` as a stub: `List`, `Int`, `String` and the others
/// that have no class file, and the package's functions (`arrayOf`). `path`
/// is its own in the library, `kotlin/collections/collections.kotlin_builtins`;
/// `known` tells the classes that do have a class file, which are left out.
pub fn builtins_stub(path: &str, data: &[u8], known: &dyn Fn(&str) -> bool) -> Option<(String, String)> {
    fn render(name: &str, all: &[(String, kotlin_metadata::Decoded)], indent: &str, out: &mut String) {
        let Some((_, decoded)) = all.iter().find(|(n, _)| n == name) else { return };
        for a in decoded.class_annotations() {
            out.push_str(&format!("{indent}{a}\n"));
        }
        out.push_str(&format!("{indent}{} {{\n", decoded.header(name.rsplit(['/', '.']).next().unwrap_or(name), None)));
        let inner = format!("{indent}    ");
        for line in decoded.members(&|_, _| Vec::new()) {
            out.push_str(&format!("{inner}{line}\n"));
        }
        let prefix = format!("{name}.");
        for (nested, _) in all.iter().filter(|(n, _)| n.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('.'))) {
            render(nested, all, &inner, out);
        }
        out.push_str(&format!("{indent}}}\n"));
    }
    let (package, classes) = kotlin_metadata::builtins(data)?;
    let folder = path.rsplit_once('/').map_or("", |(p, _)| p);
    let mut text = format!("// Decompiled .kotlin_builtins file: no sources were found for this library.\npackage {}\n\n", folder.replace('/', "."));
    for line in package.iter().flat_map(|p| p.members(&|_, _| Vec::new())) {
        text.push_str(&format!("{line}\n"));
    }
    // Another package's class (`kotlin.Cloneable` in `kotlin.collections`)
    // is in that package's file too.
    for (name, _) in classes.iter().filter(|(n, _)| n.rsplit_once('/').is_some_and(|(p, c)| p == folder && !c.contains('.')) && !known(n)) {
        render(name, &classes, "", &mut text);
    }
    Some((format!("{path}.kt"), text))
}

/// A class's named nested classes (`Outer$Inner`, not `Outer$1`).
fn nested_of<'a>(class: &ClassInfo, all: &'a BTreeMap<String, ClassInfo>) -> Vec<&'a ClassInfo> {
    let prefix = format!("{}$", class.name);
    all.range(prefix.clone()..)
        .take_while(|(k, _)| k.starts_with(&prefix))
        .filter(|(k, c)| {
            let rest = &k[prefix.len()..];
            !rest.contains('$') && !rest.starts_with(|ch: char| ch.is_ascii_digit()) && visible(c.access | if c.access & ACC_PRIVATE == 0 { ACC_PUBLIC } else { 0 })
        })
        .map(|(_, c)| c)
        .collect()
}

/// A top-level class's stub: its path in the library (`kotlin/io/ConsoleKt.kt`)
/// and text; `all` holds its nested classes. None for a nested, anonymous
/// or non-public class.
pub fn stub(class: &ClassInfo, all: &BTreeMap<String, ClassInfo>) -> Option<(String, String)> {
    // A multi-file class's part is shown in its facade.
    if class.metadata.as_ref().is_some_and(|m| m.kind == 5) {
        return None;
    }
    if class.name.contains('$') || class.access & ACC_PUBLIC == 0 || class.access & ACC_SYNTHETIC != 0 || class.name.ends_with("package-info") || class.name == "module-info" {
        return None;
    }
    let own = class.metadata.as_ref().and_then(|m| m.package.clone());
    let package = own.clone().unwrap_or_else(|| class.name.rsplit_once('/').map(|(p, _)| p.replace('/', ".")).unwrap_or_default());
    let mut text = String::from("// Decompiled .class file: no sources were found for this library.\n");
    if !package.is_empty() {
        text.push_str(&format!("package {package}{}\n\n", if class.kotlin { "" } else { ";" }));
    }
    let ext = if class.kotlin {
        if !render_metadata(class, all, "", &mut text) {
            render_kotlin(class, all, "", &mut text);
        }
        "kt"
    } else {
        render_java(class, all, "", &mut text);
        "java"
    };
    // In its Kotlin package's folder, unless a class there has its name.
    let moved = own.map(|p| format!("{}/{}", p.replace('.', "/"), class.name.rsplit('/').next().unwrap_or(&class.name))).filter(|name| !all.contains_key(name));
    Some((format!("{}.{ext}", moved.as_ref().unwrap_or(&class.name)), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str) -> ClassInfo {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain/testdata/class_file").join(name);
        parse(&std::fs::read(path).unwrap()).unwrap()
    }

    fn one(class: ClassInfo, nested: Vec<ClassInfo>) -> (String, String) {
        let mut all: BTreeMap<String, ClassInfo> = nested.into_iter().map(|c| (c.name.clone(), c)).collect();
        all.insert(class.name.clone(), class.clone());
        stub(&class, &all).unwrap()
    }

    #[test]
    fn kotlin_facades_become_top_level_functions() {
        let (path, text) = one(load("ConsoleKt.class"), vec![]);
        assert_eq!(path, "kotlin/io/ConsoleKt.kt");
        assert!(text.contains("package kotlin.io\n"), "{text}");
        // From the metadata: `println` (`@InlineOnly`, private in the class file), names, nullability.
        assert!(text.contains("\n@InlineOnly inline fun println(message: Any?) { /* compiled code */ }"), "{text}");
        assert!(text.contains("\n@SinceKotlin(version = \"1.6\") fun readln(): String { /* compiled code */ }"), "{text}");
        assert!(text.contains("fun readLine(): String? { /* compiled code */ }"), "{text}");
        assert!(!text.contains("class ConsoleKt"), "{text}");
    }

    #[test]
    fn kotlin_classes_objects_and_properties() {
        let (_, pair) = one(load("Pair.class"), vec![]);
        assert!(pair.contains("data class Pair<out A, out B> : Serializable {"), "{pair}");
        assert!(pair.contains("    val first: A\n"), "{pair}");
        assert!(pair.contains("    constructor(first: A, second: B) { /* compiled code */ }"), "{pair}");
        assert!(pair.contains("    fun copy(first: A = COMPILED_CODE, second: B = COMPILED_CODE): Pair<A, B> { /* compiled code */ }"), "{pair}");
        let (_, unit) = one(load("Unit.class"), vec![]);
        assert!(unit.contains("object Unit {"), "{unit}");
        let regex = ClassInfo { name: "kotlin/text/Regex".into(), access: ACC_PUBLIC | ACC_FINAL, super_name: Some("java/lang/Object".into()), interfaces: vec![], fields: vec![], methods: vec![], kotlin: true, metadata: None, annotations: vec![], signature: None, deprecated: String::new() };
        let (_, text) = one(regex, vec![load("Regex$Companion.class")]);
        assert!(text.contains("class Regex {\n    companion object {\n") && text.contains("        fun escape(literal: String): String { /* compiled code */ }"), "{text}");
    }

    #[test]
    fn kotlin_multi_file_facades_and_function_types() {
        let parts = vec![load("BuildersKt__BuildersKt.class"), load("BuildersKt__Builders_commonKt.class")];
        assert!(parts.iter().all(|p| stub(p, &BTreeMap::new()).is_none()));
        let (path, text) = one(load("BuildersKt.class"), parts);
        assert_eq!(path, "kotlinx/coroutines/BuildersKt.kt");
        assert!(text.contains("\nfun CoroutineScope.launch(context: CoroutineContext = COMPILED_CODE, start: CoroutineStart = COMPILED_CODE, block: suspend CoroutineScope.() -> Unit): Job { /* compiled code */ }"), "{text}");
        assert!(text.contains("\nsuspend fun <T> withContext(context: CoroutineContext, block: suspend CoroutineScope.() -> T): T { /* compiled code */ }"), "{text}");
        assert!(text.contains("fun <T> runBlocking("), "{text}");
    }

    #[test]
    fn kotlin_constraints_annotations_and_type_aliases() {
        let facade = |name: &str, part: &str| {
            let mut class = load("Unit.class");
            class.name = name.to_owned();
            class.annotations = vec![];
            class.metadata = Some(Metadata { kind: 4, d1: vec![format!("{name}__{part}")], d2: vec![], package: None });
            one(class, vec![load(&format!("{}__{part}.class", name.rsplit('/').next().unwrap()))]).1
        };
        let ranges = facade("kotlin/ranges/RangesKt", "RangesKt");
        assert!(ranges.contains("inline operator fun <T : Any, R> R.contains(element: T?): Boolean where R : ClosedRange<T>, R : Iterable<T> { /* compiled code */ }"), "{ranges}");
        assert!(ranges.contains("fun <T : Comparable<T>> T.rangeTo(that: T): ClosedRange<T>"), "{ranges}");
        // On the method the metadata's function compiles to.
        let chars = facade("kotlin/text/CharsKt", "CharJVMKt");
        let line = |what: &str| chars.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("{chars}")).to_owned();
        assert_eq!(
            line("Char.toLowerCase()"),
            "@Deprecated(message = \"Use lowercaseChar() instead.\", replaceWith = ReplaceWith(expression = \"lowercaseChar()\", imports = [])) @DeprecatedSinceKotlin(warningSince = \"1.5\") @InlineOnly inline fun Char.toLowerCase(): Char { /* compiled code */ }"
        );
        assert!(!line("Char.isDigit()").contains("Deprecated"), "{chars}");
        // `@JvmPackageName`: the package it is imported from, not its class's.
        let mut aliases = load("TypeAliasesKt.class");
        aliases.name = "kotlin/collections/jdk8/TypeAliasesKt".into();
        aliases.metadata.as_mut().unwrap().package = Some("kotlin.collections".into());
        let (path, text) = one(aliases, vec![]);
        assert!(path == "kotlin/collections/TypeAliasesKt.kt" && text.contains("\npackage kotlin.collections\n"), "{path}\n{text}");
        let (_, aliases) = one(load("TypeAliasesKt.class"), vec![]);
        assert!(aliases.contains(" typealias HashMap<K, V> = java.util.HashMap<K, V>\n"), "{aliases}");
    }

    #[test]
    fn annotation_values_are_written_as_source() {
        let a = Annotation {
            class: "a/Outer$Mark".into(),
            args: vec![
                ("text".into(), Value::Text("a \"$b\"\n it's".into())),
                ("on".into(), Value::Bool(true)),
                ("sign".into(), Value::Char('x')),
                ("types".into(), Value::Array(vec![Value::Class("b/C$D".into()), Value::Enum("b/E".into(), "ONE".into())])),
            ],
        };
        assert_eq!(a.to_string(), r#"@Outer.Mark(text = "a \"\$b\"\n it's", on = true, sign = 'x', types = [C.D::class, E.ONE])"#);
    }

    #[test]
    fn built_in_types_from_their_own_file() {
        let data = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain/testdata/class_file/collections.kotlin_builtins")).unwrap();
        let (path, text) = builtins_stub("kotlin/collections/collections.kotlin_builtins", &data, &|name| name == "kotlin/collections/IntIterator").unwrap();
        assert_eq!(path, "kotlin/collections/collections.kotlin_builtins.kt");
        assert!(text.contains("\npackage kotlin.collections\n"), "{text}");
        assert!(text.contains("interface List<out E> : Collection<E> {\n    val size: Int\n") && text.contains("    operator fun get(index: Int): E\n"), "{text}");
        assert!(text.contains("interface MutableMap<K, V> : Map<K, V> {") && text.contains("    interface MutableEntry<K, V> : Map.Entry<K, V> {\n"), "{text}");
        // It has a class file; and this one is `kotlin.Cloneable`.
        assert!(!text.contains("class IntIterator") && text.contains("class CharIterator") && !text.contains("Cloneable"), "{text}");
        // Cut short anywhere, it is read as far as it goes or not at all.
        for end in 0..data.len() {
            let _ = builtins_stub("kotlin/collections/collections.kotlin_builtins", &data[..end], &|_| false);
        }
    }

    #[test]
    fn java_classes() {
        let (path, text) = one(load("Calc.class"), vec![]);
        assert_eq!(path, "com/example/calc/Calc.java");
        assert!(text.contains("package com.example.calc;"), "{text}");
        assert!(text.contains("public class Calc {"), "{text}");
        assert!(text.contains("    public static int add(int a, int b) { /* compiled code */ }"), "{text}");
    }

    #[test]
    fn java_generic_signatures() {
        assert_eq!(
            class_generics("<E:Ljava/lang/Object;>Lcom/google/common/collect/ImmutableCollection<TE;>;Ljava/util/List<TE;>;Ljava/util/RandomAccess;"),
            Some(("<E>".into(), "ImmutableCollection<E>".into(), vec!["List<E>".into(), "RandomAccess".into()]))
        );
        assert_eq!(
            method_generics("<T::Ljava/lang/Comparable<-TT;>;K:Ljava/lang/Number;>(Ljava/util/Map$Entry<TK;*>;[TT;Ljava/util/List<+[I>;)Ljava/util/Optional<TT;>;"),
            Some(("<T extends Comparable<? super T>, K extends Number>".into(), vec!["Map.Entry<K, ?>".into(), "T[]".into(), "List<? extends int[]>".into()], "Optional<T>".into()))
        );
        assert_eq!(field_generic("Lcom/a/Outer<TT;>.Inner<Ljava/lang/String;>;"), Some("Outer<T>.Inner<String>".into()));
        let class = ClassInfo {
            name: "p/Box".into(),
            access: ACC_PUBLIC,
            super_name: Some("java/lang/Object".into()),
            interfaces: vec![],
            fields: vec![Member { name: "items".into(), descriptor: "Ljava/util/List;".into(), access: ACC_PUBLIC, signature: Some("Ljava/util/List<TT;>;".into()), annotations: vec![], parameters: vec![], throws: vec![], deprecated: String::new() }],
            methods: vec![Member { name: "of".into(), descriptor: "([Ljava/lang/Object;)Lp/Box;".into(), access: ACC_PUBLIC | ACC_STATIC | ACC_VARARGS, signature: Some("<T:Ljava/lang/Object;>([TT;)Lp/Box<TT;>;".into()), annotations: vec![], parameters: vec![], throws: vec![], deprecated: String::new() }],
            kotlin: false,
            metadata: None,
            annotations: vec![],
            signature: Some("<T:Ljava/lang/Object;>Ljava/lang/Object;".into()),
            deprecated: String::new(),
        };
        let (_, text) = one(class, vec![]);
        assert!(text.contains("public class Box<T> {") && text.contains("    public List<T> items;") && text.contains("    public static <T> Box<T> of(T... ts) { /* compiled code */ }"), "{text}");
    }

    #[test]
    fn descriptors() {
        assert_eq!(signature("(I[Ljava/lang/String;[[J)V"), Some((vec!["I", "[Ljava/lang/String;", "[[J"], "V")));
        assert_eq!(type_name("[I", true), "IntArray");
        assert_eq!(type_name("[[J", false), "long[][]");
        assert_eq!(type_name("Lkotlin/jvm/functions/Function1;", true), "Function1<*>");
    }
}

