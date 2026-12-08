use std::{
    collections::HashSet,
    path::Path,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

use crate::tools::{command, twitch_downloader_exe};
use anyhow::Result;
use serde_json::{json, Value};
use st_core::{cancel::Cancel, job_err};

pub fn read_range(
    id: &str,
    start: f64,
    end: f64,
    folder: &Path,
    cancel: &Cancel,
) -> Result<Vec<Value>> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return job_err("A Twitch archive ID is required for chat replay.");
    }
    let exe = twitch_downloader_exe()?;
    let raw = folder.join("chat-download.partial.json");
    let _ = std::fs::remove_file(&raw);
    let mut child = command(&exe)
        .args([
            "chatdownload",
            "--id",
            id,
            "--beginning",
            &format!("{}s", start.floor()),
            "--ending",
            &format!("{}s", end.ceil()),
            "--collision",
            "Overwrite",
            "-o",
        ])
        .arg(&raw)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let began = Instant::now();
    let result = (|| {
        let status = loop {
            cancel.check()?;
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if began.elapsed() > Duration::from_secs(300) {
                return job_err("The Twitch chat replay request timed out.");
            }
            thread::sleep(Duration::from_millis(100));
        };
        if !status.success() {
            return job_err(
                "Twitch chat replay is unavailable. Try again after the archive has caught up.",
            );
        }
        let data: Value =
            serde_json::from_reader(std::io::BufReader::new(std::fs::File::open(&raw)?))?;
        let Some(comments) = data["comments"].as_array() else {
            return job_err("TwitchDownloader returned an unrecognized chat file.");
        };
        Ok(normalize(comments, start, end))
    })();
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(raw);
    result
}

fn normalize(comments: &[Value], start: f64, end: f64) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut rows: Vec<_> = comments.iter().filter_map(|comment| {
        let id = comment["_id"].as_str()?;
        let time = comment["content_offset_seconds"].as_f64()?;
        let original = comment["message"]["body"].as_str()?;
        if time < start || time >= end || !seen.insert(id) {
            return None;
        }
        let user = comment["commenter"]["display_name"].as_str().or_else(|| comment["commenter"]["name"].as_str()).unwrap_or("Twitch viewer");
        let text = comment["message"]["fragments"].as_array().map(|fragments| {
            fragments.iter().filter(|part| part["emoticon"].is_null()).filter_map(|part| part["text"].as_str()).collect::<String>()
        }).unwrap_or_else(|| original.to_string());
        Some(json!({"id": id, "archive_time": time, "time": time - start, "user": user, "text": original,
            "core": st_core::chat::translation_text(&text)}))
    }).collect();
    rows.sort_by(|a, b| a["time"].as_f64().partial_cmp(&b["time"].as_f64()).unwrap());
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_uses_half_open_ranges_and_stable_order() {
        let row = |id, time| json!({"_id": id, "content_offset_seconds": time, "message": {"body": "same text"}});
        let rows = normalize(
            &[
                row("before", 9.0),
                row("b", 11.0),
                row("a", 11.0),
                row("a", 12.0),
                row("end", 15.0),
            ],
            10.0,
            15.0,
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["id"], "b");
        assert_eq!(rows[1]["id"], "a");
        assert_eq!(rows[1]["time"], 1.0);
    }
}
