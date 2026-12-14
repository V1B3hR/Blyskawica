//! Natywny 64-bitowy instalator Lightning V11 (setup_lightning.exe + lightning_data.pak).
//!
//! Obsługuje zewnętrzny plik `lightning_data.pak` obok `setup_lightning.exe` (brak limitu 4 GB
//! dla plików Windows PE `.exe`), a także wbudowany pakiet dla mniejszych modeli (< 4 GB).
//!
//! Format danych:
//!   [u32 file_count]
//!   dla każdego pliku:
//!     [u32 rel_path_len][utf8 rel_path][u64 file_len][surowe bajty pliku]
//!   [u64 payload_start_offset][16-bajtowy znacznik "LIGHTNING64INST!"]

use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FOOTER_MAGIC: &[u8; 16] = b"LIGHTNING64INST!";
const FOOTER_SIZE: u64 = 24;
const COPY_BUF_SIZE: usize = 4 * 1024 * 1024;
const EXTERNAL_PAK_NAME: &str = "lightning_data.pak";

fn main() {
    if let Err(err) = run_installer() {
        eprintln!("\n❌ Błąd instalacji Lightning: {}", err);
        pause_if_interactive();
        std::process::exit(1);
    }
}

fn run_installer() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let mut custom_target: Option<PathBuf> = None;
    let mut no_launch = false;
    let mut no_shortcuts = false;
    let mut verify_only = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--target" if i + 1 < args.len() => {
                custom_target = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--no-launch" => {
                no_launch = true;
                i += 1;
            }
            "--no-shortcuts" => {
                no_shortcuts = true;
                i += 1;
            }
            "--verify-only" => {
                verify_only = true;
                no_launch = true;
                no_shortcuts = true;
                i += 1;
            }
            _ => i += 1,
        }
    }

    println!("========================================================");
    println!("  ⚡ INSTALATOR LIGHTNING V11 (64-BIT STANDALONE AI) ⚡");
    println!("========================================================");
    println!("Twórca: Andrzej Mątewski (V1B3hR / VIBER)\n");

    let exe_path =
        env::current_exe().map_err(|e| format!("Nie można odczytać ścieżki instalatora: {e}"))?;
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "Nie można ustalić katalogu instalatora.".to_string())?;
    let external_pak = exe_dir.join(EXTERNAL_PAK_NAME);

    let (source_path, mut data_file, payload_offset) = if external_pak.is_file() {
        let mut f = File::open(&external_pak)
            .map_err(|e| format!("Nie można otworzyć {}: {e}", external_pak.display()))?;
        let offset = read_payload_offset(&mut f)?;
        (external_pak, f, offset)
    } else {
        let mut f = File::open(&exe_path)
            .map_err(|e| format!("Nie można otworzyć instalatora: {e}"))?;
        let offset = read_payload_offset(&mut f).map_err(|_| {
            format!(
                "Nie znaleziono pliku '{}' obok setup_lightning.exe.\nUpewnij się, że oba pliki znajdują się w tym samym folderze.",
                EXTERNAL_PAK_NAME
            )
        })?;
        (exe_path.clone(), f, offset)
    };

    println!("📦 Źródło pakietu: {}", source_path.display());
    data_file
        .seek(SeekFrom::Start(payload_offset))
        .map_err(|e| format!("Błąd przejścia do danych instalatora: {e}"))?;

    let file_count = read_u32(&mut data_file)?;
    println!("📋 Liczba plików w pakiecie: {}\n", file_count);

    if verify_only {
        for idx in 0..file_count {
            let rel_path = read_rel_path(&mut data_file)?;
            let file_len = read_u64(&mut data_file)?;
            let size_mb = file_len as f64 / (1024.0 * 1024.0);
            println!("  [OK {}/{}] {} ({:.2} MB)", idx + 1, file_count, rel_path, size_mb);
            data_file
                .seek(SeekFrom::Current(file_len as i64))
                .map_err(|e| format!("Uszkodzony pakiet przy pliku {}: {e}", rel_path))?;
        }
        println!("\n✅ Weryfikacja pakietu 64-bit zakończona sukcesem.");
        return Ok(());
    }

    let install_dir = match custom_target {
        Some(dir) => dir,
        None => default_install_dir()?,
    };

    println!("📂 Katalog instalacji: {}", install_dir.display());
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Nie można utworzyć katalogu instalacji: {e}"))?;

    let mut buf = vec![0u8; COPY_BUF_SIZE];
    for idx in 0..file_count {
        let rel_path = read_rel_path(&mut data_file)?;
        let safe_dest = safe_join(&install_dir, &rel_path)?;
        if let Some(parent) = safe_dest.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Nie można utworzyć podkatalogu {}: {e}", parent.display()))?;
        }

        let mut remaining = read_u64(&mut data_file)?;
        let size_mb = remaining as f64 / (1024.0 * 1024.0);

        // Jeśli duży plik modelu (> 100 MB) już istnieje w tym samym rozmiarze, pomiń zbędne nadpisywanie 4.4 GB
        if remaining > 100 * 1024 * 1024 {
            if let Ok(meta) = fs::metadata(&safe_dest) {
                if meta.len() == remaining {
                    println!(
                        "  [{}/{}] Pominięto {} ({:.1} MB — już zainstalowany).",
                        idx + 1,
                        file_count,
                        rel_path,
                        size_mb
                    );
                    data_file
                        .seek(SeekFrom::Current(remaining as i64))
                        .map_err(|e| format!("Błąd pomijania pliku {}: {e}", rel_path))?;
                    continue;
                }
            }
        }

        println!(
            "  [{}/{}] Instalowanie {} ({:.1} MB)...",
            idx + 1,
            file_count,
            rel_path,
            size_mb
        );

        let mut out = File::create(&safe_dest).map_err(|e| {
            format!(
                "Nie można zapisać pliku {} (zamknij wcześniej uruchomioną aplikację Lightning): {e}",
                safe_dest.display()
            )
        })?;

        let mut copied: u64 = 0;
        let total_for_file = remaining;
        let mut last_percent: u64 = 0;

        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            data_file
                .read_exact(&mut buf[..to_read])
                .map_err(|e| format!("Błąd odczytu danych dla {}: {e}", rel_path))?;
            out.write_all(&buf[..to_read])
                .map_err(|e| format!("Błąd zapisu pliku {}: {e}", rel_path))?;
            remaining -= to_read as u64;
            copied += to_read as u64;

            if total_for_file > 50 * 1024 * 1024 {
                let percent = (copied * 100) / total_for_file;
                if percent >= last_percent + 10 {
                    print!("\r        Postęp: {}%   ", percent);
                    let _ = io::stdout().flush();
                    last_percent = percent;
                }
            }
        }
        if total_for_file > 50 * 1024 * 1024 {
            println!("\r        Postęp: 100%  ");
        }
        out.flush()
            .map_err(|e| format!("Błąd zamykania pliku {}: {e}", rel_path))?;
    }

    let app_exe = install_dir.join("sparkle_app.exe");
    if !no_shortcuts && app_exe.is_file() {
        println!("\n🔗 Tworzenie skrótów Lightning na Pulpicie i w Menu Start...");
        if let Err(err) = create_windows_shortcuts(&app_exe, &install_dir) {
            eprintln!("⚠️ Nie udało się utworzyć skrótu automatycznie: {}", err);
        } else {
            println!("  ✓ Skróty utworzone.");
        }
    }

    println!("\n========================================================");
    println!("  ✅ INSTALACJA LIGHTNING V11 ZAKOŃCZONA POMYŚLNIE!");
    println!("========================================================");

    if !no_launch && app_exe.is_file() {
        println!("🚀 Uruchamianie Lightning w osobnym procesie...");
        let mut cmd = Command::new(&app_exe);
        cmd.current_dir(&install_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        }
        let _ = cmd.spawn();
    }

    Ok(())
}

