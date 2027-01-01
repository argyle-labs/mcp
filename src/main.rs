plugin_toolkit::instrument::bootstrap!();
use mcp as _;
use plugin_toolkit::plugin::PluginServer;

fn main() -> plugin_toolkit::anyhow::Result<()> {
    PluginServer::named("mcp", plugin_toolkit::plugin_version!())
        .tools(["mcp."])
        .instance_config::<mcp::instance::McpServerInstance>()
        .serve()
}
