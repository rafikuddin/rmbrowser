//! Backup storage. One file per device, kept in the app-only folder of Google Drive or OneDrive.
//! Listing the files gives the "choose a backup" screen its rows.

use crate::oauth::{self, http_err, Provider};
use crate::state::{Bookmark, HistoryItem, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Payload {
    pub version: u32,
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub created: String,
    pub contents: Vec<String>,
    pub bookmarks: Option<Vec<Bookmark>>,
    pub history: Option<Vec<HistoryItem>>,
    pub tabs: Option<Vec<String>>,
    pub settings: Option<Settings>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BackupMeta {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub created: String,
    pub contents: Vec<String>,
}

fn bearer(t: &str) -> String {
    format!("Bearer {t}")
}

fn json_err(e: std::io::Error) -> String {
    e.to_string()
}

pub fn upload(p: Provider, payload: &Payload) -> Result<(), String> {
    let at = oauth::access_token(p)?;
    match p {
        Provider::Google => g_upload(&at, payload),
        Provider::OneDrive => m_upload(&at, payload),
    }
}

pub fn list(p: Provider) -> Result<Vec<BackupMeta>, String> {
    let at = oauth::access_token(p)?;
    let mut items = match p {
        Provider::Google => g_list(&at)?,
        Provider::OneDrive => m_list(&at)?,
    };
    items.sort_by(|a, b| b.created.cmp(&a.created)); // newest first
    Ok(items)
}

pub fn download(p: Provider, id: &str) -> Result<Payload, String> {
    let at = oauth::access_token(p)?;
    match p {
        Provider::Google => ureq::get(&format!("https://www.googleapis.com/drive/v3/files/{id}"))
            .set("Authorization", &bearer(&at))
            .query("alt", "media")
            .call()
            .map_err(http_err)?
            .into_json()
            .map_err(json_err),
        Provider::OneDrive => m_download(&at, id),
    }
}

/// Removes the backup that belongs to this device. Other devices' backups stay.
pub fn delete_device(p: Provider, device_id: &str) -> Result<(), String> {
    let at = oauth::access_token(p)?;
    match p {
        Provider::Google => {
            for m in g_list(&at)?.into_iter().filter(|m| m.device_id == device_id) {
                ureq::delete(&format!("https://www.googleapis.com/drive/v3/files/{}", m.id))
                    .set("Authorization", &bearer(&at))
                    .call()
                    .map_err(http_err)?;
            }
            Ok(())
        }
        Provider::OneDrive => m_delete_device(&at, device_id),
    }
}

// ---------------------------------------------------------------- Google Drive

fn g_list(at: &str) -> Result<Vec<BackupMeta>, String> {
    let v: Value = ureq::get("https://www.googleapis.com/drive/v3/files")
        .set("Authorization", &bearer(at))
        .query("spaces", "appDataFolder")
        .query("pageSize", "100")
        .query("fields", "files(id,name,appProperties)")
        .call()
        .map_err(http_err)?
        .into_json()
        .map_err(json_err)?;
    let mut out = vec![];
    for f in v["files"].as_array().cloned().unwrap_or_default() {
        let props = &f["appProperties"];
        let s = |k: &str| props[k].as_str().unwrap_or("").to_string();
        if s("device_id").is_empty() {
            continue;
        }
        out.push(BackupMeta {
            id: f["id"].as_str().unwrap_or("").to_string(),
            device_id: s("device_id"),
            device_name: s("device_name"),
            os: s("os"),
            created: s("created"),
            contents: s("contents").split(',').filter(|x| !x.is_empty()).map(String::from).collect(),
        });
    }
    Ok(out)
}

fn g_upload(at: &str, pl: &Payload) -> Result<(), String> {
    let existing = g_list(at)?.into_iter().find(|m| m.device_id == pl.device_id).map(|m| m.id);
    let mut meta = json!({
        "name": format!("rm-{}.json", pl.device_id),
        "mimeType": "application/json",
        "appProperties": {
            "device_id": pl.device_id, "device_name": pl.device_name, "os": pl.os,
            "created": pl.created, "contents": pl.contents.join(",")
        }
    });
    let (method, url) = match &existing {
        Some(id) => ("PATCH", format!("https://www.googleapis.com/upload/drive/v3/files/{id}?uploadType=multipart")),
        None => {
            meta["parents"] = json!(["appDataFolder"]);
            ("POST", "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart".to_string())
        }
    };
    let data = serde_json::to_string(pl).map_err(|e| e.to_string())?;
    let b = "rm_boundary_8f3a1c";
    let body = format!(
        "--{b}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n\
         --{b}\r\nContent-Type: application/json\r\n\r\n{data}\r\n--{b}--"
    );
    ureq::request(method, &url)
        .set("Authorization", &bearer(at))
        .set("Content-Type", &format!("multipart/related; boundary={b}"))
        .send_string(&body)
        .map_err(http_err)?;
    Ok(())
}

// ---------------------------------------------------------------- OneDrive
// OneDrive has no free-form file properties, so the listing details live in the file name:
//   rm-<device_id>~<device-name>~<os>~<codes>.json      codes: b=bookmarks h=history t=tabs s=settings

const GRAPH: &str = "https://graph.microsoft.com/v1.0/me/drive";

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect()
}

fn codes(contents: &[String]) -> String {
    contents.iter().filter_map(|c| c.chars().next()).map(|c| c.to_ascii_lowercase()).collect()
}

fn m_parse(item: &Value) -> Option<BackupMeta> {
    let name = item["name"].as_str()?;
    let stem = name.strip_prefix("rm-")?.strip_suffix(".json")?;
    let parts: Vec<&str> = stem.split('~').collect();
    if parts.len() < 4 {
        return None;
    }
    let contents = parts[3]
        .chars()
        .filter_map(|c| match c {
            'b' => Some("Bookmarks"),
            'h' => Some("History"),
            't' => Some("Tabs"),
            's' => Some("Settings"),
            _ => None,
        })
        .map(String::from)
        .collect();
    Some(BackupMeta {
        id: item["id"].as_str()?.to_string(),
        device_id: parts[0].to_string(),
        device_name: parts[1].replace('-', " "),
        os: parts[2].to_string(),
        created: item["lastModifiedDateTime"].as_str().unwrap_or("").to_string(),
        contents,
    })
}

fn m_list(at: &str) -> Result<Vec<BackupMeta>, String> {
    let v: Value = ureq::get(&format!("{GRAPH}/special/approot/children"))
        .set("Authorization", &bearer(at))
        .query("$select", "id,name,lastModifiedDateTime")
        .call()
        .map_err(http_err)?
        .into_json()
        .map_err(json_err)?;
    Ok(v["value"].as_array().cloned().unwrap_or_default().iter().filter_map(m_parse).collect())
}

fn m_delete_device(at: &str, device_id: &str) -> Result<(), String> {
    for m in m_list(at)?.into_iter().filter(|m| m.device_id == device_id) {
        ureq::delete(&format!("{GRAPH}/items/{}", m.id)).set("Authorization", &bearer(at)).call().map_err(http_err)?;
    }
    Ok(())
}

fn m_upload(at: &str, pl: &Payload) -> Result<(), String> {
    m_delete_device(at, &pl.device_id)?; // the file name carries details, so replace instead of overwrite
    let name = format!("rm-{}~{}~{}~{}.json", pl.device_id, slug(&pl.device_name), slug(&pl.os), codes(&pl.contents));
    let body = serde_json::to_string(pl).map_err(|e| e.to_string())?;
    ureq::put(&format!("{GRAPH}/special/approot:/{name}:/content"))
        .set("Authorization", &bearer(at))
        .set("Content-Type", "application/json")
        .send_string(&body)
        .map_err(http_err)?;
    Ok(())
}

fn m_download(at: &str, id: &str) -> Result<Payload, String> {
    // Graph answers with a redirect to a pre-signed link, which must not receive our token.
    let agent = ureq::AgentBuilder::new().redirects(0).build();
    let resp =
        agent.get(&format!("{GRAPH}/items/{id}/content")).set("Authorization", &bearer(at)).call().map_err(http_err)?;
    if let Some(link) = resp.header("Location").map(String::from) {
        return ureq::get(&link).call().map_err(http_err)?.into_json().map_err(json_err);
    }
    resp.into_json().map_err(json_err)
}
