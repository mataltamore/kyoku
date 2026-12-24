//! Reading and writing tags and the cover image of audio files (.mp3, .opus, .flac, .ogg, .wav, .m4a, .aac) (lofty, pure Rust, no ffmpeg).
//! To make another tag editable, add one line to `FIELDS`. To show another tag in Details, add one line to `TAG_ROWS`.
//! Writing edits a copy of the file and then replaces the original, so a failure never leaves a half-written song.

use lofty::{
    config::{ParseOptions, WriteOptions},
    file::{AudioFile, FileType, TaggedFile, TaggedFileExt},
    id3::v2::Id3v2Tag,
    picture::{MimeType, Picture, PictureType},
    probe::Probe,
    tag::{Accessor, ItemKey, Tag, TagType},
};
use serde::Serialize;
use std::{collections::HashMap, fs, path::Path, thread, time::Duration};

type Result<T> = std::result::Result<T, String>;

/// A cover image: raw bytes and its mime type.
#[derive(Clone)]
pub struct Cover {
    pub data: Vec<u8>,
    pub mime: String,
}

// ---------- Opening ----------

fn open(path: &Path, properties: bool, covers: bool) -> Result<TaggedFile> {
    Probe::open(path)
        .and_then(|probe| probe.options(ParseOptions::new().read_properties(properties).read_cover_art(covers)).read())
        .map_err(|e| e.to_string())
}

/// The tag shown in the app: the format's own main tag, or whichever tag the file has.
fn main_tag(file: &TaggedFile) -> Option<&Tag> {
    file.primary_tag().or_else(|| file.first_tag())
}

fn joined(tag: &Tag, key: ItemKey) -> String {
    tag.get_strings(key).collect::<Vec<_>>().join("; ")
}

/// "3" or "3/12" from a number key and its total key.
fn of_total(tag: &Tag, number: ItemKey, total: ItemKey) -> String {
    match (tag.get_string(number), tag.get_string(total)) {
        (Some(n), _) if n.contains('/') => n.to_string(),
        (Some(n), Some(t)) => format!("{n}/{t}"),
        (Some(n), None) => n.to_string(),
        _ => String::new(),
    }
}

/// The comment. Vorbis "DESCRIPTION" counts as a comment, and so does the TXXX:comment frame that ffmpeg
/// (used by older versions of this app) writes into mp3 files.
fn comment(tag: &Tag) -> String {
    let text = joined(tag, ItemKey::Comment);
    if !text.is_empty() {
        return text;
    }
    let text = joined(tag, ItemKey::Description);
    if !text.is_empty() || tag.tag_type() != TagType::Id3v2 {
        return text;
    }
    Id3v2Tag::from(tag.clone()).get_user_text("comment").unwrap_or_default().to_string()
}

fn year(tag: &Tag) -> Option<u32> {
    tag.date().map(|d| u32::from(d.year))
}

/// Recording date as written in the file ("2021" or "2021-05-03"), or the year.
fn date(tag: &Tag) -> String {
    tag.get_string(ItemKey::RecordingDate)
        .or_else(|| tag.get_string(ItemKey::Year))
        .map(String::from)
        .or_else(|| year(tag).map(|y| y.to_string()))
        .unwrap_or_default()
}

// ---------- Song list ----------

/// What the library list shows for a song.
#[derive(Default)]
pub struct Summary {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub track: Option<u32>,
    pub year: Option<u32>,
    pub duration: f64,
}

pub fn read_summary(path: &Path) -> Result<Summary> {
    let file = open(path, true, false)?;
    let duration = file.properties().duration().as_secs_f64();
    let Some(tag) = main_tag(&file) else { return Ok(Summary { duration, ..Summary::default() }) };
    Ok(Summary {
        title: joined(tag, ItemKey::TrackTitle),
        artist: joined(tag, ItemKey::TrackArtist),
        album: joined(tag, ItemKey::AlbumTitle),
        genre: joined(tag, ItemKey::Genre),
        track: tag.track(),
        year: year(tag),
        duration,
    })
}

