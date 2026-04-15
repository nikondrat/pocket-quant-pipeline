//! Data shapes exchanged between the orchestrator and a backend implementation.

use serde::{Deserialize, Serialize};

/// One LLM↔SQL iterative step (for reports and debugging).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlIterativeStep {
    pub phase: String,
    pub prompt: String,
    pub response: String,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionMeta {
    pub success: bool,
    pub execution_time_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionData {
    pub columns: Vec<String>,
    pub data: Vec<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlExecuteOk {
    pub steps: Option<Vec<SqlIterativeStep>>,
    pub sql: String,
    pub execution: Option<ExecutionMeta>,
    pub execution_data: Option<ExecutionData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqlExecuteErr {
    pub source: String,
    pub steps: Option<Vec<SqlIterativeStep>>,
    pub sql: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeasRequest {
    pub previous_summary: Option<String>,
    pub previous_risks: Option<Vec<String>>,
    pub data_context: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeasResponse {
    pub ideas: Vec<String>,
    pub next_queries: Vec<String>,
    pub next_query: Option<String>,
    pub risks: Option<Vec<String>>,
    pub report_prompt: Option<String>,
    pub report_response: Option<String>,
    pub report_prompt_tokens: Option<u64>,
    pub report_eval_tokens: Option<u64>,
    pub report_duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryRequest {
    pub columns: Vec<String>,
    pub data: Vec<Vec<serde_json::Value>>,
    pub row_count: usize,
    pub execution_time_ms: u64,
    pub user_query: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryResponse {
    pub summary: String,
    pub report_prompt: Option<String>,
    pub report_response: Option<String>,
    pub report_prompt_tokens: Option<u64>,
    pub report_eval_tokens: Option<u64>,
    pub report_duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantResponse {
    pub next_query: Option<String>,
    pub next_queries: Vec<String>,
    pub signal: Option<String>,
    pub hypothesis: Option<String>,
    pub risks: Option<Vec<String>>,
    pub exploration_request: Option<String>,
    pub report_prompt: Option<String>,
    pub report_response: Option<String>,
    pub report_prompt_tokens: Option<u64>,
    pub report_eval_tokens: Option<u64>,
    pub report_duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryTurnResult {
    pub query_text: String,
    pub is_done: bool,
    pub raw_response: String,
    pub full_prompt: String,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryStepResult {
    pub result_text: String,
    pub error: Option<String>,
    pub sql: String,
    pub raw_llm_response: String,
    pub sql_builder_prompt: String,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuaRequest {
    pub idea: String,
    pub ticker: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuaResponse {
    pub results: Vec<serde_json::Value>,
    pub report_prompt: Option<String>,
    pub report_response: Option<String>,
    pub report_prompt_tokens: Option<u64>,
    pub report_eval_tokens: Option<u64>,
    pub report_duration_ms: Option<u64>,
}
