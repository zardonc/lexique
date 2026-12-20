use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

pub(crate) fn hold_clock_for_io() -> std::sync::mpsc::Sender<()> {
    let (release, wait) = std::sync::mpsc::channel();
    // A blocking task keeps paused Tokio time stationary while real sockets are pending.
    tokio::task::spawn_blocking(move || {
        let _ = wait.recv();
    });
    release
}

pub(crate) async fn finish_response(socket: &mut tokio::net::TcpStream) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    socket.shutdown().await.unwrap();
    // Keep the clock held until the client consumes the response or rejects it and closes.
    match socket.read(&mut [0]).await {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::ConnectionReset
            ) => {}
        result => panic!("Unexpected data after the complete HTTP request: {result:?}"),
    }
}

pub(crate) struct Request {
    pub headers: String,
    pub form: BTreeMap<String, String>,
    pub body: String,
}

pub(crate) struct Reply {
    pub status: &'static str,
    pub body: String,
    pub headers: String,
    pub release: Option<std::sync::mpsc::Receiver<()>>,
}

pub(crate) struct Server {
    pub endpoint: String,
    pub worker: tokio::task::JoinHandle<Vec<Request>>,
    pub observed: tokio::sync::mpsc::UnboundedReceiver<()>,
}

impl Server {
    pub fn new(path: &str, replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}{path}", listener.local_addr().unwrap());
        let (observed, observations) = tokio::sync::mpsc::unbounded_channel();
        let worker = tokio::task::spawn_blocking(move || {
            let mut requests = Vec::new();
            for reply in replies {
                let deadline = Instant::now() + Duration::from_secs(3);
                let mut socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            if Instant::now() >= deadline {
                                return requests;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("Loopback accept: {error}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let count = socket.read(&mut buffer).unwrap();
                    assert!(count > 0, "Incomplete loopback request");
                    bytes.extend_from_slice(&buffer[..count]);
                    let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") else {
                        continue;
                    };
                    let headers = String::from_utf8(bytes[..end].to_vec()).unwrap();
                    let length: usize = headers
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|value| value.parse().unwrap())
                        })
                        .unwrap_or(0);
                    if bytes.len() < end + 4 + length {
                        continue;
                    }
                    let form = form_urlencoded::parse(&bytes[end + 4..end + 4 + length])
                        .into_owned()
                        .collect();
                    let body =
                        String::from_utf8(bytes[end + 4..end + 4 + length].to_vec()).unwrap();
                    requests.push(Request {
                        headers,
                        form,
                        body,
                    });
                    let _ = observed.send(());
                    break;
                }
                if let Some(release) = reply.release {
                    release.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                let _ = write!(
                    socket,
                    "HTTP/1.1 {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.status,
                    reply.headers,
                    reply.body.len(),
                    reply.body
                );
            }
            requests
        });
        Self {
            endpoint,
            worker,
            observed: observations,
        }
    }
}
