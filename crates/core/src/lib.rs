//! Ядро оркестрации pocket-quant: схема цикла и подключаемый бэкенд.
//!
//! Идея: **discovery → ideas → (exploration → SQL → summary → quant → lua?)*** с подключаемым бэкендом (`ResearchBackend`).

pub mod engine;
pub mod ports;
pub mod report;
pub mod types;

pub use engine::{init_report, run_pipeline, PipelineConfig};
pub use ports::ResearchBackend;
