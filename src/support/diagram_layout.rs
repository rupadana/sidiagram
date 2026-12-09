//! Server-side table sizes and auto-arrange for MCP tools, which have no browser to measure or lay out in.

use std::collections::{HashMap, HashSet};

/// A table as the canvas draws it, keyed like the client (`schema.table` outside `public`).
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub name: String,
    pub width: f64,
    pub height: f64,
}

/// A table's name and top-left corner.
pub type Placement = (String, f64, f64);

const GAP_X: f64 = 120.0;
const GAP_Y: f64 = 40.0;

// ponytail: a line scanner, not a DBML parser; it covers `Table`, inline `ref:` and `Ref` lines/blocks.
// Swap in a real grammar if AI-arranged layouts start missing tables.
pub fn read(dbml: &str) -> (Vec<Table>, Vec<(String, String)>) {
    let mut tables = Vec::new();
    let mut aliases = HashMap::new();
    let mut refs = Vec::new();
    let mut current: Option<(String, usize, usize)> = None; // name, longest row, rows
    let mut depth = 0usize;
    let mut in_ref_block = false;

    for raw in dbml.lines() {
        let line = raw.split("//").next().unwrap_or_default().trim();
        let opens = line.matches('{').count();
        let closes = line.matches('}').count();
        let lower = line.to_ascii_lowercase();

        if depth == 0 && lower.starts_with("table ") {
            let head = line[6..].split(['{', '[']).next().unwrap_or_default();
            let mut words = head.split_whitespace();
            let name = key(words.next().unwrap_or_default());
            if let (Some(word), Some(alias)) = (words.next(), words.next())
                && word.eq_ignore_ascii_case("as")
            {
                aliases.insert(unquote(alias), name.clone());
            }
            current = Some((name.clone(), name.chars().count() + 4, 0));
        } else if depth == 0 && lower.starts_with("ref") {
            in_ref_block = opens > closes;
            if let Some(link) = line.split_once(':').map(|(_, rest)| rest).and_then(endpoints) {
                refs.push(link);
            }
        } else if in_ref_block && depth == 1 {
            refs.extend(endpoints(line));
        } else if let Some((table, longest, rows)) = current.as_mut()
            && depth == 1
            && !line.is_empty()
            && !line.starts_with('}')
            && !lower.starts_with("note")
            && !lower.starts_with("indexes")
        {
            let mut words = line.split_whitespace();
            let column = words.next().unwrap_or_default();
            let kind = words.next().unwrap_or_default();
            *longest = (*longest).max(column.chars().count() + kind.chars().count());
            *rows += 1;

            if let Some(target) = line.split("ref:").nth(1).and_then(|rest| {
                let rest = rest.trim_start().trim_start_matches(['<', '>', '-']).trim();
                rest.split([',', ']']).next().map(|endpoint| table_of(endpoint.trim()))
            }) {
                refs.push((table.clone(), target));
            }
        }

        depth = (depth + opens).saturating_sub(closes);
        if depth == 0 {
            if let Some((name, longest, rows)) = current.take() {
                tables.push(Table {
                    name,
                    // Measured in the browser: 224px minimum width, 32px header, 29px per column.
                    width: (longest as f64 * 7.0 + 64.0).max(224.0),
                    height: 32.0 + 29.0 * rows as f64,
                });
            }
            in_ref_block = false;
        }
    }

    let resolve = |name: String| aliases.get(&name).cloned().unwrap_or(name);
    let refs = refs
        .into_iter()
        .map(|(a, b)| (resolve(a), resolve(b)))
        .filter(|(a, b)| a != b)
        .collect();

    (tables, refs)
}

