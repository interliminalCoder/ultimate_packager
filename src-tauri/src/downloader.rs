use md5::{Md5, Digest};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadInfo {
    pub gid: String,
    pub url: String,
    pub filename: String,
    pub status: String,
    pub total_length: i64,
    pub completed_length: i64,
    pub download_speed: i64,
    pub progress: f64,
    pub error_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aria2Status {
    pub running: bool,
    pub version: String,
    pub error: String,
    pub active_downloads: usize,
    pub download_dir: String,
}

#[derive(Debug, Serialize)]
struct Aria2RpcRequest {
    jsonrpc: String,
    id: String,
    method: String,
    params: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct Aria2RpcResponse {
    result: Option<serde_json::Value>,
    error: Option<Aria2Error>,
}

#[derive(Debug, Deserialize)]
struct Aria2Error {
    code: i64,
    message: String,
}

#[derive(Debug, Deserialize)]
struct Aria2StatusResult {
    gid: String,
    status: String,
    total_length: String,
    completed_length: String,
    download_speed: String,
    files: Option<Vec<Aria2File>>,
    error_message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Aria2File {
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Aria2VersionResult {
    version: String,
    enabled_features: Vec<String>,
}

fn rpc_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("r{}", ts)
}

fn do_rpc(rpc_url: &str, method: &str, params: Vec<serde_json::Value>) -> Result<serde_json::Value, String> {
    let request = Aria2RpcRequest {
        jsonrpc: "2.0".to_string(),
        id: rpc_id(),
        method: method.to_string(),
        params,
    };

    let body = serde_json::to_vec(&request).map_err(|e| e.to_string())?;

    let response = ureq::post(rpc_url)
        .content_type("application/json")
        .send(body)
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("refused") || msg.contains("Connection refused") {
                format!("aria2 no está corriendo en {}. Asegúrate de que aria2c esté instalado.", rpc_url)
            } else if msg.contains("timed out") {
                format!("aria2 no responde (timeout en {})", rpc_url)
            } else {
                format!("Error de conexión con aria2: {}", msg)
            }
        })?;

    let response_body: Vec<u8> = response
        .into_body()
        .read_to_vec()
        .map_err(|e| format!("Error leyendo respuesta: {}", e))?;

    let rpc_response: Aria2RpcResponse = serde_json::from_slice(&response_body)
        .map_err(|e| format!("Error parseando respuesta JSON: {}", e))?;

    if let Some(error) = rpc_response.error {
        return Err(format!("aria2 error {}: {}", error.code, error.message));
    }

    rpc_response
        .result
        .ok_or_else(|| "aria2 no devolvió resultado".to_string())
}

pub struct Aria2Manager {
    pub rpc_url: String,
    pub download_dir: String,
    downloads: Mutex<HashMap<String, DownloadInfo>>,
}

impl Aria2Manager {
    pub fn new(download_dir: &str) -> Self {
        Aria2Manager {
            rpc_url: "http://127.0.0.1:16800/jsonrpc".to_string(),
            download_dir: download_dir.to_string(),
            downloads: Mutex::new(HashMap::new()),
        }
    }

    pub fn check_health(&self) -> Aria2Status {
        match do_rpc(&self.rpc_url, "aria2.getVersion", vec![]) {
            Ok(result) => {
                let version_info: Result<Aria2VersionResult, _> = serde_json::from_value(result);
                match version_info {
                    Ok(v) => Aria2Status {
                        running: true,
                        version: v.version,
                        error: String::new(),
                        active_downloads: self.downloads.lock().unwrap().len(),
                        download_dir: self.download_dir.clone(),
                    },
                    Err(e) => Aria2Status {
                        running: false,
                        version: String::new(),
                        error: format!("Error parseando versión: {}", e),
                        active_downloads: 0,
                        download_dir: self.download_dir.clone(),
                    },
                }
            }
            Err(e) => Aria2Status {
                running: false,
                version: String::new(),
                error: e,
                active_downloads: 0,
                download_dir: self.download_dir.clone(),
            },
        }
    }

    pub fn add_uri(&self, url: &str, filename: &str) -> Result<String, String> {
        let options = serde_json::json!({
            "out": filename,
            "continue": true,
        });

        let result = do_rpc(
            &self.rpc_url,
            "aria2.addUri",
            vec![serde_json::json!([url]), options],
        )?;

        let gid = result.as_str().unwrap_or("").to_string();

        if gid.is_empty() {
            return Err("aria2 no devolvió un GID válido".to_string());
        }

        let info = DownloadInfo {
            gid: gid.clone(),
            url: url.to_string(),
            filename: filename.to_string(),
            status: "waiting".to_string(),
            total_length: 0,
            completed_length: 0,
            download_speed: 0,
            progress: 0.0,
            error_message: String::new(),
        };

        self.downloads.lock().unwrap().insert(gid.clone(), info);
        Ok(gid)
    }

    pub fn tell_status(&self, gid: &str) -> Result<DownloadInfo, String> {
        let result = do_rpc(&self.rpc_url, "aria2.tellStatus", vec![serde_json::json!(gid)])?;
        let status: Aria2StatusResult =
            serde_json::from_value(result).map_err(|e| format!("Error parseando estado: {}", e))?;

        let total = status.total_length.parse::<i64>().unwrap_or(0);
        let completed = status.completed_length.parse::<i64>().unwrap_or(0);
        let speed = status.download_speed.parse::<i64>().unwrap_or(0);
        let progress = if total > 0 {
            (completed as f64 / total as f64) * 100.0
        } else if status.status == "complete" {
            100.0
        } else {
            0.0
        };

        let filename = status
            .files
            .as_ref()
            .and_then(|f| f.first())
            .and_then(|f| f.path.as_ref())
            .cloned()
            .unwrap_or_else(|| gid.to_string());

        let info = DownloadInfo {
            gid: status.gid.clone(),
            url: self.downloads.lock().unwrap().get(gid).map(|d| d.url.clone()).unwrap_or_default(),
            filename,
            status: status.status,
            total_length: total,
            completed_length: completed,
            download_speed: speed,
            progress,
            error_message: status.error_message.unwrap_or_default(),
        };

        self.downloads
            .lock()
            .unwrap()
            .insert(info.gid.clone(), info.clone());

        Ok(info)
    }

    pub fn pause(&self, gid: &str) -> Result<(), String> {
        do_rpc(&self.rpc_url, "aria2.pause", vec![serde_json::json!(gid)])?;
        Ok(())
    }

    pub fn unpause(&self, gid: &str) -> Result<(), String> {
        do_rpc(&self.rpc_url, "aria2.unpause", vec![serde_json::json!(gid)])?;
        Ok(())
    }

    pub fn remove(&self, gid: &str) -> Result<(), String> {
        do_rpc(&self.rpc_url, "aria2.remove", vec![serde_json::json!(gid)])?;
        self.downloads.lock().unwrap().remove(gid);
        Ok(())
    }

    pub fn get_active_downloads(&self) -> Vec<DownloadInfo> {
        self.downloads
            .lock()
            .unwrap()
            .values()
            .filter(|d| d.status == "waiting" || d.status == "active" || d.status == "paused")
            .cloned()
            .collect()
    }

    pub fn cleanup_old_downloads(&self) {
        let mut map = self.downloads.lock().unwrap();
        map.retain(|_, d| d.status == "waiting" || d.status == "active" || d.status == "paused");
    }
}

pub struct Aria2Process {
    child: Option<Child>,
}

impl Aria2Process {
    pub fn start(download_dir: &str) -> Result<Self, String> {
        log::info!("Iniciando aria2c en puerto 16800, dir: {}", download_dir);

        let mut child = Command::new("aria2c")
            .args([
                "--enable-rpc",
                "--rpc-listen-port=16800",
                "--rpc-allow-origin-all",
                "--rpc-listen-all=false",
                "--continue=true",
                "--max-connection-per-server=16",
                "--split=16",
                "--min-split-size=1M",
                "--max-concurrent-downloads=5",
                "--console-log-level=notice",
                "--summary-interval=0",
                "--dir",
                download_dir,
            ])
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| {
                format!("No se pudo iniciar aria2c: {}. ¿Está instalado?", e)
            })?;

        // Wait for aria2 to be ready
        let max_retries = 10;
        for i in 0..max_retries {
            std::thread::sleep(Duration::from_millis(200));

            match do_rpc("http://127.0.0.1:16800/jsonrpc", "aria2.getVersion", vec![]) {
                Ok(_) => {
                    log::info!("aria2c listo después de {}ms", (i + 1) * 200);
                    return Ok(Aria2Process { child: Some(child) });
                }
                Err(_) if i < max_retries - 1 => continue,
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "aria2c no respondió después de {} intentos: {}",
                        max_retries, e
                    ));
                }
            }
        }

        // Should never reach here
        Ok(Aria2Process { child: Some(child) })
    }

    pub fn is_running(&mut self) -> bool {
        if let Some(ref mut child) = self.child {
            match child.try_wait() {
                Ok(Some(_)) => false,
                Ok(None) => true,
                Err(_) => false,
            }
        } else {
            false
        }
    }

    pub fn stop(&mut self) {
        if let Some(ref mut child) = self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.child = None;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityResult {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub file_exists: bool,
    pub matches_expected: Option<bool>,
}

pub fn verify_file_integrity(path: &str, expected_md5: Option<&str>) -> Result<IntegrityResult, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("No se pudo abrir el archivo: {}", e))?;

    let mut md5_hasher = Md5::new();
    let mut sha1_hasher = Sha1::new();
    let mut sha256_hasher = Sha256::new();

    let mut buffer = [0u8; 65536];
    loop {
        let bytes_read = file.read(&mut buffer).map_err(|e| format!("Error leyendo archivo: {}", e))?;
        if bytes_read == 0 {
            break;
        }
        md5_hasher.update(&buffer[..bytes_read]);
        sha1_hasher.update(&buffer[..bytes_read]);
        sha256_hasher.update(&buffer[..bytes_read]);
    }

    let md5 = hex::encode(md5_hasher.finalize());
    let sha1 = hex::encode(sha1_hasher.finalize());
    let sha256 = hex::encode(sha256_hasher.finalize());

    let matches_expected = expected_md5.map(|expected| {
        md5.eq_ignore_ascii_case(expected)
    });

    Ok(IntegrityResult {
        md5,
        sha1,
        sha256,
        file_exists: true,
        matches_expected,
    })
}

impl Drop for Aria2Process {
    fn drop(&mut self) {
        self.stop();
    }
}
