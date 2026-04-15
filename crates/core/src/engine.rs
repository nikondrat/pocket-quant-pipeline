//! Оркестрация пайплайна: единая машина состояний вызывает [`crate::ports::ResearchBackend`].

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::ports::ResearchBackend;
use crate::report::{
    append_report_empty_result_note, append_report_error, append_report_executed_sql,
    append_report_header, append_report_section, append_report_step, append_report_step_or_section,
};
use crate::types::*;

const DEFAULT_EMPTY_SUMMARY_RU: &str = "Системное сообщение: Запрос выполнен успешно, но данные по таким критериям не найдены. Вывод пуст.";

/// Конфигурация пайплайна (поля, которые пробрасывает CLI).
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub max_cycles: Option<u32>,
    pub max_discovery_iterations: u32,
    pub max_exploration_iterations: u32,
    pub model: Option<String>,
    pub output_dir: Option<PathBuf>,
    pub ticker_for_lua: Option<String>,
    pub no_lua: bool,
    pub from_sql: Option<String>,
    pub data_context: Option<String>,
    pub data_context_file: Option<PathBuf>,
}

pub async fn run_pipeline<B: ResearchBackend>(
    backend: &B,
    cfg: &PipelineConfig,
) -> Result<()> {
    if let Some(ref hypothesis) = cfg.from_sql {
        return run_pipeline_sql_only(backend, cfg, hypothesis).await;
    }
    run_pipeline_full(backend, cfg).await
}

async fn run_pipeline_sql_only<B: ResearchBackend>(
    backend: &B,
    cfg: &PipelineConfig,
    hypothesis: &str,
) -> Result<()> {
    tracing::info!("Running in sql-only mode for hypothesis: {hypothesis}");

    let mut data_context = cfg.data_context.clone();
    if data_context.is_none() {
        if let Some(ref path) = cfg.data_context_file {
            data_context = Some(std::fs::read_to_string(path).context("read data_context_file")?);
        }
    }

    if let Some(ref dir) = cfg.output_dir {
        let path = dir.join("report.md");
        let utc_now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
        std::fs::write(
            &path,
            format!(
                "# Pipeline run (sql-only)\n\nStarted: {utc_now}\n\nHypothesis: {hypothesis}\n\n"
            ),
        )?;
    }

    let result = backend
        .iterative_sql_execute(
            hypothesis.to_string(),
            cfg.model.clone(),
            data_context.as_deref(),
        )
        .await;

    let (steps_opt, sql_str, execution_opt, execution_data_opt) = match &result {
        Ok(r) => (
            r.steps.as_ref(),
            r.sql.as_str(),
            r.execution.as_ref(),
            r.execution_data.as_ref(),
        ),
        Err(e) => (e.steps.as_ref(), e.sql.as_str(), None, None),
    };

    if let Some(ref dir) = cfg.output_dir {
        append_report_header(dir, "SQL (iterative steps)")?;
        if let Some(steps) = steps_opt {
            for step in steps {
                append_report_step(
                    dir,
                    &step.phase,
                    &step.prompt,
                    &step.response,
                    step.prompt_tokens,
                    step.eval_tokens,
                    step.duration_ms,
                )?;
            }
        } else {
            let path = dir.join("report.md");
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .context("open report.md for steps note")?;
            use std::io::Write;
            writeln!(
                f,
                "*(шаги не получены — ошибка до старта генерации)*\n"
            )?;
        }

        if !sql_str.trim().is_empty() {
            append_report_executed_sql(dir, "Executed SQL (sql-only run)", sql_str)?;
        }

        if let (Some(exec), Some(exec_data)) = (execution_opt, execution_data_opt) {
            let result_section = if exec.success {
                let row_count = exec_data.data.len();
                let preview: Vec<String> = exec_data
                    .data
                    .iter()
                    .take(5)
                    .map(|row| serde_json::to_string(row).unwrap_or_else(|_| format!("{row:?}")))
                    .collect();
                format!(
                    "**Rows:** {row_count}  **Time:** {}ms\n\n**Preview (up to 5 rows):**\n\n```json\n{}\n```",
                    exec.execution_time_ms,
                    preview.join("\n")
                )
            } else {
                format!(
                    "**Execution failed:** `{}`",
                    exec.error.as_deref().unwrap_or("unknown error")
                )
            };
            let path = dir.join("report.md");
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .context("open report.md for execution result")?;
            use std::io::Write;
            writeln!(f, "## Execution Result\n")?;
            writeln!(f, "{result_section}")?;
            writeln!(f)?;
            writeln!(f, "---")?;
            writeln!(f)?;
        }

        if let Err(ref e) = result {
            append_report_error(dir, &format!("Pipeline error: {}", e.source))?;
        }

        if let Ok(ref sql_resp) = result {
            let path = dir.join("sql_single.json");
            std::fs::write(
                &path,
                serde_json::to_string_pretty(sql_resp).unwrap_or_default(),
            )
            .context("write sql_single.json")?;
        }
    }

    match result {
        Ok(_) => {
            tracing::info!("sql-only mode finished successfully");
            Ok(())
        }
        Err(e) => {
            eprintln!("Error: {}", e.source);
            Err(anyhow::anyhow!("{}", e.source))
        }
    }
}

