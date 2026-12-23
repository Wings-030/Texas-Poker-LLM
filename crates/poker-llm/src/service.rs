use super::*;
use std::time::Instant;

impl Provider {
    pub async fn chat(
        &self,
        c: &BackendConfigInput,
        logs: &Logs,
        input: ChatRequest,
    ) -> Result<ChatResponse> {
        if input.messages.is_empty() {
            return Err(error("INVALID_RESPONSE", 400));
        }
        let request_id = input
            .request_id
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let start = Instant::now();
        let payload = body(
            &c.settings,
            &input.messages,
            input.stream,
            &input.parameters,
        );
        let result = self
            .send(c, Some(&payload), &CancellationToken::new(), |_| {})
            .await;
        let empty = Completion::default();
        let log_file = logs
            .write(
                c,
                Record {
                    request: &request_id,
                    character: input.character_name.as_deref().unwrap_or("Chat"),
                    duration: start.elapsed().as_millis() as u64,
                    status: if result.is_ok() { "success" } else { "failed" },
                    messages: &input.messages,
                    completion: result.as_ref().unwrap_or(&empty),
                    decision: None,
                    failure: result.as_ref().err().map(Box::as_ref),
                },
            )
            .await?;
        let completion = result.map_err(|mut e| {
            e.log_file = Some(log_file.clone());
            e
        })?;
        Ok(ChatResponse {
            ok: true,
            request_id,
            content: completion.content,
            log_file,
        })
    }
    pub async fn decision(
        &self,
        c: &BackendConfigInput,
        logs: &Logs,
        r: PokerAiRequest,
        guard: Guard,
        mut emit: impl FnMut(&str),
    ) -> Result<DecisionResponse> {
        let start = Instant::now();
        let mut prompts = messages(&r)?;
        let legal = &r.game_state.legal_actions;
        let mut completion = Completion::default();
        let mut attempts = 0u32;
        let mut corrections = 0;
        let result = loop {
            let payload = body(&c.settings, &prompts, None, &Object::new());
            completion = match self
                .send(c, Some(&payload), &guard.token, |s| {
                    if matches!(s, "requesting" | "retrying") {
                        attempts += 1
                    }
                    emit(s)
                })
                .await
            {
                Ok(v) => v,
                Err(e) => break Err(e),
            };
            emit("parsing");
            match parse(&completion.content, legal) {
                Ok(d) => {
                    emit("validating");
                    break Ok(d);
                }
                Err(e) if corrections < c.settings.max_retries => {
                    corrections += 1;
                    prompts.truncate(2);
                    prompts.push(Message {
                        role: "assistant".into(),
                        content: json!(completion.content),
                    });
                    prompts.push(Message {
                        role: "user".into(),
                        content: Value::String(format!(
                            "Correct {}. Legal actions: {}. Return only one decision JSON object.",
                            e.kind,
                            json!(legal)
                        )),
                    });
                }
                Err(e) => break Err(e),
            }
        };
        let (decision, mut failure) = match result {
            Ok(d) => (d, None),
            Err(e) => (fallback(legal), Some(*e)),
        };
        let cancelled = guard.token.is_cancelled() || failure.as_ref().is_some_and(|e| e.cancelled);
        let status = if cancelled {
            "cancelled"
        } else if failure.is_some() {
            "fallback"
        } else {
            "success"
        };
        let duration_ms = start.elapsed().as_millis() as u64;
        let log_file = logs
            .write(
                c,
                Record {
                    request: &r.identity.request_id,
                    character: &r.identity.character_id,
                    duration: duration_ms,
                    status,
                    messages: &prompts,
                    completion: &completion,
                    decision: (!cancelled).then_some(&decision),
                    failure: failure.as_ref(),
                },
            )
            .await?;
        if cancelled || guard.token.is_cancelled() {
            emit("cancelled");
            return Err(error("REQUEST_CANCELLED", 499));
        }
        if let Some(e) = &mut failure {
            e.request_id = Some(r.identity.request_id.clone());
            e.log_file = Some(log_file.clone())
        }
        emit(if failure.is_some() {
            "fallback"
        } else {
            "complete"
        });
        let debug = DecisionDebug {
            model: c.settings.model.clone(),
            duration_ms,
            retry_count: attempts.saturating_sub(1),
            raw_content: completion.content,
            parsed_decision: json!(decision),
            final_action: json!(decision.action).as_str().unwrap().into(),
            log_file,
        };
        Ok(DecisionResponse {
            ok: true,
            identity: r.identity,
            decision,
            fallback: failure.is_some(),
            error: failure,
            debug,
        })
    }
}