/// Lays `tables` out left to right along `refs` (each column one rank), starting at `origin`.
/// Tables without relationships go in a grid underneath. Returns positions and the overall size.
pub fn arrange(tables: &[Table], refs: &[(String, String)], origin: (f64, f64)) -> (Vec<Placement>, (f64, f64)) {
    let names: HashSet<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    let edges: Vec<(&str, &str)> = refs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .filter(|(a, b)| names.contains(a) && names.contains(b))
        .collect();
    let linked: HashSet<&str> = edges.iter().flat_map(|(a, b)| [*a, *b]).collect();

    // Longest-path ranks; capping the passes at the table count keeps cycles from looping forever.
    let mut rank: HashMap<&str, usize> = linked.iter().map(|name| (*name, 0)).collect();
    for _ in 0..tables.len() {
        let mut changed = false;
        for (a, b) in &edges {
            if rank[b] < rank[a] + 1 && rank[a] + 1 < tables.len() {
                rank.insert(b, rank[a] + 1);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut placed = Vec::new();
    let (mut x, mut bottom, mut right) = (origin.0, origin.1, origin.0);
    let columns = rank.values().copied().max().map_or(0, |max| max + 1);
    for column in 0..columns {
        let members: Vec<&Table> = tables
            .iter()
            .filter(|t| rank.get(t.name.as_str()) == Some(&column))
            .collect();
        let mut y = origin.1;
        let width = members.iter().map(|t| t.width).fold(0.0, f64::max);
        for table in members {
            placed.push((table.name.clone(), x, y));
            y += table.height + GAP_Y;
        }
        bottom = bottom.max(y - GAP_Y);
        right = right.max(x + width);
        x += width + GAP_X;
    }

    let loose: Vec<&Table> = tables.iter().filter(|t| !linked.contains(t.name.as_str())).collect();
    if !loose.is_empty() {
        let per_row = (loose.len() as f64).sqrt().ceil() as usize;
        let mut y = if placed.is_empty() {
            origin.1
        } else {
            bottom + GAP_Y * 2.0
        };
        for row in loose.chunks(per_row) {
            let mut x = origin.0;
            for table in row {
                placed.push((table.name.clone(), x, y));
                x += table.width + GAP_Y;
            }
            right = right.max(x - GAP_Y);
            y += row.iter().map(|t| t.height).fold(0.0, f64::max) + GAP_Y;
        }
        bottom = y - GAP_Y;
    }

    (placed, (right - origin.0, bottom - origin.1))
}

fn endpoints(line: &str) -> Option<(String, String)> {
    let op = [" <> ", " > ", " < ", " - "].into_iter().find(|op| line.contains(op))?;
    let (a, b) = line.split_once(op)?;
    let b = b.split('[').next().unwrap_or_default();

    Some((table_of(a.trim()), table_of(b.trim())))
}

/// `schema.table.column`, `table.column` or `table.(a, b)` → the table's key.
fn table_of(endpoint: &str) -> String {
    let endpoint = endpoint.split(".(").next().unwrap_or(endpoint);
    let parts: Vec<&str> = endpoint.split('.').collect();
    let table = if endpoint.contains(".(") {
        parts.join(".")
    } else {
        parts[..parts.len().saturating_sub(1)].join(".")
    };

    key(&table)
}

fn key(name: &str) -> String {
    let parts: Vec<String> = name.split('.').map(unquote).collect();
    match parts.as_slice() {
        [schema, table] if schema != "public" => format!("{schema}.{table}"),
        [.., table] => table.clone(),
        [] => String::new(),
    }
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DBML: &str = r#"Table users as U {
  id integer [pk]
  name varchar
  Note: 'people'
}

Table posts {
  id integer
  user_id integer [ref: > U.id]
  indexes {
    user_id
  }
}

Table "billing"."invoices" {
  id int
  post_id int
}

Table tags {
  id int
}

Ref: billing.invoices.post_id > posts.id
"#;

    #[test]
    fn reads_tables_and_refs() {
        let (tables, refs) = read(DBML);

        let names: Vec<_> = tables.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["users", "posts", "billing.invoices", "tags"]);
        assert_eq!(tables[0].height, 32.0 + 29.0 * 2.0);
        assert_eq!(tables[1].height, 32.0 + 29.0 * 2.0);
        assert_eq!(
            refs,
            [
                ("posts".into(), "users".into()),
                ("billing.invoices".into(), "posts".into())
            ]
        );
    }

    #[test]
    fn arranges_ranks_left_to_right_and_loose_tables_below() {
        let (tables, refs) = read(DBML);
        let (placed, (width, height)) = arrange(&tables, &refs, (100.0, 50.0));
        let at = |name: &str| placed.iter().find(|p| p.0 == name).map(|p| (p.1, p.2)).unwrap();

        assert_eq!(at("billing.invoices"), (100.0, 50.0));
        assert!(at("posts").0 > at("billing.invoices").0 && at("users").0 > at("posts").0);
        assert!(at("tags").1 > 50.0 + 90.0);
        assert!(width > 3.0 * 224.0 && height > 0.0);
    }
}
