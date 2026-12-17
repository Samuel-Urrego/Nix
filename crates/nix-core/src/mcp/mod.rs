pub mod adapters;
pub mod catalog;
pub mod config_file;
pub mod jsonc;
pub mod service;
pub mod state;
pub mod version_range;

pub use adapters::{
    codex_config_path, create_codex_mcp_adapter, create_open_code_mcp_adapter,
    open_code_config_path, CodexMcpAdapter, McpAgentAdapter, OpenCodeMcpAdapter,
};
pub use catalog::{
    config_path_for, find_mcp_entry, mcp_catalog, McpCatalogEntry, McpCredentialPolicy,
    McpLocalServer, McpPrerequisite,
};
pub use config_file::{config_corruption_error, read_configuration_file, write_configuration_file};
pub use service::{
    get_mcp_status, hash_server, install_mcp, mcp_config_path_for, preview_mcp,
    probe_command_version, remove_mcp, update_mcp, McpActionResult, McpInstallState, McpPlan,
    McpPlanAction, McpPrerequisiteStatus, McpStatusEntry,
};
pub use state::{
    managed_mcp_key, managed_mcp_state_path, read_managed_mcp_state, validate_managed_mcp_state,
    write_managed_mcp_state, ManagedMcpRecord, ManagedMcpState,
};
pub use version_range::{
    compare_versions, format_version, parse_version, satisfies_range, Version,
};
