//! Детерминированный бэкенд для демонстрации и тестов без Ollama/DuckDB.

use async_trait::async_trait;
use pocket_quant_core::ports::ResearchBackend;
use pocket_quant_core::types::*;

/// Поведение: быстрый выход из discovery/exploration, один цикл SQL → summary → quant без `next_query`.
pub struct StubBackend {
    /// Если true — первая итерация discovery сразу `is_done` (по умолчанию).
    pub skip_discovery: bool,
}

impl Default for StubBackend {
    fn default() -> Self {
        Self {
            skip_discovery: true,
        }
    }
}

#[async_trait]
impl ResearchBackend for StubBackend {
    async fn load_schema_short(&self) -> anyhow::Result<String> {
        Ok("-- demo schema\nCREATE TABLE metrics (ticker TEXT, ts TIMESTAMPTZ, spread_bps DOUBLE);".to_string())
    }

    async fn discovery_agent_turn(
        &self,
        _schema_text: &str,
        _data_context: &str,
        _previous_qa: &[(String, String)],
        _model: Option<String>,
    ) -> anyhow::Result<DiscoveryTurnResult> {
        Ok(DiscoveryTurnResult {
            query_text: String::new(),
            is_done: self.skip_discovery,
            raw_response: "(stub) done".to_string(),
            full_prompt: "(stub discovery prompt)".to_string(),
            prompt_tokens: Some(0),
            eval_tokens: Some(0),
            duration_ms: Some(0),
        })
    }

    async fn discovery_step(
        &self,
        query_text: &str,
        _data_context: &str,
        _model: Option<String>,
    ) -> anyhow::Result<DiscoveryStepResult> {
        Ok(DiscoveryStepResult {
            result_text: format!("(stub result for `{query_text}`)"),
            error: None,
            sql: "SELECT 1 AS stub;".to_string(),
            raw_llm_response: "SELECT 1".to_string(),
            sql_builder_prompt: query_text.to_string(),
            prompt_tokens: Some(0),
            eval_tokens: Some(0),
            duration_ms: Some(0),
        })
    }

    async fn generate_ideas(&self, req: IdeasRequest) -> anyhow::Result<IdeasResponse> {
        let ctx = req.data_context.unwrap_or_default();
        Ok(IdeasResponse {
            ideas: vec!["stub: проверить связь спреда и имбаланса".to_string()],
            next_queries: vec![],
            next_query: Some(format!(
                "stub hypothesis: исследовать spread_bps при наличии контекста: {} bytes",
                ctx.len()
            )),
            risks: Some(vec!["stub risk: данные синтетические".to_string()]),
            report_prompt: Some("(stub ideas prompt)".into()),
            report_response: Some("(stub ideas response)".into()),
            report_prompt_tokens: Some(1),
            report_eval_tokens: Some(1),
            report_duration_ms: Some(1),
        })
    }

    async fn iterative_sql_execute(
        &self,
        hypothesis: String,
        _model: Option<String>,
        _data_context: Option<&str>,
    ) -> Result<SqlExecuteOk, SqlExecuteErr> {
        Ok(SqlExecuteOk {
            steps: Some(vec![SqlIterativeStep {
                phase: "stub_sql".into(),
                prompt: hypothesis.clone(),
                response: "(stub) iterative SQL round".into(),
                prompt_tokens: Some(0),
                eval_tokens: Some(0),
                duration_ms: Some(0),
            }]),
            sql: "SELECT 'SBER' AS ticker, 1.2 AS spread_bps;".into(),
            execution: Some(ExecutionMeta {
                success: true,
                execution_time_ms: 0,
                error: None,
            }),
            execution_data: Some(ExecutionData {
                columns: vec!["ticker".into(), "spread_bps".into()],
                data: vec![vec![
                    serde_json::json!("SBER"),
                    serde_json::json!(1.2),
                ]],
            }),
        })
    }

    async fn generate_summary(&self, req: SummaryRequest) -> anyhow::Result<SummaryResponse> {
        Ok(SummaryResponse {
            summary: format!(
                "(stub summary) rows={}, cols={}",
                req.row_count,
                req.columns.len()
            ),
            report_prompt: Some("(stub summary prompt)".into()),
            report_response: Some("(stub summary response)".into()),
            report_prompt_tokens: Some(1),
            report_eval_tokens: Some(1),
            report_duration_ms: Some(1),
        })
    }

    async fn generate_quant(&self, _req: IdeasRequest) -> anyhow::Result<QuantResponse> {
        Ok(QuantResponse {
            next_query: None,
            next_queries: vec![],
            signal: None,
            hypothesis: Some("(stub) нет сигнала — один цикл достаточен".into()),
            risks: Some(vec![]),
            exploration_request: None,
            report_prompt: Some("(stub quant prompt)".into()),
            report_response: Some("(stub quant response)".into()),
            report_prompt_tokens: Some(1),
            report_eval_tokens: Some(1),
            report_duration_ms: Some(1),
        })
    }

    async fn run_lua_screening(&self, req: LuaRequest) -> anyhow::Result<LuaResponse> {
        Ok(LuaResponse {
            results: vec![serde_json::json!({
                "ticker": req.ticker,
                "stub": true
            })],
            report_prompt: None,
            report_response: None,
            report_prompt_tokens: None,
            report_eval_tokens: None,
            report_duration_ms: None,
        })
    }
}
