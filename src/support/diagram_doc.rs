use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::collections::HashMap;

use serde_json::{Map, Value};
use yrs::types::ToJson;
use yrs::updates::decoder::Decode;
use yrs::{Any, Doc, GetString, Map as _, OffsetKind, Options, ReadTxn, StateVector, Text, Transact, Update};

pub const SAMPLE_DBML: &str = r#"Table users {
  id integer [pk, increment]
  name varchar
  email varchar [unique]
  created_at timestamp
}

Table posts {
  id integer [pk, increment]
  user_id integer [ref: > users.id]
  title varchar
  body text
  created_at timestamp
}
"#;

pub const SAMPLE_MERMAID: &str = r#"flowchart LR
    signup[User signs up] --> verify{Email verified?}
    verify -- yes --> welcome[Show the dashboard]
    verify -- no --> remind[Send a reminder]
    remind --> verify
"#;

/// A diagram's collaborative document: `Y.Text("dbml")`, `Y.Map("positions")` and `Y.Map("canvas")` (frames and notes).
pub struct DiagramDoc {
    doc: Doc,
}

impl DiagramDoc {
    pub fn load(state: &str) -> laravel::Result<Self> {
        let doc = Doc::with_options(Options {
            offset_kind: OffsetKind::Utf16,
            ..Options::default()
        });

        if !state.is_empty() {
            let bytes = decode(state)?;
            let update = Update::decode_v1(&bytes).map_err(invalid_state)?;
            doc.transact_mut().apply_update(update).map_err(invalid_state)?;
        }

        Ok(Self { doc })
    }

    pub fn with_dbml(dbml: &str) -> laravel::Result<Self> {
        let doc = Self::load("")?;
        doc.replace_dbml(dbml);

        Ok(doc)
    }

    pub fn state(&self) -> String {
        STANDARD.encode(self.doc.transact().encode_state_as_update_v1(&StateVector::default()))
    }

    pub fn dbml(&self) -> String {
        let text = self.doc.get_or_insert_text("dbml");
        text.get_string(&self.doc.transact())
    }

    pub fn positions(&self) -> Value {
        self.map_json("positions")
    }

    /// Frames and sticky notes by id: `{ kind, x, y, width, height, text, color }`.
    pub fn canvas(&self) -> Value {
        self.map_json("canvas")
    }

    fn map_json(&self, name: &str) -> Value {
        let map = self.doc.get_or_insert_map(name);
        let txn = self.doc.transact();

        let entries: Map<String, Value> = map
            .iter(&txn)
            .map(|(key, value)| {
                let json = serde_json::to_value(value.to_json(&txn)).unwrap_or(Value::Null);
                (key.to_string(), json)
            })
            .collect();

        Value::Object(entries)
    }

    /// Applies a client update and returns whether it changed anything.
    pub fn apply(&self, update: &[u8]) -> laravel::Result<()> {
        let update = Update::decode_v1(update).map_err(invalid_state)?;
        self.doc.transact_mut().apply_update(update).map_err(invalid_state)
    }

    /// Replaces the DBML text and returns the update to broadcast.
    pub fn replace_dbml(&self, dbml: &str) -> Vec<u8> {
        let text = self.doc.get_or_insert_text("dbml");
        let mut txn = self.doc.transact_mut();

        let len = text.len(&txn);
        text.remove_range(&mut txn, 0, len);
        text.insert(&mut txn, 0, dbml);

        txn.encode_update_v1()
    }

    /// Replaces `old` with `new` when `old` occurs exactly once, returning the update to broadcast.
    pub fn edit_dbml(&self, old: &str, new: &str) -> Result<Vec<u8>, String> {
        let current = self.dbml();

        let matches = if old.is_empty() {
            0
        } else {
            current.matches(old).count()
        };
        if matches != 1 {
            return Err(format!(
                "old_text must occur exactly once in the DBML, found {matches} occurrences"
            ));
        }

        let byte_index = current.find(old).unwrap_or_default();
        let index = utf16_len(&current[..byte_index]);

        let text = self.doc.get_or_insert_text("dbml");
        let mut txn = self.doc.transact_mut();
        text.remove_range(&mut txn, index, utf16_len(old));
        text.insert(&mut txn, index, new);

        Ok(txn.encode_update_v1())
    }

    /// Replaces the DBML and every table position in one transaction, returning the update to broadcast.
    pub fn restore(&self, dbml: &str, positions: &Value) -> Vec<u8> {
        let text = self.doc.get_or_insert_text("dbml");
        let map = self.doc.get_or_insert_map("positions");
        let mut txn = self.doc.transact_mut();

        let len = text.len(&txn);
        text.remove_range(&mut txn, 0, len);
        text.insert(&mut txn, 0, dbml);

        map.clear(&mut txn);
        for (table, position) in positions.as_object().into_iter().flatten() {
            let coordinate = |axis: &str| Any::from(position[axis].as_f64().unwrap_or_default());
            map.insert(
                &mut txn,
                table.as_str(),
                Any::from(HashMap::from([
                    ("x".to_string(), coordinate("x")),
                    ("y".to_string(), coordinate("y")),
                ])),
            );
        }

        txn.encode_update_v1()
    }

