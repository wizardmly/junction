//! What a Kotlin declaration is for Java code (IntelliJ's light classes):
//! a property's accessors, a companion object's `@JvmStatic` functions and
//! `const` fields, a file's top level as the static members of `NameKt`.

use super::extensions::says;
use super::presentation::CompletionText;
use super::symbols::{Symbol, SymbolKind};
use crate::domain::kotlin_in_java as java;

/// What Java names to reach a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Class,
    /// `object Repo`: by `Repo.INSTANCE`.
    Object,
    /// `Topic.Companion`.
    Companion,
    /// `TopicKt`: a file's top level.
    File,
}

/// A member as Java has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightMember {
    pub name: String,
    pub method: bool,
    /// The parameters and the type written as Java's.
    pub text: CompletionText,
}

/// What Java finds of `symbol`, which `text` tells about, in its `holder`:
/// nothing of a companion object's own in the class around it.
pub fn of(symbol: &Symbol, text: &CompletionText, holder: Holder) -> Vec<LightMember> {
    let jvm = &text.jvm;
    let property = symbol.kind == SymbolKind::Property;
    if text.is_type || text.private || text.hidden || jvm.hidden || !property && !matches!(symbol.kind, SymbolKind::Method | SymbolKind::Function) {
        return Vec::new();
    }
    let companions = text.class_level;
    let field = jvm.field || jvm.lateinit;
    // Whether what isn't a field is reached without an instance.
    let class_level = match holder {
        Holder::File => true,
        Holder::Object => jvm.is_static,
        Holder::Class => companions,
        Holder::Companion => false,
    };
    let own = CompletionText { class_level, protected: text.protected, internal: text.internal, deprecated: text.deprecated, type_params: text.type_params.clone(), class_params: text.class_params.clone(), ..CompletionText::default() };
    let mut out = Vec::new();
    if property && field && holder != Holder::Companion && !jvm.private_set {
        let ty = text.ty.as_deref().map(java::returned);
        out.push(LightMember { name: symbol.name.clone(), method: false, text: CompletionText { ty, class_level: class_level || companions || holder == Holder::Object, protected: text.protected || jvm.protected_set, ..own.clone() } });
    }
    // An internal one's name has its module's in it.
    let mangled = text.internal && holder != Holder::File;
    let elsewhere = holder == Holder::Class && companions && !jvm.is_static;
    if elsewhere || property && jvm.field {
        return out;
    }
    let open: Vec<String> = text.type_params.iter().chain(&text.class_params).cloned().collect();
    let receiver = text.receiver.as_deref().map(|ty| format!("{} $this${}", java::parameter(ty, &open), symbol.name));
    let mut method = |name: String, params: Vec<String>, ty: Option<String>, protected: bool| {
        let params: Vec<String> = receiver.iter().cloned().chain(params).collect();
        out.push(LightMember { name, method: true, text: CompletionText { params: Some(format!("({})", params.join(", "))), ty, protected, ..own.clone() } });
    };
    if property {
        if !mangled || jvm.getter.is_some() {
            method(jvm.getter.clone().unwrap_or_else(|| java::getter(&symbol.name)), Vec::new(), text.ty.as_deref().map(java::returned), text.protected);
        }
        if says(symbol, "var") && !jvm.private_set && (!mangled || jvm.setter.is_some()) {
            let ty = text.ty.as_deref().map(|ty| java::parameter(ty, &open)).unwrap_or_default();
            method(jvm.setter.clone().unwrap_or_else(|| java::setter(&symbol.name)), vec![format!("{ty} value").trim_start().to_owned()], Some("void".to_owned()), text.protected || jvm.protected_set);
        }
        return out;
    }
    if mangled && jvm.name.is_none() {
        return out;
    }
    let name = jvm.name.as_ref().unwrap_or(&symbol.name);
    let mut params = java::parameters(text.params.as_deref().unwrap_or_default(), &open);
    let mut returns = text.ty.as_deref().map(java::returned);
    if says(symbol, "suspend") {
        let result = text.ty.as_deref().map_or("?".to_owned(), |ty| format!("? super {}", java::parameter(&format!("{ty}?"), &[])));
        params.push((format!("Continuation<{result}> $completion"), false));
        returns = Some("Object".to_owned());
    }
    loop {
        method(name.clone(), params.iter().map(|(p, _)| p.clone()).collect(), returns.clone(), text.protected);
        let Some(last) = params.iter().rposition(|(_, default)| *default).filter(|_| jvm.overloads) else { return out };
        params.remove(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::lang::Lang;
    use crate::index::{presentation, symbols};

    /// `name params: type`, `static` where it is.
    fn shown(text: &str, holder: Holder) -> Vec<String> {
        let texts = presentation::completion_texts(Lang::Kotlin, text, None);
        let of = symbols::extract(Lang::Kotlin, text).into_iter().filter(|s| !s.kind.is_type()).flat_map(|s| of(&s, &texts[&(s.line, s.name.clone())], holder));
        of.map(|m| format!("{}{}{}: {}", if m.text.class_level { "static " } else { "" }, m.name, m.text.params.unwrap_or_default(), m.text.ty.unwrap_or_default())).collect()
    }

    #[test]
    fn a_classs_members() {
        let text = "class Topic<T>(\n    val title: String,\n    var isRead: Boolean?,\n    private val id: Int,\n    @JvmField val raw: Int,\n) {\n    lateinit var late: List<T>\n    var count = 1\n        private set\n    @get:JvmName(\"size\") val length: Int = 1\n    internal var hidden = 1\n    @JvmOverloads\n    fun load(topics: List<T>, n: Int = 1, f: (Topic<T>) -> Unit = {}): Topic<T>? = null\n    suspend fun wait(): Int = 1\n    fun String.shown() {}\n    internal fun own() {}\n    @JvmName(\"other\") fun named() {}\n    companion object {\n        const val MAX = 10\n        val own: Int = 1\n        @JvmStatic fun make(): Topic<Int> = x\n        fun not() {}\n    }\n}\n";
        assert_eq!(
            shown(text, Holder::Class),
            [
                "getTitle(): String",
                "isRead(): Boolean",
                "setRead(Boolean value): void",
                "raw: int",
                "late: List<T>",
                "getLate(): List<T>",
                "setLate(List<? extends T> value): void",
                "getCount(): int",
                "size(): int",
                "load(List<? extends T> topics, int n, Function1<? super Topic<T>, Unit> f): Topic<T>",
                "load(List<? extends T> topics, int n): Topic<T>",
                "load(List<? extends T> topics): Topic<T>",
                "wait(Continuation<? super Integer> $completion): Object",
                "shown(String $this$shown): void",
                "other(): void",
                "static MAX: int",
                "static make(): Topic<Integer>",
            ]
        );
    }

    #[test]
    fn an_objects_and_a_files() {
        let text = "const val MAX = 1\nval title: String get() = \"\"\nfun <T> List<T>.second(): T = this[1]\ninternal fun shown() {}\ninline fun <reified T> make(): T = x\n@JvmStatic fun one() {}\n";
        assert_eq!(shown(text, Holder::File), ["static MAX: int", "static getTitle(): String", "static second(List<? extends T> $this$second): T", "static shown(): void", "static one(): void"]);
        assert_eq!(shown(text, Holder::Object), ["static MAX: int", "getTitle(): String", "second(List<? extends T> $this$second): T", "static one(): void"]);
        assert_eq!(shown(text, Holder::Companion), ["getTitle(): String", "second(List<? extends T> $this$second): T", "one(): void"]);
    }
}
