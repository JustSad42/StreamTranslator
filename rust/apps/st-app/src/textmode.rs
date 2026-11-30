//! `StreamTranslator.exe --translate-text`: other apps (Framegrab) translate text into English with the
//! same NLLB translator, without opening the app. UTF-8 text on stdin, one JSON line on stdout:
//! `{"text": …, "lang": "es"}` or `{"error": …}`. The model is loaded, used once and freed when the
//! process ends, so nothing stays in GPU memory.

use std::io::Read;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use st_core::{cancel::Cancel, langs::nllb_code, models::nllb_downloaded, paths};
use windows::Win32::Globalization::{
    MappingFreePropertyBag, MappingFreeServices, MappingGetServices, MappingRecognizeText, ELS_GUID_LANGUAGE_DETECTION, MAPPING_ENUM_OPTIONS, MAPPING_PROPERTY_BAG, MAPPING_SERVICE_INFO,
};

const MAX_BYTES: u64 = 64 * 1024;

pub fn run() {
    let reply = translate_stdin().unwrap_or_else(|e| json!({ "error": format!("{e:#}") }));
    println!("{reply}");
}

fn translate_stdin() -> Result<Value> {
    let mut text = String::new();
    std::io::stdin().take(MAX_BYTES).read_to_string(&mut text).context("The text isn't valid UTF-8")?;
    // shortcut: one language for the whole text (short single lines are too little to detect), per line if mixed text matters
    let lang = pick(&detect(&text)?).context("Couldn't tell which language this is")?;
    if lang == "en" || text.trim().is_empty() {
        return Ok(json!({ "text": text, "lang": lang }));
    }
    let settings = st_appkit::settings::Settings::load(&paths::data_dir().join("settings.json"));
    let chosen = settings.values.get("translator").and_then(Value::as_str).unwrap_or("better");
    // never start a 1-3 GB download from here: the caller is waiting
    let size = [chosen, "better", "standard"].into_iter().find(|s| nllb_downloaded(s)).context("No translator model yet: translate something in StreamTranslator once")?;
    st_ml::gpu::setup(false);
    let tr = st_ml::nllb::Translator::load(size, &|_| {}, &|_| {}, &Cancel::new())?;
    let out = by_line(&text, |lines| tr.translate(lines, &lang, 4))?;
    Ok(json!({ "text": out, "lang": lang }))
}

/// Translates the non-empty lines in one go and puts them back where they were.
fn by_line(text: &str, translate: impl FnOnce(&[String]) -> Result<Vec<String>>) -> Result<String> {
    let lines: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    let mut done = translate(&lines)?.into_iter();
    Ok(text.lines().map(|l| if l.trim().is_empty() { String::new() } else { done.next().unwrap_or_default() }).collect::<Vec<_>>().join("\n"))
}

/// The first of Windows' guesses that the translator knows (or English).
fn pick(tags: &[String]) -> Option<String> {
    tags.iter()
        .map(|t| match t.split('-').next().unwrap_or("") {
            "nb" | "nn" => "no",
            "fil" => "tl",
            l => l,
        })
        .find(|l| *l == "en" || nllb_code(l).is_some())
        .map(String::from)
}

/// Windows' language detection (Extended Linguistic Services), best guess first.
fn detect(text: &str) -> Result<Vec<String>> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return Ok(vec!["en".into()]);
    }
    let mut guid = ELS_GUID_LANGUAGE_DETECTION;
    let options = MAPPING_ENUM_OPTIONS { Size: std::mem::size_of::<MAPPING_ENUM_OPTIONS>(), pGuid: &mut guid, ..Default::default() };
    let mut services: *mut MAPPING_SERVICE_INFO = std::ptr::null_mut();
    let mut count = 0u32;
    unsafe { MappingGetServices(Some(&options), &mut services, &mut count) }.context("Windows language detection is unavailable")?;
    let mut bag = MAPPING_PROPERTY_BAG { Size: std::mem::size_of::<MAPPING_PROPERTY_BAG>(), ..Default::default() };
    let found = unsafe { MappingRecognizeText(services, &wide, 0, None, &mut bag) }.map(|()| {
        let mut tags = Vec::new();
        // the result is a list of UTF-16 tags, each ended by a null, the list by an empty one
        if bag.dwRangesCount > 0 {
            let range = unsafe { &*bag.prgResultRanges };
            if !range.pData.is_null() {
                let data = unsafe { std::slice::from_raw_parts(range.pData as *const u16, range.dwDataSize as usize / 2) };
                tags = data.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
            }
        }
        let _ = unsafe { MappingFreePropertyBag(&bag) };
        tags
    });
    let _ = unsafe { MappingFreeServices(services) };
    found.context("Windows couldn't read the language of this text")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_stay_where_they_were() {
        let out = by_line("hola\n\n  adios \n", |l| Ok(l.iter().map(|s| s.to_uppercase()).collect())).unwrap();
        assert_eq!(out, "HOLA\n\nADIOS");
    }

    #[test]
    fn windows_tells_languages_apart() {
        for (text, want) in [("¿Dónde está la biblioteca? Mañana vamos a jugar otra partida.", "es"), ("오늘 게임 진짜 재미있었어요", "ko"), ("The quick brown fox jumps over the lazy dog.", "en")] {
            assert_eq!(pick(&detect(text).unwrap()).as_deref(), Some(want), "{text}");
        }
        assert_eq!(pick(&["nb".into()]).as_deref(), Some("no"));
        assert_eq!(pick(&["xx".into(), "zh-Hans".into()]).as_deref(), Some("zh"));
    }
}