async fn run_pipeline_full<B: ResearchBackend>(backend: &B, cfg: &PipelineConfig) -> Result<()> {
    let model = cfg.model.clone();
    let schema_text = backend.load_schema_short().await.context("load_schema_short")?;

    let mut data_context = String::new();
    let mut previous_qa: Vec<(String, String)> = Vec::new();

    if let Some(ref dir) = cfg.output_dir {
        append_report_header(dir, "Discovery (pre-Ideas)")?;
    }

    for iter in 1..=cfg.max_discovery_iterations {
        let turn = backend
            .discovery_agent_turn(
                &schema_text,
                &data_context,
                &previous_qa,
                model.clone(),
            )
            .await
            .context("discovery_agent_turn")?;

        if let Some(ref dir) = cfg.output_dir {
            append_report_step(
                dir,
                &format!("Discovery agent turn {iter}"),
                &turn.full_prompt,
                &turn.raw_response,
                turn.prompt_tokens,
                turn.eval_tokens,
                turn.duration_ms,
            )?;
        }

        if turn.is_done {
            tracing::info!("Discovery: agent replied done");
            break;
        }
        if turn.query_text.trim().is_empty() {
            continue;
        }

        let step_result = backend
            .discovery_step(&turn.query_text, &data_context, model.clone())
            .await;

        if let Some(ref dir) = cfg.output_dir {
            write_discovery_step_report(dir, &turn.query_text, &step_result)?;
        }

        match step_result {
            Ok(step) => {
                if let Some(ref err) = step.error {
                    previous_qa.push((turn.query_text.clone(), format!("Ошибка: {err}")));
                } else {
                    previous_qa.push((turn.query_text.clone(), step.result_text.clone()));
                    if !step.result_text.is_empty() {
                        if !data_context.is_empty() {
                            data_context.push_str("\n\n");
                        }
                        data_context.push_str(&step.result_text);
                    }
                }
            }
            Err(e) => {
                previous_qa.push((turn.query_text.clone(), format!("Ошибка: {e}")));
            }
        }
    }

    if let Some(ref dir) = cfg.output_dir {
        if !previous_qa.is_empty() {
            let path = dir.join("report.md");
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .context("append Discovery summary to report")?;
            use std::io::Write;
            writeln!(
                f,
                "**Итого Discovery:** {} пар Q/A",
                previous_qa.len()
            )?;
            writeln!(f)?;
            writeln!(f, "---")?;
            writeln!(f)?;
        }
    }

    let ideas_req = IdeasRequest {
        previous_summary: None,
        previous_risks: None,
        data_context: if data_context.is_empty() {
            None
        } else {
            Some(data_context.clone())
        },
        model: model.clone(),
    };
    let ideas_req_json = serde_json::to_string_pretty(&ideas_req).unwrap_or_default();
    let ideas_resp = backend
        .generate_ideas(ideas_req)
        .await
        .context("generate_ideas (start)")?;

    let mut next_query = ideas_resp
        .next_query
        .clone()
        .or_else(|| ideas_resp.next_queries.first().cloned())
        .or_else(|| ideas_resp.ideas.first().cloned());

    if let Some(ref dir) = cfg.output_dir {
        let path = dir.join("ideas_0.json");
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&ideas_resp).unwrap_or_default(),
        )
        .context("write ideas_0.json")?;
        let resp_json = serde_json::to_string_pretty(&ideas_resp).unwrap_or_default();
        append_report_step_or_section(
            dir,
            "Ideas (start)",
            &ideas_req_json,
            &resp_json,
            ideas_resp.report_prompt.as_deref(),
            ideas_resp.report_response.as_deref(),
            ideas_resp.report_prompt_tokens,
            ideas_resp.report_eval_tokens,
            ideas_resp.report_duration_ms,
        )?;
    }

    if next_query.is_none() {
        tracing::info!("No next_query from ideas (start), exiting");
        return Ok(());
    }

    let mut cycles_left = cfg.max_cycles.unwrap_or(u32::MAX);
    let mut cycle = 1u32;
    let mut last_risks = ideas_resp.risks.clone();

    loop {
        let nq = next_query
            .as_ref()
            .context("next_query")?
            .clone();

        tracing::info!(
            "Cycle {cycle} next_query: {}",
            nq.trim().chars().take(80).collect::<String>()
        );

        let exploration_instruction = "Перед построением запроса по гипотезе: что нужно узнать из данных? (мин/макс по колонкам, доли NULL, период.) Если ничего — ответь done.";
        let mut cycle_data_context = data_context.clone();
        let mut exploration_qa: Vec<(String, String)> =
            vec![(exploration_instruction.to_string(), String::new())];

        if let Some(ref dir) = cfg.output_dir {
            append_report_header(dir, &format!("Exploration (before SQL cycle {cycle})"))?;
        }

        for exp_iter in 1..=cfg.max_exploration_iterations {
            let turn = backend
                .discovery_agent_turn(
                    &schema_text,
                    &cycle_data_context,
                    &exploration_qa,
                    model.clone(),
                )
                .await
                .context("discovery_agent_turn (exploration)")?;

            if let Some(ref dir) = cfg.output_dir {
                append_report_step(
                    dir,
                    &format!("Exploration agent turn {exp_iter}"),
                    &turn.full_prompt,
                    &turn.raw_response,
                    turn.prompt_tokens,
                    turn.eval_tokens,
                    turn.duration_ms,
                )?;
            }

            if turn.is_done {
                break;
            }
            if turn.query_text.trim().is_empty() {
                continue;
            }

            let step_result = backend
                .discovery_step(&turn.query_text, &cycle_data_context, model.clone())
                .await;

            if let Some(ref dir) = cfg.output_dir {
                write_discovery_step_report(dir, &turn.query_text, &step_result)?;
            }

            match &step_result {
                Ok(step) => {
                    if let Some(ref err) = step.error {
                        exploration_qa.push((turn.query_text.clone(), format!("Ошибка: {err}")));
                    } else {
                        exploration_qa.push((turn.query_text.clone(), step.result_text.clone()));
                        if !step.result_text.is_empty() {
                            if !cycle_data_context.is_empty() {
                                cycle_data_context.push_str("\n\n");
                            }
                            cycle_data_context.push_str(&step.result_text);
                        }
                    }
                }
                Err(e) => {
                    exploration_qa.push((turn.query_text.clone(), format!("Ошибка: {e}")));
                }
            }
        }

        let data_context_for_sql = if cycle_data_context.is_empty() {
            None
        } else {
            Some(cycle_data_context.as_str())
        };

        let sql_resp = match backend
            .iterative_sql_execute(nq.clone(), model.clone(), data_context_for_sql)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                if let Some(ref dir) = cfg.output_dir {
                    if let Some(ref steps) = e.steps {
                        append_report_header(dir, &format!("Cycle {cycle}: SQL (iterative)"))?;
                        for step in steps {
                            append_report_step(
                                dir,
                                &step.phase,
                                &step.prompt,
                                &step.response,
                                step.prompt_tokens,
                                step.eval_tokens,
                                step.duration_ms,
                            )?;
                        }
                    }
                }
                eprintln!("Error: {}", e.source);
                return Err(anyhow::anyhow!("{}", e.source));
            }
        };

        let execution_data = sql_resp
            .execution_data
            .as_ref()
            .context("execution_data missing")?;
        let execution = sql_resp
            .execution
            .as_ref()
            .context("execution missing")?;

        if let Some(ref dir) = cfg.output_dir {
            let path = dir.join(format!("sql_{cycle}.json"));
            std::fs::write(
                &path,
                serde_json::to_string_pretty(&sql_resp).unwrap_or_default(),
            )
            .context("write sql_N.json")?;
            if let Some(ref steps) = sql_resp.steps {
                append_report_header(dir, &format!("Cycle {cycle}: SQL (iterative)"))?;
                for step in steps {
                    append_report_step(
                        dir,
                        &step.phase,
                        &step.prompt,
                        &step.response,
                        step.prompt_tokens,
                        step.eval_tokens,
                        step.duration_ms,
                    )?;
                }
            } else {
                let resp_json = serde_json::to_string_pretty(&sql_resp).unwrap_or_default();
                append_report_section(
                    dir,
                    &format!("Cycle {cycle}: SQL (iterative)"),
                    &nq,
                    &resp_json,
                )?;
            }
            append_report_executed_sql(
                dir,
                &format!("Executed SQL (cycle {cycle})"),
                &sql_resp.sql,
            )?;
        }

        if !execution.success {
            tracing::warn!(
                "Cycle {cycle} SQL execution reported non-success ({})",
                execution.error.as_deref().unwrap_or("unknown execution error")
            );
        }

        let row_count = if execution.success {
            execution_data.data.len()
        } else {
            0
        };
        let execution_time_ms = execution.execution_time_ms;

        let (summary_req_json, summary_resp) = if row_count == 0 {
            tracing::info!("Query returned 0 rows. Short-circuiting Summary agent.");
            let resp = SummaryResponse {
                summary: DEFAULT_EMPTY_SUMMARY_RU.to_string(),
                report_prompt: None,
                report_response: None,
                report_prompt_tokens: None,
                report_eval_tokens: None,
                report_duration_ms: None,
            };
            (String::new(), resp)
        } else {
            let summary_req = SummaryRequest {
                columns: execution_data.columns.clone(),
                data: execution_data.data.clone(),
                row_count,
                execution_time_ms,
                user_query: Some(nq.clone()),
                model: model.clone(),
            };
            let req_json = serde_json::to_string_pretty(&summary_req).unwrap_or_default();
            let resp = backend
                .generate_summary(summary_req)
                .await
                .context("generate_summary")?;
            (req_json, resp)
        };

        tracing::info!("summary len={}", summary_resp.summary.len());

        if let Some(ref dir) = cfg.output_dir {
            let path = dir.join(format!("summary_{cycle}.json"));
            std::fs::write(
                &path,
                serde_json::to_string_pretty(&summary_resp).unwrap_or_default(),
            )
            .context("write summary_N.json")?;
            let resp_json = serde_json::to_string_pretty(&summary_resp).unwrap_or_default();
            append_report_step_or_section(
                dir,
                &format!("Cycle {cycle}: Summary"),
                &summary_req_json,
                &resp_json,
                summary_resp.report_prompt.as_deref(),
                summary_resp.report_response.as_deref(),
                summary_resp.report_prompt_tokens,
                summary_resp.report_eval_tokens,
                summary_resp.report_duration_ms,
            )?;
            if row_count == 0 {
                let exploration_used = data_context_for_sql.is_some();
                append_report_empty_result_note(dir, exploration_used)?;
            }
        }

        let quant_req = IdeasRequest {
            previous_summary: Some(summary_resp.summary.clone()),
            previous_risks: last_risks.clone(),
            data_context: None,
            model: model.clone(),
        };
        let quant_req_json = serde_json::to_string_pretty(&quant_req).unwrap_or_default();
        let quant_resp = backend
            .generate_quant(quant_req)
            .await
            .context("generate_quant")?;

        if let Some(ref dir) = cfg.output_dir {
            let path = dir.join(format!("quant_{cycle}.json"));
            std::fs::write(
                &path,
                serde_json::to_string_pretty(&quant_resp).unwrap_or_default(),
            )
            .context("write quant_N.json")?;
            let resp_json = serde_json::to_string_pretty(&quant_resp).unwrap_or_default();
            append_report_step_or_section(
                dir,
                &format!("Cycle {cycle}: Quant"),
                &quant_req_json,
                &resp_json,
                quant_resp.report_prompt.as_deref(),
                quant_resp.report_response.as_deref(),
                quant_resp.report_prompt_tokens,
                quant_resp.report_eval_tokens,
                quant_resp.report_duration_ms,
            )?;
        }

        let (effective_next_query, effective_signal, effective_quant_resp) =
            if let Some(ref exploration_req) = quant_resp
                .exploration_request
                .as_ref()
                .filter(|s| !s.trim().is_empty())
            {
                let step_result = backend
                    .discovery_step(exploration_req, &data_context, model.clone())
                    .await;
                let exploration_result_text = match &step_result {
                    Ok(s) if s.error.is_none() => s.result_text.clone(),
                    Ok(s) => s.error.as_deref().unwrap_or("").to_string(),
                    Err(e) => e.to_string(),
                };
                if let Some(ref dir) = cfg.output_dir {
                    append_report_header(dir, &format!("Cycle {cycle}: Quant exploration"))?;
                    let req_display = exploration_req.as_str();
                    let res_display = if exploration_result_text.is_empty() {
                        "(пусто)"
                    } else {
                        &exploration_result_text
                    };
                    append_report_step(
                        dir,
                        "Exploration request",
                        req_display,
                        res_display,
                        None,
                        None,
                        None,
                    )?;
                }
                let summary_with_exploration = format!(
                    "{}\n\nРезультат разведки:\n{}",
                    summary_resp.summary.trim(),
                    exploration_result_text.trim()
                );
                let second_quant_req = IdeasRequest {
                    previous_summary: Some(summary_with_exploration),
                    previous_risks: last_risks.clone(),
                    data_context: None,
                    model: model.clone(),
                };
                let second_quant_resp = backend
                    .generate_quant(second_quant_req)
                    .await
                    .context("generate_quant (after exploration)")?;
                if let Some(ref dir) = cfg.output_dir {
                    let path = dir.join(format!("quant_{cycle}_second.json"));
                    std::fs::write(
                        &path,
                        serde_json::to_string_pretty(&second_quant_resp).unwrap_or_default(),
                    )?;
                    let resp_json = serde_json::to_string_pretty(&second_quant_resp).unwrap_or_default();
                    append_report_step_or_section(
                        dir,
                        &format!("Cycle {cycle}: Quant (after exploration)"),
                        "",
                        &resp_json,
                        second_quant_resp.report_prompt.as_deref(),
                        second_quant_resp.report_response.as_deref(),
                        second_quant_resp.report_prompt_tokens,
                        second_quant_resp.report_eval_tokens,
                        second_quant_resp.report_duration_ms,
                    )?;
                }
                (
                    second_quant_resp
                        .next_query
                        .clone()
                        .or(quant_resp.next_query.clone()),
                    second_quant_resp
                        .signal
                        .clone()
                        .or(quant_resp.signal.clone()),
                    second_quant_resp,
                )
            } else {
                (
                    quant_resp.next_query.clone(),
                    quant_resp.signal.clone(),
                    quant_resp.clone(),
                )
            };

        tracing::info!(
            "quant next_query={} signal={} hypothesis={}",
            effective_next_query.is_some(),
            effective_signal.is_some(),
            effective_quant_resp.hypothesis.is_some()
        );

        if effective_signal.is_some() {
            if let Some(ref ticker) = cfg.ticker_for_lua {
                if !cfg.no_lua {
                    let idea = effective_quant_resp
                        .hypothesis
                        .clone()
                        .or(effective_signal.clone())
                        .unwrap_or_default();
                    let lua_req = LuaRequest {
                        idea,
                        ticker: ticker.clone(),
                        model: model.clone(),
                    };
                    let lua_req_json = serde_json::to_string_pretty(&lua_req).unwrap_or_default();
                    match backend.run_lua_screening(lua_req).await {
                        Ok(lua_resp) => {
                            tracing::info!("lua screening rows={}", lua_resp.results.len());
                            if let Some(ref dir) = cfg.output_dir {
                                let path = dir.join(format!("lua_{cycle}.json"));
                                std::fs::write(
                                    &path,
                                    serde_json::to_string_pretty(&lua_resp).unwrap_or_default(),
                                )
                                .context("write lua_N.json")?;
                                let resp_json =
                                    serde_json::to_string_pretty(&lua_resp).unwrap_or_default();
                                append_report_step_or_section(
                                    dir,
                                    &format!("Cycle {cycle}: Lua"),
                                    &lua_req_json,
                                    &resp_json,
                                    lua_resp.report_prompt.as_deref(),
                                    lua_resp.report_response.as_deref(),
                                    lua_resp.report_prompt_tokens,
                                    lua_resp.report_eval_tokens,
                                    lua_resp.report_duration_ms,
                                )?;
                            }
                        }
                        Err(e) => {
                            tracing::error!("run_lua_screening: {e}");
                            return Err(e.into());
                        }
                    }
                }
            }
        }

        next_query = effective_next_query
            .clone()
            .or_else(|| effective_quant_resp.next_queries.first().cloned());
        last_risks = effective_quant_resp.risks.clone();

        if next_query.is_none() {
            tracing::info!("No next_query after quant, exiting normally");
            return Ok(());
        }

        cycles_left = match cycles_left.checked_sub(1) {
            Some(0) => {
                tracing::info!("Max cycles reached");
                return Ok(());
            }
            Some(n) => n,
            None => break,
        };
        cycle += 1;
    }

    Ok(())
}

