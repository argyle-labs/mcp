use plugin_toolkit::serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(crate = "plugin_toolkit::serde")]
pub struct Manifest {
    pub plugin: PluginSection,
}

#[derive(Deserialize)]
#[serde(crate = "plugin_toolkit::serde")]
pub struct PluginSection {
    #[serde(default)]
    pub mcp: Option<McpSection>,
}

#[derive(Deserialize, Default)]
#[serde(crate = "plugin_toolkit::serde")]
pub struct McpSection {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    pub token_env: Option<String>,
    pub url: Option<String>,
    #[serde(default)]
    pub urls: Vec<String>,
}

impl McpSection {
    pub fn urls(&self) -> Vec<String> {
        if !self.urls.is_empty() {
            self.urls.clone()
        } else if let Some(u) = &self.url {
            vec![u.clone()]
        } else {
            vec![]
        }
    }

    pub fn command_nonempty(&self) -> Option<&str> {
        if self.command.is_empty() {
            None
        } else {
            Some(&self.command)
        }
    }
}

pub fn parse_path(path: &str) -> plugin_toolkit::anyhow::Result<(Manifest, String)> {
    use plugin_toolkit::anyhow::Context;

    let resolved = plugin_toolkit::path::expand_tilde(path);
    let abs = std::fs::canonicalize(&resolved)
        .with_context(|| format!("manifest not found: {resolved}"))?;
    let text = std::fs::read_to_string(&abs)
        .with_context(|| format!("failed to read {}", abs.display()))?;
    let manifest: Manifest = toml::from_str(&text)
        .with_context(|| format!("invalid orca-plugin.toml at {}", abs.display()))?;
    Ok((manifest, abs.to_string_lossy().into_owned()))
}
