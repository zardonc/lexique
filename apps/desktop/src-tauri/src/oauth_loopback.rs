use crate::cloud_error::CloudError;
use reqwest::Url;
use std::collections::BTreeMap;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use zeroize::Zeroizing;

pub(crate) type CallbackQuery = BTreeMap<String, Zeroizing<String>>;

pub(crate) async fn open_browser(url: String) -> Result<(), CloudError> {
    tokio::task::spawn_blocking(move || {
        crate::dictionary_links::open(&url).map_err(|_| CloudError::BrowserUnavailable)
    })
    .await
    .map_err(|_| CloudError::BrowserUnavailable)?
}

pub(crate) async fn receive(
    listener: &TcpListener,
    validate: impl Fn(&[u8]) -> Result<Zeroizing<String>, CloudError>,
) -> Result<Zeroizing<String>, CloudError> {
    let (mut socket, address) = listener.accept().await.map_err(|_| CloudError::Transport)?;
    if !address.ip().is_loopback() {
        return Err(CloudError::CallbackRejected);
    }
    let mut request = Zeroizing::new(Vec::new());
    loop {
        let mut chunk = [0; 1024];
        let count = socket
            .read(&mut chunk)
            .await
            .map_err(|_| CloudError::Transport)?;
        if count == 0 || request.len() + count > 8192 {
            return Err(CloudError::CallbackRejected);
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|part| part == b"\r\n\r\n") {
            break;
        }
    }
    let result = validate(&request);
    let (status, text) = if result.is_ok() {
        ("200 OK", "Authorization received. You may close this tab.")
    } else {
        ("400 Bad Request", "Authorization callback rejected.")
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    socket
        .write_all(response.as_bytes())
        .await
        .map_err(|_| CloudError::Transport)?;
    result
}

pub(crate) fn validate_request(
    request: &[u8],
    redirect_uri: &str,
    state: &str,
) -> Result<CallbackQuery, CloudError> {
    let request = std::str::from_utf8(request).map_err(|_| CloudError::CallbackRejected)?;
    let mut lines = request.lines();
    let first: Vec<_> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    if first.len() != 3
        || first[0] != "GET"
        || first[2] != "HTTP/1.1"
        || !first[1].starts_with("/oauth/callback?")
    {
        return Err(CloudError::CallbackRejected);
    }
    let redirect = Url::parse(redirect_uri).map_err(|_| CloudError::CallbackRejected)?;
    let hosts: Vec<_> = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case("host").then_some(value.trim())
        })
        .collect();
    let host = format!(
        "{}:{}",
        redirect.host_str().ok_or(CloudError::CallbackRejected)?,
        redirect.port().ok_or(CloudError::CallbackRejected)?
    );
    if hosts != [host.as_str()] {
        return Err(CloudError::CallbackRejected);
    }
    let mut query = BTreeMap::new();
    for (key, value) in form_urlencoded::parse(first[1]["/oauth/callback?".len()..].as_bytes()) {
        if query
            .insert(key.into_owned(), Zeroizing::new(value.into_owned()))
            .is_some()
        {
            return Err(CloudError::CallbackRejected);
        }
    }
    if query.get("state").map(|state| state.as_str()) != Some(state) {
        return Err(CloudError::CallbackRejected);
    }
    Ok(query)
}

pub(crate) fn authorization_code(
    query: &mut CallbackQuery,
) -> Result<Zeroizing<String>, CloudError> {
    query
        .remove("code")
        .filter(|code| {
            !code.is_empty() && code.len() <= 4096 && !code.chars().any(char::is_control)
        })
        .ok_or(CloudError::CallbackRejected)
}
