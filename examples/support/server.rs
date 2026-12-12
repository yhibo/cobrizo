//! One HTTP/1.1 request per connection, using only synthetic loopback data.
use std::{collections::HashMap, io, time::Duration};

use cobrizo::{Client, IdempotencyKey};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    task::JoinHandle,
    time::timeout,
};

/// A single exchange in the order the example must perform it.
pub struct Step {
    request_line: String,
    key: Option<IdempotencyKey>,
    body: Vec<u8>,
    response: Option<Value>,
}

impl Step {
    /// Expect the exact encoded target, including any query string.
    pub fn get(target: &str, response: Value) -> Self {
        Self {
            request_line: format!("GET {target} HTTP/1.1"),
            key: None,
            body: Vec::new(),
            response: Some(response),
        }
    }

    /// With `None`, lose the response only after receiving the entire write.
    pub fn post(
        target: &str,
        key: &IdempotencyKey,
        body: Vec<u8>,
        response: Option<Value>,
    ) -> Self {
        Self {
            request_line: format!("POST {target} HTTP/1.1"),
            key: Some(key.clone()),
            body,
            response,
        }
    }

    fn check_headers(&self, head: &str) -> io::Result<()> {
        let mut lines = head.split("\r\n");
        if lines.next() != Some(self.request_line.as_str()) {
            return Err(io::Error::other("unexpected fixture method or target"));
        }
        let mut headers = HashMap::new();
        for line in lines {
            let (name, value) = line.split_once(':').ok_or_else(invalid_headers)?;
            if name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                || value.contains(['\r', '\n'])
                || headers
                    .insert(name.to_ascii_lowercase(), value.trim_matches([' ', '\t']))
                    .is_some()
            {
                return Err(invalid_headers());
            }
        }
        // Determine the allocation from the fixture, never from the peer.
        if headers.get("authorization").copied() != Some("Bearer fixture")
            || headers.get("x-idempotency-key").copied()
                != self.key.as_ref().map(IdempotencyKey::as_str)
            || headers.contains_key("transfer-encoding")
            || self.body.len() > 1024 * 1024
            || headers.get("content-length").map_or("0", |s| *s) != self.body.len().to_string()
        {
            return Err(invalid_headers());
        }
        Ok(())
    }

    async fn serve(self, listener: &TcpListener) -> io::Result<()> {
        let (mut stream, _) = listener.accept().await?;
        let mut reader = BufReader::new(&mut stream);
        let mut limited = (&mut reader).take(16 * 1024);
        let mut head = String::new();
        loop {
            if limited.read_line(&mut head).await? == 0 {
                return Err(invalid_headers());
            }
            if let Some(headers) = head.strip_suffix("\r\n\r\n") {
                self.check_headers(headers)?;
                break;
            }
        }
        let mut body = vec![0; self.body.len()];
        reader.read_exact(&mut body).await?;
        if body != self.body || !reader.buffer().is_empty() {
            return Err(io::Error::other("unexpected fixture body"));
        }
        if let Some(response) = self.response {
            let status = if self.request_line == "POST /v1/orders HTTP/1.1" {
                "201 Created"
            } else {
                "200 OK"
            };
            let json = serde_json::to_string(&response)?;
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{json}",
                json.len()
            );
            stream.write_all(reply.as_bytes()).await?;
        }
        Ok(())
    }
}

fn invalid_headers() -> io::Error {
    io::Error::other("unexpected or incomplete fixture headers")
}

/// Await the returned task to check that every exchange took place.
pub async fn simulate(steps: Vec<Step>) -> io::Result<(Client, JoinHandle<io::Result<()>>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let client = Client::loopback(listener.local_addr()?).map_err(io::Error::other)?;
    let server = tokio::spawn(async move {
        for step in steps {
            timeout(Duration::from_secs(5), step.serve(&listener)).await??;
        }
        Ok(())
    });
    Ok((client, server))
}
