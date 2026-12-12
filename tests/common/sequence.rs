//! Serve exactly the expected number of responses on one local endpoint.
use crate::common::{self, Request};
use std::time::Duration;
use tokio::{io::AsyncWriteExt, net::TcpListener};

pub async fn serve(listener: TcpListener, replies: Vec<(u16, String)>) -> Vec<Request> {
    let mut requests = Vec::with_capacity(replies.len());
    for (status, body) in replies {
        let (mut stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
            .await
            .expect("missing request")
            .unwrap();
        requests.push(common::read(&mut stream).await);
        let response = format!(
            "HTTP/1.1 {status} Fixture\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    }
    requests
}
