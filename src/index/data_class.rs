//! What the compiler adds to a Kotlin data class: `copy(…)`, which no file
//! declares.

use super::kotlin_signature::class_type_params;
use super::lang::Lang;
use super::nav;
use super::nested_types;
use super::overloads;
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};

/// The data class whose `copy` a value of the class `ty` has.
pub struct DataClass<'a> {
    pub path: &'a str,
    pub symbol: &'a Symbol,
    pub type_params: Vec<String>,
    /// Name and type of each of the constructor's parameters.
    pub params: Vec<(String, String)>,
}

/// `ty` as a data class. None when its file has a `copy` of its own (one
/// read from class files does).
pub fn of<'a>(index: &'a ProjectIndex, ty: &str) -> Option<DataClass<'a>> {
    let simple = ty.rsplit('.').next().unwrap_or(ty);
    index.symbols_named(simple).filter(|(_, entry, s)| entry.lang == Lang::Kotlin && s.kind == SymbolKind::Class && nav::names_type(s, ty)).find_map(|(path, entry, symbol)| {
        if entry.symbols.iter().any(|m| m.name == "copy" && nav::owned_by(m.container.as_deref(), simple)) {
            return None;
        }
        let text = index.read_text(path)?;
        if !overloads::modified(&text, symbol, "data") {
            return None;
        }
        let own = nested_types::path_of(symbol);
        let params = overloads::parameters(entry.lang, &text, symbol)?.into_iter().map(|p| (p.name, nested_types::declared_type(index, path, Some(&own), &p.ty))).collect();
        let type_params = class_type_params(&text, crate::domain::rename::offset_of(&text, symbol.line, symbol.col)?);
        Some(DataClass { path, symbol, type_params, params })
    })
}
