# StreamTranslator

Translate other streamers into English with Whisper on your own GPU. Nothing is sent to an AI service.

![Clip tab: pick a section of a VOD on the timeline, with start and end frames, then translate it](docs/screenshots/clip-section.webp)

Open **StreamTranslator** from the Start menu.

Download the installer from [Releases](https://github.com/JustSad42/StreamTranslator/releases/latest).

The channels, VODs and captions in these screenshots are made up.

## Clip tab: a VOD section, translated

Works with Twitch, YouTube and Kick VODs, and with video files on your PC (**Video file**).

![Typing a channel name lists their recent VODs](docs/screenshots/clip-vods.png)

1. Choose how to find the moment:
   - **Their VOD**: paste their VOD link (Twitch, YouTube or Kick), or type a Twitch channel name to pick from their recent VODs.
     For a broadcast still live, paste its Twitch archive link from the channel's Videos page. Use **Refresh archive**
     to see how much Twitch has published. Enter a start and end within that range.
     A link with `?t=1h02m30s` starts the section there.
   - **Sync from my VOD**: give your VOD, when the game started and ended in *your* VOD, and one or more of
     their channels. The app finds each one's VOD covering that moment and maps the times, using when each
     stream went live. It pads ±15 s because streamers' broadcast delays differ (tested: 8 s apart).
     With several channels, **Translate all** queues every streamer from that game.
2. Adjust the section:
   - **Snap to game** reads the in-game clock (Windows' built-in OCR) and sets the section to exactly the
     game: start at 0:00 on the clock, end when the clock disappears. Broadcast replays are skipped.
   - Drag the handles or the purple area, or type times.
   - Scroll the timeline to zoom; hovering shows instant previews.
3. Options: **Isolate voices** removes game sound and music before Whisper listens (GPU, ~18x realtime).
   It's worth turning on for loud teamfights and music-heavy streams.
4. **Translate this section** (Ctrl+Enter). Jobs queue up, so you can keep adding more. You get:
   - `*.subbed.mp4` with English subtitles burned in
   - `*.en.srt`
   - `*.transcript.txt` with VOD timestamps
   - optionally original-language subtitles
   - With **Include translated chat**, a second MP4 shows Twitch replay chat alongside the video. Open
     **Edit subtitles** to preview the synchronized chat or retry a delayed replay without repeating speech translation.
     Chat replay requires [TwitchDownloaderCLI 1.56.6 Windows x64](https://github.com/lay295/TwitchDownloader/releases/tag/1.56.6).
     Extract it into the `twitch-downloader` folder under `%LOCALAPPDATA%/StreamTranslator`, or put it beside the app.
5. **Edit subtitles**: watch the clip with the subtitles exactly as they'll be burned in, fix text or timing
   (split, set start/end at the playhead, add or delete lines), then **Save & burn video** to re-burn without
   translating again. The original `.srt` is kept as a backup.

## Live tab: any live stream, translated in real time

![Live tab: the newest English caption in large text, the original Korean under it, and the caption log](docs/screenshots/live.png)

Type a channel (or paste any Twitch / YouTube / Kick live link) and press **Go live**. You get:

- Draft captions while they talk, then the final translation about 1–2 s after each sentence.
- **Translate chat**: their Twitch chat, translated on your GPU with Meta's NLLB model (one-time 1.2 GB
  download). Emotes, laughs ("jajaja", "kkkk") and messages already in English are left as they are.
- **Isolate voices**: same as for clips, adds ~0.4 s per line.
- **Floating caption window**: always on top. Drag it over any player, or enable **Show chat in floating window** and place it beside your player. Scroll to change text size.
- **OBS browser source**: click *Get link* and add it in OBS as a Browser source to put the captions on your
  own stream. Add `?size=56&bg=0.4&bottom=8` to the link to change the style.
- A transcript and SRT saved to `Videos\StreamTranslator\Live\`.

Turn off the League glossary for non-League streams.

## Team voice: your own call, captioned

![Live tab in Team voice mode: each line of the call in English with the speaker's name](docs/screenshots/team-voice.png)

Switch the Live tab to **Team voice** to translate your team's call, with each speaker's name in their own colour.

1. Choose how to hear the call:
   - **Discord bot:** paste your bot token, press **Connect**, send the invite link to whoever manages the
     server, and pick the voice channel. The bot hears everyone separately, so lines are named automatically.
   - **Audio device:** pick the device the call plays on and, if you like, your microphone. Teach each
     teammate's voice once (about 15 seconds) so their lines are named.
2. Pick the spoken language and press **Start**. Captions show in the app, the floating window and OBS.
3. While it runs: **Hide** someone from stream, click a wrong word to fix it for good, and change the OBS
   look under **Caption style**.
4. When you stop, a recap shows who talked, with an `.srt` file named by speaker.

## History tab

![History: translated clips and live sessions as cards](docs/screenshots/history.webp)

Every clip and live session, with thumbnails. Search finds titles, channels **and what was said** (with
timestamps). From a card you can play, edit subtitles, open the transcript, re-open the section in the Clip tab,
or remove it from the list (files stay on disk).

## Glossary tab: League vocabulary, no AI service

- Before translating, Whisper gets a short list of game words: champions in the game (add them on the Clip or
  Live tab), your own words, then core terms (Baron, Rift Herald, Void Grubs, Flash…).
- Afterwards, leftover foreign terms (*Heraldo → Herald*) and garbled names (*Nafiri → Naafiri*,
  *Casante → K'Sante*) are fixed.
- The champion list comes from Riot's Data Dragon and updates itself. It also works offline.
- Add pro players and nicknames under **Your words**, and permanent corrections under **Fixes**. Test lines
  in **Try it**.
- Stored in `%APPDATA%\StreamTranslator\glossary.json`.

## Settings

- **Interface size**: Auto picks a size from your screen (180% on a 4K monitor at 100% Windows scaling).
  Ctrl + / Ctrl − to adjust, Ctrl 0 to reset.
- **Windows notifications** when a translation or the whole queue finishes while you're in another window.
- **Keep the downloader up to date**: checks for a new yt-dlp at startup (Twitch changes break old versions).
  New versions are checksum-verified and used from the next launch.
- Your Twitch channel (for **My VODs** in sync mode), output folder, and preloading Whisper at startup.
- Shortcuts: Ctrl+1–5 switch tabs. Drag a link onto the window to load it.

## Command line

```
streamtranslator-cli https://www.twitch.tv/videos/123 --start 1:02:30 --end 1:35:00
```

Built from `rust\apps\st-cli` (see `rust\README.md`).

## Limits

- Whisper translates only **into English**, and literally. Slang and caster shorthand can come out odd.
- Chat translation uses a small model: short slangy messages are hit-and-miss.
- Snap to game needs the League HUD or broadcast clock visible at the top of the screen.
- Sub-only VODs can't be downloaded (no login support).
- Live captions trail the stream by a few seconds: the length of each sentence plus about 1 s of processing.

## Building

The app is Rust (Tauri) in `rust\`; the interface is in `streamtranslator\ui\`. Build and test steps are in
`rust\README.md`. The installer:

```
powershell -ExecutionPolicy Bypass -File rust\build-installer.ps1
```

Needs an NVIDIA GPU for speed (it falls back to the CPU, which is slow).

## Publishing an update

```
powershell -ExecutionPolicy Bypass -File release.ps1 -Version 3.6.0 -Notes "What changed"
```

Sets the version, runs the tests, builds the installer, commits, tags, pushes and creates the GitHub
release with the installer attached. Installed copies offer the update the next time they open.
Needs the GitHub CLI logged in (`gh auth login`).
