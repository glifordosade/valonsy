use crate::models::{Account, GitHubPullRequest, GitHubRepoItem};
use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::time::Duration;

fn build_client() -> Result<reqwest::Client, String> {
    let net = crate::process_log::get_network_config();
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .danger_accept_invalid_certs(!net.ssl_verify);
    if net.proxy_mode != "none" && net.proxy_mode != "system" {
        if let Some(url) = crate::process_log::build_proxy_url(&net) {
            if let Ok(proxy) = reqwest::Proxy::all(&url) {
                builder = builder.proxy(proxy);
            }
        }
    }
    builder
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[derive(Debug, Deserialize)]
struct GhUserResponse {
    login: String,
    name: Option<String>,
    email: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhEmailEntry {
    email: String,
    primary: bool,
    verified: bool,
}

#[derive(Debug, Deserialize)]
struct GhRepoOwner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GhRepoResponse {
    id: u64,
    name: String,
    full_name: String,
    owner: GhRepoOwner,
    clone_url: String,
    ssh_url: String,
    html_url: String,
    private: bool,
    fork: bool,
    default_branch: String,
    description: Option<String>,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct GhPrHead {
    #[serde(rename = "ref")]
    ref_name: String,
}

#[derive(Debug, Deserialize)]
struct GhPrUser {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GhPrResponse {
    number: u64,
    title: String,
    state: String,
    draft: Option<bool>,
    html_url: String,
    user: Option<GhPrUser>,
    head: GhPrHead,
    base: GhPrHead,
    updated_at: String,
}

pub fn normalize_enterprise_endpoint(raw_url: &str) -> Result<(String, String), String> {
    let mut trimmed = raw_url.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        return Err("Please enter your GitHub Enterprise address.".to_string());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        trimmed = format!("https://{trimmed}");
    }
    if trimmed.starts_with("http://") {
        return Err(
            "Unsupported protocol. Only https is supported when authenticating with GitHub Enterprise instances."
                .to_string(),
        );
    }
    let without_scheme = trimmed.trim_start_matches("https://");
    if without_scheme.is_empty() || !without_scheme.contains('.') {
        return Err(
            "The GitHub Enterprise instance address doesn't appear to be a valid URL. We're expecting something like https://example.ghe.com."
                .to_string(),
        );
    }
    let host_part = without_scheme.split('/').next().unwrap_or("");
    if host_part.eq_ignore_ascii_case("github.com")
        || host_part.eq_ignore_ascii_case("api.github.com")
    {
        return Ok((
            "https://api.github.com".to_string(),
            "https://github.com".to_string(),
        ));
    }
    let html_url = format!("https://{host_part}");
    let api_url = format!("{html_url}/api/v3");
    Ok((api_url, html_url))
}

#[tauri::command]
pub fn validate_enterprise_url(url: String) -> Result<(String, String, bool), String> {
    let (api_url, html_url) = normalize_enterprise_endpoint(&url)?;
    let is_dotcom = api_url == "https://api.github.com";
    Ok((api_url, html_url, is_dotcom))
}

#[tauri::command]
pub async fn authenticate_with_token(
    endpoint: String,
    html_url: String,
    token: String,
    is_enterprise: bool,
) -> Result<Account, String> {
    let clean_token = token.trim().to_string();
    if clean_token.is_empty() || clean_token.chars().any(char::is_whitespace) {
        return Err("Please enter a valid GitHub access token.".to_string());
    }
    let client = build_client()?;
    let user_url = format!("{}/user", endpoint.trim_end_matches('/'));
    let resp = client
        .get(&user_url)
        .header(USER_AGENT, "Valonsy/1.0.0")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {clean_token}"))
        .send()
        .await
        .map_err(|e| format!("Network error connecting to {endpoint}: {e}"))?;

    if !resp.status().is_success() {
        let code = resp.status();
        return Err(format!("Authentication failed ({code}). Check your token or server address."));
    }

    let user: GhUserResponse = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse user profile: {e}"))?;

    let mut email = user.email.unwrap_or_default();
    if email.is_empty() {
        let emails_url = format!("{}/user/emails", endpoint.trim_end_matches('/'));
        if let Ok(er) = client
            .get(&emails_url)
            .header(USER_AGENT, "Valonsy/1.0.0")
            .header(ACCEPT, "application/vnd.github+json")
            .header(AUTHORIZATION, format!("Bearer {clean_token}"))
            .send()
            .await
        {
            if er.status().is_success() {
                if let Ok(list) = er.json::<Vec<GhEmailEntry>>().await {
                    if let Some(primary) = list.iter().find(|e| e.primary && e.verified) {
                        email = primary.email.clone();
                    } else if let Some(first) = list.first() {
                        email = first.email.clone();
                    }
                }
            }
        }
    }

    let display_name = user
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| user.login.clone());

    Ok(Account {
        id: format!("{}@{}", user.login.to_lowercase(), html_url.to_lowercase()),
        login: user.login,
        name: display_name,
        email,
        avatar_url: user.avatar_url.unwrap_or_default(),
        endpoint,
        html_url,
        token: clean_token,
        is_enterprise,
        provider: if is_enterprise {
            "github-enterprise".to_string()
        } else {
            "github".to_string()
        },
    })
}

#[tauri::command]
pub async fn fetch_github_repositories(
    endpoint: String,
    token: String,
) -> Result<Vec<GitHubRepoItem>, String> {
    let client = build_client()?;
    let url = format!(
        "{}/user/repos?per_page=100&sort=updated&affiliation=owner,collaborator,organization_member",
        endpoint.trim_end_matches('/')
    );
    let resp = client
        .get(&url)
        .header(USER_AGENT, "Valonsy/1.0.0")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token.trim()))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch repositories: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned {}", resp.status()));
    }
    let repos: Vec<GhRepoResponse> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(repos
        .into_iter()
        .map(|r| GitHubRepoItem {
            id: r.id,
            name: r.name,
            full_name: r.full_name,
            owner_login: r.owner.login,
            clone_url: r.clone_url,
            ssh_url: r.ssh_url,
            html_url: r.html_url,
            private: r.private,
            fork: r.fork,
            default_branch: r.default_branch,
            description: r.description,
            updated_at: r.updated_at,
        })
        .collect())
}

