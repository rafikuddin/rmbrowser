//! Backup storage. One file per device, kept in the app-only folder of OneDrive.
//! Listing the files gives the "choose a backup" screen its rows.

use crate::oauth::{self, http_err, Provider};
use crate::secrets::Sealed;
use crate::state::{Bookmark, HistoryItem, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    /// Saved passwords and addresses, locked with the backup password (secrets.rs). Only when that is switched on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secrets: Option<Sealed>,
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
    m_upload(&at, payload)
}

pub fn list(p: Provider) -> Result<Vec<BackupMeta>, String> {
    let at = oauth::access_token(p)?;
    let mut items = m_list(&at)?;
    items.sort_by(|a, b| b.created.cmp(&a.created)); // newest first
    Ok(items)
}

pub fn download(p: Provider, id: &str) -> Result<Payload, String> {
    let at = oauth::access_token(p)?;
    m_download(&at, id)
}

/// Removes the backup that belongs to this device. Other devices' backups stay.
pub fn delete_device(p: Provider, device_id: &str) -> Result<(), String> {
    let at = oauth::access_token(p)?;
    m_delete_device(&at, device_id)
}

// ---------------------------------------------------------------- OneDrive
// OneDrive has no free-form file properties, so the listing details live in the file name:
//   rm-<device_id>~<device-name>~<os>~<codes>.json      codes: b=bookmarks h=history t=tabs s=settings p=passwords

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
            'p' => Some("Passwords"),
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

/// Which of this device's older files a new upload makes obsolete. A backup without saved passwords never takes the
/// place of one that has them (a switch turned off, or a password store that was deleted and started again): that
/// one stays in the list until the person deletes this device's backup.
fn superseded(list: Vec<BackupMeta>, pl: &Payload, new_id: &str) -> Vec<String> {
    list.into_iter()
        .filter(|m| m.device_id == pl.device_id && m.id != new_id)
        .filter(|m| pl.secrets.is_some() || !m.contents.iter().any(|c| c == "Passwords"))
        .map(|m| m.id)
        .collect()
}

fn m_upload(at: &str, pl: &Payload) -> Result<(), String> {
    let name = format!("rm-{}~{}~{}~{}.json", pl.device_id, slug(&pl.device_name), slug(&pl.os), codes(&pl.contents));
    let body = serde_json::to_string(pl).map_err(|e| e.to_string())?;
    let answer = ureq::put(&format!("{GRAPH}/special/approot:/{name}:/content"))
        .set("Authorization", &bearer(at))
        .set("Content-Type", "application/json")
        .send_string(&body)
        .map_err(http_err)?;
    // The new file is there: only now remove the ones it replaces. Without its id nothing is removed.
    let new: Value = answer.into_json().map_err(json_err)?;
    let Some(new_id) = new["id"].as_str() else { return Ok(()) };
    for id in superseded(m_list(at)?, pl, new_id) {
        ureq::delete(&format!("{GRAPH}/items/{id}")).set("Authorization", &bearer(at)).call().map_err(http_err)?;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: &str, device: &str, codes: &str) -> BackupMeta {
        let item = serde_json::json!({ "id": id, "name": format!("rm-{device}~Desk~Linux~{codes}.json") });
        m_parse(&item).unwrap()
    }

    fn payload(secrets: bool) -> Payload {
        let mut v = serde_json::json!({ "version": 1, "device_id": "me", "device_name": "Desk", "os": "Linux",
            "created": "", "contents": [] });
        if secrets {
            v["secrets"] = serde_json::json!({ "v": 1 });
        }
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_backup_without_passwords_does_not_remove_one_with_them() {
        let files =
            || vec![meta("new", "me", "bs"), meta("old", "me", "b"), meta("pw", "me", "bsp"), meta("x", "you", "b")];
        assert_eq!(superseded(files(), &payload(false), "new"), ["old"]);
        assert_eq!(superseded(files(), &payload(true), "new"), ["old", "pw"]);
    }
}
