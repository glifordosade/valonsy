use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub login: String,
    pub name: String,
    pub email: String,
    pub avatar_url: String,
    pub endpoint: String,
    pub html_url: String,
    pub token: String,
    pub is_enterprise: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub alias: Option<String>,
    pub remote_url: Option<String>,
    pub owner: Option<String>,
    pub is_github: bool,
    pub is_tutorial: bool,
    pub last_fetched_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesState {
    pub theme: String, // "light" | "dark" | "system"
    pub tab_size: u32,
    pub external_editor: String,
    pub custom_editor_path: String,
    pub custom_editor_args: String,
    pub use_custom_editor: bool,
    pub shell: String,
    pub custom_shell_path: String,
    pub custom_shell_args: String,
    pub use_custom_shell: bool,
    pub default_branch: String,
    pub confirm_repository_removal: bool,
    pub confirm_discard_changes: bool,
    pub confirm_discard_stash: bool,
    pub confirm_checkout_commit: bool,
    pub confirm_force_push: bool,
    pub confirm_undo_commit: bool,
    pub show_commit_length_warning: bool,
    pub uncommitted_changes_strategy: String, // "ask" | "stash" | "leave"
    pub notifications_enabled: bool,
    pub opt_out_usage_tracking: bool,
    pub repository_indicators_enabled: bool,
    pub underline_links: bool,
    pub show_diff_check_marks: bool,
    pub prefer_absolute_dates: bool,
    pub show_side_by_side_diff: bool,
    pub hide_whitespace_in_diff: bool,
    pub sidebar_width: u32,
    #[serde(default = "default_interface_scale")]
    pub interface_scale: u32,
}

fn default_interface_scale() -> u32 {
    100
}

impl Default for PreferencesState {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            tab_size: 4,
            external_editor: "Visual Studio Code".to_string(),
            custom_editor_path: String::new(),
            custom_editor_args: "$path".to_string(),
            use_custom_editor: false,
            shell: "Default Terminal".to_string(),
            custom_shell_path: String::new(),
            custom_shell_args: String::new(),
            use_custom_shell: false,
            default_branch: "main".to_string(),
            confirm_repository_removal: true,
            confirm_discard_changes: true,
            confirm_discard_stash: true,
            confirm_checkout_commit: true,
            confirm_force_push: true,
            confirm_undo_commit: true,
            show_commit_length_warning: true,
            uncommitted_changes_strategy: "ask".to_string(),
            notifications_enabled: true,
            opt_out_usage_tracking: false,
            repository_indicators_enabled: true,
            underline_links: false,
            show_diff_check_marks: true,
            prefer_absolute_dates: false,
            show_side_by_side_diff: false,
            hide_whitespace_in_diff: false,
            sidebar_width: 250,
            interface_scale: 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedAppState {
    pub accounts: Vec<Account>,
    pub repositories: Vec<RepositoryEntry>,
    pub selected_repository_id: Option<String>,
    pub welcome_completed: bool,
    pub preferences: PreferencesState,
}

impl Default for PersistedAppState {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            repositories: Vec::new(),
            selected_repository_id: None,
            welcome_completed: false,
            preferences: PreferencesState::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalGitConfig {
    pub user_name: String,
    pub user_email: String,
    pub default_branch: String,
    pub git_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String, // "added" | "modified" | "deleted" | "renamed" | "conflicted" | "copied"
    pub staged: bool,
    pub unstaged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub branch: String,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: i32,
    pub behind: i32,
    pub changes: Vec<ChangedFile>,
    pub operation_in_progress: Option<String>, // "merge" | "rebase" | "cherry-pick" | "revert"
    pub has_commits: bool,
    pub remote_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: String, // "context" | "add" | "delete" | "hunk"
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub is_binary: bool,
    pub is_too_large: bool,
    pub additions: u32,
    pub deletions: u32,
    pub hunks: Vec<DiffHunk>,
    pub raw_patch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub sha: String,
    pub short_sha: String,
    pub summary: String,
    pub body: String,
    pub author_name: String,
    pub author_email: String,
    pub timestamp: i64,
    pub refs: Vec<String>,
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub is_remote: bool,
    pub is_current: bool,
    pub upstream: Option<String>,
    pub last_commit_sha: String,
    pub last_commit_timestamp: i64,
    pub last_commit_author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StashInfo {
    pub index: u32,
    pub name: String,
    pub branch: String,
    pub message: String,
    pub sha: String,
    pub timestamp: i64,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoSettingsInfo {
    pub remote_name: String,
    pub remote_url: String,
    pub gitignore_content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRepoItem {
    pub id: u64,
    pub name: String,
    pub full_name: String,
    pub owner_login: String,
    pub clone_url: String,
    pub ssh_url: String,
    pub html_url: String,
    pub private: bool,
    pub fork: bool,
    pub default_branch: String,
    pub description: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubPullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub html_url: String,
    pub user_login: String,
    pub head_ref: String,
    pub base_ref: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOption {
    pub id: String,
    pub name: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoWatchFingerprint {
    pub status_changed: bool,
    pub active_file_changed: bool,
    pub fingerprint: String,
    pub active_file_stamp: Option<String>,
    pub elapsed_ms: u64,
}
