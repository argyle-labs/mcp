#![allow(clippy::disallowed_types)]

use std::collections::HashMap;

use plugin_toolkit::anyhow::Result;
use plugin_toolkit::contract::config::OrcaEnv;
use plugin_toolkit::instances::{InstanceConfig, instances};
use plugin_toolkit::mcp::client::McpServerConfig;
use plugin_toolkit::secrets::get_required;
use plugin_toolkit::tool_manifest::minimal_ctx;

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct McpServerInstance {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
}

impl InstanceConfig for McpServerInstance {
    const PLUGIN: &'static str = "mcp";
}

pub fn servers() -> Result<Vec<(String, McpServerConfig)>> {
    let mut ctx = minimal_ctx(OrcaEnv::default());
    ctx.set_plugin_principal(McpServerInstance::PLUGIN);
    instances::<McpServerInstance>(&ctx)?
        .into_iter()
        .filter(|i| i.enabled)
        .map(|i| {
            let mut env = i.config.env;
            for (key, decl) in &i.secrets {
                let value = get_required(&decl.path.to_string())?;
                env.insert(key.clone(), value.expose_secret().to_owned());
            }
            Ok((
                i.name,
                McpServerConfig {
                    command: i.config.command,
                    args: i.config.args,
                    env,
                    token: None,
                    fallback_urls: vec![],
                },
            ))
        })
        .collect()
}

pub fn server(name: &str) -> Result<McpServerConfig> {
    servers()?
        .into_iter()
        .find_map(|(n, c)| (n == name).then_some(c))
        .ok_or_else(|| plugin_toolkit::anyhow::anyhow!("MCP server '{name}' is not registered"))
}