#[tauri::command]
pub async fn fetch_pull_requests(
    endpoint: String,
    token: Option<String>,
    owner: String,
    repo: String,
) -> Result<Vec<GitHubPullRequest>, String> {
    let client = build_client()?;
    let url = format!(
        "{}/repos/{owner}/{repo}/pulls?state=open&per_page=50",
        endpoint.trim_end_matches('/')
    );
    let mut req = client
        .get(&url)
        .header(USER_AGENT, "Valonsy/1.0.0")
        .header(ACCEPT, "application/vnd.github+json");
    if let Some(tok) = token {
        if !tok.trim().is_empty() {
            req = req.header(AUTHORIZATION, format!("Bearer {}", tok.trim()));
        }
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GitHub API returned {}", resp.status()));
    }
    let prs: Vec<GhPrResponse> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(prs
        .into_iter()
        .map(|p| GitHubPullRequest {
            number: p.number,
            title: p.title,
            state: p.state,
            draft: p.draft.unwrap_or(false),
            html_url: p.html_url,
            user_login: p.user.map(|u| u.login).unwrap_or_else(|| "ghost".to_string()),
            head_ref: p.head.ref_name,
            base_ref: p.base.ref_name,
            updated_at: p.updated_at,
        })
        .collect())
}

#[tauri::command]
pub async fn publish_github_repository(
    endpoint: String,
    token: String,
    name: String,
    description: String,
    private: bool,
) -> Result<GitHubRepoItem, String> {
    let client = build_client()?;
    let url = format!("{}/user/repos", endpoint.trim_end_matches('/'));
    let body = serde_json::json!({
        "name": name,
        "description": description,
        "private": private,
    });
    let resp = client
        .post(&url)
        .header(USER_AGENT, "Valonsy/1.0.0")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {}", token.trim()))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Failed to publish repository: {txt}"));
    }
    let r: GhRepoResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(GitHubRepoItem {
        id: r.id,
        name: r.name,
        full_name: r.full_name,
        owner_login: r.owner.login,
        clone_url: r.clone_url,
        ssh_url: r.ssh_url,
        html_url: r.html_url,
        private: r.private,
        fork: r.fork,
        default_branch: r.default_branch,
        description: r.description,
        updated_at: r.updated_at,
    })
}

fn normalize_gitlab_base(server_url: Option<String>) -> Result<(String, String), String> {
    let raw = server_url.unwrap_or_else(|| "https://gitlab.com".to_string());
    let mut trimmed = raw.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        trimmed = "https://gitlab.com".to_string();
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        trimmed = format!("https://{trimmed}");
    }
    let html_url = trimmed.trim_end_matches("/api/v4").to_string();
    let api_url = format!("{html_url}/api/v4");
    Ok((api_url, html_url))
}

fn normalize_azure_org_base(server_url: Option<String>, username: &str) -> Result<(String, String), String> {
    let raw = server_url.unwrap_or_default();
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        let org = username.trim();
        if org.is_empty() {
            return Err("Enter your Azure DevOps organization URL or organization name (e.g. https://dev.azure.com/myorg).".to_string());
        }
        let org_url = format!("https://dev.azure.com/{org}");
        return Ok((org_url.clone(), org_url));
    }
    let org_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.contains('.') {
        format!("https://{trimmed}")
    } else {
        format!("https://dev.azure.com/{trimmed}")
    };
    Ok((org_url.clone(), org_url))
}

