//! [Moduł: Compute Backend & Wykrywanie GPU (NVIDIA / AMD / Intel / iGPU / CPU)]
//!
//! Rzeczywista detekcja kart graficznych obsługujących Vulkan (NVIDIA, AMD, Intel, iGPU)
//! oraz wybór faktycznego backendu obliczeniowego:
//! - `vulkan_llama_cli`: jeśli obok aplikacji obecny jest 64-bitowy binarny silnik Vulkan
//!   (`engine/llama-cli.exe`) i wykryto GPU z Vulkanem;
//! - `candle_cpu`: wbudowany natywny silnik Rust Candle na CPU (zawsze dostępny offline).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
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

fn engine_sha256_sidecar(engine_bin: &Path) -> PathBuf {
    let name = engine_bin
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "llama-cli".to_string());
    engine_bin.with_file_name(format!("{name}.sha256"))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|e| format!("Nie można otworzyć silnika do kontroli SHA-256: {e}"))?;
    let mut digest = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|e| format!("Nie można odczytać silnika do kontroli SHA-256: {e}"))?;
        if read == 0 {
            break;
        }
        digest.update(&buf[..read]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn verify_engine_binary(engine_bin: &Path) -> Result<(), String> {
    let binary_metadata = std::fs::symlink_metadata(engine_bin)
        .map_err(|_| "Nie znaleziono wskazanego binarnego silnika Vulkan.".to_string())?;
    if !binary_metadata.file_type().is_file() || binary_metadata.file_type().is_symlink() {
        return Err("Binarnego silnika Vulkan nie można bezpiecznie zweryfikować.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if binary_metadata.file_attributes() & 0x400 != 0 {
            return Err("Binarny silnik Vulkan jest punktem przekierowania.".into());
        }
    }
    let sidecar = engine_sha256_sidecar(engine_bin);
    let sidecar_metadata = std::fs::symlink_metadata(&sidecar).map_err(|e| {
        format!(
            "Brak zaufanego skrótu SHA-256 dla {}: {e}",
            engine_bin.display()
        )
    })?;
    if !sidecar_metadata.file_type().is_file() || sidecar_metadata.file_type().is_symlink() {
        return Err("Nieprawidłowy plik skrótu SHA-256 silnika.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if sidecar_metadata.file_attributes() & 0x400 != 0 {
            return Err("Skrót SHA-256 silnika jest punktem przekierowania.".into());
        }
    }
    let mut sidecar_bytes = Vec::new();
    File::open(&sidecar)
        .map_err(|e| format!("Nie można otworzyć skrótu silnika: {e}"))?
        .take(1025)
        .read_to_end(&mut sidecar_bytes)
        .map_err(|e| format!("Nie można odczytać skrótu silnika: {e}"))?;
    if sidecar_bytes.len() > 1024 {
        return Err("Plik skrótu SHA-256 silnika jest zbyt duży.".into());
    }
    let sidecar_text =
        std::str::from_utf8(&sidecar_bytes).map_err(|_| "Skrót silnika nie jest UTF-8.")?;
    let expected = sidecar_text
        .split_whitespace()
        .next()
        .map(str::trim)
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| format!("Nieprawidłowy skrót SHA-256 w {}.", sidecar.display()))?;
    let actual = sha256_file(engine_bin)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(format!(
            "Niezgodność SHA-256 silnika {}. Plik nie zostanie uruchomiony.",
            engine_bin.display()
        ));
    }
    Ok(())
}

/// Szuka zweryfikowanego 64-bitowego silnika Vulkan obok aplikacji.
pub fn find_vulkan_engine_binary(extra_dirs: &[PathBuf]) -> Result<Option<PathBuf>, String> {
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
            verify_engine_binary(&candidate)?;
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

/// Zwraca pełny, rzetelny raport możliwości obliczeniowych tej instalacji Lightning.
pub fn probe_compute_capabilities(extra_dirs: &[PathBuf]) -> ComputeCapabilities {
    let gpus = detect_vulkan_gpus();
    let vulkan_engine_present = matches!(find_vulkan_engine_binary(extra_dirs), Ok(Some(_)));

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
    verify_engine_binary(engine_bin)?;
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
    use std::time::{SystemTime, UNIX_EPOCH};

    fn engine_test_dir(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "blyskawica-engine-integrity-{label}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn engine_integrity_accepts_matching_sha256_only() {
        let dir = engine_test_dir("valid");
        let binary = dir.join(if cfg!(windows) {
            "llama-cli.exe"
        } else {
            "llama-cli"
        });
        std::fs::write(&binary, b"trusted engine bytes").unwrap();
        let sidecar = engine_sha256_sidecar(&binary);
        std::fs::write(&sidecar, format!("{}\n", sha256_file(&binary).unwrap())).unwrap();

        assert_eq!(
            find_vulkan_engine_binary(std::slice::from_ref(&dir)).unwrap(),
            Some(binary.clone())
        );
        assert!(verify_engine_binary(&binary).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn engine_integrity_rejects_missing_or_mismatched_sha256() {
        let dir = engine_test_dir("invalid");
        let binary = dir.join(if cfg!(windows) {
            "llama-cli.exe"
        } else {
            "llama-cli"
        });
        std::fs::write(&binary, b"untrusted engine bytes").unwrap();

        let missing = find_vulkan_engine_binary(std::slice::from_ref(&dir)).unwrap_err();
        assert!(missing.contains("Brak zaufanego skrótu SHA-256"));

        let sidecar = engine_sha256_sidecar(&binary);
        std::fs::write(&sidecar, format!("{}\n", "0".repeat(64))).unwrap();
        let mismatch =
            run_vulkan_cli_inference(&binary, Path::new("model.gguf"), "x", 1).unwrap_err();
        assert!(mismatch.contains("Niezgodność SHA-256"));
        assert!(find_vulkan_engine_binary(std::slice::from_ref(&dir)).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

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
