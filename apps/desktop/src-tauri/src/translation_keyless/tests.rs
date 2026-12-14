use super::*;

struct FlatteningAdapter(usize);

impl Adapter for FlatteningAdapter {
    fn chunk_limit(&self) -> usize {
        self.0
    }

    async fn request(
        &self,
        text: &str,
        _source: &str,
        _target: &str,
    ) -> Result<ChunkTranslation, &'static str> {
        Ok(ChunkTranslation {
            text: text.replace(['\r', '\n'], " ").to_uppercase(),
            detected_source: "fr".into(),
        })
    }
}

#[tokio::test]
async fn preserves_line_breaks_when_service_flattens_them() {
    for limit in [1_000, 4_000] {
        let mut deltas = Vec::new();
        let result = translate(
            &FlatteningAdapter(limit),
            "a\nb",
            "fr",
            "en",
            |text, _, _| {
                deltas.push(text.to_string());
            },
        )
        .await
        .unwrap();
        assert_eq!(result.text, "A\nB");
        assert_eq!(deltas, ["A\n", "B"]);
    }
}

#[tokio::test]
async fn preserves_paragraphs_whitespace_and_line_endings_across_chunk_limits() {
    for limit in [1_000, 4_000] {
        for input in [
            "a\rb".into(),
            "a\r\nb".into(),
            "\n \ta\n\n \tb\r\n \tc\r d\n\t".into(),
            format!("{}\r\n \t{}\n", "é".repeat(limit + 1), "b".repeat(120)),
        ] {
            let mut deltas = Vec::new();
            let result = translate(
                &FlatteningAdapter(limit),
                &input,
                "fr",
                "en",
                |text, _, _| {
                    deltas.push(text.to_string());
                },
            )
            .await
            .unwrap();
            assert_eq!(result.text, input.to_uppercase());
            assert_eq!(deltas.concat(), result.text);
            assert!(
                chunks(input.trim_start_matches(char::is_whitespace), limit)
                    .iter()
                    .all(|chunk| !chunk.text.contains(['\r', '\n'])
                        && chunk.text.chars().count() <= limit)
            );
        }
    }
}
