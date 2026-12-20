use serde::Deserialize;
use std::io::{self, BufRead};
#[derive(Deserialize)]
struct Request {
    entry: u32,
    input: Input,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Json(String),
    Bytes(Vec<u8>),
}
fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let request: Request = serde_json::from_str(&line?).map_err(io::Error::other)?;
        let bytes = match request.input {
            Input::Json(text) => text.into_bytes(),
            Input::Bytes(bytes) => bytes,
        };
        println!(
            "{}",
            String::from_utf8(lexique_core::json::execute_json(request.entry, &bytes))
                .map_err(io::Error::other)?
        );
    }
    Ok(())
}
