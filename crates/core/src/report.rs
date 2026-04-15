//! Markdown report helpers (artifacts for portfolio / reproducibility).

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};

pub fn append_report_section(
    output_dir: &Path,
    section_title: &str,
    request_json: &str,
    response_json: &str,
) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append")?;
    writeln!(f, "## {}", section_title)?;
    writeln!(f)?;
    writeln!(f, "### Request")?;
    writeln!(f)?;
    writeln!(f, "```json")?;
    f.write_all(request_json.as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    writeln!(f, "### Response")?;
    writeln!(f)?;
    writeln!(f, "```json")?;
    f.write_all(response_json.as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    writeln!(f, "---")?;
    writeln!(f)?;
    Ok(())
}

pub fn append_report_step(
    output_dir: &Path,
    section_title: &str,
    prompt: &str,
    response: &str,
    prompt_tokens: Option<u64>,
    eval_tokens: Option<u64>,
    duration_ms: Option<u64>,
) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append")?;
    writeln!(f, "## Step: {}", section_title)?;
    writeln!(f)?;
    let has_metrics = prompt_tokens.is_some() || eval_tokens.is_some() || duration_ms.is_some();
    if has_metrics {
        let parts: Vec<String> = [
            prompt_tokens.map(|n| format!("prompt_tokens={n}")),
            eval_tokens.map(|n| format!("eval_tokens={n}")),
            duration_ms.map(|n| format!("duration_ms={n}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        writeln!(f, "{}", parts.join(" "))?;
        writeln!(f)?;
    }
    writeln!(f, "### Prompt")?;
    writeln!(f)?;
    writeln!(f, "```")?;
    f.write_all(prompt.trim().as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    writeln!(f, "### Response")?;
    writeln!(f)?;
    writeln!(f, "```")?;
    f.write_all(response.trim().as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    writeln!(f, "---")?;
    writeln!(f)?;
    Ok(())
}

pub fn append_report_step_or_section(
    output_dir: &Path,
    section_title: &str,
    request_json: &str,
    response_json: &str,
    report_prompt: Option<&str>,
    report_response: Option<&str>,
    prompt_tokens: Option<u64>,
    eval_tokens: Option<u64>,
    duration_ms: Option<u64>,
) -> Result<()> {
    if let (Some(p), Some(r)) = (report_prompt, report_response) {
        append_report_step(
            output_dir,
            section_title,
            p,
            r,
            prompt_tokens,
            eval_tokens,
            duration_ms,
        )
    } else {
        append_report_section(output_dir, section_title, request_json, response_json)
    }
}

pub fn append_report_header(output_dir: &Path, title: &str) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append")?;
    writeln!(f, "## {}", title)?;
    writeln!(f)?;
    Ok(())
}

pub fn append_report_error(output_dir: &Path, err: &str) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append (error)")?;
    writeln!(f, "## Error")?;
    writeln!(f)?;
    writeln!(f, "```")?;
    f.write_all(err.as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    Ok(())
}

pub fn append_report_executed_sql(output_dir: &Path, section_title: &str, sql: &str) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append (executed SQL)")?;
    writeln!(f, "## {}", section_title)?;
    writeln!(f)?;
    writeln!(f, "```sql")?;
    f.write_all(sql.trim().as_bytes())?;
    writeln!(f)?;
    writeln!(f, "```")?;
    writeln!(f)?;
    writeln!(f, "---")?;
    writeln!(f)?;
    Ok(())
}

pub fn append_report_empty_result_note(output_dir: &Path, exploration_used: bool) -> Result<()> {
    let path = output_dir.join("report.md");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .context("open report.md for append (empty result note)")?;
    let note = if exploration_used {
        "Результат пуст. Разведка по использованным колонкам/фильтрам: да."
    } else {
        "Результат пуст. Разведка по использованным колонкам/фильтрам: нет."
    };
    writeln!(f)?;
    writeln!(f, "**Примечание:** {note}")?;
    writeln!(f)?;
    Ok(())
}
