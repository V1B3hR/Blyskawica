//! [Moduł: Compute Backend & Wykrywanie GPU (NVIDIA / AMD / Intel / iGPU / CPU)]
//!
//! Rzeczywista detekcja kart graficznych obsługujących Vulkan (NVIDIA, AMD, Intel, iGPU)
//! oraz wybór faktycznego backendu obliczeniowego:
//! - `vulkan_llama_cli`: jeśli obok aplikacji obecny jest 64-bitowy binarny silnik Vulkan
//!   (`engine/llama-cli.exe`) i wykryto GPU z Vulkanem;
//! - `candle_cpu`: wbudowany natywny silnik Rust Candle na CPU (zawsze dostępny offline).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedGpu {
    pub name: String,
    pub vendor: String,
    pub device_type: String,
    pub vulkan_api: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComputeCapabilities {
    pub architecture: String,
    pub active_backend: String,
    pub active_device_label: String,
    pub vulkan_engine_present: bool,
    pub gpus: Vec<DetectedGpu>,
}

/// Parsuje wynik `vulkaninfo --summary` i wyciąga rzeczywiste urządzenia GPU (NVIDIA, AMD, Intel).
pub fn parse_vulkaninfo_summary(output: &str) -> Vec<DetectedGpu> {
    let mut gpus = Vec::new();
    let mut current_api = String::new();
    let mut current_type = String::new();

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if let Some(val) = line.strip_prefix("apiVersion") {
            if let Some((_, rhs)) = val.split_once('=') {
                current_api = rhs.trim().to_string();
            }
        } else if let Some(val) = line.strip_prefix("deviceType") {
            if let Some((_, rhs)) = val.split_once('=') {
                current_type = match rhs.trim() {
                    "PHYSICAL_DEVICE_TYPE_DISCRETE_GPU" => "Discrete GPU".to_string(),
                    "PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU" => "Integrated GPU".to_string(),
                    "PHYSICAL_DEVICE_TYPE_VIRTUAL_GPU" => "Virtual GPU".to_string(),
                    "PHYSICAL_DEVICE_TYPE_CPU" => "Software Vulkan CPU".to_string(),
                    other => other.to_string(),
                };
            }
        } else if let Some(val) = line.strip_prefix("deviceName")
            && let Some((_, rhs)) = val.split_once('=')
        {
            let name = rhs.trim().to_string();
            if !name.is_empty() && current_type != "Software Vulkan CPU" {
                let vendor = classify_vendor(&name);
                gpus.push(DetectedGpu {
                    name,
                    vendor,
                    device_type: if current_type.is_empty() {
                        "GPU".to_string()
                    } else {
                        current_type.clone()
                    },
                    vulkan_api: if current_api.is_empty() {
                        "Vulkan".to_string()
                    } else {
                        format!("Vulkan {}", current_api)
                    },
                });
            }
        }
    }

    // Preferuj dedykowane GPU przed zintegrowanym iGPU
    gpus.sort_by_key(|g| match g.device_type.as_str() {
        "Discrete GPU" => 0,
        "Integrated GPU" => 1,
        _ => 2,
    });
    gpus
}

fn classify_vendor(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.contains("nvidia")
        || lower.contains("geforce")
        || lower.contains("rtx")
        || lower.contains("gtx")
    {
        "NVIDIA".to_string()
    } else if lower.contains("amd") || lower.contains("radeon") {
        "AMD".to_string()
    } else if lower.contains("intel")
        || lower.contains("arc")
        || lower.contains("uhd")
        || lower.contains("iris")
    {
        "Intel".to_string()
    } else {
        "GPU".to_string()
    }
}

/// Wykrywa dostępne karty graficzne Vulkan na bieżącym hoście (bezpiecznie, z twardym limitem 2s).
pub fn detect_vulkan_gpus() -> Vec<DetectedGpu> {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut cmd = Command::new("vulkaninfo");
    cmd.arg("--summary")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(mut child) = cmd.spawn() else {
        return Vec::new();
    };

    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let mut buf = String::new();
                if let Some(mut stdout) = child.stdout.take() {
                    let _ = stdout.read_to_string(&mut buf);
                }
                return parse_vulkaninfo_summary(&buf);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Vec::new();
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
        }
    }
}

/// Szuka opcjonalnego 64-bitowego silnika Vulkan (`engine/llama-cli.exe`) obok aplikacji.
pub fn find_vulkan_engine_binary(extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    let bin_name = if cfg!(windows) {
        "llama-cli.exe"
    } else {
        "llama-cli"
    };

    let mut search_dirs: Vec<PathBuf> = extra_dirs.to_vec();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        search_dirs.push(dir.join("engine"));
        search_dirs.push(dir.to_path_buf());
    }

    for dir in search_dirs {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Zwraca pełny, rzetelny raport możliwości obliczeniowych tej instalacji Lightning.
pub fn probe_compute_capabilities(extra_dirs: &[PathBuf]) -> ComputeCapabilities {
    let gpus = detect_vulkan_gpus();
    let vulkan_engine = find_vulkan_engine_binary(extra_dirs);
    let vulkan_engine_present = vulkan_engine.is_some();

    let (active_backend, active_device_label) = match (vulkan_engine_present, gpus.first()) {
        (true, Some(primary_gpu)) => (
            "vulkan_gpu".to_string(),
            format!(
                "{} ({} — {})",
                primary_gpu.name, primary_gpu.vendor, primary_gpu.vulkan_api
            ),
        ),
        _ => (
            "candle_cpu".to_string(),
            format!("CPU 64-bit ({})", std::env::consts::ARCH),
        ),
    };

    ComputeCapabilities {
        architecture: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        active_backend,
        active_device_label,
        vulkan_engine_present,
        gpus,
    }
}

/// Uruchamia inferencję GGUF przez zewnętrzny silnik Vulkan (`llama-cli`) jeśli został dostarczony.
pub fn run_vulkan_cli_inference(
    engine_bin: &Path,
    model_path: &Path,
    prompt: &str,
    max_tokens: usize,
) -> Result<String, String> {
    let mut cmd = Command::new(engine_bin);
    cmd.arg("-m")
        .arg(model_path)
        .arg("-p")
        .arg(prompt)
        .arg("-n")
        .arg(max_tokens.to_string())
        .arg("-ngl")
        .arg("99")
        .arg("--no-display-prompt");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Nie można uruchomić silnika Vulkan GPU: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Błąd silnika Vulkan GPU: {}", stderr.trim()));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err("Silnik Vulkan GPU zwrócił pustą odpowiedź.".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_amd_and_intel_vulkan_devices() {
        let sample = r#"
GPU0:
	apiVersion         = 1.4.323
	deviceType         = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU
	deviceName         = Intel(R) UHD Graphics 770
GPU1:
	apiVersion         = 1.4.357
	deviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU
	deviceName         = NVIDIA GeForce RTX 4070
GPU2:
	apiVersion         = 1.3.280
	deviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU
	deviceName         = AMD Radeon RX 7800 XT
"#;
        let gpus = parse_vulkaninfo_summary(sample);
        assert_eq!(gpus.len(), 3);
        // Discrete GPU sortowane przed Integrated GPU
        assert_eq!(gpus[0].vendor, "NVIDIA");
        assert_eq!(gpus[1].vendor, "AMD");
        assert_eq!(gpus[2].vendor, "Intel");
        assert_eq!(gpus[2].device_type, "Integrated GPU");
    }
}