pub fn read_picture(path: &Path) -> Option<Cover> {
    let file = open(path, false, true).ok()?;
    let pictures = main_tag(&file)?.pictures();
    let pic = pictures.iter().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| pictures.first())?;
    Some(Cover { data: pic.data().to_vec(), mime: pic.mime_type().map_or("image/jpeg", MimeType::as_str).to_string() })
}

// ---------- Editor ----------

/// key: id used by the UI | label | tag keys it is stored in (the first one is written)
struct FieldDef {
    key: &'static str,
    label: &'static str,
    item: ItemKey,
    multiline: bool,
}

const fn field(key: &'static str, label: &'static str, item: ItemKey) -> FieldDef {
    FieldDef { key, label, item, multiline: false }
}

const FIELDS: [FieldDef; 10] = [
    field("title", "Title", ItemKey::TrackTitle),
    field("artist", "Artist", ItemKey::TrackArtist),
    field("album", "Album", ItemKey::AlbumTitle),
    field("albumartist", "Album artist", ItemKey::AlbumArtist),
    field("composer", "Composer", ItemKey::Composer),
    field("genre", "Genre", ItemKey::Genre),
    field("year", "Year", ItemKey::RecordingDate),
    field("track", "Track", ItemKey::TrackNumber), // "3" or "3/12": the total is stored separately
    field("disc", "Disc", ItemKey::DiscNumber),    // same
    FieldDef { multiline: true, ..field("comment", "Comment", ItemKey::Comment) },
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    key: &'static str,
    label: &'static str,
    multiline: bool,
    value: String,
}

pub fn read_fields(path: &Path) -> Result<Vec<Field>> {
    let file = open(path, false, false)?;
    let tag = main_tag(&file);
    let value_of = |def: &FieldDef| -> String {
        let Some(tag) = tag else { return String::new() };
        match def.key {
            "year" => date(tag),
            "track" => of_total(tag, ItemKey::TrackNumber, ItemKey::TrackTotal),
            "disc" => of_total(tag, ItemKey::DiscNumber, ItemKey::DiscTotal),
            "comment" => comment(tag),
            _ => joined(tag, def.item.clone()),
        }
    };
    Ok(FIELDS
        .iter()
        .map(|def| Field { key: def.key, label: def.label, multiline: def.multiline, value: value_of(def) })
        .collect())
}

// ---------- Details (the list under the player controls; empty values are left out) ----------

#[derive(Serialize)]
pub struct DetailRow {
    label: String,
    value: String,
}

#[derive(Serialize)]
pub struct DetailSection {
    title: &'static str,
    rows: Vec<DetailRow>,
}

/// [label, tag keys] - the first key with a value is shown. Add a row here to show another tag.
/// (album, genre, track, time and year are already shown in the panel header)
const TAG_ROWS: [(&str, &[ItemKey]); 20] = [
    ("Album artist", &[ItemKey::AlbumArtist]),
    ("Original year", &[ItemKey::OriginalReleaseDate]),
    ("Composer", &[ItemKey::Composer]),
    ("Lyricist", &[ItemKey::Lyricist]),
    ("Conductor", &[ItemKey::Conductor]),
    ("Producer", &[ItemKey::Producer]),
    ("Remixer", &[ItemKey::Remixer]),
    ("Work", &[ItemKey::Work]),
    ("Grouping", &[ItemKey::ContentGroup]),
    ("BPM", &[ItemKey::IntegerBpm, ItemKey::Bpm]),
    ("Key", &[ItemKey::InitialKey]),
    ("Mood", &[ItemKey::Mood]),
    ("Label", &[ItemKey::Label, ItemKey::Publisher]),
    ("Catalog no.", &[ItemKey::CatalogNumber]),
    ("ISRC", &[ItemKey::Isrc]),
    ("Barcode", &[ItemKey::Barcode]),
    ("Media", &[ItemKey::OriginalMediaType]),
    ("Language", &[ItemKey::Language]),
    ("Copyright", &[ItemKey::CopyrightMessage]),
    ("License", &[ItemKey::License]),
];