    pub fn set_position(&self, table: &str, x: f64, y: f64) -> Vec<u8> {
        self.set_positions(&[(table.to_string(), x, y)])
    }

    pub fn set_positions(&self, moves: &[(String, f64, f64)]) -> Vec<u8> {
        let positions = self.doc.get_or_insert_map("positions");
        let mut txn = self.doc.transact_mut();

        for (table, x, y) in moves {
            positions.insert(
                &mut txn,
                table.as_str(),
                Any::from(HashMap::from([
                    ("x".to_string(), Any::from(x.round())),
                    ("y".to_string(), Any::from(y.round())),
                ])),
            );
        }

        txn.encode_update_v1()
    }

    /// Writes whole canvas items (already validated, see `canvas_item`) and removes `deleted`, in one transaction.
    pub fn set_canvas(&self, items: &[(String, Value)], deleted: &[String]) -> Vec<u8> {
        let canvas = self.doc.get_or_insert_map("canvas");
        let mut txn = self.doc.transact_mut();

        for (id, item) in items {
            let fields = item
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| {
                    let any = match value {
                        Value::Number(n) => Any::from(n.as_f64().unwrap_or_default().round()),
                        other => Any::from(other.as_str().unwrap_or_default().to_string()),
                    };
                    (key.clone(), any)
                })
                .collect::<HashMap<_, _>>();
            canvas.insert(&mut txn, id.as_str(), Any::from(fields));
        }
        for id in deleted {
            canvas.remove(&mut txn, id);
        }

        txn.encode_update_v1()
    }
}

pub fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub fn decode(value: &str) -> laravel::Result<Vec<u8>> {
    STANDARD.decode(value).map_err(invalid_state)
}

fn utf16_len(value: &str) -> u32 {
    value.encode_utf16().count() as u32
}

fn invalid_state(error: impl std::fmt::Display) -> laravel::Error {
    laravel::abort_with(422, format!("Invalid document update: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_round_trip_through_state() {
        let doc = DiagramDoc::with_dbml("Table a {\n  id int\n}\n").unwrap();

        doc.edit_dbml("id int", "id bigint").unwrap();
        doc.set_position("a", 10.0, 20.0);

        let reloaded = DiagramDoc::load(&doc.state()).unwrap();
        assert_eq!(reloaded.dbml(), "Table a {\n  id bigint\n}\n");
        assert_eq!(reloaded.positions()["a"]["x"], 10.0);

        assert!(reloaded.edit_dbml("missing", "x").is_err());
    }

    #[test]
    fn restore_replaces_text_and_positions() {
        let doc = DiagramDoc::with_dbml("Table a {}").unwrap();
        doc.set_position("a", 1.0, 2.0);
        let client = DiagramDoc::load(&doc.state()).unwrap();

        let update = doc.restore("Table b {}", &serde_json::json!({ "b": { "x": 5, "y": 6 } }));
        client.apply(&update).unwrap();

        assert_eq!(client.dbml(), "Table b {}");
        let positions = client.positions();
        assert_eq!(positions.as_object().unwrap().len(), 1);
        assert_eq!(positions["b"]["x"].as_f64(), Some(5.0));
        assert_eq!(positions["b"]["y"].as_f64(), Some(6.0));
    }

    #[test]
    fn canvas_items_round_trip() {
        let doc = DiagramDoc::with_dbml("Table a {}").unwrap();
        let note = serde_json::json!({ "kind": "note", "x": 1.4, "y": 2, "width": 200, "height": 140, "text": "Hi", "color": "pink" });
        doc.set_canvas(
            &[
                ("n1".into(), note),
                ("n2".into(), serde_json::json!({ "kind": "frame" })),
            ],
            &[],
        );
        doc.set_canvas(&[], &["n2".into()]);

        let canvas = DiagramDoc::load(&doc.state()).unwrap().canvas();
        assert_eq!(canvas.as_object().unwrap().len(), 1);
        assert_eq!(canvas["n1"]["x"].as_f64(), Some(1.0));
        assert_eq!(canvas["n1"]["text"], "Hi");
    }

    #[test]
    fn remote_updates_merge() {
        let server = DiagramDoc::with_dbml("Table a {}").unwrap();
        let client = DiagramDoc::load(&server.state()).unwrap();

        let update = client.edit_dbml(" a ", " émoji_b ").unwrap();
        server.apply(&update).unwrap();

        assert_eq!(server.dbml(), "Table émoji_b {}");
    }
}
