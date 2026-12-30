//! История распознаваний: только текст, только на этом компьютере.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const MAX_ENTRIES: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: u64,
    /// Начало записи, мс с 1970 года.
    pub at: u64,
    pub text: String,
    pub seconds: f32,
    pub language: String,
    /// Приложение, в которое диктовали.
    #[serde(default)]
    pub app: Option<String>,
}

pub struct History {
    path: PathBuf,
    entries: Vec<Entry>,
}

impl History {
    /// Нечитаемый файл не затирается, а откладывается в сторону.
    pub fn open(path: PathBuf) -> History {
        let entries = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                let _ = fs::rename(&path, path.with_extension("broken.json"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        History { path, entries }
    }

    /// Новые сверху.
    pub fn list(&self) -> Vec<Entry> {
        self.entries.iter().rev().cloned().collect()
    }

    pub fn add(&mut self, mut entry: Entry) -> io::Result<()> {
        entry.id = self.next_id();
        self.entries.push(entry);
        let extra = self.entries.len().saturating_sub(MAX_ENTRIES);
        self.entries.drain(..extra);
        self.save()
    }

    pub fn remove(&mut self, id: u64) -> io::Result<()> {
        self.entries.retain(|e| e.id != id);
        self.save()
    }

    /// Возвращает удалённую запись на её место по времени.
    pub fn restore(&mut self, mut entry: Entry) -> io::Result<()> {
        // номер последней записи после удаления мог достаться новой
        if self.entries.iter().any(|e| e.id == entry.id) {
            entry.id = self.next_id();
        }
        let place = self.entries.partition_point(|e| e.at <= entry.at);
        self.entries.insert(place, entry);
        self.save()
    }

    fn next_id(&self) -> u64 {
        self.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        self.save()
    }

    /// Удаляет записи старше `days` дней; 0 означает «хранить всегда».
    pub fn expire(&mut self, days: u32, now_ms: u64) -> io::Result<()> {
        if days == 0 {
            return Ok(());
        }
        let oldest = now_ms.saturating_sub(days as u64 * 86_400_000);
        let before = self.entries.len();
        self.entries.retain(|e| e.at >= oldest);
        if self.entries.len() == before { Ok(()) } else { self.save() }
    }

    fn save(&self) -> io::Result<()> {
        crate::store::write_private(&self.path, &serde_json::to_vec(&self.entries)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("stt-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("history.json")
    }

    fn entry(at: u64, text: &str) -> Entry {
        Entry { id: 0, at, text: text.into(), seconds: 1.0, language: "ru".into(), app: None }
    }

    #[test]
    fn survives_reopen_and_expires() {
        let path = temp("reopen");
        let mut h = History::open(path.clone());
        h.add(entry(1_000, "старое")).unwrap();
        h.add(entry(90_000_000_000, "новое")).unwrap();
        h.expire(0, 90_000_000_000).unwrap();
        assert_eq!(h.list().len(), 2);

        let mut h = History::open(path);
        assert_eq!(h.list()[0].text, "новое");
        h.expire(30, 90_000_000_000).unwrap();
        assert_eq!(h.list().len(), 1);
        h.remove(h.list()[0].id).unwrap();
        assert!(h.list().is_empty());
    }

    #[test]
    fn a_removed_entry_returns_to_its_place() {
        let mut h = History::open(temp("restore"));
        for (at, text) in [(1, "а"), (2, "б"), (3, "в")] {
            h.add(entry(at, text)).unwrap();
        }
        let (last, middle) = (h.list()[0].clone(), h.list()[1].clone());
        h.remove(last.id).unwrap();
        h.remove(middle.id).unwrap();
        h.add(entry(4, "г")).unwrap();
        h.restore(last).unwrap();
        h.restore(middle).unwrap();
        let list = h.list();
        assert_eq!(list.iter().map(|e| e.text.as_str()).collect::<String>(), "гвба");
        let mut ids: Vec<u64> = list.iter().map(|e| e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let path = temp("broken");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{не json").unwrap();
        assert!(History::open(path.clone()).list().is_empty());
        assert!(path.with_extension("broken.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn readable_only_by_owner() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp("mode");
        History::open(path.clone()).add(entry(1, "x")).unwrap();
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