fn write_discovery_step_report(
    dir: &Path,
    query_text: &str,
    step_result: &Result<DiscoveryStepResult, anyhow::Error>,
) -> Result<()> {
    let (answer, err_msg, step_prompt_tokens, step_eval_tokens, step_duration_ms) = match step_result {
        Ok(s) if s.error.is_none() => (
            s.result_text.clone(),
            None,
            s.prompt_tokens,
            s.eval_tokens,
            s.duration_ms,
        ),
        Ok(s) => (
            String::new(),
            s.error.clone(),
            s.prompt_tokens,
            s.eval_tokens,
            s.duration_ms,
        ),
        Err(e) => (String::new(), Some(e.to_string()), None, None, None),
    };
    let step_sql = step_result.as_ref().ok().map(|s| s.sql.as_str()).unwrap_or("");
    let step_raw_llm = step_result
        .as_ref()
        .ok()
        .map(|s| s.raw_llm_response.as_str())
        .unwrap_or("");
    let step_prompt_full = step_result
        .as_ref()
        .ok()
        .map(|s| s.sql_builder_prompt.as_str())
        .unwrap_or(query_text);
    let exec_label = if err_msg.is_some() {
        "Execution error"
    } else {
        "Execution result"
    };
    let exec_body = err_msg
        .as_deref()
        .unwrap_or(if answer.is_empty() { "(пусто)" } else { &answer });
    let response_text = format!(
        "**Raw LLM output:**\n\n```\n{step_raw_llm}\n```\n\n**Parsed SQL:**\n\n```sql\n{step_sql}\n```\n\n**{exec_label}:**\n\n```\n{exec_body}\n```"
    );
    append_report_step(
        dir,
        "Discovery step (запрос к данным)",
        step_prompt_full,
        &response_text,
        step_prompt_tokens,
        step_eval_tokens,
        step_duration_ms,
    )
}

/// Initialize `report.md` when `output_dir` is set.
pub fn init_report(output_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(output_dir).context("create output_dir")?;
    let path = output_dir.join("report.md");
    let utc_now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    std::fs::write(
        &path,
        format!("# Pocket quant pipeline run\n\nStarted: {utc_now}\n\n"),
    )
    .context("init report.md")?;
    Ok(())
}