fn read_payload_offset(file: &mut File) -> Result<u64, String> {
    let total_size = file
        .metadata()
        .map_err(|e| format!("Nie można odczytać rozmiaru pakietu: {e}"))?
        .len();
    if total_size < FOOTER_SIZE {
        return Err("Pakiet jest zbyt mały.".into());
    }
    file.seek(SeekFrom::End(-(FOOTER_SIZE as i64)))
        .map_err(|e| format!("Błąd odczytu stopki pakietu: {e}"))?;
    let mut footer = [0u8; 24];
    file.read_exact(&mut footer)
        .map_err(|e| format!("Błąd odczytu stopki pakietu: {e}"))?;
    if &footer[8..24] != FOOTER_MAGIC {
        return Err("Brak znacznika LIGHTNING64INST!.".into());
    }
    let payload_offset = u64::from_le_bytes(footer[0..8].try_into().unwrap());
    if payload_offset >= total_size - FOOTER_SIZE {
        return Err("Nieprawidłowy offset danych w pakiecie.".into());
    }
    Ok(payload_offset)
}

fn read_rel_path(r: &mut impl Read) -> Result<String, String> {
    let path_len = read_u32(r)? as usize;
    if path_len == 0 || path_len > 1024 {
        return Err("Nieprawidłowa długość ścieżki w archiwum.".into());
    }
    let mut path_bytes = vec![0u8; path_len];
    r.read_exact(&mut path_bytes)
        .map_err(|e| format!("Błąd odczytu nazwy pliku: {e}"))?;
    String::from_utf8(path_bytes)
        .map_err(|_| "Nieprawidłowe kodowanie UTF-8 nazwy pliku.".to_string())
}

