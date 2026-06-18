use dirs::home_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::env;

#[derive(Debug, Serialize, Deserialize)]
struct Extension {
    extension_id: String,
    name: String,
    version: String,
    manifest_version: i64,
}

#[derive(Debug, Serialize, Deserialize)]
struct AgentInventoryPayload {
    hostname: String,
    os_type: String,
    extensions: Vec<Extension>,
}

#[tokio::main]
async fn main() {
    println!("ExtGuard Agent starting up...");
    
    let extensions = scan_brave_extensions();
    
    for ext in &extensions {
        println!("Found Extension: {} (ID: {}, Version: {})", ext.name, ext.extension_id, ext.version);
    }
    
    println!("Total extensions found: {}", extensions.len());
    
    // Gather endpoint info
    let hostname = env::var("HOSTNAME").unwrap_or_else(|_| "unknown_macos_host".to_string());
    let os_type = if cfg!(target_os = "macos") {
        "macos".to_string()
    } else if cfg!(target_os = "windows") {
        "windows".to_string()
    } else {
        "linux".to_string()
    };

    let payload = AgentInventoryPayload {
        hostname,
        os_type,
        extensions,
    };

    println!("Sending payload to ExtGuard API...");
    
    // Send data to Python API
    let client = reqwest::Client::new();
    let res = client.post("http://127.0.0.1:8000/api/v1/agent/inventory")
        .json(&payload)
        .send()
        .await;

    match res {
        Ok(response) => {
            if response.status().is_success() {
                println!("Successfully reported to ExtGuard API.");
            } else {
                eprintln!("API returned error status: {}", response.status());
                if let Ok(text) = response.text().await {
                    eprintln!("Error details: {}", text);
                }
            }
        }
        Err(err) => {
            eprintln!("Failed to connect to ExtGuard API: {}", err);
        }
    }
}

fn resolve_i18n_name(raw_name: &str, ext_version_path: &Path) -> String {
    if !raw_name.starts_with("__MSG_") {
        return raw_name.to_string();
    }

    // Extract the message key (e.g., "extName" from "__MSG_extName__")
    let key = raw_name.trim_start_matches("__MSG_").trim_end_matches("__");
    
    // Look for _locales/en/messages.json (fallback to _locales if en isn't there)
    let locales_dir = ext_version_path.join("_locales");
    if !locales_dir.exists() {
        return raw_name.to_string();
    }

    // Try to find an English locale, or fallback to the first locale found
    let locale_path = locales_dir.join("en").join("messages.json")
        .exists().then(|| locales_dir.join("en").join("messages.json"))
        .or_else(|| fs::read_dir(&locales_dir).ok()
            .and_then(|mut entries| entries.next())
            .and_then(|entry| entry.ok())
            .map(|entry| entry.path().join("messages.json")));

    if let Some(path) = locale_path {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                // Manifest keys are case-insensitive, but JSON keys usually lowercase. 
                // We check lowercase first, then exact match.
                let lower_key = key.to_lowercase();
                if let Some(msg) = json.get(&lower_key).or_else(|| json.get(key)) {
                    if let Some(message) = msg.get("message").and_then(|m| m.as_str()) {
                        return message.to_string();
                    }
                }
            }
        }
    }
    
    raw_name.to_string()
}

fn scan_brave_extensions() -> Vec<Extension> {
    let mut found_extensions = Vec::new();
    
    let home = match home_dir() {
        Some(h) => h,
        None => return found_extensions,
    };
    
    // Standard macOS Brave profile path
    let brave_ext_dir = home.join("Library/Application Support/BraveSoftware/Brave-Browser/Default/Extensions");
    
    if !brave_ext_dir.exists() {
        println!("Brave extensions directory not found: {:?}", brave_ext_dir);
        return found_extensions;
    }

    // Read extension IDs
    let ext_ids = match fs::read_dir(&brave_ext_dir) {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("Error reading extensions dir: {}", e);
            return found_extensions;
        }
    };

    for ext_entry in ext_ids.flatten() {
        let ext_id_path = ext_entry.path();
        let extension_id = match ext_entry.file_name().into_string() {
            Ok(s) => s,
            Err(_) => continue,
        };

        // Inside the ID folder, there are version folders
        if let Ok(version_dirs) = fs::read_dir(&ext_id_path) {
            for ver_entry in version_dirs.flatten() {
                let ver_path = ver_entry.path();
                let manifest_path = ver_path.join("manifest.json");
                
                if manifest_path.exists() {
                    if let Ok(manifest_str) = fs::read_to_string(&manifest_path) {
                        if let Ok(manifest_json) = serde_json::from_str::<serde_json::Value>(&manifest_str) {
                            let raw_name = manifest_json["name"].as_str().unwrap_or("Unknown");
                            // Resolve __MSG_...__ to a real name
                            let name = resolve_i18n_name(raw_name, &ver_path);
                            
                            let version = manifest_json["version"].as_str().unwrap_or("0.0.0").to_string();
                            let manifest_version = manifest_json["manifest_version"].as_i64().unwrap_or(0);
                            
                            found_extensions.push(Extension {
                                extension_id: extension_id.clone(),
                                name,
                                version,
                                manifest_version,
                            });
                        }
                    }
                }
            }
        }
    }
    
    found_extensions
}