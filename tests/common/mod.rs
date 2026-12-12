use mercadopago::Client;
use std::{collections::HashMap, net::TcpListener};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    sync::oneshot,
};

pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}
pub async fn read(stream: &mut TcpStream) -> Request {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let mut parts = line.split_ascii_whitespace();
    let method = parts.next().unwrap().to_owned();
    let target = parts.next().unwrap().to_owned();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        reader.read_line(&mut line).await.unwrap();
        if line.trim().is_empty() {
            break;
        }
        let (k, v) = line.split_once(':').unwrap();
        headers.insert(k.to_lowercase(), v.trim().to_owned());
    }
    let len = headers
        .get("content-length")
        .map_or(0, |s| s.parse().unwrap());
    let mut body = vec![0; len];
    reader.read_exact(&mut body).await.unwrap();
    Request {
        method,
        target,
        headers,
        body: String::from_utf8(body).unwrap(),
    }
}
pub fn listener() -> (Client, tokio::net::TcpListener) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    (
        Client::loopback(socket.local_addr().unwrap()).unwrap(),
        tokio::net::TcpListener::from_std(socket).unwrap(),
    )
}
pub fn mock(status: u16, response: &str) -> (Client, oneshot::Receiver<Request>) {
    let (client, listener) = listener();
    let (tx, rx) = oneshot::channel();
    let raw = format!(
        "HTTP/1.1 {status} Fixture\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{response}",
        response.len()
    );
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = tx.send(read(&mut stream).await);
        let _ = stream.write_all(raw.as_bytes()).await;
    });
    (client, rx)
}
