use std::sync::Arc;

use plugin_toolkit::contract::config::OrcaEnv;
use plugin_toolkit::core_tables;
use plugin_toolkit::mcp::client::{
    McpPool, McpRegistry, McpServerConfig, PluginMcp, PluginMcpManifest,
};

#[derive(Debug)]
struct CoreTablesRegistry;

impl McpRegistry for CoreTablesRegistry {
    fn servers(&self) -> Vec<(String, McpServerConfig)> {
        core_tables::mcp_servers::list()
            .unwrap_or_default()
            .into_iter()
            .map(|row| {
                (
                    row.name,
                    McpServerConfig {
                        command: row.command,
                        args: row.args,
                        env: row.env,
                        token: None,
                        fallback_urls: vec![],
                    },
                )
            })
            .collect()
    }

    fn enabled_plugins(&self) -> Vec<PluginMcp> {
        core_tables::plugins::list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.enabled)
            .map(|p| {
                let server = crate::manifest::parse_path(&p.manifest_path)
                    .ok()
                    .and_then(|(manifest, _)| manifest.plugin.mcp)
                    .and_then(|mcp| {
                        let manifest = PluginMcpManifest {
                            urls: mcp.urls(),
                            command: mcp.command_nonempty().map(str::to_owned),
                            args: mcp.args,
                            env: mcp.env,
                            token_env: mcp.token_env,
                        };
                        let creds = core_tables::plugin_creds::list(&p.id)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|c| (c.key, c.value));
                        McpServerConfig::from_plugin_manifest(manifest, creds)
                    });
                PluginMcp {
                    id: p.id,
                    command_map: p.command_map,
                    server,
                }
            })
            .collect()
    }
}

pub(crate) fn mcp_pool(env: &OrcaEnv) -> McpPool {
    McpPool::new(env).with_registry(Arc::new(CoreTablesRegistry))
}
