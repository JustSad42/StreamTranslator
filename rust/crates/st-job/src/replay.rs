use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    path::Path,
};

use crate::{read_meta, write_meta, Callbacks, Engines};
use anyhow::Result;
use serde_json::{json, Value};
use st_core::job_err;
use st_media::{ffmpeg, replay_chat};

pub fn messages(folder: &Path) -> Vec<Value> {
    std::fs::read(folder.join("chat-replay.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|mut data| data["messages"].take().as_array().cloned())
        .unwrap_or_default()
}

pub fn retry(folder: &Path, cb: &Callbacks, engines: &Engines) -> Result<()> {
    let meta = read_meta(folder)?;
    let Some(video) = meta["subbed"].as_str() else {
        return job_err("A saved subtitled video is required to retry chat replay.");
    };
    prepare(folder, &meta, &folder.join(video), cb, engines)
}

pub fn prepare(
    folder: &Path,
    meta: &Value,
    video: &Path,
    cb: &Callbacks,
    engines: &Engines,
) -> Result<()> {
    let log = |s: &str| (cb.log)(s);
    let id = meta["vod_id"].as_str().unwrap_or_default();
    let start = meta["start"].as_f64().unwrap_or_default();
    let end = meta["end"].as_f64().unwrap_or_default();
    let shift = meta["shift"].as_f64().unwrap_or_default();
    if meta["site"] != "twitch" || end <= start {
        return job_err("This job has no Twitch archive range.");
    }

    let mut meta = meta.clone();
    let mut rows = messages(folder);
    if rows.is_empty() {
        log("Fetching Twitch chat replay…");
        rows = replay_chat::read_range(id, start, end, folder, &cb.cancel)?;
        if rows.is_empty() {
            if st_media::ytdlp::fetch_info(meta["vod_url"].as_str().unwrap_or_default())
                .map(|vod| vod.growing_archive)
                .unwrap_or(true)
            {
                return job_err("Twitch returned no messages while the archive is growing. Replay may still be catching up.");
            }
            meta["chat_status"] = "empty".into();
            meta["chat_error"] = Value::Null;
            write_meta(folder, &meta)?;
            return Ok(());
        }
        let lang = meta["language"].as_str().unwrap_or("en");
        if lang != "en" && st_core::langs::nllb_code(lang).is_some() {
            let mut seen = HashSet::new();
            let unique: Vec<String> = rows
                .iter()
                .filter_map(|row| row["core"].as_str())
                .filter(|text| seen.insert(*text))
                .map(str::to_string)
                .collect();
            if !unique.is_empty() {
                let size = meta["chat_translator"].as_str().unwrap_or("better");
                let translator = engines.translator(size, &log, &*cb.progress, &cb.cancel)?;
                let mut translations = HashMap::new();
                for batch in unique.chunks(24) {
                    cb.cancel.check()?;
                    translations.extend(
                        batch
                            .iter()
                            .cloned()
                            .zip(translator.translate(batch, lang, 4)?),
                    );
                }
                for row in &mut rows {
                    if let Some(text) = row["core"].as_str().and_then(|text| translations.get(text))
                    {
                        if !text.trim().is_empty() && row["text"].as_str() != Some(text.as_str()) {
                            row["en"] = text.clone().into();
                        }
                    }
                }
            }
        }
        for row in &mut rows {
            row["time"] = (row["time"].as_f64().unwrap_or_default() + shift)
                .max(0.0)
                .into();
            row.as_object_mut().unwrap().remove("core");
        }
        cb.cancel.check()?;
        let temp = folder.join("chat-replay.partial.json");
        std::fs::write(
            &temp,
            serde_json::to_vec(
                &json!({"version": 1, "archive_id": id, "start": start, "end": end, "messages": rows}),
            )?,
        )?;
        std::fs::rename(temp, folder.join("chat-replay.json"))?;
    }
    log("Rendering video with chat replay…");
    let out = render(folder, video, &rows, (end - start + shift).max(1.0), cb)?;
    meta["chat_video"] = out
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
        .into();
    meta["chat_status"] = "ready".into();
    meta["chat_error"] = Value::Null;
    write_meta(folder, &meta)?;
    Ok(())
}

pub fn render(
    folder: &Path,
    video: &Path,
    rows: &[Value],
    duration: f64,
    cb: &Callbacks,
) -> Result<std::path::PathBuf> {
    let mut ass = String::from("[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\nWrapStyle: 0\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Chat,Segoe UI,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,7,972,18,0,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    let time = |i: usize| rows[i]["time"].as_f64().unwrap_or_default();
    let stamp = |t: f64| {
        let cs = (t * 100.0).ceil() as u64;
        format!(
            "{}:{:02}:{:02}.{:02}",
            cs / 360000,
            cs / 6000 % 60,
            cs / 100 % 60,
            cs % 100
        )
    };
    let _ = writeln!(
        ass,
        "Dialogue: 0,0:00:00.00,{},Chat,,0,0,9,,{{\\b1}}Twitch chat",
        stamp(duration)
    );
    let clean = |text: &str, max| {
        text.chars()
            .take(max)
            .map(|c| match c {
                '{' => '｛',
                '}' => '｝',
                '\\' => '＼',
                c if c.is_control() => ' ',
                c => c,
            })
            .collect::<String>()
    };
    for i in 0..rows.len() {
        let from = time(i);
        let to = rows.get(i + 1).map(|_| time(i + 1)).unwrap_or(duration);
        if stamp(from) == stamp(to) {
            continue;
        }
        for (slot, row) in rows[..=i].iter().rev().take(6).enumerate() {
            let user = clean(row["user"].as_str().unwrap_or_default(), 24);
            let text = clean(
                row["en"]
                    .as_str()
                    .or_else(|| row["text"].as_str())
                    .unwrap_or_default(),
                70,
            );
            let _ = writeln!(
                ass,
                "Dialogue: 0,{},{},Chat,,0,0,{},,{{\\clip(972,{},1262,{})}}{}: {}",
                stamp(from),
                stamp(to),
                40 + slot * 105,
                40 + slot * 105,
                140 + slot * 105,
                user,
                text
            );
        }
    }

    let script = folder.join("chat-render.ass");
    let partial = folder.join("chat-render.partial.mp4");
    let out = folder.join("translated-chat.mp4");
    std::fs::write(&script, ass)?;
    let result = (|| {
        let args = [
            "-i".into(),
            video.to_string_lossy().into_owned(),
            "-vf".into(),
            "pad=ceil(iw*2/3)*2:ih:0:0:color=0x171421,ass=chat-render.ass".into(),
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            "18".into(),
            "-c:a".into(),
            "copy".into(),
            "-movflags".into(),
            "+faststart".into(),
            partial.to_string_lossy().into_owned(),
        ];
        ffmpeg::run_ffmpeg(&args, duration, &*cb.progress, &cb.cancel, Some(folder))?;
        cb.cancel.check()?;
        std::fs::rename(&partial, &out)?;
        Ok(out)
    })();
    let _ = std::fs::remove_file(script);
    if result.is_err() {
        let _ = std::fs::remove_file(partial);
    }
    result
}