fn default_install_dir() -> Result<PathBuf, String> {
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        return Ok(PathBuf::from(local_app_data).join("Lightning"));
    }
    if let Ok(home) = env::var("USERPROFILE").or_else(|_| env::var("HOME")) {
        return Ok(PathBuf::from(home).join("Lightning"));
    }
    Err("Nie można ustalić domyślnego katalogu instalacji.".into())
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(format!("Odrzucono ścieżkę bezwzględną: {}", rel));
    }
    let mut joined = base.to_path_buf();
    for component in rel_path.components() {
        match component {
            std::path::Component::Normal(part) => joined.push(part),
            _ => return Err(format!("Odrzucono niebezpieczną ścieżkę: {}", rel)),
        }
    }
    Ok(joined)
}

fn read_u32(r: &mut impl Read) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)
        .map_err(|e| format!("Błąd odczytu nagłówka u32: {e}"))?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64(r: &mut impl Read) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)
        .map_err(|e| format!("Błąd odczytu nagłówka u64: {e}"))?;
    Ok(u64::from_le_bytes(b))
}

fn create_windows_shortcuts(app_exe: &Path, work_dir: &Path) -> Result<(), String> {
    let exe_str = app_exe.to_string_lossy().replace('\'', "''");
    let dir_str = work_dir.to_string_lossy().replace('\'', "''");
    let ps_script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $desktop = [Environment]::GetFolderPath('Desktop'); \
         $startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Lightning'; \
         New-Item -ItemType Directory -Force -Path $startMenu | Out-Null; \
         foreach ($lnk in @((Join-Path $desktop 'Lightning.lnk'), (Join-Path $startMenu 'Lightning.lnk'))) {{ \
           $s = $ws.CreateShortcut($lnk); \
           $s.TargetPath = '{exe_str}'; \
           $s.WorkingDirectory = '{dir_str}'; \
           $s.IconLocation = '{exe_str},0'; \
           $s.Description = 'Lightning V11 - Offline AI Partner'; \
           $s.Save(); \
         }}"
    );
    let status = Command::new("powershell")
        .stdin(Stdio::null())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_script,
        ])
        .status()
        .map_err(|e| format!("Nie można uruchomić PowerShell: {e}"))?;
    if !status.success() {
        return Err("PowerShell zwrócił błąd podczas tworzenia skrótów.".into());
    }
    Ok(())
}

fn pause_if_interactive() {
    if env::args().any(|a| a == "--no-launch" || a == "--verify-only") {
        return;
    }
    println!("\nNaciśnij Enter, aby zamknąć...");
    let mut line = String::new();
    let _ = io::stdin().read_line(&mut line);
}
