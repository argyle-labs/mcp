#![allow(clippy::disallowed_types)]

use plugin_toolkit::anyhow;
use plugin_toolkit::contract;
use plugin_toolkit::core_tables;
use plugin_toolkit::prelude::*;
use plugin_toolkit::serde_json as sj;
use std::sync::Arc;

use crate::registry::mcp_pool;
use crate::sync::mcp_sync_server;
use plugin_toolkit::mcp::types::{McpContent, SyncToolsServerEntry};

#[orca::object(args)]
pub struct McpUpdateArgs {
    #[orca(description = "Registered MCP server. Required unless `sync_all` is set.")]
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub map_orca_tool: Option<String>,
    #[arg(long)]
    pub map_external_tool: Option<String>,
    #[arg(long)]
    pub unmap_orca_tool: Option<String>,
    #[orca(default)]
    #[arg(long)]
    pub sync: bool,
    #[orca(default)]
    #[arg(long)]
    pub sync_all: bool,
}

#[orca::object(no_clone, default, omit_empty)]
pub struct McpUpdateOutput {
    pub applied: Vec<String>,
    pub synced: Vec<SyncToolsServerEntry>,
}

#[orca::tool(
    id = "01a2641e-ed38-718a-a4d8-9dc1a3a3e655",
    domain = "mcp",
    verb = "update",
    role = "admin",
    description = "Map or unmap a federated tool, or discover and map a registered server's tools."
)]
async fn mcp_update(
    args: McpUpdateArgs,
    _ctx: &contract::ToolCtx,
) -> anyhow::Result<McpUpdateOutput> {
    let mut out = McpUpdateOutput::default();

    match (
        args.map_orca_tool.as_deref(),
        args.map_external_tool.as_deref(),
    ) {
        (Some(orca), Some(ext)) => {
            let name = args
                .name
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("name required to create a mapping"))?;
            crate::instance::server(name)?;
            core_tables::tool_mappings::upsert(&core_tables::tool_mappings::MappingRow {
                orca_tool: orca.to_string(),
                mcp_name: name.to_string(),
                external_tool: ext.to_string(),
                match_type: "explicit".to_string(),
                confidence: None,
                enabled: true,
            })?;
            out.applied.push(format!("mapping:{orca}->{name}:{ext}"));
        }
        (Some(_), None) | (None, Some(_)) => {
            anyhow::bail!("map_orca_tool and map_external_tool must be set together");
        }
        (None, None) => {}
    }

    if let Some(orca) = &args.unmap_orca_tool {
        let changed = core_tables::tool_mappings::remove(orca)?;
        out.applied.push(format!(
            "unmapped:{orca}:{}",
            if changed { "yes" } else { "absent" }
        ));
    }

    if args.sync {
        let targets = if args.sync_all {
            crate::instance::servers()?
        } else {
            let name = args
                .name
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("sync requires name or sync_all=true"))?;
            vec![(name.to_string(), crate::instance::server(name)?)]
        };
        out.synced = targets
            .iter()
            .map(|(name, config)| match mcp_sync_server(name, config) {
                Ok((added, skipped)) => SyncToolsServerEntry {
                    server: name.clone(),
                    added: added as u32,
                    skipped: skipped as u32,
                    error: None,
                },
                Err(e) => SyncToolsServerEntry {
                    server: name.clone(),
                    added: 0,
                    skipped: 0,
                    error: Some(e.to_string()),
                },
            })
            .collect();
        out.applied.push("sync".to_string());
    }

    if out.applied.is_empty() {
        anyhow::bail!("no update operation specified");
    }
    Ok(out)
}

#[orca::object(args)]
pub struct McpRunArgs {
    pub server: String,
    pub tool: String,
    #[arg(skip)]
    pub args: Option<sj::Map<String, sj::Value>>,
}

#[orca::object(no_clone, omit_empty)]
pub struct McpRunOutput {
    pub content: Vec<McpContent>,
    pub is_error: bool,
    pub structured_content: Option<sj::Value>,
}

#[orca::tool(
    id = "01a2641e-ed38-7ac4-a039-31c51b7b9816",
    domain = "mcp",
    verb = "run",
    role = "admin",
    description = "Invoke a tool on a registered MCP server."
)]
async fn mcp_run(args: McpRunArgs, ctx: &contract::ToolCtx) -> anyhow::Result<McpRunOutput> {
    let arguments = match args.args {
        Some(m) => sj::Value::Object(m),
        None => sj::json!({}),
    };
    let pool = Arc::new(mcp_pool(&ctx.config.env));
    let client = pool
        .get_or_connect(&args.server)
        .await
        .map_err(|e| anyhow::anyhow!("connect to mcp server '{}': {e}", args.server))?;
    let cid = "tool:mcp.run";
    let raw = match client.call_tool(&args.tool, arguments, cid).await {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("MCP server closed") {
                pool.evict(&args.server).await;
            }
            return Err(e);
        }
    };
    Ok(parse_mcp_call_result(raw))
}

fn parse_mcp_call_result(raw: sj::Value) -> McpRunOutput {
    let obj = match raw {
        sj::Value::Object(m) => m,
        other => {
            return McpRunOutput {
                content: vec![McpContent {
                    kind: "text".to_string(),
                    text: Some(other.to_string()),
                    data: None,
                    mime_type: None,
                    resource: None,
                }],
                is_error: false,
                structured_content: None,
            };
        }
    };

    let is_error = obj
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let structured_content = obj.get("structuredContent").cloned();

    let content = match obj.get("content") {
        Some(sj::Value::Array(items)) => items
            .iter()
            .map(|item| {
                sj::from_value::<McpContent>(item.clone()).unwrap_or_else(|_| McpContent {
                    kind: item
                        .get("type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    text: item
                        .get("text")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    data: item
                        .get("data")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    mime_type: item
                        .get("mimeType")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    resource: item.get("resource").cloned(),
                })
            })
            .collect(),
        _ => Vec::new(),
    };

    McpRunOutput {
        content,
        is_error,
        structured_content,
    }
}
