use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::History;

pub const HISTORY_FILE_NAME: &str = "history.json";

/// Папка истории по умолчанию — текущий рабочий каталог.
pub fn default_history_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Создаёт папку (если нужно) и возвращает её канонический путь.
pub fn prepare_history_dir(dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|error| format!("не удалось создать {}: {error}", dir.display()))?;
    let canonical = fs::canonicalize(dir)
        .map_err(|error| format!("не удалось открыть {}: {error}", dir.display()))?;
    if !canonical.is_dir() {
        return Err(format!("{} — это не папка", canonical.display()));
    }
    Ok(canonical)
}

/// Читает историю. Если файла ещё нет — возвращает пустую историю.
pub fn load_history(path: &Path) -> Result<History, String> {
    match fs::read_to_string(path) {
        Ok(data) => {
            let mut history: History = serde_json::from_str(&data)
                .map_err(|error| format!("не удалось разобрать {}: {error}", path.display()))?;
            history.migrate_legacy_bets();
            Ok(history)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(History::default()),
        Err(error) => Err(format!("не удалось прочитать {}: {error}", path.display())),
    }
}

/// Сохраняет историю атомарно: сначала во временный файл, затем переименование.
pub fn save_history(path: &Path, history: &History) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("не удалось создать {}: {error}", parent.display()))?;
    }

    let mut json = serde_json::to_string_pretty(history)
        .map_err(|error| format!("не удалось сериализовать историю: {error}"))?;
    json.push('\n');

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(HISTORY_FILE_NAME);
    let temp_path = path.with_file_name(format!(".{file_name}.tmp"));

    fs::write(&temp_path, json)
        .map_err(|error| format!("не удалось записать {}: {error}", temp_path.display()))?;
    fs::rename(&temp_path, path)
        .map_err(|error| format!("не удалось заменить {}: {error}", path.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bet, PairRecord, Press};
    use chrono::Local;

    fn sample_history() -> History {
        let now = Local::now();
        History {
            pairs: vec![PairRecord {
                id: 1,
                bets: vec![
                    Bet {
                        name: "Иван".to_owned(),
                        expected_words: 12,
                    },
                    Bet {
                        name: "Пётр".to_owned(),
                        expected_words: 8,
                    },
                ],
                name: String::new(),
                expected_words: None,
                started_at: now,
                ended_at: now,
                duration_secs: 0,
                words: 2,
                presses: vec![
                    Press {
                        number: 1,
                        at: now,
                        elapsed_secs: 0,
                    },
                    Press {
                        number: 2,
                        at: now,
                        elapsed_secs: 0,
                    },
                ],
            }],
        }
    }

    #[test]
    fn missing_file_is_an_empty_history() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.json");

        let history = load_history(&path).unwrap();

        assert!(history.pairs.is_empty());
    }

    #[test]
    fn history_survives_save_and_load() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.json");
        let history = sample_history();

        save_history(&path, &history).unwrap();
        let loaded = load_history(&path).unwrap();

        assert_eq!(loaded.pairs.len(), 1);
        assert_eq!(loaded.pairs[0].id, 1);
        assert_eq!(loaded.pairs[0].bets.len(), 2);
        assert_eq!(loaded.pairs[0].bets[0].name, "Иван");
        assert_eq!(loaded.pairs[0].bets[1].expected_words, 8);
        assert_eq!(loaded.pairs[0].words, 2);
        assert_eq!(loaded.pairs[0].presses.len(), 2);
        assert!(path.exists());
        assert!(!path.with_file_name(".history.json.tmp").exists());
    }

    #[test]
    fn prepare_history_dir_creates_nested_directory() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("nested").join("history");

        let prepared = prepare_history_dir(&dir).unwrap();

        assert!(prepared.is_dir());
        assert_eq!(prepared, fs::canonicalize(&dir).unwrap());
    }

    #[test]
    fn broken_json_returns_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.json");
        fs::write(&path, "{ definitely not json").unwrap();

        assert!(load_history(&path).is_err());
    }
}
