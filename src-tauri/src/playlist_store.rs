//! Playlists saved in playlists.json (same folder as settings.json). Editable while the app is off:
//!   { "playlists": [ { "id": "abc", "name": "Road trip", "songs": ["C:\\Music\\a.mp3"] } ] }
//! "id" may be left out when editing by hand, it is added on load.

use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_NAME: usize = 80;

#[derive(Clone, Debug, Serialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub songs: Vec<String>,
}

/// What the windows need to list a playlist.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub count: usize,
    /// The first song (its cover is shown next to the name), if any.
    pub first: Option<String>,
}

fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{nanos:x}{:x}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn clean_name(name: &str) -> String {
    name.trim().chars().take(MAX_NAME).collect()
}

pub struct PlaylistStore {
    file: PathBuf,
    items: Vec<Playlist>,
}

impl PlaylistStore {
    pub fn new(file: PathBuf) -> Self {
        let mut store = Self { file, items: Vec::new() };
        store.load();
        store
    }

    /// (Re)reads the file. Invalid entries are skipped; an unreadable file is copied to `.broken` so a later save cannot destroy it.
    pub fn load(&mut self) {
        self.items.clear();
        let Ok(text) = fs::read_to_string(&self.file) else { return }; // no file yet
        let Ok(data) = serde_json::from_str::<Value>(&text) else {
            let _ = fs::copy(&self.file, self.file.with_extension("json.broken"));
            return;
        };
        let list = if data.is_array() { Some(&data) } else { data.get("playlists") };
        let mut ids = HashSet::new();
        for entry in list.and_then(Value::as_array).into_iter().flatten() {
            let name = clean_name(entry.get("name").and_then(Value::as_str).unwrap_or(""));
            if name.is_empty() {
                continue;
            }
            let mut id = entry.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            while id.is_empty() || ids.contains(&id) {
                id = new_id();
            }
            ids.insert(id.clone());
            let songs = entry
                .get("songs")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(String::from).collect())
                .unwrap_or_default();
            self.items.push(Playlist { id, name, songs });
        }
    }

    /// Writes the file atomically (temp file, then rename).
    pub fn save(&self) {
        if let Some(dir) = self.file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = self.file.with_extension("json.tmp");
        let body = serde_json::json!({ "playlists": self.items });
        if let Ok(text) = serde_json::to_string_pretty(&body) {
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, &self.file);
            }
        }
    }

    pub fn list(&self) -> Vec<Summary> {
        self.items.iter().map(|p| Summary { id: p.id.clone(), name: p.name.clone(), count: p.songs.len(), first: p.songs.first().cloned() }).collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn get(&self, id: &str) -> Option<&Playlist> {
        self.items.iter().find(|p| p.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Playlist> {
        self.items.iter_mut().find(|p| p.id == id)
    }

    /// Returns an error text, or None when the name can be used.
    pub fn validate_name(&self, name: &str, except_id: Option<&str>) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return Some("Enter a name.".into());
        }
        if name.chars().count() > MAX_NAME {
            return Some(format!("Use at most {MAX_NAME} characters."));
        }
        let taken = self.items.iter().any(|p| Some(p.id.as_str()) != except_id && p.name.to_lowercase() == name.to_lowercase());
        taken.then(|| "A playlist with this name already exists.".into())
    }

    pub fn create(&mut self, name: &str, songs: Vec<String>) -> Playlist {
        let mut seen = HashSet::new();
        let songs = songs.into_iter().filter(|s| seen.insert(s.clone())).collect();
        let playlist = Playlist { id: new_id(), name: clean_name(name), songs };
        self.items.push(playlist.clone());
        self.save();
        playlist
    }

    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let name = clean_name(name);
        let Some(playlist) = self.get_mut(id) else { return false };
        playlist.name = name;
        self.save();
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|p| p.id != id);
        let removed = self.items.len() != before;
        if removed {
            self.save();
        }
        removed
    }

    /// Moves the playlist at `from` so that it ends up at position `to` in the list.
    pub fn move_playlist(&mut self, from: usize, to: usize) -> bool {
        let len = self.items.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let playlist = self.items.remove(from);
        self.items.insert(to, playlist);
        self.save();
        true
    }

    /// A song is only added once per playlist. Returns how many were added.
    pub fn add_songs(&mut self, id: &str, paths: &[String]) -> usize {
        let Some(playlist) = self.get_mut(id) else { return 0 };
        let mut have: HashSet<String> = playlist.songs.iter().cloned().collect();
        let mut added = 0;
        for path in paths {
            if have.insert(path.clone()) {
                playlist.songs.push(path.clone());
                added += 1;
            }
        }
        if added > 0 {
            self.save();
        }
        added
    }

    pub fn remove_song(&mut self, id: &str, index: usize) -> bool {
        let Some(playlist) = self.get_mut(id) else { return false };
        if index >= playlist.songs.len() {
            return false;
        }
        playlist.songs.remove(index);
        self.save();
        true
    }

    /// Moves the song at `from` so that it ends up at position `to` (both are positions in the current list).
    pub fn move_song(&mut self, id: &str, from: usize, to: usize) -> bool {
        let Some(playlist) = self.get_mut(id) else { return false };
        let len = playlist.songs.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let song = playlist.songs.remove(from);
        playlist.songs.insert(to, song);
        self.save();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mp-test-{name}-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("playlists.json")
    }

    #[test]
    fn create_save_and_reload() {
        let file = temp_file("reload");
        let mut store = PlaylistStore::new(file.clone());
        let pl = store.create("Road trip", vec!["a.mp3".into(), "b.opus".into(), "a.mp3".into()]);
        assert_eq!(store.get(&pl.id).unwrap().songs, ["a.mp3", "b.opus"]); // duplicates dropped
        let again = PlaylistStore::new(file);
        assert_eq!(again.list(), store.list());
    }

    #[test]
    fn names_are_validated() {
        let mut store = PlaylistStore::new(temp_file("names"));
        let pl = store.create("Mix", vec![]);
        assert!(store.validate_name("  ", None).is_some());
        assert!(store.validate_name("mix", None).is_some()); // case-insensitive duplicate
        assert!(store.validate_name("mix", Some(&pl.id)).is_none()); // renaming to itself is fine
        assert!(store.validate_name(&"x".repeat(81), None).is_some());
    }

    #[test]
    fn songs_are_added_once_and_removed_by_index() {
        let mut store = PlaylistStore::new(temp_file("songs"));
        let id = store.create("Mix", vec![]).id;
        assert_eq!(store.add_songs(&id, &["a".into(), "b".into(), "a".into()]), 2);
        assert_eq!(store.add_songs(&id, &["b".into()]), 0);
        assert!(!store.remove_song(&id, 5));
        assert!(store.remove_song(&id, 0));
        assert_eq!(store.get(&id).unwrap().songs, ["b"]);
        assert!(store.remove(&id));
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn songs_can_be_moved() {
        let file = temp_file("move");
        let mut store = PlaylistStore::new(file.clone());
        let id = store.create("Mix", vec!["a".into(), "b".into(), "c".into(), "d".into()]).id;
        assert!(store.move_song(&id, 0, 2));
        assert_eq!(store.get(&id).unwrap().songs, ["b", "c", "a", "d"]);
        assert!(store.move_song(&id, 3, 0));
        assert_eq!(store.get(&id).unwrap().songs, ["d", "b", "c", "a"]);
        assert!(!store.move_song(&id, 1, 1)); // same place: nothing to do
        assert!(!store.move_song(&id, 4, 0)); // out of range
        assert!(!store.move_song(&id, 0, 4));
        assert!(!store.move_song("nope", 0, 1));
        assert_eq!(PlaylistStore::new(file).get(&id).unwrap().songs, ["d", "b", "c", "a"]); // saved
    }

    #[test]
    fn playlists_can_be_moved() {
        let file = temp_file("move-lists");
        let mut store = PlaylistStore::new(file.clone());
        for name in ["A", "B", "C"] {
            store.create(name, vec![]);
        }
        let names = |s: &PlaylistStore| s.list().into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert!(store.move_playlist(2, 0));
        assert_eq!(names(&store), ["C", "A", "B"]);
        assert!(store.move_playlist(0, 1));
        assert_eq!(names(&store), ["A", "C", "B"]);
        assert!(!store.move_playlist(1, 1));
        assert!(!store.move_playlist(3, 0));
        assert!(!store.move_playlist(0, 3));
        assert_eq!(names(&PlaylistStore::new(file)), ["A", "C", "B"]); // saved
    }

    #[test]
    fn hand_edited_files_are_repaired_and_broken_ones_kept() {
        let file = temp_file("manual");
        fs::write(&file, r#"{"playlists":[{"name":"A","songs":["x",3,""]},{"name":""},{"id":"d","name":"B"},{"id":"d","name":"C"}]}"#).unwrap();
        let store = PlaylistStore::new(file.clone());
        let list = store.list();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].count, 1); // only the valid song
        assert_ne!(list[1].id, list[2].id); // duplicate id replaced
        fs::write(&file, "{ not json").unwrap();
        assert_eq!(PlaylistStore::new(file.clone()).len(), 0);
        assert!(file.with_extension("json.broken").exists());
    }
}