fn basic_auth_header(username: &str, token: &str) -> String {
    format!("Basic {}", base64_encode(format!("{username}:{token}").as_bytes()))
}

#[tauri::command]
pub async fn authenticate_host_account(
    provider: String,
    server_url: Option<String>,
    username: String,
    token: String,
) -> Result<Account, String> {
    let clean_token = token.trim().to_string();
    let clean_user = username.trim().to_string();
    if clean_token.is_empty() {
        return Err("Please paste a valid Personal Access Token or App Password.".to_string());
    }
    let client = build_client()?;

    match provider.as_str() {
        "bitbucket" => {
            let auth_header = if !clean_user.is_empty() {
                basic_auth_header(&clean_user, &clean_token)
            } else {
                format!("Bearer {clean_token}")
            };
            let resp = client
                .get("https://api.bitbucket.org/2.0/user")
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header(AUTHORIZATION, &auth_header)
                .send()
                .await
                .map_err(|e| format!("Failed connecting to Bitbucket: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Bitbucket authentication failed ({}). Check your username and App Password.", resp.status()));
            }
            let data: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let login = data.get("username").and_then(|v| v.as_str())
                .or_else(|| data.get("nickname").and_then(|v| v.as_str()))
                .unwrap_or(if clean_user.is_empty() { "bitbucket-user" } else { &clean_user })
                .to_string();
            let name = data.get("display_name").and_then(|v| v.as_str()).unwrap_or(&login).to_string();
            let avatar_url = data.pointer("/links/avatar/href").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let stored_token = if !clean_user.is_empty() {
                format!("{clean_user}:{clean_token}")
            } else {
                clean_token
            };
            Ok(Account {
                id: format!("{}@bitbucket.org", login.to_lowercase()),
                login,
                name,
                email: String::new(),
                avatar_url,
                endpoint: "https://api.bitbucket.org/2.0".to_string(),
                html_url: "https://bitbucket.org".to_string(),
                token: stored_token,
                is_enterprise: false,
                provider: "bitbucket".to_string(),
            })
        }
        "gitlab" => {
            let (api_url, html_url) = normalize_gitlab_base(server_url)?;
            let resp = client
                .get(format!("{api_url}/user"))
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header("PRIVATE-TOKEN", &clean_token)
                .send()
                .await
                .map_err(|e| format!("Failed connecting to GitLab: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("GitLab authentication failed ({}). Check your Personal Access Token and server URL.", resp.status()));
            }
            let data: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let login = data.get("username").and_then(|v| v.as_str()).unwrap_or("gitlab-user").to_string();
            let name = data.get("name").and_then(|v| v.as_str()).unwrap_or(&login).to_string();
            let email = data.get("email").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let avatar_url = data.get("avatar_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            Ok(Account {
                id: format!("{}@{}", login.to_lowercase(), html_url.to_lowercase()),
                login,
                name,
                email,
                avatar_url,
                endpoint: api_url,
                html_url,
                token: clean_token,
                is_enterprise: false,
                provider: "gitlab".to_string(),
            })
        }
        "azure-devops" => {
            let (endpoint, html_url) = normalize_azure_org_base(server_url, &clean_user)?;
            let auth_header = basic_auth_header("", &clean_token);
            let resp = client
                .get(format!("{endpoint}/_apis/projects?api-version=7.1"))
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header(AUTHORIZATION, &auth_header)
                .send()
                .await
                .map_err(|e| format!("Failed connecting to Azure DevOps: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Azure DevOps authentication failed ({}). Check organization URL and PAT.", resp.status()));
            }
            let org_name = endpoint.rsplit('/').next().unwrap_or("azure-org").to_string();
            let login = if clean_user.is_empty() { org_name.clone() } else { clean_user };
            Ok(Account {
                id: format!("{}@{}", login.to_lowercase(), html_url.to_lowercase()),
                login: login.clone(),
                name: format!("Azure DevOps ({org_name})"),
                email: String::new(),
                avatar_url: String::new(),
                endpoint,
                html_url,
                token: clean_token,
                is_enterprise: false,
                provider: "azure-devops".to_string(),
            })
        }
        _ => {
            if let Some(url) = server_url.filter(|s| !s.trim().is_empty()) {
                let (api_url, html_url) = normalize_enterprise_endpoint(&url)?;
                authenticate_with_token(api_url, html_url, clean_token, true).await
            } else {
                authenticate_with_token(
                    "https://api.github.com".to_string(),
                    "https://github.com".to_string(),
                    clean_token,
                    false,
                )
                .await
            }
        }
    }
}

