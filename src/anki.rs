use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;

const ANKI_CONNECT_URL: &str = "http://localhost:8765";

#[derive(Debug, Serialize)]
struct AnkiRequest<T> {
    action: String,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<T>,
}

#[derive(Debug, Deserialize)]
struct AnkiResponse<T> {
    result: Option<T>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct NoteParams {
    note: Note,
}

#[derive(Debug, Serialize)]
struct Note {
    #[serde(rename = "deckName")]
    deck_name: String,
    #[serde(rename = "modelName")]
    model_name: String,
    fields: serde_json::Value,
    tags: Vec<String>,
}

/// Get list of all deck names from Anki
pub fn get_deck_names() -> Result<Vec<String>> {
    let request = AnkiRequest::<()> {
        action: "deckNames".to_string(),
        version: 6,
        params: None,
    };

    let client = reqwest::blocking::Client::new();
    let response = client
        .post(ANKI_CONNECT_URL)
        .json(&request)
        .send()?;

    let anki_response: AnkiResponse<Vec<String>> = response.json()?;

    if let Some(error) = anki_response.error {
        return Err(anyhow::anyhow!("Anki-Connect error: {}", error));
    }

    anki_response
        .result
        .ok_or_else(|| anyhow::anyhow!("No result from Anki-Connect"))
}

/// Add a note (flashcard) to Anki
/// Returns the note ID on success
pub fn add_note(
    deck_name: &str,
    front: &str,
    back: &str,
    tags: Vec<String>,
) -> Result<i64> {
    let note = Note {
        deck_name: deck_name.to_string(),
        model_name: "Basic (and reversed card)".to_string(),
        fields: json!({
            "Front": front,
            "Back": back,
        }),
        tags,
    };

    let request = AnkiRequest {
        action: "addNote".to_string(),
        version: 6,
        params: Some(NoteParams { note }),
    };

    let client = reqwest::blocking::Client::new();
    let response = client
        .post(ANKI_CONNECT_URL)
        .json(&request)
        .send()?;

    let anki_response: AnkiResponse<i64> = response.json()?;

    if let Some(error) = anki_response.error {
        return Err(anyhow::anyhow!("Anki-Connect error: {}", error));
    }

    anki_response
        .result
        .ok_or_else(|| anyhow::anyhow!("No result from Anki-Connect"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // Only run when Anki is running
    fn test_get_deck_names() {
        let decks = get_deck_names().unwrap();
        assert!(!decks.is_empty());
    }

    #[test]
    #[ignore] // Only run when Anki is running
    fn test_add_note() {
        let note_id = add_note(
            "Default",
            "Test Front",
            "Test Back",
            vec!["test".to_string()],
        )
        .unwrap();
        assert!(note_id > 0);
    }
}
