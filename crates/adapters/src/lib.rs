//! Реализации [`pocket_quant_core::ResearchBackend`]: сейчас только [`stub::StubBackend`].
//!
//! Сюда же можно добавить `OllamaBackend`, `DuckDbSql` и т.д., не трогая ядро.

mod stub;

pub use stub::StubBackend;