#[tauri::command]
pub async fn fetch_host_repositories(account: Account) -> Result<Vec<GitHubRepoItem>, String> {
    match account.provider.as_str() {
        "bitbucket" => {
            let client = build_client()?;
            let auth_header = if let Some((u, p)) = account.token.split_once(':') {
                basic_auth_header(u, p)
            } else {
                format!("Bearer {}", account.token.trim())
            };
            let resp = client
                .get("https://api.bitbucket.org/2.0/repositories?role=member&pagelen=50")
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header(AUTHORIZATION, &auth_header)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Bitbucket API returned {}", resp.status()));
            }
            let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let vals = json.get("values").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let mut out = Vec::new();
            for (idx, item) in vals.iter().enumerate() {
                let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let full_name = item.get("full_name").and_then(|v| v.as_str()).unwrap_or(&name).to_string();
                let owner_login = full_name.split('/').next().unwrap_or(&account.login).to_string();
                let mut clone_url = String::new();
                let mut ssh_url = String::new();
                if let Some(clones) = item.pointer("/links/clone").and_then(|v| v.as_array()) {
                    for c in clones {
                        let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
                        let href = c.get("href").and_then(|v| v.as_str()).unwrap_or("");
                        if cname == "https" {
                            clone_url = href.to_string();
                        } else if cname == "ssh" {
                            ssh_url = href.to_string();
                        }
                    }
                }
                let html_url = item.pointer("/links/html/href").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let default_branch = item.pointer("/mainbranch/name").and_then(|v| v.as_str()).unwrap_or("main").to_string();
                out.push(GitHubRepoItem {
                    id: (idx as u64) + 1,
                    name,
                    full_name,
                    owner_login,
                    clone_url,
                    ssh_url,
                    html_url,
                    private: item.get("is_private").and_then(|v| v.as_bool()).unwrap_or(true),
                    fork: item.get("parent").is_some(),
                    default_branch,
                    description: item.get("description").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string),
                    updated_at: item.get("updated_on").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                });
            }
            Ok(out)
        }
        "gitlab" => {
            let client = build_client()?;
            let url = format!("{}/projects?membership=true&simple=true&per_page=50&order_by=last_activity_at", account.endpoint.trim_end_matches('/'));
            let resp = client
                .get(&url)
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header("PRIVATE-TOKEN", account.token.trim())
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("GitLab API returned {}", resp.status()));
            }
            let vals: Vec<serde_json::Value> = resp.json().await.map_err(|e| e.to_string())?;
            Ok(vals
                .into_iter()
                .map(|item| GitHubRepoItem {
                    id: item.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                    name: item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    full_name: item.get("path_with_namespace").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    owner_login: item.pointer("/namespace/path").and_then(|v| v.as_str()).unwrap_or(&account.login).to_string(),
                    clone_url: item.get("http_url_to_repo").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    ssh_url: item.get("ssh_url_to_repo").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    html_url: item.get("web_url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    private: item.get("visibility").and_then(|v| v.as_str()).unwrap_or("private") != "public",
                    fork: item.get("forked_from_project").is_some(),
                    default_branch: item.get("default_branch").and_then(|v| v.as_str()).unwrap_or("main").to_string(),
                    description: item.get("description").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string),
                    updated_at: item.get("last_activity_at").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                })
                .collect())
        }
        "azure-devops" => {
            let client = build_client()?;
            let url = format!("{}/_apis/git/repositories?api-version=7.1", account.endpoint.trim_end_matches('/'));
            let resp = client
                .get(&url)
                .header(USER_AGENT, "Valonsy/1.0.0")
                .header(AUTHORIZATION, basic_auth_header("", account.token.trim()))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Azure DevOps API returned {}", resp.status()));
            }
            let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            let vals = json.get("value").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            Ok(vals
                .into_iter()
                .enumerate()
                .map(|(idx, item)| {
                    let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let proj = item.pointer("/project/name").and_then(|v| v.as_str()).unwrap_or("project");
                    let def_branch = item.get("defaultBranch").and_then(|v| v.as_str()).unwrap_or("main").trim_start_matches("refs/heads/").to_string();
                    GitHubRepoItem {
                        id: (idx as u64) + 1,
                        name: name.clone(),
                        full_name: format!("{proj}/{name}"),
                        owner_login: proj.to_string(),
                        clone_url: item.get("remoteUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        ssh_url: item.get("sshUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        html_url: item.get("webUrl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        private: true,
                        fork: item.get("isFork").and_then(|v| v.as_bool()).unwrap_or(false),
                        default_branch: def_branch,
                        description: None,
                        updated_at: String::new(),
                    }
                })
                .collect())
        }
        _ => fetch_github_repositories(account.endpoint, account.token).await,
    }
}
