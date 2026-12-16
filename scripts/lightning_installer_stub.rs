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
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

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
        let metadata = fs::symlink_metadata(&external_pak)
            .map_err(|e| format!("Nie można sprawdzić {}: {e}", external_pak.display()))?;
        if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
            return Err("Plik lightning_data.pak nie jest bezpiecznym zwykłym plikiem.".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err("Plik lightning_data.pak jest punktem przekierowania.".into());
            }
        }
        let mut f = File::open(&external_pak)
            .map_err(|e| format!("Nie można otworzyć {}: {e}", external_pak.display()))?;
        verify_external_pak_sha256(&external_pak, &mut f)?;
        let offset = read_payload_offset(&mut f)?;
        (external_pak, f, offset)
    } else {
        let mut f =
            File::open(&exe_path).map_err(|e| format!("Nie można otworzyć instalatora: {e}"))?;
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
            println!(
                "  [OK {}/{}] {} ({:.2} MB)",
                idx + 1,
                file_count,
                rel_path,
                size_mb
            );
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

fn verify_external_pak_sha256(pak_path: &Path, file: &mut File) -> Result<(), String> {
    let expected = option_env!("LIGHTNING_DATA_PAK_SHA256").ok_or_else(|| {
        "Instalator nie zawiera oczekiwanego skrótu lightning_data.pak.".to_string()
    })?;
    if expected.len() != 64 || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Instalator zawiera nieprawidłowy oczekiwany skrót lightning_data.pak.".into());
    }

    let actual = sha256_file(file)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(format!(
            "Niezgodność SHA-256 pliku {}. Pakiet nie zostanie rozpakowany.",
            pak_path.display()
        ));
    }
    Ok(())
}

fn sha256_file(file: &mut File) -> Result<String, String> {
    fn compress(state: &mut [u32; 8], block: &[u8]) {
        let mut schedule = [0u32; 64];
        for (index, word) in schedule[..16].iter_mut().enumerate() {
            let offset = index * 4;
            *word = u32::from_be_bytes(block[offset..offset + 4].try_into().unwrap());
        }
        for index in 16..64 {
            let s0 = schedule[index - 15].rotate_right(7)
                ^ schedule[index - 15].rotate_right(18)
                ^ (schedule[index - 15] >> 3);
            let s1 = schedule[index - 2].rotate_right(17)
                ^ schedule[index - 2].rotate_right(19)
                ^ (schedule[index - 2] >> 10);
            schedule[index] = schedule[index - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[index - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for index in 0..64 {
            let sum1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(sum1)
                .wrapping_add(choice)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(schedule[index]);
            let sum0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = sum0.wrapping_add(majority);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        for (word, addend) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *word = word.wrapping_add(addend);
        }
    }

    let mut state = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut pending = [0u8; 64];
    let mut pending_len = 0;
    let mut total_len: u64 = 0;
    let mut read_buf = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut read_buf)
            .map_err(|e| format!("Błąd odczytu pakietu podczas kontroli SHA-256: {e}"))?;
        if count == 0 {
            break;
        }
        total_len = total_len
            .checked_add(count as u64)
            .ok_or_else(|| "Pakiet jest zbyt duży do kontroli SHA-256.".to_string())?;
        let mut offset = 0;
        while offset < count {
            let copied = (64 - pending_len).min(count - offset);
            pending[pending_len..pending_len + copied]
                .copy_from_slice(&read_buf[offset..offset + copied]);
            pending_len += copied;
            offset += copied;
            if pending_len == 64 {
                compress(&mut state, &pending);
                pending_len = 0;
            }
        }
    }

    let bit_len = total_len
        .checked_mul(8)
        .ok_or_else(|| "Pakiet jest zbyt duży do kontroli SHA-256.".to_string())?;
    pending[pending_len] = 0x80;
    pending_len += 1;
    if pending_len > 56 {
        pending[pending_len..].fill(0);
        compress(&mut state, &pending);
        pending.fill(0);
    } else {
        pending[pending_len..56].fill(0);
    }
    pending[56..].copy_from_slice(&bit_len.to_be_bytes());
    compress(&mut state, &pending);

    use std::fmt::Write as _;
    let mut hex = String::with_capacity(64);
    for word in state {
        write!(&mut hex, "{word:08x}").expect("writing SHA-256 hex cannot fail");
    }
    Ok(hex)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_standard_vector() {
        let path =
            std::env::temp_dir().join(format!("lightning-installer-sha-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        let mut file = File::open(&path).unwrap();
        let digest = sha256_file(&mut file).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
