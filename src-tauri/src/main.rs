#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fmt::Display,
    io::{Cursor, Read},
    sync::OnceLock,
    time::Duration,
};

const MAX_ARCHIVE_BYTES: usize = 20 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 2000;
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_OUTPUT_BYTES: usize = 180_000;
const MAX_ERROR_CHARS: usize = 300;

#[derive(Deserialize)]
struct Provider {
    endpoint: String,
    model: String,
    id: String,
}

#[derive(Deserialize, Serialize)]
struct Message {
    role: String,
    content: Value,
}

fn err(e: impl Display) -> String {
    e.to_string()
}

fn credential(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("Aven", id).map_err(err)
}

/// Shared client, so connections are reused between requests.
fn client() -> Result<reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Aven/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(err)?;

    Ok(CLIENT.get_or_init(|| client).clone())
}

fn chat_url(endpoint: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(endpoint.trim()).map_err(err)?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));

    if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
        return Err("Use HTTPS or a loopback HTTP endpoint".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Endpoint must not contain credentials".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("Endpoint must not contain a query or fragment".into());
    }

    Ok(format!("{}/chat/completions", url.as_str().trim_end_matches('/')))
}

#[tauri::command]
async fn save_key(id: String, key: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let entry = credential(&id)?;
        let key = key.trim();

        if !key.is_empty() {
            return entry.set_password(key).map_err(err);
        }

        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(err(e)),
        }
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn chat(provider: Provider, messages: Vec<Message>) -> Result<String, String> {
    let url = chat_url(&provider.endpoint)?;
    let mut request = client()?.post(url).json(&json!({
        "model": provider.model,
        "messages": messages,
        "stream": false
    }));

    match credential(&provider.id)?.get_password() {
        Ok(key) => request = request.bearer_auth(key),
        Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(err(e)),
    }

    let response = request.send().await.map_err(err)?;
    let status = response.status();

    if !status.is_success() {
        let body: Value = response.json().await.unwrap_or_default();
        let detail: String = body["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(MAX_ERROR_CHARS)
            .collect();

        return Err(if detail.is_empty() {
            format!("Provider returned HTTP {status}")
        } else {
            format!("Provider returned HTTP {status}: {detail}")
        });
    }

    let data: Value = response.json().await.map_err(err)?;

    data["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "Provider returned no text".into())
}

/// True for dependency folders, build output and likely secrets.
fn is_excluded(path: &str) -> bool {
    path.to_lowercase().replace('\\', "/").split('/').any(|part| {
        matches!(
            part,
            ".git" | "node_modules" | "target" | "dist" | ".npmrc" | "id_rsa" | "id_ed25519"
        ) || part.starts_with(".env")
            || part.contains("secret")
            || [".env", ".pem", ".key", ".pfx", ".p12"]
                .iter()
                .any(|suffix| part.ends_with(suffix))
    })
}

fn read_archive(data: &str) -> Result<String, String> {
    // Reject oversized input before spending memory on decoding it.
    if data.len() > MAX_ARCHIVE_BYTES.div_ceil(3) * 4 {
        return Err("Archive exceeds 20 MiB".into());
    }

    let bytes = STANDARD.decode(data).map_err(err)?;
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err("Archive exceeds 20 MiB".into());
    }

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(err)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("Too many archive entries".into());
    }

    let mut output = String::new();

    for index in 0..archive.len() {
        // Skip unreadable entries (e.g. encrypted) instead of failing the whole archive.
        let Ok(mut file) = archive.by_index(index) else {
            continue;
        };

        if file.is_dir()
            || file.enclosed_name().is_none()
            || file.size() > MAX_FILE_BYTES
            || is_excluded(file.name())
        {
            continue;
        }

        let name = file.name().to_owned();
        let mut buffer = Vec::new();

        // The declared size can lie, so cap the actual read too.
        if file
            .by_ref()
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut buffer)
            .is_err()
            || buffer.len() as u64 > MAX_FILE_BYTES
        {
            continue;
        }

        let Ok(text) = String::from_utf8(buffer) else {
            continue;
        };

        let section = format!("\n--- {name} ---\n{text}\n");

        // A smaller file later in the archive may still fit.
        if output.len() + section.len() <= MAX_OUTPUT_BYTES {
            output.push_str(&section);
        }
    }

    Ok(output)
}

#[tauri::command]
async fn inspect_zip(data: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_archive(&data))
        .await
        .map_err(err)?
}

fn is_repo_part(part: &str) -> bool {
    !matches!(part, "" | "." | "..")
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

#[tauri::command]
async fn check_release(repo: String) -> Result<Value, String> {
    let repo = repo.trim();

    if !repo
        .split_once('/')
        .is_some_and(|(owner, name)| is_repo_part(owner) && is_repo_part(name))
    {
        return Err("Enter owner/repository".into());
    }

    let response = client()?
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(err)?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("Repository not found or has no releases".into());
    }

    let release: Value = response
        .error_for_status()
        .map_err(err)?
        .json()
        .await
        .map_err(err)?;

    Ok(json!({
        "tag": release["tag_name"],
        "url": release["html_url"],
        "notes": release["body"]
    }))
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            save_key,
            chat,
            inspect_zip,
            check_release
        ])
        .run(tauri::generate_context!())
        .expect("Aven failed to start");
}