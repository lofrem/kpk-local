use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Настройки приложения, которые должны переживать перезапуск.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub history_dir: Option<String>,
}

pub fn config_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        PathBuf::from(dir).join("da-counter").join("config.json")
    } else if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
        PathBuf::from(home)
            .join(".config")
            .join("da-counter")
            .join("config.json")
    } else {
        PathBuf::from("da-counter-config.json")
    }
}

pub fn load() -> Result<Config, String> {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(data) => serde_json::from_str(&data)
            .map_err(|error| format!("не удалось разобрать {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(error) => Err(format!("не удалось прочитать {}: {error}", path.display())),
    }
}

pub fn save(config: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("не удалось создать {}: {error}", parent.display()))?;
    }

    let json = serde_json::to_string_pretty(config)
        .map_err(|error| format!("не удалось сериализовать настройки: {error}"))?;
    fs::write(&path, format!("{json}\n"))
        .map_err(|error| format!("не удалось записать {}: {error}", path.display()))?;
    Ok(())
}

pub fn save_history_dir(dir: &std::path::Path) -> Result<(), String> {
    save(&Config {
        history_dir: Some(dir.display().to_string()),
    })
}
