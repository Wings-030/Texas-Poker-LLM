use super::*;
use chrono::{NaiveDate, Utc};
use regex::Regex;
use std::{path::PathBuf, sync::LazyLock};
use tokio::fs;
use uuid::Uuid;
static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:proxy-authorization|authorization|x-poker-client-token|(?:x-)?api[-_]?key|(?:session_|access_|refresh_)?token|cookie|password|secret)["' ]*[:=][^\r\n]*"#).unwrap()
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new("[0-9a-f]{64}").unwrap());
fn scrub(s: &str, c: &BackendConfigInput) -> String {
    let mut text = s.to_string();
    for key in c
        .api_key
        .iter()
        .map(String::as_str)
        .chain(c.settings.custom_headers.values().filter_map(Value::as_str))
        .filter(|k| !k.is_empty())
    {
        text = text.replace(key, REDACTED);
        if let Some(token) = key.strip_prefix("Bearer ") {
            text = text.replace(token, REDACTED)
        }
    }
    TOKEN
        .replace_all(&HEADER.replace_all(&text, REDACTED), REDACTED)
        .chars()
        .take(8000)
        .collect()
}

#[derive(Clone)]
pub struct Logs(PathBuf);
pub struct Record<'a> {
    pub request: &'a str,
    pub character: &'a str,
    pub duration: u64,
    pub status: &'a str,
    pub messages: &'a [Message],
    pub completion: &'a Completion,
    pub decision: Option<&'a Decision>,
    pub failure: Option<&'a BackendError>,
}
fn log_error(_: std::io::Error) -> Box<BackendError> {
    error("LOG_ERROR", 500)
}
fn missing() -> Box<BackendError> {
    error("LOG_NOT_FOUND", 404)
}
impl Logs {
    pub fn new(root: PathBuf, scope: &str) -> Result<Self> {
        if scope.len() != 64 || !scope.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(error("VISITOR_REQUIRED", 401));
        }
        Ok(Self(root.join("visitors").join(scope)))
    }
    pub async fn write(&self, c: &BackendConfigInput, r: Record<'_>) -> Result<String> {
        let now = Utc::now();
        let day = now.date_naive().to_string();
        let dir = self.0.join(&day);
        fs::create_dir_all(&dir).await.map_err(log_error)?;
        let filename = format!("{}.txt", Uuid::new_v4());
        let relative_path = format!("{day}/{filename}");
        let summary = LogSummary {
            id: relative_path.replace('/', "__"),
            filename: filename.clone(),
            relative_path: relative_path.clone(),
            timestamp: now.to_rfc3339(),
            character: scrub(r.character, c),
            model: scrub(&c.settings.model, c),
            duration_ms: r.duration,
            status: r.status.into(),
            request_id: scrub(r.request, c),
        };
        let mut text = format!("{}\nRequest ID: {}\n", json!(summary), summary.request_id);
        let mut section = |title: &str, data: String| {
            text.push_str(&format!("\n=== {title} ===\n{}\n", scrub(&data, c)));
        };
        if c.settings.detailed_logging {
            let mut messages = json!(r.messages);
            redact(&mut messages, c.api_key.as_deref().unwrap_or(""));
            section("MESSAGES SENT TO MODEL", format!("{messages:#}"));
            section("MODEL REASONING", r.completion.reasoning.clone());
            section("MODEL CONTENT", r.completion.content.clone());
        }
        section(
            "FINAL DECISION",
            r.decision
                .map(|d| {
                    format!(
                        "Action: {:?}\nAmount: {}\nTable Talk: {}",
                        d.action, d.amount, d.table_talk
                    )
                })
                .unwrap_or_default(),
        );
        section("TOKEN USAGE", r.completion.usage.to_string());
        section(
            "ERRORS",
            r.failure.map(|e| e.kind.clone()).unwrap_or_default(),
        );
        fs::write(dir.join(filename), text)
            .await
            .map_err(log_error)?;
        Ok(relative_path)
    }
    pub async fn read(&self, id: &str) -> Result<(String, String)> {
        let (day, name) = id.split_once("__").ok_or_else(missing)?;
        if day.len() != 10
            || day.parse::<NaiveDate>().is_err()
            || name.len() != 40
            || name
                .strip_suffix(".txt")
                .and_then(|s| Uuid::parse_str(s).ok())
                .is_none()
        {
            return Err(missing());
        }
        let path = self.0.join(day).join(name);
        let canonical = fs::canonicalize(&path).await.map_err(|_| missing())?;
        if canonical
            != fs::canonicalize(&self.0)
                .await
                .map_err(|_| missing())?
                .join(day)
                .join(name)
        {
            return Err(missing());
        }
        Ok((
            format!("{day}/{name}"),
            fs::read_to_string(path).await.map_err(|_| missing())?,
        ))
    }
    async fn days(&self) -> Result<Vec<NaiveDate>> {
        let mut dirs = match fs::read_dir(&self.0).await {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(log_error(e)),
        };
        let mut days = vec![];
        while let Some(entry) = dirs.next_entry().await.map_err(log_error)? {
            if entry.file_type().await.map_err(log_error)?.is_dir() {
                if let Ok(day) = entry.file_name().to_string_lossy().parse() {
                    days.push(day)
                }
            }
        }
        Ok(days)
    }
    pub async fn list(&self) -> Result<Vec<LogSummary>> {
        let mut rows = vec![];
        for day in self.days().await? {
            let mut files = fs::read_dir(self.0.join(day.to_string()))
                .await
                .map_err(log_error)?;
            while let Some(file) = files.next_entry().await.map_err(log_error)? {
                if file.file_type().await.map_err(log_error)?.is_file() {
                    if let Ok((_, text)) = self
                        .read(&format!("{day}__{}", file.file_name().to_string_lossy()))
                        .await
                    {
                        if let Ok(summary) =
                            serde_json::from_str::<LogSummary>(text.lines().next().unwrap_or(""))
                        {
                            rows.push(summary)
                        }
                    }
                }
            }
        }
        rows.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(rows)
    }
    pub async fn prune(&self, retain: Option<u32>) -> Result<()> {
        for day in self.days().await? {
            if retain.is_none_or(|n| (Utc::now().date_naive() - day).num_days() >= i64::from(n)) {
                fs::remove_dir_all(self.0.join(day.to_string()))
                    .await
                    .map_err(log_error)?;
            }
        }
        Ok(())
    }
}