fn kilobytes_or_megabytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", (bytes as f64 / 1024.0).round())
    }
}

fn container_name(kind: FileType) -> String {
    match kind {
        FileType::Mpeg => "MPEG / MP3".into(),
        FileType::Opus => "Ogg / Opus".into(),
        FileType::Vorbis => "Ogg / Vorbis".into(),
        FileType::Flac => "FLAC".into(),
        FileType::Wav => "WAV".into(),
        FileType::Mp4 => "MPEG-4 audio".into(),
        FileType::Aac => "AAC".into(),
        other => format!("{other:?}"),
    }
}

fn tag_type_name(kind: TagType) -> String {
    match kind {
        TagType::Id3v2 => "ID3v2".into(),
        TagType::Id3v1 => "ID3v1".into(),
        TagType::VorbisComments => "Vorbis comments".into(),
        TagType::Ape => "APE".into(),
        TagType::Mp4Ilst => "MP4 (iTunes)".into(),
        TagType::RiffInfo => "RIFF INFO".into(),
        other => format!("{other:?}"),
    }
}

pub fn read_details(path: &Path) -> Result<Vec<DetailSection>> {
    let file = open(path, true, false)?;
    let props = file.properties();
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let row = |label: &str, value: String| DetailRow { label: label.into(), value };

    let mut tags = Vec::new();
    if let Some(tag) = main_tag(&file) {
        let (year, date) = (year(tag).map(|y| y.to_string()).unwrap_or_default(), date(tag));
        tags.push(row("Album artist", joined(tag, ItemKey::AlbumArtist)));
        tags.push(row("Release date", if date != year { date } else { String::new() }));
        for (label, keys) in TAG_ROWS.iter().skip(1) {
            let value = keys.iter().map(|k| joined(tag, k.clone())).find(|v| !v.is_empty()).unwrap_or_default();
            tags.push(row(label, value));
            if *label == "Original year" {
                tags.push(row("Disc", of_total(tag, ItemKey::DiscNumber, ItemKey::DiscTotal)));
            }
        }
        tags.push(row("Encoded by", joined(tag, ItemKey::EncodedBy)));
        tags.push(row("Encoder settings", joined(tag, ItemKey::EncoderSettings)));
        tags.push(row("Comment", comment(tag)));
    }

    let channels = match props.channels() {
        Some(1) => "Mono".into(),
        Some(2) => "Stereo".into(),
        Some(n) => format!("{n} channels"),
        None => String::new(),
    };
    let modified = meta.modified().map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y.%m.%d").to_string());
    let info = vec![
        row("Format", container_name(file.file_type())),
        row("Bitrate", props.audio_bitrate().map(|k| format!("{k} kbps")).unwrap_or_default()),
        row("Sample rate", props.sample_rate().map(|hz| format!("{} kHz", (hz as f64 / 100.0).round() / 10.0)).unwrap_or_default()),
        row("Channels", channels),
        row("Bit depth", props.bit_depth().map(|b| format!("{b}-bit")).unwrap_or_default()),
        row("Tag type", file.tags().iter().map(|t| tag_type_name(t.tag_type())).collect::<Vec<_>>().join(", ")),
        row("Size", kilobytes_or_megabytes(meta.len())),
        row("Modified", modified.unwrap_or_default()),
        row("File", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
    ];

    Ok([DetailSection { title: "Tags", rows: tags }, DetailSection { title: "File", rows: info }]
        .into_iter()
        .map(|mut s| {
            s.rows.retain(|r| !r.value.is_empty());
            s
        })
        .filter(|s| !s.rows.is_empty())
        .collect())
}

// ---------- Write ----------

/// Splits "3/12" into the number and the total ("" when absent).
fn split_total(text: &str) -> (&str, &str) {
    text.split_once('/').map_or((text.trim(), ""), |(n, t)| (n.trim(), t.trim()))
}

fn set_or_remove(tag: &mut Tag, key: ItemKey, value: &str) {
    if value.is_empty() {
        tag.remove_key(key);
    } else {
        tag.insert_text(key, value.to_string());
    }
}

fn apply_fields(tag: &mut Tag, values: &HashMap<String, String>) {
    for def in &FIELDS {
        let value = values.get(def.key).map_or("", |v| v.trim());
        match def.key {
            "track" | "disc" => {
                let total_key = if def.key == "track" { ItemKey::TrackTotal } else { ItemKey::DiscTotal };
                let (number, total) = split_total(value);
                set_or_remove(tag, def.item.clone(), number);
                set_or_remove(tag, total_key, total);
            }
            "year" => {
                tag.remove_key(ItemKey::Year); // both keys hold the date in some formats
                set_or_remove(tag, def.item.clone(), value);
            }
            "comment" => {
                tag.remove_key(ItemKey::Description); // read as a comment too, so it must not outlive an edit
                set_or_remove(tag, def.item.clone(), value);
            }
            _ => set_or_remove(tag, def.item.clone(), value),
        }
    }
}

/// Windows refuses to replace a file that something still has open, so retry for a moment.
fn replace_file(from: &Path, to: &Path) -> Result<()> {
    let mut last = String::new();
    for _ in 0..8 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        thread::sleep(Duration::from_millis(250));
    }
    Err(format!("Could not replace the file: {last}"))
}

