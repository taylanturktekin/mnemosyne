use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub owner: String,
    pub host: String,
    pub port: u16,
    #[serde(default = "default_service_label")]
    pub service_label: String,
    pub data_dir: PathBuf,
    pub budgets: BudgetsConfig,
    pub ollama: OllamaConfig,
    pub mirror: MirrorConfig,
}

fn default_service_label() -> String {
    "com.mnemosyne.server".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetsConfig {
    pub core_default: usize,
    pub working_default: usize,
    pub ordinary_retrieval: usize,
    pub complex_retrieval: usize,
    pub historical_max: usize,
    pub combined_target: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    pub enabled: bool,
    pub base_url: String,
    pub embedding_model: String,
    pub extraction_model: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorConfig {
    pub auto_sync: bool,
    pub sync_project_handoffs: bool,
}

impl Default for Config {
    fn default() -> Self {
        let data_dir = default_data_dir();
        Self {
            owner: "User".to_string(),
            host: "127.0.0.1".to_string(),
            port: 7749,
            service_label: default_service_label(),
            data_dir,
            budgets: BudgetsConfig {
                core_default: 800,
                working_default: 800,
                ordinary_retrieval: 1000,
                complex_retrieval: 1200,
                historical_max: 3000,
                combined_target: 3000,
            },
            ollama: OllamaConfig {
                enabled: true,
                base_url: "http://127.0.0.1:11434".to_string(),
                embedding_model: "bge-m3".to_string(),
                extraction_model: "qwen3:1.7b".to_string(),
                timeout_secs: 60,
            },
            mirror: MirrorConfig {
                auto_sync: true,
                sync_project_handoffs: true,
            },
        }
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(env_dir) = std::env::var("MNEMOSYNE_DATA_DIR") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir);
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".mnemosyne")
}

impl Config {
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("mnemosyne.db")
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.toml")
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.data_dir.join("exports")
    }

    pub fn load_or_default(data_dir_override: Option<&Path>) -> Result<Self> {
        let base_dir = data_dir_override
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);
        let cfg_path = base_dir.join("config.toml");
        if cfg_path.exists() {
            let raw = fs::read_to_string(&cfg_path)
                .with_context(|| format!("failed to read {}", cfg_path.display()))?;
            let mut cfg: Config = toml::from_str(&raw)
                .with_context(|| format!("failed to parse {}", cfg_path.display()))?;
            cfg.data_dir = base_dir;
            Ok(cfg)
        } else {
            let mut cfg = Config::default();
            cfg.data_dir = base_dir;
            Ok(cfg)
        }
    }

    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        enforce_dir_mode_0700(&self.data_dir);
        fs::create_dir_all(self.exports_dir())?;
        enforce_dir_mode_0700(&self.exports_dir());
        let projects_dir = self.exports_dir().join("projects");
        fs::create_dir_all(&projects_dir)?;
        enforce_dir_mode_0700(&projects_dir);
        let toml_str = toml::to_string_pretty(self)?;
        let cfg_path = self.config_path();
        fs::write(&cfg_path, toml_str)?;
        enforce_file_mode_0600(&cfg_path);
        Ok(())
    }
}

/// Restricts directory permissions to owner-only (`0700`) on Unix systems.
pub fn enforce_dir_mode_0700(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Restricts file permissions to owner-only (`0600`) on Unix systems.
pub fn enforce_file_mode_0600(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}
