use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

fn strip_outer_parens(mut line: String) -> String {
    if line.starts_with('(') && line.ends_with(')') {
        line = line[1..line.len() - 1].trim().to_string();
    }
    line
}

fn get_command_name(line: &str) -> String {
    let mut normalized = line.trim();
    while normalized.starts_with('(') {
        normalized = normalized[1..].trim_start();
    }
    while normalized.ends_with(')') {
        normalized = normalized[..normalized.len() - 1].trim_end();
    }
    if normalized.is_empty() {
        return String::new();
    }
    normalized.split_whitespace().next().unwrap_or("").to_string()
}

fn is_known_command(line: &str) -> bool {
    let cmd = get_command_name(line);
    matches!(
        cmd.as_str(),
        "append-file" | "episodes" | "metta" | "pin" | "query" | "read-file" |
        "remember" | "search" | "send" | "shell" | "tavily-search" |
        "technical-analysis" | "write-file"
    )
}

fn decode_quoted_arg(text: &str) -> Option<String> {
    serde_json::from_str::<String>(text).ok()
}

fn merge_send_continuations(lines: Vec<String>) -> Vec<String> {
    let mut merged = Vec::new();
    let mut idx = 0;
    while idx < lines.len() {
        let line = &lines[idx];
        if get_command_name(line) != "send" {
            merged.push(line.clone());
            idx += 1;
            continue;
        }

        let send_wrapped = line.trim().starts_with('(');
        let mut head = line.trim();
        while head.starts_with('(') {
            head = head[1..].trim_start();
        }

        let parts: Vec<&str> = head.splitn(2, char::is_whitespace).collect();
        let payload = if parts.len() > 1 { parts[1].trim() } else { "" };

        let decoded_payload = if payload.starts_with('"') {
            decode_quoted_arg(payload)
        } else {
            None
        };
        let mut text = decoded_payload.unwrap_or_else(|| payload.to_string());

        idx += 1;
        let mut continuations = Vec::new();
        while idx < lines.len() && !is_known_command(&lines[idx]) {
            let mut continuation = lines[idx].trim().to_string();
            if send_wrapped && continuation.ends_with(')') {
                continuation = continuation[..continuation.len() - 1].trim_end().to_string();
                continuations.push(continuation);
                idx += 1;
                break;
            }
            continuations.push(continuation);
            idx += 1;
        }

        if !continuations.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&continuations.join("\n"));
            merged.push(format!("send {}", serde_json::to_string(&text).unwrap()));
        } else {
            merged.push(line.clone());
        }
    }
    merged
}

