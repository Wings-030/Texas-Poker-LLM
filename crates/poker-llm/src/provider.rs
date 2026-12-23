use super::*;
use reqwest::{Client, Url};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => !matches!(
            ip.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (0x2000..=0x3fff).contains(&a)
                && !matches!(
                    (a, b),
                    (0x2001, 0..=0x1ff | 0xdb8) | (0x2002, _) | (0x3fff, 0..=0xfff)
                )
        }
    }
}
fn validate(addrs: &[SocketAddr], private: bool) -> Result<()> {
    if addrs.is_empty() || (!private && addrs.iter().any(|a| !public(a.ip()))) {
        return Err(error("BLOCKED_API_ADDRESS", 400));
    }
    Ok(())
}
fn endpoint(base: &str, suffix: &str) -> Result<Url> {
    let invalid = || error("INVALID_BASE_URL", 400);
    let mut url = Url::parse(base.trim()).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid());
    }
    url.set_query(None);
    url.set_fragment(None);
    let path = url.path().trim_end_matches('/');
    let version = if path.to_ascii_lowercase().ends_with("/v1") {
        ""
    } else {
        "/v1"
    };
    url.set_path(&format!("{path}{version}/{suffix}"));
    Ok(url)
}
pub fn body(s: &Settings, messages: &[Message], stream: Option<bool>, params: &Object) -> Value {
    let mut body = json!({"messages":messages,"model":s.model,"stream":stream.unwrap_or(s.stream),"temperature":s.temperature,"top_p":s.top_p,"max_tokens":s.max_tokens,"reasoning_effort":s.reasoning_effort});
    let fields = body.as_object_mut().unwrap();
    fields.extend(s.custom_parameters.clone());
    fields.extend(params.clone());
    fields.retain(|_, v| !v.is_null() && v != "");
    body
}
#[derive(Clone, Copy, Default)]
pub struct Provider {
    pub allow_private: bool,
}
impl Provider {
    async fn once(
        &self,
        c: &BackendConfigInput,
        url: Url,
        body: Option<&Value>,
        emit: &mut impl FnMut(&str),
    ) -> Result<Completion> {
        let host = url.host_str().unwrap().trim_matches(['[', ']']);
        let port = url.port_or_known_default().unwrap();
        let addresses: Vec<_> = tokio::net::lookup_host((host, port))
            .await
            .map_err(|_| error("DNS_ERROR", 502))?
            .collect();
        validate(&addresses, self.allow_private)?;
        // Pin the validated set on a fresh client. Keep the URL hostname for SNI and certificate verification.
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(host, &addresses)
            .build()
            .map_err(|_| error("NETWORK_ERROR", 502))?;
        let mut req = if let Some(payload) = body {
            client.post(url).json(payload)
        } else {
            client.get(url)
        };
        let mut headers = reqwest::header::HeaderMap::new();
        if let Some(key) = &c.api_key {
            headers.insert(
                "authorization",
                format!("Bearer {key}")
                    .parse()
                    .map_err(|_| error("INVALID_API_KEY", 400))?,
            );
        }
        for (k, v) in &c.settings.custom_headers {
            let name = reqwest::header::HeaderName::from_bytes(k.as_bytes())
                .map_err(|_| error("INVALID_CONFIG", 400))?;
            if matches!(
                name.as_str(),
                "host"
                    | "content-length"
                    | "connection"
                    | "transfer-encoding"
                    | "proxy-authorization"
                    | "upgrade"
                    | "x-poker-client-token"
            ) {
                continue;
            }
            if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                headers.insert(name, s.parse().map_err(|_| error("INVALID_CONFIG", 400))?);
            }
        }
        req = req.headers(headers);
        let mut res = req.send().await.map_err(|e| {
            error(
                if e.is_connect() {
                    "CONNECTION_REFUSED"
                } else {
                    "NETWORK_ERROR"
                },
                502,
            )
        })?;
        let code = res.status().as_u16();
        if res.status().is_redirection() {
            return Err(error("INVALID_BASE_URL", 400));
        }
        if !res.status().is_success() {
            let kind = match code {
                401 | 403 => "INVALID_API_KEY",
                402 => "INSUFFICIENT_QUOTA",
                404 => "MODEL_NOT_FOUND",
                429 => "RATE_LIMITED",
                _ => "PROVIDER_ERROR",
            };
            return Err(error(kind, code));
        }
        let stream = body.is_some()
            && res
                .headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|h| h.starts_with("text/event-stream"));
        let mut events = stream::Events::default();
        let mut buf = vec![];
        let mut size = 0;
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|_| error("STREAM_INTERRUPTED", 502))?
        {
            size += chunk.len();
            if size > 8 * 1024 * 1024 {
                return Err(error("INVALID_RESPONSE", 502));
            }
            if stream {
                events.feed(&chunk, emit)?;
                if events.result.done {
                    break;
                }
            } else {
                buf.extend_from_slice(&chunk)
            }
        }
        if stream {
            events.feed(b"\n\n", emit)?;
            if !events.result.done && !events.result.finished {
                return Err(error("STREAM_INTERRUPTED", 502));
            }
        } else {
            let value = serde_json::from_slice(&buf).map_err(|_| error("INVALID_RESPONSE", 502))?;
            if body.is_none() {
                events.result.events.push(value);
                return Ok(events.result);
            }
            events.result.add(value, emit);
        }
        if events.result.content.is_empty() && events.result.reasoning.is_empty() {
            return Err(error("INVALID_RESPONSE", 502));
        }
        Ok(events.result)
    }

    pub async fn send(
        &self,
        c: &BackendConfigInput,
        body: Option<&Value>,
        token: &CancellationToken,
        mut emit: impl FnMut(&str),
    ) -> Result<Completion> {
        let s = &c.settings;
        if s.api_base_url.is_empty() || body.is_some() && s.model.is_empty() {
            return Err(error("CONFIG_MISSING", 400));
        }
        let url = endpoint(
            &s.api_base_url,
            if body.is_some() {
                "chat/completions"
            } else {
                "models"
            },
        )?;
        let work = async {
            let mut retries = 0;
            loop {
                emit(if retries == 0 {
                    "requesting"
                } else {
                    "retrying"
                });
                let result = tokio::time::timeout(
                    Duration::from_millis(s.timeout_ms),
                    self.once(c, url.clone(), body, &mut emit),
                )
                .await;
                let mut e = match result {
                    Ok(Ok(v)) => return Ok(v),
                    Ok(Err(e)) => e,
                    Err(_) => error("REQUEST_TIMEOUT", 504),
                };
                e.retry_count = Some(retries);
                let retry = matches!(
                    e.kind.as_str(),
                    "NETWORK_ERROR"
                        | "CONNECTION_REFUSED"
                        | "DNS_ERROR"
                        | "STREAM_INTERRUPTED"
                        | "RATE_LIMITED"
                ) || e.kind == "PROVIDER_ERROR"
                    && matches!(e.http_status, Some(500 | 502 | 503 | 504));
                if !retry || retries >= s.max_retries {
                    if e.kind == "PROVIDER_ERROR" && e.http_status >= Some(500) {
                        e.http_status = Some(502)
                    }
                    return Err(e);
                }
                retries += 1;
                tokio::time::sleep(Duration::from_millis(
                    s.retry_delay_ms.saturating_mul(retries as u64),
                ))
                .await;
            }
        };
        tokio::select! {biased; _=token.cancelled()=>Err(error("REQUEST_CANCELLED",499)),r=work=>r}
    }
    pub async fn models(&self, c: &BackendConfigInput) -> Result<Vec<String>> {
        let result = self
            .send(c, None, &CancellationToken::new(), |_| {})
            .await?;
        let v = &result.events[0];
        let rows = [v, &v["data"], &v["items"], &v["models"]]
            .into_iter()
            .find_map(Value::as_array)
            .ok_or_else(|| error("INVALID_RESPONSE", 502))?;
        let mut names: Vec<String> = rows
            .iter()
            .filter_map(|item| {
                [item, &item["id"], &item["name"], &item["model"]]
                    .into_iter()
                    .find_map(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Err(error("INVALID_RESPONSE", 502));
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_policy() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "fe80::1",
            "2002:7f00:1::",
            "224.0.0.2",
            "2001:db8::1",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}")
        }
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "2606:4700:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(public(ip.parse().unwrap()))
        }
        for ip in [
            "198.18.0.1:443",
            "198.19.255.254:443",
            "192.168.1.1:8080",
            "127.0.0.1:3999",
        ] {
            let addresses = [ip.parse().unwrap()];
            assert_eq!(
                validate(&addresses, false).unwrap_err().kind,
                "BLOCKED_API_ADDRESS"
            );
            assert!(validate(&addresses, true).is_ok());
        }
        assert!(validate(&[], true).is_err());
        let mixed = [
            "8.8.8.8:80".parse().unwrap(),
            "127.0.0.1:80".parse().unwrap(),
        ];
        assert_eq!(
            validate(&mixed, false).unwrap_err().kind,
            "BLOCKED_API_ADDRESS"
        );
        assert!(validate(&mixed[..1], false).is_ok());
        assert_eq!(
            endpoint("https://example.com/api/v1/?x=1", "models")
                .unwrap()
                .as_str(),
            "https://example.com/api/v1/models"
        );
    }
    #[test]
    fn fragmented_stream() {
        let mut s = stream::Events::default();
        let delta="data: {\"choices\":[{\"delta\":{\"content\":\"0\",\"reasoning_content\":\"哈\"}}]}\r\n\r\n";
        for b in delta.repeat(2).bytes() {
            s.feed(&[b], &mut |_| {}).unwrap()
        }
        assert_eq!(s.result.content, "00");
        assert_eq!(s.result.reasoning, "哈哈");
        s.feed(
            b"data: {\"choices\":[{\"message\":{\"content\":\"001\"}}]}\n\ndata: [DONE]\n\n",
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(s.result.content, "001");
        assert!(s.result.done);
    }
    #[tokio::test]
    async fn mock_matrix() {
        let (addr, task) = poker_mock_provider::spawn().await.unwrap();
        let mut c = BackendConfigInput::default();
        c.settings.api_base_url = format!("http://{addr}");
        c.settings.max_retries = 2;
        c.settings.retry_delay_ms = 1;
        assert_eq!(
            Provider::default().models(&c).await.unwrap_err().kind,
            "BLOCKED_API_ADDRESS"
        );
        let provider = Provider {
            allow_private: true,
        };
        assert!(provider
            .models(&c)
            .await
            .unwrap()
            .contains(&"mock-stream".into()));
        let token = CancellationToken::new();
        for (model, kind, n) in [
            ("401", "INVALID_API_KEY", 1),
            ("404", "MODEL_NOT_FOUND", 1),
            ("429", "RATE_LIMITED", 3),
            ("500", "PROVIDER_ERROR", 3),
            ("disconnect", "STREAM_INTERRUPTED", 3),
            ("garbled", "INVALID_RESPONSE", 1),
            ("redirect", "INVALID_BASE_URL", 1),
            ("timeout", "REQUEST_TIMEOUT", 1),
        ] {
            c.settings.model = format!("mock-{model}");
            c.settings.timeout_ms = if model == "timeout" { 50 } else { 2000 };
            let mut count = 0;
            let result = provider
                .send(
                    &c,
                    Some(&body(&c.settings, &[], None, &Object::new())),
                    &token,
                    |s| {
                        if matches!(s, "requesting" | "retrying") {
                            count += 1
                        }
                    },
                )
                .await;
            assert_eq!(result.err().unwrap().kind, kind);
            assert_eq!(count, n);
        }
        c.settings.timeout_ms = 2000;
        for model in ["normal", "markdown", "reasoning", "stream", "no-done"] {
            c.settings.model = format!("mock-{model}");
            let result = provider
                .send(
                    &c,
                    Some(&body(
                        &c.settings,
                        &[],
                        Some(model != "normal"),
                        &Object::new(),
                    )),
                    &token,
                    |_| {},
                )
                .await
                .unwrap();
            assert!(result.content.contains("\"action\":\"check\""));
            if model == "reasoning" {
                assert_eq!(result.reasoning, "Private provider reasoning.")
            }
            assert_eq!(result.usage["total_tokens"], 30);
        }
        c.settings.model = "mock-429".into();
        c.settings.retry_delay_ms = 30000;
        let cancel = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cancel.cancel()
        });
        let result = tokio::time::timeout(
            Duration::from_secs(1),
            provider.send(
                &c,
                Some(&body(&c.settings, &[], None, &Object::new())),
                &token,
                |_| {},
            ),
        )
        .await
        .unwrap();
        assert_eq!(result.err().unwrap().kind, "REQUEST_CANCELLED");
        task.abort();
    }
}
