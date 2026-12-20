use serde::Deserialize;
use std::io::{self, BufRead};
#[derive(Deserialize)]
struct Request {
    entry: u32,
    input: String,
}
fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let request: Request = serde_json::from_str(&line?).map_err(io::Error::other)?;
        println!(
            "{}",
            String::from_utf8(lexique_core::json::execute_json(
                request.entry,
                request.input.as_bytes()
            ))
            .map_err(io::Error::other)?
        );
    }
    Ok(())
}