pub fn balance_parens(params: &Value) -> Result<String, String> {
    let s = params["str"].as_str().unwrap_or("");
    let s = s.replace("_quote_", "\"").replace("_newline_", "\n");
    let mut sexprs = Vec::new();

    let special_two_arg_cmds = ["write-file", "append-file"];

    let raw_lines: Vec<String> = s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let lines = merge_send_continuations(raw_lines);

    for mut line in lines {
        if line.starts_with("(-") {
            line = format!("(pin -{}", &line[2..]);
        } else if line.starts_with("-") {
            line = format!("pin {}", line);
        }

        line = strip_outer_parens(line);

        let parts: Vec<&str> = line.splitn(2, char::is_whitespace).collect();
        if parts.is_empty() || parts[0].is_empty() {
            continue;
        }

        let cmd = parts[0];
        let rest = if parts.len() > 1 { parts[1].trim() } else { "" };

        if special_two_arg_cmds.contains(&cmd) {
            if rest.is_empty() {
                sexprs.push(format!("({})", cmd));
                continue;
            }

            let mut filename = String::new();
            let mut content = String::new();

            if rest.starts_with('"') {
                let mut end = 1;
                let mut escaped = false;
                let chars: Vec<char> = rest.chars().collect();
                while end < chars.len() {
                    let ch = chars[end];
                    if ch == '"' && !escaped {
                        break;
                    }
                    escaped = ch == '\\' && !escaped;
                    if ch != '\\' {
                        escaped = false;
                    }
                    end += 1;
                }
                if end < chars.len() && chars[end] == '"' {
                    filename = chars[..=end].iter().collect();
                    content = chars[end + 1..].iter().collect::<String>().trim().to_string();
                } else {
                    filename = format!("\"{}\"", rest[1..].replace('"', "\\\""));
                }
            } else {
                let split_rest: Vec<&str> = rest.splitn(2, char::is_whitespace).collect();
                filename = format!("\"{}\"", split_rest[0].replace('"', "\\\""));
                if split_rest.len() > 1 {
                    content = split_rest[1].trim().to_string();
                }
            }

            if !content.is_empty() {
                if content.starts_with('"') && content.ends_with('"') {
                    sexprs.push(format!("({} {} {})", cmd, filename, content));
                } else {
                    let c = content.replace('"', "\\\"");
                    sexprs.push(format!("({} {} \"{}\")", cmd, filename, c));
                }
            } else {
                sexprs.push(format!("({} {})", cmd, filename));
            }
            continue;
        }

        if !rest.is_empty() {
            if rest.starts_with('"') && rest.ends_with('"') {
                sexprs.push(format!("({} {})", cmd, rest));
            } else {
                let r = rest.replace('"', "\\\"");
                sexprs.push(format!("({} \"{}\")", cmd, r));
            }
        } else {
            sexprs.push(format!("({})", cmd));
        }
    }

    let ret = sexprs.join(" ");
    Ok(format!("({})", ret))
}

pub fn normalize_string(params: &Value) -> Result<String, String> {
    let x = &params["str"];
    match x {
        Value::String(s) => Ok(s.to_string()),
        _ => Ok(x.to_string()),
    }
}

pub fn around_time(params: &Value) -> Result<String, String> {
    let time_str = params["time"]
        .as_str()
        .unwrap_or("")
        .replace("\\\"", "")
        .replace("\"", "")
        .trim()
        .to_string();
    let k = params["k"].as_u64().unwrap_or(20) as usize;

    // Fallback logic for reading history and parsing date
    // Simple implementation mimicking the python script.

    let target_time = match chrono::NaiveDateTime::parse_from_str(&time_str, "%Y-%m-%d %H:%M:%S") {
        Ok(t) => t.timestamp(),
        Err(_) => return Ok("".to_string()),
    };

    let history_path = Path::new("lib/omegaclaw/memory/history.metta");
    if !history_path.exists() {
        return Ok("".to_string());
    }

    let file = File::open(history_path).map_err(|e| e.to_string())?;
    let reader = BufReader::new(file);

    let mut buffer = Vec::new();
    let mut best_diff = i64::MAX;
    let mut best_idx = None;

    for (i, line) in reader.lines().enumerate() {
        if let Ok(l) = line {
            buffer.push((i + 1, l.clone()));
            if let Some(ts_start) = l.find("(\"") {
                let ts_part = &l[ts_start + 2..];
                if ts_part.len() >= 19 {
                    if let Ok(ts) =
                        chrono::NaiveDateTime::parse_from_str(&ts_part[0..19], "%Y-%m-%d %H:%M:%S")
                    {
                        let diff = (ts.timestamp() - target_time).abs();
                        if diff < best_diff {
                            best_diff = diff;
                            best_idx = Some(buffer.len() - 1);
                        }
                    }
                }
            }
        }
    }

    if let Some(idx) = best_idx {
        let start = idx.saturating_sub(k);
        let end = (idx + k + 1).min(buffer.len());

        let mut ret = String::new();
        for (lineno, line) in &buffer[start..end] {
            ret.push_str(&format!("{}:{}\n", lineno, line));
        }
        return Ok(ret);
    }

    Ok("".to_string())
}
