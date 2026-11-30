use crate::models::{Account, GitHubPullRequest, GitHubRepoItem};
use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::time::Duration;

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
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
        .header(USER_AGENT, "GitHubDesktop-Linux/3.7.1")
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
            .header(USER_AGENT, "GitHubDesktop-Linux/3.7.1")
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
        .header(USER_AGENT, "GitHubDesktop-Linux/3.7.1")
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
        .header(USER_AGENT, "GitHubDesktop-Linux/3.7.1")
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
        .header(USER_AGENT, "GitHubDesktop-Linux/3.7.1")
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
