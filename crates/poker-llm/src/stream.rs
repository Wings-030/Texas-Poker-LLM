use super::*;

#[derive(Default)]
pub struct Completion {
    pub content: String,
    pub reasoning: String,
    pub usage: Value,
    pub events: Vec<Value>,
    pub done: bool,
    pub finished: bool,
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                [item, &item["text"], &item["content"], &item["output_text"]]
                    .into_iter()
                    .find_map(Value::as_str)
                    .unwrap_or("")
            })
            .collect(),
        _ => String::new(),
    }
}
fn merge(target: &mut String, s: String, cumulative: bool) {
    if cumulative && s.starts_with(target.as_str()) {
        *target = s
    } else {
        target.push_str(&s)
    }
}
impl Completion {
    pub fn add(&mut self, v: Value, emit: &mut impl FnMut(&str)) {
        let c = &v["choices"][0];
        let cumulative = c["delta"].is_null();
        let parts = [&c["delta"], &c["message"], &v];
        let extract = |keys: &[&str]| {
            parts
                .iter()
                .find_map(|obj| keys.iter().map(|k| text(&obj[*k])).find(|s| !s.is_empty()))
                .unwrap_or_default()
        };
        let content = extract(&["content", "output_text"]);
        let reasoning = extract(&["reasoning_content", "reasoning"]);
        if !content.is_empty() {
            emit("streaming")
        }
        if !reasoning.is_empty() {
            emit("reasoning")
        }
        merge(&mut self.content, content, cumulative);
        merge(&mut self.reasoning, reasoning, cumulative);
        if !v["usage"].is_null() {
            self.usage = v["usage"].clone()
        }
        self.finished |= !c["finish_reason"].is_null() || !v["finish_reason"].is_null();
        self.events.push(v);
    }
}

/// Wait for complete lines before decoding UTF-8. CR and LF may arrive separately.
#[derive(Default)]
pub(crate) struct Events {
    line: Vec<u8>,
    data: String,
    pub result: Completion,
}
impl Events {
    pub fn feed(&mut self, bytes: &[u8], emit: &mut impl FnMut(&str)) -> Result<()> {
        for &byte in bytes {
            if self.result.done {
                break;
            }
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = std::str::from_utf8(&self.line)
                .map_err(|_| error("INVALID_RESPONSE", 502))?
                .trim_end_matches('\r');
            if let Some(value) = line.strip_prefix("data:") {
                self.data.push_str(value.trim_start());
                self.data.push('\n');
            } else if line.is_empty() && !self.data.is_empty() {
                if self.data.trim() == "[DONE]" {
                    self.result.done = true
                } else if let Ok(json) = serde_json::from_str(&self.data) {
                    self.result.add(json, emit)
                }
                self.data.clear();
            }
            self.line.clear();
        }
        Ok(())
    }
}