/// values: { "title": ..., ... } (an empty value removes the tag). new_cover: None keeps the existing cover.
/// Tags the editor does not show are kept as they are; the audio is never touched.
pub fn write(path: &Path, values: &HashMap<String, String>, new_cover: Option<&Cover>) -> Result<()> {
    let mut file = open(path, false, true)?;
    let kind = main_tag(&file).map_or_else(|| file.primary_tag_type(), Tag::tag_type);
    if file.tag(kind).is_none() {
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.tag_mut(kind).ok_or("This file cannot hold tags.")?;

    apply_fields(tag, values);
    if kind == TagType::Id3v2 {
        // the comment may also live in a TXXX:comment frame, which would come back after clearing it
        let mut native = Id3v2Tag::from(std::mem::replace(tag, Tag::new(kind)));
        native.remove_user_text("comment");
        *tag = Tag::from(native);
    }
    if let Some(cover) = new_cover {
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
        let picture = Picture::unchecked(cover.data.clone()).pic_type(PictureType::CoverFront).mime_type(MimeType::from_str(&cover.mime)).build();
        tag.push_picture(picture);
    }

    let extension = path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{stem}.editing.{extension}"));
    let result = fs::copy(path, &temp)
        .map_err(|e| e.to_string())
        .and_then(|_| file.save_to_path(&temp, WriteOptions::new().use_id3v23(true)).map_err(|e| e.to_string()))
        .and_then(|_| replace_file(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Makes a one second song with ffmpeg. Returns None when ffmpeg is not installed (the test is then skipped).
    fn make_song(dir: &Path, name: &str, with_cover: bool) -> Option<std::path::PathBuf> {
        let file = dir.join(name);
        let cover = dir.join("cover.png");
        Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "lavfi", "-i", "color=c=red:s=64x64", "-frames:v", "1"]).arg(&cover).status().ok()?;
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=1"]);
        if with_cover && name.ends_with(".mp3") {
            cmd.arg("-i").arg(&cover).args(["-map", "0:a", "-map", "1:v", "-disposition:v", "attached_pic"]);
        }
        cmd.args(["-metadata", "title=Old title", "-metadata", "artist=Old artist", "-metadata", "comment=old comment", "-metadata", "date=2020", "-metadata", "track=2/9", "-metadata", "mood=Calm", "-metadata", "genre=Rock"]);
        cmd.arg(&file);
        cmd.status().ok()?.success().then_some(file)
    }

    fn probe_tags(file: &Path) -> String {
        let out = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format_tags:stream_tags:stream=codec_name", "-of", "default=nw=1"]).arg(file).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_lowercase()
    }

    fn audio_md5(file: &Path) -> String {
        let out = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(file).args(["-map", "0:a", "-c", "copy", "-f", "md5", "-"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn round_trip(name: &str, with_cover: bool) {
        let dir = std::env::temp_dir().join(format!("mp-tags-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let Some(file) = make_song(&dir, name, with_cover) else { eprintln!("ffmpeg missing: skipped"); return };

        let fields = read_fields(&file).unwrap();
        let get = |k: &str| fields.iter().find(|f| f.key == k).unwrap().value.clone();
        eprintln!("{name} read: title={:?} comment={:?} year={:?} track={:?} genre={:?}", get("title"), get("comment"), get("year"), get("track"), get("genre"));
        assert_eq!(get("title"), "Old title");
        assert_eq!(get("comment"), "old comment");
        assert_eq!(get("year"), "2020");
        assert_eq!(get("track"), "2/9");
        assert_eq!(get("genre"), "Rock");
        let summary = read_summary(&file).unwrap();
        assert_eq!((summary.title.as_str(), summary.year, summary.track), ("Old title", Some(2020), Some(2)));
        assert!((summary.duration - 1.0).abs() < 0.2, "duration {}", summary.duration);
        let details = read_details(&file).unwrap();
        eprintln!("{name} details: {}", serde_json::to_string(&details).unwrap());

        let before = audio_md5(&file);
        let png = Cover { data: fs::read(dir.join("cover.png")).unwrap(), mime: "image/png".into() };
        let edit = values(&[("title", "New \"title\"; \u{e9}"), ("artist", ""), ("album", "Alb"), ("year", "2021-05-03"), ("track", "3/12"), ("disc", "1/2"), ("comment", "line1\nline2"), ("genre", "Jazz")]);
        write(&file, &edit, Some(&png)).unwrap();

        let after = read_fields(&file).unwrap();
        let get = |k: &str| after.iter().find(|f| f.key == k).unwrap().value.clone();
        assert_eq!(get("title"), "New \"title\"; \u{e9}");
        assert_eq!(get("artist"), ""); // removed
        assert_eq!(get("album"), "Alb");
        assert_eq!(get("year"), "2021-05-03");
        assert_eq!(get("track"), "3/12");
        assert_eq!(get("disc"), "1/2");
        assert_eq!(get("comment"), "line1\nline2");
        assert_eq!(get("genre"), "Jazz");
        assert_eq!(read_picture(&file).unwrap().mime, "image/png");
        assert_eq!(audio_md5(&file), before, "audio must be untouched");
        let probed = probe_tags(&file);
        eprintln!("{name} ffprobe: {}", probed.replace('\n', " | "));
        assert!(probed.contains("mood=calm"), "unedited tags are kept");
        assert!(!probed.contains("old comment"), "old comment frames are gone");

        // clearing the comment really clears it
        write(&file, &values(&[("comment", "")]), None).unwrap();
        let cleared = read_fields(&file).unwrap();
        assert_eq!(cleared.iter().find(|f| f.key == "comment").unwrap().value, "");
        write(&file, &edit, None).unwrap();
        assert!(!fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".editing")), "temp file removed");

        // second write without a new cover keeps the cover
        write(&file, &edit, None).unwrap();
        assert!(read_picture(&file).is_some());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mp3_round_trip() {
        round_trip("t.mp3", true);
    }

    #[test]
    fn opus_round_trip() {
        round_trip("t.opus", false);
    }

    #[test]
    fn file_without_tags_gets_a_tag() {
        let dir = std::env::temp_dir().join(format!("mp-tags-bare-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bare.mp3");
        let ok = Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=duration=1", "-map_metadata", "-1", "-write_id3v2", "0", "-write_xing", "0"]).arg(&file).status().map(|s| s.success()).unwrap_or(false);
        if !ok { eprintln!("ffmpeg missing: skipped"); return }
        write(&file, &values(&[("title", "Fresh")]), None).unwrap();
        assert_eq!(read_summary(&file).unwrap().title, "Fresh");
        fs::remove_dir_all(&dir).ok();
    }
}
