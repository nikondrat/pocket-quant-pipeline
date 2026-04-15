//! Backend port: replace with Ollama + DuckDB, HTTP client to your API, etc.

use async_trait::async_trait;

use crate::types::*;

#[async_trait]
pub trait ResearchBackend: Send + Sync {
    /// Short schema text for prompts (may be cached in the adapter).
    async fn load_schema_short(&self) -> anyhow::Result<String>;

    async fn discovery_agent_turn(
        &self,
        schema_text: &str,
        data_context: &str,
        previous_qa: &[(String, String)],
        model: Option<String>,
    ) -> anyhow::Result<DiscoveryTurnResult>;

    async fn discovery_step(
        &self,
        query_text: &str,
        data_context: &str,
        model: Option<String>,
    ) -> anyhow::Result<DiscoveryStepResult>;

    async fn generate_ideas(&self, req: IdeasRequest) -> anyhow::Result<IdeasResponse>;

    async fn iterative_sql_execute(
        &self,
        hypothesis: String,
        model: Option<String>,
        data_context: Option<&str>,
    ) -> Result<SqlExecuteOk, SqlExecuteErr>;

    async fn generate_summary(&self, req: SummaryRequest) -> anyhow::Result<SummaryResponse>;

    /// Quant step: uses `IdeasRequest` with `previous_summary` set.
    async fn generate_quant(&self, req: IdeasRequest) -> anyhow::Result<QuantResponse>;

    async fn run_lua_screening(&self, req: LuaRequest) -> anyhow::Result<LuaResponse>;
}
