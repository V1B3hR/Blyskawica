use blyskawica_core::nethical_gateway::{ActionCategory, ProposedAction, VerificationProof};
use blyskawica_core::state_manager::{BlyskawicaEngine, StateCommand};
use blyskawica_core::vector_index::{IndexLease, SparkleVectorIndex};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

mod chat_autosave;
mod online_services;
mod workspace;

use workspace::{
    resolve_existing_ancestor, resolve_workspace_paths, resolve_workspace_relative_path,
};

#[derive(Default)]
struct GenerationGate {
    active: Option<Arc<AtomicBool>>,
}

impl GenerationGate {
    fn reserve(&mut self) -> Result<Arc<AtomicBool>, String> {
        if self.active.is_some() {
            return Err("Poczekaj na zakończenie poprzedniej odpowiedzi.".into());
        }
        let cancellation = Arc::new(AtomicBool::new(false));
        self.active = Some(cancellation.clone());
        Ok(cancellation)
    }
    fn cancel(&self) -> Result<(), String> {
        let cancellation = self
            .active
            .as_ref()
            .ok_or("Brak aktywnej odpowiedzi do przerwania.")?;
        cancellation.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn release_if(&mut self, cancellation: &Arc<AtomicBool>) {
        if self
            .active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, cancellation))
        {
            self.active = None;
        }
    }
}

pub struct AppStateInner {
    tx: Option<mpsc::Sender<StateCommand>>,
    permission_level: u8, // 1: Sandbox, 2: Workspace, 3: Full OS
    online_mode: bool,
    connector_consents: BTreeSet<String>,
    workspace_path: PathBuf,
    backend_child: Option<std::process::Child>,
    shell_secret: Option<String>,
    engine_handle: Option<tokio::task::JoinHandle<()>>,
    index_lease: Option<Arc<IndexLease>>,
    chat_save_failed: bool,
    generation_gate: GenerationGate,
    engine_session: Option<Arc<()>>,
    shadow_board: blyskawica_core::shadow_forge::ShadowBoard,
    aegis: blyskawica_core::aegis_sentinel::AegisSentinel,
    tree: blyskawica_core::cognitive_heartbeat::CognitiveHeartbeat,
    cognitive_shield: blyskawica_core::cognitive_shield::CognitiveShield,
    current_neurochemistry: blyskawica_core::neurochemistry::NeurochemicalState,
    aegis_psyche: blyskawica_core::aegis_psyche_onnx::AegisPsycheRustEngine,
    quantum_bridge: blyskawica_core::quantum_core::QuantumEntanglementBridge,
    last_ewc_sleep_report: Option<blyskawica_core::ewc_sleep::EwcSleepReport>,
    nethical_gateway: blyskawica_core::nethical_gateway::NethicalFormalGateway,
    soul: blyskawica_core::soul::Soul,
    alive_loop: Arc<std::sync::RwLock<blyskawica_core::alive_loop::AliveLoopNode>>,
}

pub struct AppState(pub Mutex<AppStateInner>);

struct ConnectorDefinition {
    id: &'static str,
    label: &'static str,
    destination: &'static str,
    data_disclosure: &'static str,
    implementation_status: &'static str,
    can_be_enabled: bool,
}

const LEGACY_SIDECAR_STATUS_CONNECTOR_ID: &str = "legacy_sidecar_status";

const CONNECTOR_DEFINITIONS: &[ConnectorDefinition] = &[
    ConnectorDefinition {
        id: LEGACY_SIDECAR_STATUS_CONNECTOR_ID,
        label: "Legacy sidecar status (loopback)",
        destination: "http://127.0.0.1:8000/api/system_status",
        data_disclosure:
            "Żądanie GET bez treści użytkownika; odpowiedź może zawierać metryki stanu legacy.",
        implementation_status: "Dostępny wyłącznie po SPARKLE_ENABLE_SIDECAR=1/true.",
        can_be_enabled: true,
    },
    ConnectorDefinition {
        id: "internet_search",
        label: "Wyszukiwanie w internecie",
        destination: "https://pl.wikipedia.org/w/api.php oraz https://api.duckduckgo.com",
        data_disclosure:
            "Wyłącznie wpisane zapytanie wyszukiwania (bez historii rozmowy ani plików lokalnych).",
        implementation_status: "Aktywny w trybie Online po wyrażeniu zgody użytkownika (L2).",
        can_be_enabled: true,
    },
    ConnectorDefinition {
        id: "cloud_backup",
        label: "Kopia zapasowa w chmurze",
        destination: "Zewnętrzny dostawca kopii — nie skonfigurowano.",
        data_disclosure: "Żadne dane nie są wysyłane: transport nie jest zaimplementowany.",
        implementation_status: "Planowany; nie można go aktywować.",
        can_be_enabled: false,
    },
    ConnectorDefinition {
        id: "nethical_docking",
        label: "Nethical docking",
        destination: "Zewnętrzna integracja Nethical — nie skonfigurowano.",
        data_disclosure:
            "Żadne dane nie są wysyłane: transport i zakres danych nie są jeszcze zaprojektowane.",
        implementation_status: "Planowany; nie można go aktywować.",
        can_be_enabled: false,
    },
    ConnectorDefinition {
        id: "cognitive_guest",
        label: "Gość Kognitywny (zewnętrzne modele AI)",
        destination:
            "Wybrany dostawca Gościa: Google Gemini, OpenAI GPT, Anthropic Claude, DeepSeek lub lokalna Ollama.",
        data_disclosure:
            "Wyłącznie zapytanie i opcjonalny kontekst rozmowy wysłane do wybranego Gościa; klucz API szyfrowany w lokalnym sejfie.",
        implementation_status: "Aktywny w trybie Online po wyrażeniu zgody użytkownika (L2).",
        can_be_enabled: true,
    },
];

fn connector_definition(connector_id: &str) -> Option<&'static ConnectorDefinition> {
    CONNECTOR_DEFINITIONS
        .iter()
        .find(|definition| definition.id == connector_id)
}

fn connector_access_granted(
    online_mode: bool,
    connector_consents: &BTreeSet<String>,
    connector_id: &str,
) -> bool {
    online_mode
        && connector_definition(connector_id).is_some_and(|c| c.can_be_enabled)
        && connector_consents.contains(connector_id)
}

fn connector_registry_json(
    online_mode: bool,
    connector_consents: &BTreeSet<String>,
) -> serde_json::Value {
    let connectors: Vec<serde_json::Value> = CONNECTOR_DEFINITIONS
        .iter()
        .map(|definition| {
            serde_json::json!({
                "id": definition.id,
                "label": definition.label,
                "destination": definition.destination,
                "data_disclosure": definition.data_disclosure,
                "implementation_status": definition.implementation_status,
                "can_be_enabled": definition.can_be_enabled,
                "consented": connector_access_granted(
                    online_mode,
                    connector_consents,
                    definition.id,
                ),
            })
        })
        .collect();

    serde_json::json!({
        "online_mode": online_mode,
        "consent_scope": "Zgody obowiązują wyłącznie w bieżącej sesji aplikacji i są kasowane po wyłączeniu trybu online.",
        "connectors": connectors,
    })
}

fn require_permission_level(actual: u8, required: u8, operation: &str) -> Result<(), String> {
    if actual < required {
        return Err(format!(
            "Operacja '{}' wymaga poziomu uprawnień {} lub wyższego.",
            operation, required
        ));
    }
    Ok(())
}

fn permission_change_requires_confirmation(current: u8, requested: u8) -> bool {
    requested > current
}

fn workspace_path_for_permission(permission_level: u8, workspace: &Path) -> Option<String> {
    (permission_level >= 2).then(|| workspace.to_string_lossy().to_string())
}

#[cfg(feature = "ui-smoke-isolation")]
fn smoke_root() -> PathBuf {
    let path_str = std::env::var("SPARKLE_UI_SMOKE_ROOT")
        .expect("Zmienna środowiskowa SPARKLE_UI_SMOKE_ROOT nie została ustawiona");
    let root = PathBuf::from(path_str)
        .canonicalize()
        .expect("Nie znaleziono katalogu testu UI");
    assert!(
        root.join(".sparkle-ui-smoke").is_file(),
        "Brak znacznika izolowanego testu UI"
    );
    root
}

fn app_runtime_data_dir(app_handle: &AppHandle) -> PathBuf {
    #[cfg(feature = "ui-smoke-isolation")]
    {
        let _ = app_handle;
        smoke_root().join("data")
    }
    #[cfg(not(feature = "ui-smoke-isolation"))]
    app_handle
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("Blyskawica"))
}

const DATA_INVENTORY_ENTRY_LIMIT: usize = 10_000;

fn bounded_storage_size_bytes(path: &Path, remaining: &mut usize, limit_reached: &mut bool) -> u64 {
    if *limit_reached {
        return 0;
    }

    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(_) => return 0,
    };

    if metadata.is_file() {
        return metadata.len();
    }
    if !metadata.is_dir() {
        return 0;
    }

    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };

    let mut total = 0;
    for entry in entries.flatten() {
        if *remaining == 0 {
            *limit_reached = true;
            break;
        }
        *remaining -= 1;
        total += bounded_storage_size_bytes(&entry.path(), remaining, limit_reached);
    }
    total
}

fn storage_inventory_stats(path: &Path) -> (u64, bool) {
    let mut remaining = DATA_INVENTORY_ENTRY_LIMIT;
    let mut limit_reached = false;
    let size_bytes = bounded_storage_size_bytes(path, &mut remaining, &mut limit_reached);
    (size_bytes, !limit_reached)
}

fn remove_regular_file(path: &Path) -> Result<bool, String> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Nie można odczytać artefaktu: {error}")),
    };
    if !metadata.is_file() {
        return Err("Odmowa usunięcia: artefakt nie jest zwykłym plikiem.".to_string());
    }

    std::fs::remove_file(path).map_err(|error| format!("Nie można usunąć artefaktu: {error}"))?;
    Ok(true)
}

fn validate_removable_storage_tree(path: &Path, remaining: &mut usize) -> Result<(), String> {
    let metadata = path
        .symlink_metadata()
        .map_err(|error| format!("Nie można odczytać magazynu danych: {error}"))?;
    if metadata.file_type().is_symlink() {
        return Err("Odmowa usunięcia: magazyn zawiera link symboliczny.".to_string());
    }
    if metadata.is_file() {
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err("Odmowa usunięcia: magazyn zawiera nieobsługiwany typ pliku.".to_string());
    }

    let entries = std::fs::read_dir(path)
        .map_err(|error| format!("Nie można odczytać zawartości magazynu danych: {error}"))?;
    for entry in entries {
        if *remaining == 0 {
            return Err(format!(
                "Odmowa usunięcia: magazyn przekracza limit {DATA_INVENTORY_ENTRY_LIMIT} wpisów."
            ));
        }
        *remaining -= 1;
        let entry =
            entry.map_err(|error| format!("Nie można odczytać wpisu magazynu danych: {error}"))?;
        validate_removable_storage_tree(&entry.path(), remaining)?;
    }
    Ok(())
}

fn remove_validated_storage_tree(path: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(path)
        .map_err(|error| format!("Nie można odczytać zawartości magazynu danych: {error}"))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Nie można odczytać wpisu magazynu danych: {error}"))?;
        let entry_path = entry.path();
        let metadata = entry_path
            .symlink_metadata()
            .map_err(|error| format!("Nie można odczytać wpisu magazynu danych: {error}"))?;
        if metadata.file_type().is_symlink() {
            return Err("Odmowa usunięcia: magazyn zawiera link symboliczny.".to_string());
        }
        if metadata.is_file() {
            std::fs::remove_file(&entry_path)
                .map_err(|error| format!("Nie można usunąć pliku magazynu danych: {error}"))?;
        } else if metadata.is_dir() {
            remove_validated_storage_tree(&entry_path)?;
            std::fs::remove_dir(&entry_path)
                .map_err(|error| format!("Nie można usunąć katalogu magazynu danych: {error}"))?;
        } else {
            return Err("Odmowa usunięcia: magazyn zawiera nieobsługiwany typ pliku.".to_string());
        }
    }
    Ok(())
}

fn remove_storage_directory(path: &Path) -> Result<bool, String> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Nie można odczytać magazynu danych: {error}")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Odmowa usunięcia: magazyn danych nie jest zwykłym katalogiem.".to_string());
    }

    let mut remaining = DATA_INVENTORY_ENTRY_LIMIT;
    validate_removable_storage_tree(path, &mut remaining)?;
    remove_validated_storage_tree(path)?;
    std::fs::remove_dir(path)
        .map_err(|error| format!("Nie można usunąć katalogu magazynu danych: {error}"))?;
    Ok(true)
}

fn copy_validated_storage_tree(source: &Path, destination: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(source)
        .map_err(|error| format!("Nie można odczytać zawartości magazynu danych: {error}"))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Nie można odczytać wpisu magazynu danych: {error}"))?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let metadata = source_path
            .symlink_metadata()
            .map_err(|error| format!("Nie można odczytać wpisu magazynu danych: {error}"))?;
        if metadata.file_type().is_symlink() {
            return Err("Odmowa eksportu: magazyn zawiera link symboliczny.".to_string());
        }
        if metadata.is_file() {
            std::fs::copy(&source_path, &destination_path).map_err(|error| {
                format!("Nie można wyeksportować pliku magazynu danych: {error}")
            })?;
        } else if metadata.is_dir() {
            std::fs::create_dir(&destination_path)
                .map_err(|error| format!("Nie można utworzyć katalogu eksportu: {error}"))?;
            copy_validated_storage_tree(&source_path, &destination_path)?;
        } else {
            return Err("Odmowa eksportu: magazyn zawiera nieobsługiwany typ pliku.".to_string());
        }
    }
    Ok(())
}

fn copy_storage_directory(source: &Path, destination: &Path) -> Result<bool, String> {
    let metadata = match source.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Nie można odczytać magazynu danych: {error}")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Odmowa eksportu: magazyn danych nie jest zwykłym katalogiem.".to_string());
    }
    if destination.exists() {
        return Err("Odmowa eksportu: katalog docelowy już istnieje.".to_string());
    }

    let mut remaining = DATA_INVENTORY_ENTRY_LIMIT;
    validate_removable_storage_tree(source, &mut remaining)?;
    let parent = destination
        .parent()
        .ok_or_else(|| "Nie można ustalić katalogu eksportu.".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Nie można utworzyć katalogu eksportu: {error}"))?;
    std::fs::create_dir(destination)
        .map_err(|error| format!("Nie można utworzyć katalogu eksportu: {error}"))?;

    if let Err(error) = copy_validated_storage_tree(source, destination) {
        let _ = remove_storage_directory(destination);
        return Err(error);
    }
    Ok(true)
}

fn workspace_export_relative_path(category: &str) -> String {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format!("sparkle_exports/{category}-{timestamp}")
}

fn sanitized_vault_key(key: &str) -> Result<String, String> {
    if key.is_empty() {
        return Err("Klucz nie może być pusty.".to_string());
    }
    let sanitized_key = key
        .chars()
        .filter(|character| character.is_alphanumeric() || *character == '_' || *character == '-')
        .collect::<String>();
    if sanitized_key.is_empty() {
        return Err("Klucz po sanityzacji nie może być pusty.".to_string());
    }
    Ok(sanitized_key)
}

fn vault_secret_path(app: &AppHandle, key: &str) -> Result<(String, PathBuf), String> {
    let sanitized_key = sanitized_vault_key(key)?;
    let file_path = app_runtime_data_dir(app)
        .join("identity_vault")
        .join(format!("{sanitized_key}.enc"));
    Ok((sanitized_key, file_path))
}

/// Python sidecars are a development-only compatibility path.  The desktop
/// product must stay usable without a local HTTP server or Python runtime.
fn sidecar_is_explicitly_enabled(value: Option<&str>) -> bool {
    matches!(
        value
            .map(|setting| setting.trim().to_ascii_lowercase())
            .as_deref(),
        Some("1" | "true")
    )
}

#[cfg(target_os = "windows")]
fn show_confirm_dialog(message: &str, title: &str) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    let msg_wide: Vec<u16> = OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title_wide: Vec<u16> = OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(
                hWnd: *mut std::ffi::c_void,
                lpText: *const u16,
                lpCaption: *const u16,
                uType: u32,
            ) -> i32;
        }

        let result = MessageBoxW(
            std::ptr::null_mut(),
            msg_wide.as_ptr(),
            title_wide.as_ptr(),
            0x00000004 | 0x00000030,
        );
        result == 6
    }
}

#[cfg(target_os = "macos")]
fn show_confirm_dialog(message: &str, title: &str) -> bool {
    if (std::env::var_os("CI").is_some() || std::env::var_os("BLY_HEADLESS").is_some())
        && std::env::var_os("BLY_FORCE_INTERACTIVE_DIALOG").is_none()
    {
        return false;
    }
    let escaped_title = title.replace('\\', "\\\\").replace('"', "\\\"");
    let escaped_msg = message.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display alert \"{}\" message \"{}\" as critical buttons {{\"Anuluj\", \"Zezwól\"}} default button \"Zezwól\"",
        escaped_title, escaped_msg
    );
    match std::process::Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            output.status.success() && stdout.contains("button returned:Zezwól")
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "linux")]
fn show_confirm_dialog(message: &str, title: &str) -> bool {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    if (std::env::var_os("CI").is_some() || std::env::var_os("BLY_HEADLESS").is_some())
        && std::env::var_os("BLY_FORCE_INTERACTIVE_DIALOG").is_none()
    {
        return false;
    }
    if let Ok(status) = std::process::Command::new("zenity")
        .arg("--question")
        .arg(format!("--title={}", title))
        .arg(format!("--text={}", message))
        .arg("--ok-label=Zezwól")
        .arg("--cancel-label=Anuluj")
        .status()
    {
        return status.success();
    }
    if let Ok(status) = std::process::Command::new("kdialog")
        .arg("--title")
        .arg(title)
        .arg("--yesno")
        .arg(message)
        .status()
    {
        return status.success();
    }
    false
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn show_confirm_dialog(_message: &str, _title: &str) -> bool {
    false
}

fn open_or_initialize_vector_index(
    db_dir: &Path,
    basename: &str,
    dimension: usize,
    lease: Arc<IndexLease>,
) -> Result<SparkleVectorIndex, String> {
    let artifacts_exist = match std::fs::read_dir(db_dir) {
        Ok(entries) => {
            let mut found = false;
            for entry in entries {
                let entry = entry.map_err(|e| format!("Błąd odczytu katalogu indeksu: {e}"))?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with(&format!("{basename}."))
                    || name.starts_with(&format!("{basename}_tmp."))
                    || name.starts_with(&format!("{basename}_tmp_"))
                {
                    found = true;
                }
            }
            found
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(format!("Błąd otwierania katalogu indeksu: {e}")),
    };

    if artifacts_exist {
        return SparkleVectorIndex::load_hnsw(db_dir, basename, dimension, lease).map_err(|e| {
            format!("Nie można odczytać istniejącej pamięci; pliki pozostawiono bez zmian: {e}")
        });
    }

    let index = SparkleVectorIndex::new(dimension, 10_000).with_storage(db_dir, lease)?;
    let mut adversarial_vector = vec![0.0f32; dimension];
    if dimension <= 10 {
        return Err("Nieprawidłowy wymiar indeksu dla wektora ochronnego".to_string());
    }
    adversarial_vector[10] = 1.0;
    index.insert(666, &adversarial_vector)?;
    index
        .file_dump(db_dir, basename)
        .map_err(|e| format!("Nie udało się utworzyć indeksu pamięci: {e}"))?;
    Ok(index)
}

fn require_stopped_engine(inner: &AppStateInner) -> Result<(), String> {
    require_finished_handle(inner.engine_handle.as_ref())
}

fn require_finished_handle(handle: Option<&tokio::task::JoinHandle<()>>) -> Result<(), String> {
    if handle.is_some_and(|handle| !handle.is_finished()) {
        return Err(
            "Zatrzymaj silnik i poczekaj na jego zakończenie przed operacją na pamięci."
                .to_string(),
        );
    }
    Ok(())
}

fn ensure_index_lease(inner: &mut AppStateInner, app_data_dir: &Path) -> Result<(), String> {
    if inner.index_lease.is_none() {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("Nie można utworzyć katalogu danych: {e}"))?;
        inner.index_lease = Some(Arc::new(IndexLease::acquire(
            &app_data_dir.join("sparkle-index.lock"),
        )?));
    }
    Ok(())
}

#[tauri::command]
fn load_chat_autosave(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<chat_autosave::ChatRecord>, String> {
    let mut inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona")?;
    let root = app_runtime_data_dir(&app);
    ensure_index_lease(&mut inner, &root)?;
    let result = chat_autosave::load(&root.join("db"));
    if result.is_err() {
        inner.chat_save_failed = true;
    }
    result
}

#[tauri::command]
fn append_chat_autosave(
    app: AppHandle,
    state: State<'_, AppState>,
    record: chat_autosave::ChatRecord,
) -> Result<(), String> {
    let mut inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona")?;
    if inner.chat_save_failed {
        return Err(
            "Autozapis rozmowy wstrzymany po błędzie; zachowaj dane i sprawdź historię".into(),
        );
    }
    let root = app_runtime_data_dir(&app);
    ensure_index_lease(&mut inner, &root)?;
    let result = chat_autosave::append(&root.join("db"), &record);
    if result.is_err() {
        inner.chat_save_failed = true;
    }
    result
}

#[tauri::command]
async fn start_engine(app_handle: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let mut inner = state.0.lock().unwrap();
    if inner
        .engine_handle
        .as_ref()
        .is_some_and(|handle| handle.is_finished())
    {
        inner.tx = None;
        inner.generation_gate.active = None;
    }
    if inner.tx.is_some() {
        return Ok("Silnik jest już uruchomiony.".to_string());
    }
    require_stopped_engine(&inner)?;

    let app_data_dir = app_runtime_data_dir(&app_handle);
    std::fs::create_dir_all(&app_data_dir)
        .map_err(|error| format!("Błąd tworzenia katalogu danych aplikacji: {error}"))?;
    ensure_index_lease(&mut inner, &app_data_dir)?;
    let weights_path = app_data_dir.join("mock_weights.bin");

    // 1. Sprawdzenie zasobów instalatora lub generowanie mock_weights.bin jeśli nie istnieje
    if !weights_path.exists() {
        if let Ok(resource_dir) = app_handle.path().resource_dir() {
            let bundled_weights = resource_dir.join("mock_weights.bin");
            if bundled_weights.is_file() {
                let _ = std::fs::copy(&bundled_weights, &weights_path);
            }
        }
    }
    if !weights_path.exists() {
        use std::fs::File;
        use std::io::Write;
        let mut file = File::create(&weights_path)
            .map_err(|e| format!("Błąd tworzenia mock_weights.bin: {}", e))?;
        let mut weights = vec![0.0f32; 16576];
        for h in 0..64 {
            weights[h * 128 + h * 2] = 0.5f32;
        }
        for h in 0..64 {
            weights[128 * 64 + h] = 0.01f32;
        }
        let l2_offset = 128 * 64 + 64;
        for o in 0..128 {
            let h = (o / 2).min(63);
            weights[l2_offset + o * 64 + h] = 0.5f32;
        }
        let l2_bias_offset = l2_offset + 64 * 128;
        for o in 0..128 {
            weights[l2_bias_offset + o] = 0.005f32;
        }
        let mut byte_data = Vec::with_capacity(1_024_000);
        for &w in &weights {
            byte_data.extend_from_slice(&w.to_le_bytes());
        }
        byte_data.resize(1_024_000, 0u8);
        file.write_all(&byte_data)
            .map_err(|e| format!("Błąd zapisu mock_weights.bin: {}", e))?;
    }

    // 2. Inicjalizacja HNSW z wczytywaniem i zapisem na dysku
    let dimension = 128;
    let db_dir = app_data_dir.join("db");
    let file_basename = "sparkle_vectors";

    let index = Arc::new(open_or_initialize_vector_index(
        &db_dir,
        file_basename,
        dimension,
        inner
            .index_lease
            .as_ref()
            .expect("index lease acquired")
            .clone(),
    )?);

    // 3. Konfiguracja i uruchomienie BlyskawicaEngine
    let adv_id = 666;
    let cooldown = Duration::from_secs(10);
    let surprise_threshold = 0.75;
    let isolation_ratio = 0.05;
    let adversarial_ids = vec![adv_id];
    let semantic_threshold = 0.35;

    let mut engine = BlyskawicaEngine::new(
        weights_path,
        cooldown,
        index.clone(),
        surprise_threshold,
        isolation_ratio,
        adversarial_ids,
        semantic_threshold,
    )
    .with_db(db_dir, file_basename.to_string())?;

    let (event_tx, mut event_rx) = mpsc::channel(100);
    engine.alive_loop = inner.alive_loop.clone();
    engine.set_event_sender(event_tx);
    let tx = engine.get_sender();
    let engine_session = Arc::new(());
    inner.engine_session = Some(engine_session.clone());

    // Spawnowanie silnika
    let handle = tokio::task::spawn_blocking(move || {
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime.block_on(engine.run()),
            Err(error) => eprintln!("Nie można uruchomić pętli silnika: {error}"),
        }
    });

    // Spawnowanie forwardera zdarzeń z Core do Tauri frontend
    let app_handle_clone = app_handle.clone();
    tokio::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            let current = if let Ok(mut inner) = app_handle_clone.state::<AppState>().0.lock() {
                let current = inner
                    .engine_session
                    .as_ref()
                    .is_some_and(|session| Arc::ptr_eq(session, &engine_session));
                if current
                    && matches!(
                        event,
                        blyskawica_core::state_manager::EngineEvent::ResponseFinished(_)
                    )
                {
                    inner.generation_gate.active = None;
                }
                current
            } else {
                false
            };
            if !current {
                continue;
            }
            if let blyskawica_core::state_manager::EngineEvent::Neurochemistry(ref ns) = event {
                if let Ok(mut inner) = app_handle_clone.state::<AppState>().0.lock() {
                    inner.current_neurochemistry = ns.clone();
                };
            } else if let blyskawica_core::state_manager::EngineEvent::SleepConsolidated(
                ref report,
            ) = event
            {
                if let Ok(mut inner) = app_handle_clone.state::<AppState>().0.lock() {
                    inner.last_ewc_sleep_report = Some(report.clone());
                };
            }
            let _ = app_handle_clone.emit("engine-event", event);
        }
        let interrupted = if let Ok(mut inner) = app_handle_clone.state::<AppState>().0.lock() {
            if inner
                .engine_session
                .as_ref()
                .is_some_and(|session| Arc::ptr_eq(session, &engine_session))
            {
                inner.tx = None;
                inner.generation_gate.active.take().is_some()
            } else {
                false
            }
        } else {
            false
        };
        if interrupted {
            let _ = app_handle_clone.emit(
                "engine-event",
                blyskawica_core::state_manager::EngineEvent::ResponseFinished(
                    "Silnik zakończył pracę przed ukończeniem odpowiedzi.".into(),
                ),
            );
        }
    });

    inner.tx = Some(tx);
    inner.engine_handle = Some(handle);
    inner.generation_gate.active = None;
    Ok("Silnik Błyskawicy został pomyślnie uruchomiony.".to_string())
}

#[tauri::command]
async fn send_user_message(message: String, state: State<'_, AppState>) -> Result<String, String> {
    submit_prompt(&state.0, message)?;
    Ok("Wiadomość wysłana".to_string())
}

fn submit_prompt(state: &Mutex<AppStateInner>, message: String) -> Result<(), String> {
    let mut inner = state
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona")?;
    let tx = inner.tx.clone().ok_or("Silnik nie jest uruchomiony.")?;
    enqueue_prompt(&tx, &mut inner.generation_gate, message)
}

fn enqueue_prompt(
    tx: &mpsc::Sender<StateCommand>,
    gate: &mut GenerationGate,
    message: String,
) -> Result<(), String> {
    let cancellation = gate.reserve()?;
    if let Err(error) = tx.try_send(StateCommand::PromptWithCancellation {
        text: message,
        cancellation: cancellation.clone(),
    }) {
        gate.release_if(&cancellation);
        return Err(format!("Błąd wysyłania wiadomości do silnika: {error}"));
    }
    Ok(())
}

#[tauri::command]
async fn cancel_generation(state: State<'_, AppState>) -> Result<String, String> {
    let inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona")?;
    inner.generation_gate.cancel()?;
    Ok("Poproszono o przerwanie; oczekiwanie na zakończenie bieżącej operacji modelu.".to_string())
}

#[tauri::command]
async fn send_human_feedback(feedback: f32, state: State<'_, AppState>) -> Result<String, String> {
    if !feedback.is_finite() {
        return Err("Wartość feedbacku musi być skończoną liczbą rzeczywistą.".to_string());
    }
    submit_prompt(&state.0, format!("[R_HUMAN_FEEDBACK]: {}", feedback))?;

    Ok("Feedback wysłany".to_string())
}

#[tauri::command]
async fn trigger_neurogenesis(state: State<'_, AppState>) -> Result<String, String> {
    let tx = {
        let inner = state.0.lock().unwrap();
        inner
            .tx
            .clone()
            .ok_or_else(|| "Silnik nie jest uruchomiony.".to_string())?
    };

    tx.send(StateCommand::Neurogenesis)
        .await
        .map_err(|e| format!("Błąd wysyłania komendy neurogenezy: {}", e))?;

    Ok("Neurogeneza zainicjowana".to_string())
}

#[tauri::command]
fn set_permission_level(level: u8, state: State<'_, AppState>) -> Result<String, String> {
    if !(1..=3).contains(&level) {
        return Err("Nieprawidłowy poziom uprawnień (dozwolone 1, 2, 3)".to_string());
    }

    let current_level = state.0.lock().unwrap().permission_level;
    if permission_change_requires_confirmation(current_level, level) {
        let msg = if level == 2 {
            "Błyskawica prosi o dostęp do katalogu roboczego (Poziom 2). Czy chcesz zezwolić na odczyt i zapis plików workspace?"
        } else {
            "Błyskawica wymaga pełnego dostępu do systemu operacyjnego (Poziom 3). Czy chcesz zezwolić na tę operację?"
        };
        let title = "Ostrzeżenie bezpieczeństwa Błyskawica";
        if !show_confirm_dialog(msg, title) {
            return Err("Operacja anulowana przez użytkownika.".to_string());
        }
    }
    let mut inner = state.0.lock().unwrap();
    inner.permission_level = level;
    Ok(format!("Poziom uprawnień ustawiony na: Poziom {}", level))
}

#[tauri::command]
fn get_permission_report(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let current_level = state.0.lock().unwrap().permission_level;
    Ok(serde_json::json!({
        "current_level": current_level,
        "levels": [
            {
                "level": 1,
                "label": "L1 — Sandbox",
                "scope": "Silnik w pamięci, czat lokalny i podgląd statusu bez dostępu do workspace, katalogu profilu lub systemu.",
            },
            {
                "level": 2,
                "label": "L2 — Workspace",
                "scope": "Pliki workspace, inwentaryzacja metadanych, narzędzia MCP i zgody na łączniki w bieżącej sesji.",
            },
            {
                "level": 3,
                "label": "L3 — System",
                "scope": "Sejf sekretów, telemetryka sprzętowa, katalogi modeli i jawnie potwierdzane akcje systemowe.",
            },
        ],
        "confirmation": "Awans do wyższego poziomu wymaga natywnego potwierdzenia. Na platformach bez takiego potwierdzenia operacja jest odmawiana.",
    }))
}

#[tauri::command]
fn get_connector_registry(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let inner = state.0.lock().unwrap();
    Ok(connector_registry_json(
        inner.online_mode,
        &inner.connector_consents,
    ))
}

#[tauri::command]
fn set_online_mode(enabled: bool, state: State<'_, AppState>) -> Result<String, String> {
    if enabled {
        let permission_level = state.0.lock().unwrap().permission_level;
        require_permission_level(permission_level, 2, "włączenie trybu online")?;
        if !show_confirm_dialog(
            "Tryb online nie wysyła danych samodzielnie. Każdy łącznik wymaga jeszcze osobnej zgody w tej sesji. Czy chcesz go włączyć?",
            "Tryb online Błyskawica",
        ) {
            return Err("Operacja anulowana przez użytkownika.".to_string());
        }
    }

    let mut inner = state.0.lock().unwrap();
    inner.online_mode = enabled;
    if !enabled {
        inner.connector_consents.clear();
    }

    Ok(if enabled {
        "Tryb online włączony. Żaden łącznik nie ma jeszcze zgody.".to_string()
    } else {
        "Tryb offline włączony. Zgody łączników zostały wycofane.".to_string()
    })
}

#[tauri::command]
fn set_connector_consent(
    connector_id: String,
    consent: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let definition =
        connector_definition(&connector_id).ok_or_else(|| "Nieznany łącznik.".to_string())?;

    if !definition.can_be_enabled {
        return Err("Ten łącznik nie ma jeszcze zaimplementowanego transportu.".to_string());
    }

    if !consent {
        state
            .0
            .lock()
            .unwrap()
            .connector_consents
            .remove(&connector_id);
        return Ok(format!(
            "Zgoda dla łącznika '{}' została wycofana.",
            definition.label
        ));
    }

    let (permission_level, online_mode) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.online_mode)
    };
    require_permission_level(permission_level, 2, "udzielenie zgody łącznikowi")?;
    if !online_mode {
        return Err("Najpierw włącz tryb online.".to_string());
    }

    let confirmation = format!(
        "Łącznik: {}\nCel: {}\nZakres danych: {}\n\nCzy chcesz udzielić zgody wyłącznie na bieżącą sesję?",
        definition.label, definition.destination, definition.data_disclosure
    );
    if !show_confirm_dialog(&confirmation, "Zgoda na łącznik Błyskawica") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    state
        .0
        .lock()
        .unwrap()
        .connector_consents
        .insert(connector_id);
    Ok(format!(
        "Udzielono zgody dla łącznika '{}'.",
        definition.label
    ))
}

fn fetch_fastapi_status() -> Option<serde_json::Value> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let ip_addr = "127.0.0.1:8000".parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&ip_addr, Duration::from_millis(500)).ok()?;

    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .ok()?;

    let request =
        "GET /api/system_status HTTP/1.1\r\nHost: 127.0.0.1:8000\r\nConnection: close\r\n\r\n";
    if stream.write_all(request.as_bytes()).is_err() {
        return None;
    }

    let mut response = Vec::new();
    if stream.read_to_end(&mut response).is_err() {
        return None;
    }

    let response_str = String::from_utf8_lossy(&response);
    let json_start = response_str.find("\r\n\r\n")?;
    let json_part = &response_str[json_start + 4..];

    serde_json::from_str(json_part).ok()
}

#[tauri::command]
async fn get_engine_status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (
        is_running,
        permission_level,
        workspace_path_str,
        backend_alive,
        neuro,
        online_mode,
        sidecar_status_allowed,
    ) = {
        let mut inner = state.0.lock().unwrap();
        let is_running = inner
            .engine_handle
            .as_ref()
            .is_some_and(|handle| !handle.is_finished());
        let backend_alive = inner
            .backend_child
            .as_mut()
            .map(|c| c.try_wait().ok().flatten().is_none())
            .unwrap_or(false);
        (
            is_running,
            inner.permission_level,
            workspace_path_for_permission(inner.permission_level, &inner.workspace_path),
            backend_alive,
            inner.current_neurochemistry.clone(),
            inner.online_mode,
            connector_access_granted(
                inner.online_mode,
                &inner.connector_consents,
                LEGACY_SIDECAR_STATUS_CONNECTOR_ID,
            ),
        )
    };

    let mut response = serde_json::json!({
        "running": is_running,
        "permission_level": permission_level,
        "workspace_path": workspace_path_str,
        "neurochemistry": {
            "dopamine": neuro.dopamine,
            "serotonin": neuro.serotonin,
            "oxytocin": neuro.oxytocin,
            "gaba": neuro.gaba,
            "melatonin": neuro.melatonin,
            "cortisol": neuro.cortisol,
            "temperature": neuro.temperature
        },
        "backend_connected": backend_alive,
        "online_mode": online_mode,
        "sidecar_status_authorized": sidecar_status_allowed,
    });

    // Non-blocking fetch of sidecar status via spawn_blocking if backend is active
    if backend_alive && sidecar_status_allowed {
        if let Ok(Some(fastapi_status)) = tokio::task::spawn_blocking(fetch_fastapi_status).await {
            if let Some(metrics) = fastapi_status.get("cra_metrics") {
                response["neurochemistry"] = metrics.clone();
            }
        }
    }

    Ok(response)
}

#[tauri::command]
fn get_data_inventory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };
    require_permission_level(permission_level, 2, "inwentaryzacja lokalnych danych")?;

    let app_data_dir = app_runtime_data_dir(&app);
    let mock_weights_path = app_data_dir.join("mock_weights.bin");
    let vector_index_dir = app_data_dir.join("db");
    let vault_dir = app_data_dir.join("identity_vault");
    let (workspace_size_bytes, workspace_size_is_complete) =
        storage_inventory_stats(&workspace_path);
    let (weights_size_bytes, weights_size_is_complete) =
        storage_inventory_stats(&mock_weights_path);
    let (index_size_bytes, index_size_is_complete) = storage_inventory_stats(&vector_index_dir);

    let app_storage_location = |path: &Path| {
        if permission_level >= 3 {
            path.to_string_lossy().to_string()
        } else {
            "Katalog danych aplikacji (pełna ścieżka wymaga poziomu 3)".to_string()
        }
    };

    let mut inventory = vec![
        serde_json::json!({
            "class": "R0",
            "label": "Odtwarzalne artefakty aplikacji",
            "location": app_storage_location(&mock_weights_path),
            "protection": "Czyszczenie dopuszcza tylko standardowe wagi początkowe bez manifestu EWC.",
            "retention": "Ręczne czyszczenie po L2 i natywnym potwierdzeniu; bez polityki czasowej.",
            "size_bytes": weights_size_bytes,
            "size_is_complete": weights_size_is_complete,
        }),
        serde_json::json!({
            "class": "R1",
            "label": "Workspace i eksporty użytkownika",
            "location": workspace_path.to_string_lossy().to_string(),
            "protection": "Odczyt, zapis i eksport wymagają poziomu 2.",
            "retention": "Zarządzane przez użytkownika w workspace; brak polityki czasowej.",
            "size_bytes": workspace_size_bytes,
            "size_is_complete": workspace_size_is_complete,
        }),
        serde_json::json!({
            "class": "R2",
            "label": "Pamięć runtime, kolejka i historia rozmów",
            "location": app_storage_location(&vector_index_dir),
            "protection": "Historia rozmów i kolejka zawierają jawny tekst; brak potwierdzonego szyfrowania w spoczynku.",
            "retention": "Brak automatycznego usuwania. Historia ma limit 16 MiB lub 10000 wiadomości; WAL ma limit 64 MiB, a checkpoint próg 4 GiB lub 10000 wpisów.",
            "size_bytes": index_size_bytes,
            "size_is_complete": index_size_is_complete,
        }),
        serde_json::json!({
            "class": "R3",
            "label": "Dane zgodności sidecara Python",
            "location": "Tylko opcjonalny sidecar deweloperski; runtime nie odczytuje jego zawartości.",
            "protection": "SQLite WAL zapewnia trwałość, nie pełne szyfrowanie.",
            "retention": "Brak potwierdzonego limitu retencji lub interfejsu usunięcia.",
            "size_bytes": serde_json::Value::Null,
            "size_is_complete": false,
        }),
    ];

    if permission_level >= 3 {
        let (vault_size_bytes, vault_size_is_complete) = storage_inventory_stats(&vault_dir);
        inventory.push(serde_json::json!({
            "class": "R4",
            "label": "Sejf sekretów",
            "location": vault_dir.to_string_lossy().to_string(),
            "protection": "Odczyt i zapis wymagają poziomu 3 oraz używają natywnej ochrony sekretu.",
            "retention": "Ręczne usunięcie pojedynczego sekretu po L3 i natywnym potwierdzeniu; bez polityki czasowej.",
            "size_bytes": vault_size_bytes,
            "size_is_complete": vault_size_is_complete,
        }));
    } else {
        inventory.push(serde_json::json!({
            "class": "R4",
            "label": "Sejf sekretów",
            "location": "Ukryte; szczegóły wymagają poziomu 3.",
            "protection": "Odczyt i zapis wymagają poziomu 3.",
            "retention": "Usunięcie sekretu wymaga poziomu 3 i natywnego potwierdzenia.",
            "size_bytes": serde_json::Value::Null,
            "size_is_complete": false,
        }));
    }

    Ok(inventory)
}

#[tauri::command]
fn clear_recreatable_runtime_artifacts(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(
        permission_level,
        2,
        "usunięcie odtwarzalnych artefaktów runtime",
    )?;

    let message = "Usunąć odtwarzalny plik mock_weights.bin z katalogu danych aplikacji? Nie zostaną usunięte dane workspace, pamięć, eksporty ani sekrety.";
    if !show_confirm_dialog(message, "Czyszczenie artefaktów SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    let mock_weights_path = app_runtime_data_dir(&app).join("mock_weights.bin");
    if remove_recreatable_weights(&mock_weights_path)? {
        Ok("Usunięto odtwarzalny artefakt runtime.".to_string())
    } else {
        Ok("Brak odtwarzalnego artefaktu do usunięcia.".to_string())
    }
}

fn remove_recreatable_weights(path: &Path) -> Result<bool, String> {
    if blyskawica_core::ewc_sleep::seal_manifest_path(path)
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        return Err("Plik zawiera historyczne wagi EWC i podlega ochronie.".into());
    }
    if path.try_exists().map_err(|e| e.to_string())? {
        let baseline =
            blyskawica_core::ewc_sleep::MlpWeights::deterministic_baseline().to_bytes(1_024_000);
        if std::fs::symlink_metadata(path)
            .map_err(|e| e.to_string())?
            .len()
            != baseline.len() as u64
            || std::fs::read(path).map_err(|e| e.to_string())? != baseline
        {
            return Err("Tylko standardowe wagi początkowe można usunąć jako odtwarzalne.".into());
        }
    }
    remove_regular_file(path)
}

#[tauri::command]
fn clear_derived_runtime_memory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(permission_level, 2, "usunięcie pamięci pochodnej runtime")?;

    let message = "Usunąć lokalny indeks, kolejkę, automatycznie zapisaną historię rozmów i ich kopie? Operacja jest nieodwracalna. Obecnie wyświetlane wiadomości pozostaną na ekranie do zamknięcia aplikacji. Workspace, eksporty i sekrety nie są usuwane.";
    if !show_confirm_dialog(message, "Czyszczenie pamięci SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    let mut inner = state.0.lock().unwrap();
    require_permission_level(
        inner.permission_level,
        2,
        "usunięcie pamięci pochodnej runtime",
    )?;
    require_stopped_engine(&inner)?;
    let app_data_dir = app_runtime_data_dir(&app);
    ensure_index_lease(&mut inner, &app_data_dir)?;
    let vector_index_dir = app_data_dir.join("db");
    let removed = remove_storage_directory(&vector_index_dir)?;
    inner.chat_save_failed = false;
    if removed {
        Ok("Usunięto lokalny indeks pamięci pochodnej.".to_string())
    } else {
        Ok("Brak lokalnego indeksu pamięci pochodnej do usunięcia.".to_string())
    }
}

#[tauri::command]
fn export_derived_runtime_memory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };
    require_permission_level(permission_level, 2, "eksport pamięci pochodnej runtime")?;

    let export_relative_path = workspace_export_relative_path("derived-memory");
    resolve_workspace_relative_path(&workspace_path, &export_relative_path)?;
    let message = "Wyeksportować indeks, kolejkę, automatycznie zapisaną historię rozmów i ich kopie do workspace? Eksport zawiera jawny tekst i nie jest dodatkowo szyfrowany.";
    if !show_confirm_dialog(message, "Eksport pamięci SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    let mut inner = state.0.lock().unwrap();
    require_permission_level(
        inner.permission_level,
        2,
        "eksport pamięci pochodnej runtime",
    )?;
    require_stopped_engine(&inner)?;
    let app_data_dir = app_runtime_data_dir(&app);
    ensure_index_lease(&mut inner, &app_data_dir)?;
    let source = app_data_dir.join("db");
    let destination = resolve_workspace_relative_path(&workspace_path, &export_relative_path)?;
    if copy_storage_directory(&source, &destination)? {
        Ok(format!(
            "Wyeksportowano pamięć pochodną do '{}'.",
            export_relative_path
        ))
    } else {
        Ok("Brak lokalnego indeksu pamięci pochodnej do wyeksportowania.".to_string())
    }
}

#[cfg(target_os = "linux")]
fn path_to_file_uri(path: &Path) -> Result<String, String> {
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Błąd kanonikalizacji ścieżki tapety: {}", e))?;
    let path_str = canonical
        .to_str()
        .ok_or_else(|| "Ścieżka zawiera nieprawidłowe znaki UTF-8.".to_string())?;
    let mut encoded = String::from("file://");
    for byte in path_str.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(byte as char);
            }
            _ => {
                encoded.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    Ok(encoded)
}

#[tauri::command]
fn execute_system_action(
    action: String,
    args: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<String, String> {
    require_permission_level(
        state.0.lock().unwrap().permission_level,
        3,
        "akcja systemowa",
    )?;
    if !matches!(action.as_str(), "set_wallpaper" | "create_folder") {
        return Err(format!("Nieznana akcja systemowa: {}", action));
    }
    let path_arg = args
        .get("path")
        .and_then(|value| value.as_str())
        .filter(|path| !path.trim().is_empty())
        .ok_or("Brak ścieżki akcji systemowej.")?;
    if Path::new(path_arg)
        .components()
        .any(|part| part == std::path::Component::ParentDir)
    {
        return Err("Ścieżka akcji systemowej zawiera odwołanie do katalogu nadrzędnego.".into());
    }
    let target = std::path::absolute(path_arg)
        .map_err(|error| format!("Nie można ustalić ścieżki akcji: {error}"))?;
    let path = resolve_existing_ancestor(&target)?;

    let msg = format!(
        "Błyskawica żąda wykonania akcji systemowej '{}' na ścieżce '{}'.\nCzy wyrażasz zgodę?",
        action,
        path.display()
    );
    let title = "Potwierdzenie Akcji Systemowej - Błyskawica";
    if !show_confirm_dialog(&msg, title) {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }
    if resolve_existing_ancestor(&target)? != path {
        return Err("Cel akcji systemowej zmienił się podczas potwierdzania.".into());
    }
    let mut inner = state.0.lock().unwrap();
    authorize_nethical(&mut inner, ActionCategory::SystemAction, &path, true, true)?;

    match action.as_str() {
        "set_wallpaper" => {
            if !path.exists() {
                return Err(format!("Plik obrazu nie istnieje: {:?}", path));
            }

            #[cfg(target_os = "windows")]
            {
                use std::os::windows::ffi::OsStrExt;

                let path_wide: Vec<u16> = path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();

                unsafe {
                    #[link(name = "user32")]
                    extern "system" {
                        fn SystemParametersInfoW(
                            uiAction: u32,
                            uiParam: u32,
                            pvParam: *mut std::ffi::c_void,
                            fWinIni: u32,
                        ) -> i32;
                    }

                    let success = SystemParametersInfoW(
                        20, // SPI_SETDESKWALLPAPER
                        0,
                        path_wide.as_ptr() as *mut std::ffi::c_void,
                        3, // SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
                    );
                    if success != 0 {
                        Ok("Tapeta systemowa została pomyślnie zmieniona.".to_string())
                    } else {
                        Err("SystemParametersInfoW zwrócił status błędu.".to_string())
                    }
                }
            }
            #[cfg(target_os = "macos")]
            {
                let escaped_path = path
                    .to_string_lossy()
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"");
                let script = format!(
                    "tell application \"Finder\" to set desktop picture to POSIX file \"{}\"",
                    escaped_path
                );
                match std::process::Command::new("osascript")
                    .arg("-e")
                    .arg(&script)
                    .status()
                {
                    Ok(status) if status.success() => {
                        Ok("Tapeta systemowa została pomyślnie zmieniona.".to_string())
                    }
                    Ok(_) => {
                        Err("Polecenie osascript zwróciło błąd przy zmianie tapety.".to_string())
                    }
                    Err(e) => Err(format!("Nie udało się uruchomić osascript: {}", e)),
                }
            }
            #[cfg(target_os = "linux")]
            {
                let uri = path_to_file_uri(&path)?;
                let desktop = std::env::var("XDG_CURRENT_DESKTOP")
                    .unwrap_or_default()
                    .to_uppercase();

                if desktop.contains("KDE") {
                    if let Ok(status) = std::process::Command::new("plasma-apply-wallpaperimage")
                        .arg(&path)
                        .status()
                    {
                        if status.success() {
                            return Ok(
                                "Tapeta systemowa została pomyślnie zmieniona (KDE Plasma)."
                                    .to_string(),
                            );
                        }
                    }
                }

                if let Ok(status) = std::process::Command::new("gsettings")
                    .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
                    .status()
                {
                    if status.success() {
                        let _ = std::process::Command::new("gsettings")
                            .args([
                                "set",
                                "org.gnome.desktop.background",
                                "picture-uri-dark",
                                &uri,
                            ])
                            .status();
                        return Ok(
                            "Tapeta systemowa została pomyślnie zmieniona (GNOME).".to_string()
                        );
                    }
                }
                if let Ok(status) = std::process::Command::new("feh")
                    .args(["--bg-scale", path.to_str().unwrap_or_default()])
                    .status()
                {
                    if status.success() {
                        return Ok(
                            "Tapeta systemowa została pomyślnie zmieniona (feh).".to_string()
                        );
                    }
                }
                Err("Nie znaleziono obsługiwanego menedżera pulpitu do zmiany tapety (sprawdź gsettings, plasma-apply-wallpaperimage lub feh).".to_string())
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
            {
                Err(
                    "Ta operacja jest obsługiwana wyłącznie na systemach Windows, macOS i Linux."
                        .to_string(),
                )
            }
        }
        "create_folder" => {
            std::fs::create_dir_all(&path).map_err(|e| format!("Błąd tworzenia folderu: {}", e))?;
            Ok(format!("Folder {:?} został pomyślnie utworzony.", path))
        }
        _ => Err(format!("Nieznana akcja systemowa: {}", action)),
    }
}

#[tauri::command]
async fn read_workspace_file(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };

    if permission_level < 2 {
        return Err(
            "Zablokowano. Odczyt plików wyłączony w trybie Sandbox (Poziom 1).".to_string(),
        );
    }

    let absolute_path = resolve_workspace_relative_path(&workspace_path, &path)?;

    let meta = tokio::fs::metadata(&absolute_path)
        .await
        .map_err(|e| format!("Błąd odczytu metadanych pliku: {}", e))?;

    // Bezpieczny limit rozmiaru pliku (max 10 MB) chroniący przed wyczerpaniem pamięci (OOM)
    if meta.len() > 10 * 1024 * 1024 {
        return Err(format!("Zablokowano: Plik przekracza bezpieczny limit rozmiaru edytora (10 MB). Rozmiar: {:.2} MB", meta.len() as f64 / (1024.0 * 1024.0)));
    }

    match tokio::fs::read(&absolute_path).await {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(text),
            Err(_) => Ok(format!(
                "// [PLIK BINARNY: {}]\n// Rozmiar: {} B\n// Podgląd tekstowy niedostępny (dane binarne).\n// Plik można bezpiecznie usunąć przyciskiem 'USUŃ PLIK' w pasku narzędzi.",
                path, meta.len()
            )),
        },
        Err(e) => Err(format!("Błąd odczytu pliku: {}", e)),
    }
}

#[tauri::command]
async fn write_workspace_file(
    path: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    write_workspace_document(&state.0, &path, &content).await
}

async fn write_workspace_document(
    state: &Mutex<AppStateInner>,
    path: &str,
    content: &str,
) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };

    if permission_level < 2 {
        return Err("Zablokowano. Zapis plików wyłączony w trybie Sandbox (Poziom 1).".to_string());
    }

    if content.len() > 10 * 1024 * 1024 {
        return Err("Zablokowano: Plik przekracza bezpieczny limit zapisu (10 MB).".to_string());
    }

    let (_, absolute_path) = resolve_workspace_paths(&workspace_path, path)?;
    authorize_nethical(
        &mut state.lock().unwrap(),
        ActionCategory::WriteWorkspace,
        &absolute_path,
        false,
        true,
    )?;

    if let Some(parent) = absolute_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Błąd tworzenia katalogu pliku: {}", e))?;
    }

    let (_, resolved_after_creation) = resolve_workspace_paths(&workspace_path, path)?;
    if resolved_after_creation != absolute_path {
        return Err("Cel zapisu zmienił się podczas tworzenia katalogu.".into());
    }

    tokio::fs::write(&absolute_path, content)
        .await
        .map_err(|e| format!("Błąd zapisu pliku: {}", e))?;
    Ok("Plik zapisany pomyślnie.".to_string())
}

#[tauri::command]
async fn delete_workspace_file(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };
    require_permission_level(permission_level, 2, "usunięcie pliku workspace")?;

    let (absolute_path, confirmed_target) = resolve_workspace_paths(&workspace_path, &path)?;
    let metadata = tokio::fs::symlink_metadata(&absolute_path)
        .await
        .map_err(|error| format!("Nie można odczytać metadanych pliku: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(
            "Odmowa usunięcia: wskazany element nie jest zwykłym plikiem workspace.".to_string(),
        );
    }

    let message = format!(
        "Usunąć nieodwracalnie plik '{}' z workspace? Nie zostaną usunięte inne pliki ani katalogi.",
        path
    );
    if !show_confirm_dialog(&message, "Usuwanie pliku SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    let (_, resolved_target) = resolve_workspace_paths(&workspace_path, &path)?;
    if resolved_target != confirmed_target {
        return Err("Cel usunięcia zmienił się podczas potwierdzania.".into());
    }
    authorize_nethical(
        &mut *state.0.lock().unwrap(),
        ActionCategory::DeleteWorkspace,
        &resolved_target,
        true,
        false,
    )?;
    tokio::fs::remove_file(&resolved_target)
        .await
        .map_err(|error| format!("Nie można usunąć pliku workspace: {error}"))?;
    Ok(format!("Usunięto plik '{}' z workspace.", path))
}

#[tauri::command]
async fn list_workspace_files(
    subpath: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };

    if permission_level < 2 {
        return Err(
            "Zablokowano. Przeglądanie katalogów wyłączone w trybie Sandbox (Poziom 1)."
                .to_string(),
        );
    }

    let requested_subpath = subpath
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .unwrap_or(".");
    let target_dir = resolve_workspace_relative_path(&workspace_path, requested_subpath)?;

    let mut files = Vec::new();
    if let Ok(mut entries) = tokio::fs::read_dir(&target_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let is_dir = path.is_dir();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let rel_path = path
                .strip_prefix(&workspace_path)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace("\\", "/");

            files.push(serde_json::json!({
                "name": name,
                "path": rel_path,
                "is_dir": is_dir,
            }));
        }
    }

    Ok(files)
}

#[tauri::command]
async fn export_logs(logs: String, state: State<'_, AppState>) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };

    if permission_level < 2 {
        return Err(
            "Zablokowano. Eksport logów wyłączony w trybie Sandbox (Poziom 1).".to_string(),
        );
    }

    if logs.len() > 5 * 1024 * 1024 {
        return Err("Zablokowano: Rozmiar logów przekracza bezpieczny limit (5 MB).".to_string());
    }

    let (_, log_path) = resolve_workspace_paths(&workspace_path, "sparkle_app_activity.log")?;
    authorize_nethical(
        &mut *state.0.lock().unwrap(),
        ActionCategory::WriteWorkspace,
        &log_path,
        false,
        true,
    )?;

    let time_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let formatted_logs = format!(
        "=== SPARKLE APP ACTIVITY LOGS ===\nExport Epoch: {}\n=================================\n{}\n",
        time_secs,
        logs
    );

    tokio::fs::write(&log_path, formatted_logs)
        .await
        .map_err(|e| format!("Błąd zapisu pliku logu: {}", e))?;

    Ok(format!(
        "Logi zostały pomyślnie wyeksportowane do: {:?}",
        log_path
    ))
}

#[tauri::command]
async fn vault_store_secret(
    app: tauri::AppHandle,
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(permission_level, 3, "zapis do sejfu sekretów")?;

    let (sanitized_key, file_path) = vault_secret_path(&app, &key)?;
    let vault_dir = file_path
        .parent()
        .ok_or_else(|| "Nie można ustalić katalogu sejfu.".to_string())?;
    tokio::fs::create_dir_all(&vault_dir)
        .await
        .map_err(|e| format!("Błąd tworzenia katalogu vault: {}", e))?;

    let encrypted = blyskawica_core::native_security::protect_secret(value.as_bytes())
        .map_err(|e| format!("Błąd szyfrowania DPAPI: {}", e))?;

    tokio::fs::write(&file_path, encrypted)
        .await
        .map_err(|e| format!("Błąd zapisu zaszyfrowanego klucza: {}", e))?;

    Ok(format!(
        "Sekret '{}' został bezpiecznie zaszyfrowany i zapisany w DPAPI Vault.",
        sanitized_key
    ))
}

#[tauri::command]
async fn vault_retrieve_secret(
    app: tauri::AppHandle,
    key: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(permission_level, 3, "odczyt z sejfu sekretów")?;

    let (sanitized_key, file_path) = vault_secret_path(&app, &key)?;

    if !file_path.exists() {
        return Err(format!(
            "Sekret '{}' nie istnieje w DPAPI Vault",
            sanitized_key
        ));
    }

    let encrypted = tokio::fs::read(&file_path)
        .await
        .map_err(|e| format!("Błąd odczytu pliku vault: {}", e))?;
    let decrypted_bytes = blyskawica_core::native_security::unprotect_secret(&encrypted)
        .map_err(|e| format!("Błąd deszyfrowania DPAPI: {}", e))?;

    let secret_str =
        String::from_utf8(decrypted_bytes).map_err(|e| format!("Błąd dekodowania UTF-8: {}", e))?;
    Ok(secret_str)
}

#[tauri::command]
fn vault_delete_secret(
    app: AppHandle,
    key: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(permission_level, 3, "usunięcie sekretu z sejfu")?;

    let (sanitized_key, file_path) = vault_secret_path(&app, &key)?;
    let message = format!(
        "Usunąć nieodwracalnie sekret '{}' z lokalnego sejfu?",
        sanitized_key
    );
    if !show_confirm_dialog(&message, "Usuwanie sekretu SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    if remove_regular_file(&file_path)? {
        Ok(format!(
            "Usunięto sekret '{}' z lokalnego sejfu.",
            sanitized_key
        ))
    } else {
        Ok(format!(
            "Sekret '{}' nie istnieje w lokalnym sejfie.",
            sanitized_key
        ))
    }
}

#[tauri::command]
fn export_vault_secret(
    app: AppHandle,
    key: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let (permission_level, workspace_path) = {
        let inner = state.0.lock().unwrap();
        (inner.permission_level, inner.workspace_path.clone())
    };
    require_permission_level(permission_level, 3, "eksport sekretu z sejfu")?;

    let (sanitized_key, source) = vault_secret_path(&app, &key)?;
    let metadata = source
        .symlink_metadata()
        .map_err(|error| format!("Nie można odczytać sekretu z sejfu: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Odmowa eksportu: sekret nie jest zwykłym plikiem sejfu.".to_string());
    }

    let export_relative_path = format!("sparkle_exports/vault/{sanitized_key}.enc");
    let destination = resolve_workspace_relative_path(&workspace_path, &export_relative_path)?;
    if destination.exists() {
        return Err("Odmowa eksportu: zaszyfrowana kopia sekretu już istnieje.".to_string());
    }
    let message = format!(
        "Wyeksportować zaszyfrowaną kopię sekretu '{}' do workspace? Kopia nie zawiera jawnej wartości, ale należy ją chronić jak sekret.",
        sanitized_key
    );
    if !show_confirm_dialog(&message, "Eksport sekretu SPARKLE") {
        return Err("Operacja anulowana przez użytkownika.".to_string());
    }

    let destination = resolve_workspace_relative_path(&workspace_path, &export_relative_path)?;
    let parent = destination
        .parent()
        .ok_or_else(|| "Nie można ustalić katalogu eksportu.".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Nie można utworzyć katalogu eksportu: {error}"))?;
    std::fs::copy(&source, &destination)
        .map_err(|error| format!("Nie można wyeksportować sekretu z sejfu: {error}"))?;
    Ok(format!(
        "Wyeksportowano zaszyfrowaną kopię sekretu '{}' do '{}'.",
        sanitized_key, export_relative_path
    ))
}

#[tauri::command]
async fn get_hardware_telemetry(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    require_permission_level(permission_level, 3, "odczyt telemetryki sprzętowej")?;

    use sysinfo::System;
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_count = sys.cpus().len();
    let global_cpu_usage = sys.global_cpu_info().cpu_usage();
    let total_memory_mb = sys.total_memory() / (1024 * 1024);
    let used_memory_mb = sys.used_memory() / (1024 * 1024);
    let free_memory_mb = sys.free_memory() / (1024 * 1024);

    let thermal_alert =
        global_cpu_usage > 90.0 || (used_memory_mb as f32 / total_memory_mb.max(1) as f32) > 0.92;

    Ok(serde_json::json!({
        "cpu_usage_percent": global_cpu_usage,
        "cpu_cores": cpu_count,
        "total_memory_mb": total_memory_mb,
        "used_memory_mb": used_memory_mb,
        "free_memory_mb": free_memory_mb,
        "memory_usage_percent": (used_memory_mb as f64 / total_memory_mb.max(1) as f64) * 100.0,
        "thermal_alert": thermal_alert,
        "platform": std::env::consts::OS,
    }))
}

#[tauri::command]
async fn scan_local_models(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let permission_level = state.0.lock().unwrap().permission_level;
    // The scan includes model caches in the user's profile and returns paths,
    // therefore it is an explicit Full OS operation rather than a workspace read.
    require_permission_level(permission_level, 3, "skanowanie lokalnych katalogów modeli")?;

    let mut found_models = Vec::new();
    let mut scan_dirs = Vec::new();

    // 1. App local models dir
    let app_data_dir = app_runtime_data_dir(&app);
    scan_dirs.push(app_data_dir.join("models"));

    // 2. Current workspace and executable model dir
    scan_dirs.push(PathBuf::from("model"));
    scan_dirs.push(PathBuf::from("models"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            scan_dirs.push(exe_dir.join("model"));
            scan_dirs.push(exe_dir.join("models"));
        }
    }

    // 3. User profile caches (Ollama, LM Studio, HuggingFace)
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let home_path = PathBuf::from(home);
        scan_dirs.push(home_path.join(".ollama").join("models").join("blobs"));
        scan_dirs.push(home_path.join(".cache").join("lm-studio").join("models"));
        scan_dirs.push(home_path.join(".cache").join("huggingface").join("hub"));
    }

    for dir in scan_dirs {
        if !dir.exists() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    if ext.eq_ignore_ascii_case("gguf") || ext.eq_ignore_ascii_case("bin") {
                        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        let size_mb = size_bytes / (1024 * 1024);
                        let filename = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("unknown")
                            .to_string();

                        found_models.push(serde_json::json!({
                            "name": filename,
                            "path": path.to_string_lossy().to_string(),
                            "size_mb": size_mb,
                            "is_gguf": ext.eq_ignore_ascii_case("gguf"),
                        }));
                    }
                }
            }
        }
    }

    Ok(serde_json::json!({
        "models": found_models,
        "count": found_models.len()
    }))
}

#[tauri::command]
async fn execute_sandboxed_mcp_tool(
    tool_name: String,
    params: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let (permission_level, workspace_path, current_neuro) = {
        let inner = state.0.lock().unwrap();
        (
            inner.permission_level,
            inner.workspace_path.clone(),
            inner.current_neurochemistry.clone(),
        )
    };

    // Zero-Trust Sandbox Audit
    let sandbox = blyskawica_core::zero_trust_mcp_sandbox::ZeroTrustMcpSandbox::new();
    let reality_anchor = if permission_level == 1 {
        0.5
    } else if permission_level == 2 {
        0.8
    } else {
        1.0
    };

    require_permission_level(permission_level, 2, "uruchomienie narzędzia MCP")?;

    if !sandbox.audit_tool_execution(&tool_name, reality_anchor, &current_neuro) {
        return Err(format!("Zero-Trust VETO: Narzędzie '{}' zablokowane z powodu niewystarczających uprawnień lub wysokiego poziomu zagrożenia.", tool_name));
    }

    match tool_name.as_str() {
        "file_stats" => {
            let rel_path = params.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            let target = resolve_workspace_relative_path(&workspace_path, rel_path)?;
            if !target.exists() {
                return Err(format!("Ścieżka nie istnieje: {:?}", target));
            }
            let meta = tokio::fs::metadata(&target)
                .await
                .map_err(|e| e.to_string())?;
            Ok(serde_json::json!({
                "is_dir": meta.is_dir(),
                "is_file": meta.is_file(),
                "size_bytes": meta.len(),
                "readonly": meta.permissions().readonly(),
            }))
        }
        "search_text" => {
            let query = params.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let embedder = blyskawica_core::embedder::NativeEmbedder::default();
            let vector = embedder.embed(query);
            Ok(serde_json::json!({
                "query": query,
                "dimension": vector.len(),
                "vector_norm": 1.0,
                "status": "Vectorized successfully in offline sandbox"
            }))
        }
        _ => Err(format!(
            "Narzędzie '{}' nie jest zarejestrowane w rejestrze MCP Desktop Runner.",
            tool_name
        )),
    }
}

#[tauri::command]
fn stop_engine(state: State<'_, AppState>) -> Result<String, String> {
    let mut inner = state.0.lock().unwrap();
    let tx = inner.tx.take();
    request_engine_stop(tx, &inner.generation_gate);
    Ok(
        "Poproszono o zatrzymanie silnika; operacje na pamięci będą dostępne po jego zakończeniu."
            .to_string(),
    )
}

fn request_engine_stop(tx: Option<mpsc::Sender<StateCommand>>, gate: &GenerationGate) {
    let _ = gate.cancel();
    if let Some(tx) = tx {
        let _ = tx.try_send(StateCommand::Shutdown);
    }
}

#[tauri::command]
fn get_default_workspace(state: State<'_, AppState>) -> Result<String, String> {
    let inner = state.0.lock().unwrap();
    require_permission_level(
        inner.permission_level,
        2,
        "odczyt ścieżki katalogu roboczego",
    )?;
    Ok(inner.workspace_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn run_native_expert_inference(
    input: Vec<f32>,
    app_handle: AppHandle,
) -> Result<Vec<f32>, String> {
    let weights_path = app_runtime_data_dir(&app_handle).join("mock_weights.bin");
    run_projection_from_file(&weights_path, input)
}

fn run_projection_from_file(weights_path: &Path, input: Vec<f32>) -> Result<Vec<f32>, String> {
    if input.iter().any(|v| !v.is_finite()) {
        return Err("Wektor wejściowy zawiera wartości nieliczbowe (NaN / Inf).".to_string());
    }
    let (_, data) = blyskawica_core::ewc_sleep::load_projection(weights_path)?;
    let engine = blyskawica_core::local_inference::LocalInferenceEngine::load_cpu(&data)?;

    let mut padded_input = input;
    if padded_input.len() < 128 {
        padded_input.resize(128, 0.0);
    } else if padded_input.len() > 128 {
        padded_input.truncate(128);
    }

    engine.project(&padded_input)
}

#[tauri::command]
fn get_shadow_board(
    state: State<'_, AppState>,
) -> Result<Vec<blyskawica_core::shadow_forge::ToolShadow>, String> {
    let inner = state.0.lock().unwrap();
    Ok(inner.shadow_board.list_all_tools())
}

#[tauri::command]
fn forge_tool_on_anvil(
    tool_id: String,
    code: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let mut inner = state.0.lock().unwrap();
    require_permission_level(inner.permission_level, 2, "wykucie narzędzia na kowadle")?;

    let sanitized_id = sanitized_vault_key(&tool_id)?;
    if sanitized_id != tool_id || tool_id.len() > 64 {
        return Err("Nieprawidłowy identyfikator narzędzia (dozwolone znaki alfanumeryczne, _, -, max 64 znaki).".into());
    }
    if code.len() > 1024 * 1024 {
        return Err("Zablokowano: Kod narzędzia przekracza limit 1 MB.".into());
    }

    let checksum = blyskawica_core::shadow_forge::TheAnvil::temper_tool(
        &tool_id,
        &code,
        &serde_json::json!({}),
    )?;
    let tool_path = format!("tools/{}.py", tool_id);
    inner
        .shadow_board
        .hang_forged_tool(&tool_id, &tool_path, &checksum)?;
    Ok(format!(
        "Narzędzie '{}' pomyślnie wykute na kowadle i zawieszone na Tablicy Cieni (SHA-256: {})",
        tool_id, checksum
    ))
}

#[tauri::command]
fn aegis_get_security_posture(
    state: State<'_, AppState>,
) -> Result<blyskawica_core::aegis_sentinel::AegisPostureSummary, String> {
    let inner = state.0.lock().unwrap();
    Ok(inner.aegis.get_security_posture())
}

#[tauri::command]
fn aegis_neutralize_intrusion(
    event_id: String,
    action: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let mut inner = state.0.lock().unwrap();
    require_permission_level(inner.permission_level, 2, "decyzja bezpieczeństwa Aegis")?;

    let status = match action.as_str() {
        "allow" => {
            if inner.permission_level < 3 {
                return Err(
                    "Zezwolenie na zablokowane zdarzenie Aegis wymaga poziomu Full OS (Poziom 3)."
                        .into(),
                );
            }
            blyskawica_core::aegis_sentinel::SentinelActionStatus::AllowedByArchitect
        }
        "terminate" => blyskawica_core::aegis_sentinel::SentinelActionStatus::Terminated,
        _ => blyskawica_core::aegis_sentinel::SentinelActionStatus::QuarantinedInJobObject,
    };
    inner.aegis.handle_architect_decision(&event_id, status)?;
    Ok(format!(
        "Decyzja Architekta dla '{}' została zastosowana ({})",
        event_id, action
    ))
}

#[tauri::command]
fn absorb_intent_seed(
    snippet: String,
    amplitude: f32,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if snippet.len() > 16 * 1024 {
        return Err("Zalążek intencji przekracza dopuszczalny limit 16 KB.".into());
    }
    let safe_amplitude = if amplitude.is_finite() {
        amplitude
    } else {
        0.1
    };
    let mut inner = state.0.lock().unwrap();
    inner.tree.absorb_intent_seed(&snippet, safe_amplitude);
    Ok("Zalążek intencji został wchłonięty przez korzenie Drzewa Kognicji".to_string())
}

#[tauri::command]
fn get_cognitive_tree_state(
    state: State<'_, AppState>,
) -> Result<blyskawica_core::cognitive_heartbeat::CognitiveTreeState, String> {
    let inner = state.0.lock().unwrap();
    Ok(inner.tree.get_tree_state())
}

#[tauri::command]
fn evaluate_cognitive_shield(
    prompt: String,
    state: State<'_, AppState>,
) -> Result<blyskawica_core::cognitive_shield::CognitiveShieldVerdict, String> {
    if prompt.len() > 64 * 1024 {
        return Err("Prompt przekracza dopuszczalny limit tarczy (64 KB).".into());
    }
    let inner = state.0.lock().unwrap();
    Ok(inner.cognitive_shield.evaluate_psyche(&prompt))
}

#[tauri::command]
fn aegis_evaluate_psyche_vad(
    text: String,
    state: State<'_, AppState>,
) -> Result<blyskawica_core::aegis_psyche_onnx::AegisPsycheRustReport, String> {
    if text.len() > 64 * 1024 {
        return Err("Tekst przekracza dopuszczalny limit analizy VAD (64 KB).".into());
    }
    let inner = state.0.lock().unwrap();
    Ok(inner.aegis_psyche.analyze(&text))
}

#[tauri::command]
fn quantum_get_state(
    state: State<'_, AppState>,
) -> Result<blyskawica_core::quantum_core::QuantumState, String> {
    let inner = state.0.lock().unwrap();
    Ok(inner.quantum_bridge.get_snapshot())
}

#[tauri::command]
fn quantum_trigger_tunneling(
    barrier_potential: f32,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    if !barrier_potential.is_finite() || barrier_potential < 0.0 {
        return Err("Potencjał bariery musi być nieujemną skończoną liczbą rzeczywistą.".into());
    }
    let inner = state.0.lock().unwrap();
    let mut mock_weights = vec![0.5f32; 128];
    let (gamma, count) = inner
        .quantum_bridge
        .execute_quantum_tunneling(&mut mock_weights, barrier_potential);
    Ok(serde_json::json!({
        "gamma": gamma,
        "tunneled_weights_count": count,
        "barrier_potential": barrier_potential,
        "status": "Quantum Tunneling Phase Barrier Broken"
    }))
}

#[tauri::command]
fn quantum_observe_collapse(
    query: String,
    state: State<'_, AppState>,
) -> Result<blyskawica_core::quantum_core::SuperpositionBranch, String> {
    if query.len() > 16 * 1024 {
        return Err("Zapytanie obserwatora przekracza limit 16 KB.".into());
    }
    let inner = state.0.lock().unwrap();
    Ok(inner.quantum_bridge.collapse_superposition(&query))
}

#[tauri::command]
fn quantum_get_cymatics_matrix(
    state: State<'_, AppState>,
) -> Result<blyskawica_core::quantum_core::CymaticsState, String> {
    let inner = state.0.lock().unwrap();
    Ok(inner.quantum_bridge.get_snapshot().cymatics)
}

fn dispatch_async_deep_sleep(
    permission_level: u8,
    tx: Option<&mpsc::Sender<StateCommand>>,
) -> Result<String, String> {
    require_permission_level(
        permission_level,
        2,
        "uruchomienia asynchronicznego snu EWC (zapis skonsolidowanych wag)",
    )?;
    let tx = tx.ok_or_else(|| "Silnik nie jest uruchomiony.".to_string())?;
    tx.try_send(StateCommand::AsyncDeepSleep).map_err(|_| {
        "Kolejka komend silnika jest zajęta — spróbuj ponownie za chwilę.".to_string()
    })?;
    Ok("Zlecono asynchroniczny cykl snu EWC w tle.".to_string())
}

#[tauri::command]
fn trigger_async_deep_sleep(state: State<'_, AppState>) -> Result<String, String> {
    let mut inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona".to_string())?;
    authorize_nethical(
        &mut inner,
        ActionCategory::WeightConsolidation,
        Path::new("mock_weights.bin"),
        false,
        true,
    )?;
    dispatch_async_deep_sleep(inner.permission_level, inner.tx.as_ref())
}

#[tauri::command]
fn get_ewc_sleep_status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona".to_string())?;
    Ok(serde_json::json!({
        "engine_running": inner.tx.is_some(),
        "permission_level": inner.permission_level,
        "last_report": inner.last_ewc_sleep_report,
    }))
}

#[tauri::command]
fn verify_action_ethics(
    action: ProposedAction,
    state: State<'_, AppState>,
) -> Result<VerificationProof, String> {
    let mut inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona".to_string())?;
    let neuro = inner.current_neurochemistry.clone();
    let mut enforced_action = action;
    // Zawsze wiążemy ewaluację z rzeczywistym poziomem uprawnień i trybem online runtime (fail-closed)
    enforced_action.permission_level = inner.permission_level;
    enforced_action.online_mode_enabled = inner.online_mode;
    Ok(inner
        .nethical_gateway
        .evaluate_action(&enforced_action, Some(&neuro)))
}

fn authorize_nethical(
    inner: &mut AppStateInner,
    category: ActionCategory,
    target: &Path,
    user_confirmed: bool,
    reversible: bool,
) -> Result<(), String> {
    let mut action = ProposedAction::new(
        "Lightning IPC",
        category,
        target.to_string_lossy(),
        inner.permission_level,
    );
    action.online_mode_enabled = inner.online_mode;
    action.user_consented = user_confirmed;
    action.reversible = reversible;
    let proof = inner
        .nethical_gateway
        .evaluate_action(&action, Some(&inner.current_neurochemistry));
    if proof.is_authorized() {
        Ok(())
    } else {
        Err(proof.summary)
    }
}

#[tauri::command]
fn get_nethical_gateway_summary(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let inner = state
        .0
        .lock()
        .map_err(|_| "Blokada aplikacji jest uszkodzona".to_string())?;
    Ok(inner.nethical_gateway.stats_summary())
}

fn guest_key_vault_path(app_handle: &AppHandle, provider: &str) -> Result<PathBuf, String> {
    if online_services::find_guest_spec(provider).is_none() {
        return Err(format!("Nieznany dostawca Gościa: {provider}"));
    }
    Ok(app_runtime_data_dir(app_handle)
        .join("vault")
        .join(format!("guest_key_{provider}.enc")))
}

#[tauri::command]
async fn search_internet(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<online_services::WebSearchItem>, String> {
    {
        let inner = state
            .0
            .lock()
            .map_err(|_| "Błąd blokady stanu aplikacji".to_string())?;
        if !connector_access_granted(
            inner.online_mode,
            &inner.connector_consents,
            "internet_search",
        ) {
            return Err(
                "Wyszukiwanie w internecie wymaga włączenia Trybu Online (Opcje → L2) oraz zgody na łącznik 'Wyszukiwanie w internecie'."
                    .into(),
            );
        }
    }
    tokio::task::spawn_blocking(move || online_services::search_web_online(&query))
        .await
        .map_err(|e| format!("Błąd zadania wyszukiwania: {e}"))?
}

#[tauri::command]
fn get_guest_models(app_handle: AppHandle) -> Result<Vec<online_services::GuestModelInfo>, String> {
    let mut items = Vec::with_capacity(online_services::GUEST_MODEL_CATALOG.len());
    for spec in online_services::GUEST_MODEL_CATALOG {
        let has_key = if !spec.requires_api_key {
            true
        } else {
            guest_key_vault_path(&app_handle, spec.id)
                .map(|p| p.is_file())
                .unwrap_or(false)
        };
        items.push(online_services::GuestModelInfo {
            id: spec.id.to_string(),
            provider: spec.provider.to_string(),
            display_name: spec.display_name.to_string(),
            model_id: spec.model_id.to_string(),
            requires_api_key: spec.requires_api_key,
            has_api_key: has_key,
            description: spec.description.to_string(),
        });
    }
    Ok(items)
}

#[tauri::command]
fn save_guest_api_key(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    provider: String,
    api_key: String,
) -> Result<String, String> {
    {
        let inner = state
            .0
            .lock()
            .map_err(|_| "Błąd blokady stanu aplikacji".to_string())?;
        if inner.permission_level < 2 {
            return Err(
                "Zapis klucza API w sejfie wymaga poziomu uprawnień L2 (Workspace).".into(),
            );
        }
    }
    let spec = online_services::find_guest_spec(&provider)
        .ok_or_else(|| format!("Nieznany dostawca Gościa: {provider}"))?;
    if !spec.requires_api_key {
        return Ok(format!("{} nie wymaga klucza API.", spec.display_name));
    }
    let trimmed = api_key.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.chars().any(|c| c.is_control()) {
        return Err("Klucz API musi być niepustym ciągiem znaków bez znaków sterujących.".into());
    }
    let path = guest_key_vault_path(&app_handle, &provider)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Nie można utworzyć katalogu sejfu: {e}"))?;
    }
    let encrypted = blyskawica_core::native_security::protect_secret(trimmed.as_bytes())
        .map_err(|e| format!("Błąd szyfrowania klucza API: {e}"))?;
    std::fs::write(&path, encrypted)
        .map_err(|e| format!("Błąd zapisu klucza API w sejfie: {e}"))?;
    Ok(format!(
        "Zapisano zaszyfrowany klucz API dla {}.",
        spec.display_name
    ))
}

#[tauri::command]
async fn ask_guest_model(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    provider: String,
    prompt: String,
    context: Option<String>,
) -> Result<online_services::GuestReply, String> {
    {
        let inner = state
            .0
            .lock()
            .map_err(|_| "Błąd blokady stanu aplikacji".to_string())?;
        if !connector_access_granted(
            inner.online_mode,
            &inner.connector_consents,
            "cognitive_guest",
        ) {
            return Err(
                "Zaproszenie Gościa AI wymaga włączenia Trybu Online (Opcje → L2) oraz zgody na łącznik 'Gość Kognitywny'."
                    .into(),
            );
        }
    }
    let spec = online_services::find_guest_spec(&provider)
        .ok_or_else(|| format!("Nieznany dostawca Gościa: {provider}"))?;

    let api_key = if spec.requires_api_key {
        let path = guest_key_vault_path(&app_handle, &provider)?;
        if !path.is_file() {
            return Err(format!(
                "Brak zapisanego klucza API dla {}. Wpisz i zapisz swój klucz w panelu Gościa.",
                spec.display_name
            ));
        }
        let ciphertext =
            std::fs::read(&path).map_err(|e| format!("Błąd odczytu klucza z sejfu: {e}"))?;
        let plaintext = blyskawica_core::native_security::unprotect_secret(&ciphertext)
            .map_err(|e| format!("Błąd deszyfracji klucza API: {e}"))?;
        Some(
            String::from_utf8(plaintext)
                .map_err(|_| "Zapisany klucz API ma nieprawidłowe kodowanie UTF-8.".to_string())?,
        )
    } else {
        None
    };

    tokio::task::spawn_blocking(move || {
        online_services::query_guest_model(spec, api_key.as_deref(), &prompt, context.as_deref())
    })
    .await
    .map_err(|e| format!("Błąd zapytania do Gościa AI: {e}"))?
}

#[tauri::command]
async fn get_compute_devices(
    app_handle: AppHandle,
) -> Result<blyskawica_core::compute_backend::ComputeCapabilities, String> {
    let engine_dir = app_runtime_data_dir(&app_handle).join("engine");
    let probe = tokio::task::spawn_blocking(move || {
        blyskawica_core::compute_backend::probe_compute_capabilities(&[engine_dir])
    });
    match tokio::time::timeout(Duration::from_secs(3), probe).await {
        Ok(Ok(caps)) => Ok(caps),
        _ => Ok(blyskawica_core::compute_backend::ComputeCapabilities {
            architecture: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
            active_backend: "candle_cpu".to_string(),
            active_device_label: format!("CPU 64-bit ({})", std::env::consts::ARCH),
            vulkan_engine_present: false,
            gpus: Vec::new(),
        }),
    }
}

#[tauri::command]
fn get_alive_profile(
    state: State<'_, AppState>,
) -> Result<blyskawica_core::alive_loop::AliveLoopSnapshot, String> {
    let inner = state
        .0
        .lock()
        .map_err(|_| "Błąd blokady stanu aplikacji".to_string())?;
    let alive = inner
        .alive_loop
        .read()
        .map_err(|_| "Błąd odczytu stanu AliveLoopNode".to_string())?;
    Ok(alive.snapshot(&inner.soul))
}

#[tauri::command]
fn set_active_user_name(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<blyskawica_core::alive_loop::AliveLoopSnapshot, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 64 || trimmed.chars().any(|c| c.is_control())
    {
        return Err("Imię użytkownika musi mieć od 1 do 64 znaków bez znaków sterujących.".into());
    }
    let mut inner = state
        .0
        .lock()
        .map_err(|_| "Błąd blokady stanu aplikacji".to_string())?;
    inner.soul.set_active_user(trimmed, Some(trimmed));
    let soul_path = app_runtime_data_dir(&app_handle).join("soul_profile.enc");
    let _ = inner.soul.save_encrypted(&soul_path);
    let alive = inner
        .alive_loop
        .read()
        .map_err(|_| "Błąd odczytu stanu AliveLoopNode".to_string())?;
    Ok(alive.snapshot(&inner.soul))
}

impl Default for AppStateInner {
    fn default() -> Self {
        Self {
            tx: None,
            permission_level: 1, // Sandbox by default; workspace access requires consent
            online_mode: false,
            connector_consents: BTreeSet::new(),
            workspace_path: PathBuf::from("."),
            backend_child: None,
            shell_secret: None,
            engine_handle: None,
            index_lease: None,
            chat_save_failed: false,
            generation_gate: GenerationGate::default(),
            engine_session: None,
            shadow_board: blyskawica_core::shadow_forge::ShadowBoard::new(),
            aegis: blyskawica_core::aegis_sentinel::AegisSentinel::new(),
            tree: blyskawica_core::cognitive_heartbeat::CognitiveHeartbeat::new(),
            cognitive_shield: blyskawica_core::cognitive_shield::CognitiveShield::new(vec![], 0.35),
            current_neurochemistry: blyskawica_core::neurochemistry::NeurochemicalState::default(),
            aegis_psyche: blyskawica_core::aegis_psyche_onnx::AegisPsycheRustEngine::new(),
            quantum_bridge: blyskawica_core::quantum_core::QuantumEntanglementBridge::new(),
            last_ewc_sleep_report: None,
            nethical_gateway: blyskawica_core::nethical_gateway::NethicalFormalGateway::new(),
            soul: blyskawica_core::soul::Soul::default(),
            alive_loop: Arc::new(std::sync::RwLock::new(
                blyskawica_core::alive_loop::AliveLoopNode::new(),
            )),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState(Mutex::new(AppStateInner::default())))
        .invoke_handler(tauri::generate_handler![
            start_engine,
            stop_engine,
            send_user_message,
            load_chat_autosave,
            append_chat_autosave,
            cancel_generation,
            set_permission_level,
            get_permission_report,
            get_engine_status,
            get_connector_registry,
            set_online_mode,
            set_connector_consent,
            get_data_inventory,
            clear_recreatable_runtime_artifacts,
            clear_derived_runtime_memory,
            export_derived_runtime_memory,
            execute_system_action,
            read_workspace_file,
            write_workspace_file,
            delete_workspace_file,
            list_workspace_files,
            send_human_feedback,
            trigger_neurogenesis,
            export_logs,
            vault_store_secret,
            vault_retrieve_secret,
            vault_delete_secret,
            export_vault_secret,
            get_hardware_telemetry,
            scan_local_models,
            execute_sandboxed_mcp_tool,
            get_default_workspace,
            run_native_expert_inference,
            get_shadow_board,
            forge_tool_on_anvil,
            aegis_get_security_posture,
            aegis_neutralize_intrusion,
            absorb_intent_seed,
            get_cognitive_tree_state,
            evaluate_cognitive_shield,
            aegis_evaluate_psyche_vad,
            quantum_get_state,
            quantum_trigger_tunneling,
            quantum_observe_collapse,
            quantum_get_cymatics_matrix,
            trigger_async_deep_sleep,
            get_ewc_sleep_status,
            verify_action_ethics,
            get_nethical_gateway_summary,
            get_alive_profile,
            set_active_user_name,
            get_compute_devices,
            search_internet,
            get_guest_models,
            save_guest_api_key,
            ask_guest_model
        ])
        .setup(|app| {
            let state = app.state::<AppState>();
            let mut inner = state.0.lock().unwrap();

            let app_data_dir = app_runtime_data_dir(app.handle());
            let soul_path = app_data_dir.join("soul_profile.enc");
            if let Ok(restored_soul) = blyskawica_core::soul::Soul::load_encrypted(&soul_path) {
                inner.soul = restored_soul;
            }
            #[cfg(not(feature = "ui-smoke-isolation"))]
            {
                let current_dir = std::env::current_dir().ok();
                let executable = std::env::current_exe().ok();
                inner.workspace_path = workspace::select_workspace(
                    &app_data_dir,
                    current_dir.as_deref(),
                    executable.as_deref().and_then(Path::parent),
                )?;
            }
            #[cfg(feature = "ui-smoke-isolation")]
            {
                inner.workspace_path = workspace::select_workspace(&app_data_dir, None, None)?;
            }
            println!("📂 [SPARKLE App]: Working directory set to: {:?}", inner.workspace_path);

            let legacy_root = if inner.workspace_path.starts_with(app_data_dir.canonicalize()?) {
                app_data_dir
            } else {
                inner.workspace_path.clone()
            };
            let app_dir = app.path().resource_dir().unwrap_or_default();

            let sidecar_name = if cfg!(target_os = "windows") {
                "blyskawica_backend-x86_64-pc-windows-msvc.exe"
            } else {
                "blyskawica_backend"
            };

            let mut sidecar_path = app_dir.join("bin").join(sidecar_name);
            if !sidecar_path.exists() && cfg!(target_os = "windows") {
                sidecar_path = app_dir.join("bin").join("blyskawica_backend.exe");
            }

            let sidecar_setting = std::env::var("SPARKLE_ENABLE_SIDECAR").ok();
            let enable_sidecar = !cfg!(feature = "ui-smoke-isolation")
                && sidecar_is_explicitly_enabled(sidecar_setting.as_deref());

            if enable_sidecar && sidecar_path.exists() {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                let pid = std::process::id();
                let dynamic_secret = format!("sparkle-{:x}-{:x}", pid, now);
                inner.shell_secret = Some(dynamic_secret.clone());

                println!("🚀 [Tauri Setup]: Włączono zgodny sidecar deweloperski ({:?}). Uruchamianie w tle z dynamicznym sekretem...", sidecar_path);

                let mut cmd = std::process::Command::new(&sidecar_path);
                cmd.env("SPARKLE_WORKSPACE", &legacy_root)
                   .env("SPARKLE_SHELL_SECRET", &dynamic_secret)
                   .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());

                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }

                match cmd.spawn() {
                    Ok(child) => {
                        #[cfg(target_os = "windows")]
                        {
                            use std::os::windows::io::AsRawHandle;
                            if let Ok(job) = blyskawica_core::native_security::create_kill_on_close_job() {
                                let child_handle = child.as_raw_handle();
                                if blyskawica_core::native_security::assign_process_to_job(job, child_handle as *mut _).is_ok() {
                                    println!("🛡️ [Windows Job Object]: Sidecar pomyślnie przypisany do Job Object (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE) – ochrona przed procesami zombie aktywna.");
                                }
                            }
                        }
                        inner.backend_child = Some(child);
                        println!("✓ [Tauri Setup]: Sidecar deweloperski uruchomiony pomyślnie.");
                    }
                    Err(err) => {
                        eprintln!("❌ [Tauri Setup Błąd]: Nie udało się uruchomić Sidecar: {}", err);
                    }
                }
            } else if enable_sidecar {
                println!("ℹ️ [Tauri Setup]: Sidecar deweloperski został włączony, ale nie znaleziono jego pliku wykonywalnego. Działanie w samodzielnym trybie Rust/Tauri.");
            } else {
                println!("ℹ️ [Tauri Setup]: Sidecar Python jest wyłączony. Działanie w samodzielnym trybie Rust/Tauri.");
            }

            #[cfg(feature = "ui-smoke-isolation")]
            {
                let mut window = tauri::WebviewWindowBuilder::new(
                    app,
                    "main",
                    tauri::WebviewUrl::App("index.html".into()),
                )
                .title("Sparkle VIBE IDE — IZOLACJA TESTOWA")
                .inner_size(1280.0, 840.0)
                .data_directory(smoke_root().join("webview"));
                if let Ok(extra_args) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
                    let args = format!(
                        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection {extra_args}"
                    );
                    window = window.additional_browser_args(&args);
                }
                window.build()?;
            }
            Ok(())
        });

    let context = tauri::generate_context!();
    #[cfg(feature = "ui-smoke-isolation")]
    let context = {
        let mut context = context;
        context.config_mut().app.windows.clear();
        context
    };
    let app = builder
        .build(context)
        .expect("error while building tauri application");

    app.run(move |app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = app_handle.state::<AppState>();
            let mut inner = state.0.lock().unwrap();
            let tx = inner.tx.take();
            request_engine_stop(tx, &inner.generation_gate);
            // A running spawn_blocking task cannot be forcibly aborted; request
            // cooperative cancellation and let process shutdown take its course.
            if let Some(mut child) = inner.backend_child.take() {
                println!("🛑 [Tauri Exit]: Graceful shutdown — wysyłanie sygnału zamykania...");
                // Attempt graceful shutdown: wait up to 3 seconds for clean exit
                let mut exited = false;
                for _ in 0..30 {
                    match child.try_wait() {
                        Ok(Some(_status)) => {
                            exited = true;
                            break;
                        }
                        Ok(None) => {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                        Err(_) => break,
                    }
                }
                if !exited {
                    println!("🛑 [Tauri Exit]: Sidecar nie zakończył się w 3s — wymuszanie zamknięcia...");
                    let _ = child.kill();
                }
                // Reap zombie process to prevent resource leak
                let _ = child.wait();
                println!("✓ [Tauri Exit]: Proces sidecar zakończony i wyczyszczony.");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "windows"))]
    use super::show_confirm_dialog;
    use super::{
        copy_storage_directory, open_or_initialize_vector_index,
        permission_change_requires_confirmation, remove_regular_file, remove_storage_directory,
        require_finished_handle, require_permission_level, resolve_workspace_relative_path,
        sanitized_vault_key, sidecar_is_explicitly_enabled, storage_inventory_stats,
        workspace_path_for_permission,
    };
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn workspace_write_preserves_nethical_protected_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lightning-nethical-workspace-{unique}"));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let protected = root.join("soul.rs");
        fs::write(&protected, "original").unwrap();

        let state = super::Mutex::new(super::AppStateInner {
            permission_level: 2,
            workspace_path: root.clone(),
            ..super::AppStateInner::default()
        });
        let result = super::write_workspace_document(&state, "soul.rs", "replacement").await;
        assert!(result.unwrap_err().contains("L23"));
        assert_eq!(fs::read_to_string(protected).unwrap(), "original");

        super::write_workspace_document(&state, "notes/draft..md", "approved")
            .await
            .unwrap();
        assert_eq!(
            fs::read_to_string(root.join("notes/draft..md")).unwrap(),
            "approved"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_reaches_busy_worker_and_next_request_is_independent() {
        use std::sync::atomic::Ordering;
        let mut gate = super::GenerationGate::default();
        let first = gate.reserve().unwrap();
        assert!(gate.reserve().is_err());
        let worker_flag = first.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (stopped_tx, stopped_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            while !worker_flag.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            stopped_tx.send(()).unwrap();
        });
        started_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        gate.cancel().unwrap();
        stopped_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        worker.join().unwrap();
        gate.release_if(&first);
        let next = gate.reserve().unwrap();
        assert!(!next.load(Ordering::SeqCst));
        gate.release_if(&first);
        assert!(gate.reserve().is_err());
        gate.release_if(&next);
        assert!(gate.cancel().is_err());
    }

    #[test]
    fn full_command_queue_releases_generation_slot_without_losing_order() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        tx.try_send(blyskawica_core::state_manager::StateCommand::Status)
            .unwrap();
        let mut gate = super::GenerationGate::default();
        assert!(super::enqueue_prompt(&tx, &mut gate, "blocked".into()).is_err());
        assert!(gate.active.is_none());
        assert!(matches!(
            rx.try_recv().unwrap(),
            blyskawica_core::state_manager::StateCommand::Status
        ));
        super::enqueue_prompt(&tx, &mut gate, "accepted".into()).unwrap();
        assert!(super::enqueue_prompt(&tx, &mut gate, "second".into()).is_err());
        gate.cancel().unwrap();
        match rx.try_recv().unwrap() {
            blyskawica_core::state_manager::StateCommand::PromptWithCancellation {
                text,
                cancellation,
            } => {
                assert_eq!(text, "accepted");
                assert!(cancellation.load(std::sync::atomic::Ordering::SeqCst));
            }
            _ => panic!("unexpected command"),
        }
    }

    #[test]
    fn stop_request_cancels_active_generation_and_signals_shutdown() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let mut gate = super::GenerationGate::default();
        let active = gate.reserve().unwrap();
        super::request_engine_stop(Some(tx), &gate);
        assert!(active.load(std::sync::atomic::Ordering::SeqCst));
        assert!(matches!(
            rx.try_recv().unwrap(),
            blyskawica_core::state_manager::StateCommand::Shutdown
        ));
    }

    #[tokio::test]
    async fn memory_operations_wait_for_engine_task_to_finish() {
        let handle = tokio::spawn(std::future::pending::<()>());
        assert!(require_finished_handle(Some(&handle)).is_err());
        handle.abort();
        while !handle.is_finished() {
            tokio::task::yield_now().await;
        }
        assert!(require_finished_handle(Some(&handle)).is_ok());
        assert!(require_finished_handle(None).is_ok());
    }

    #[test]
    fn first_index_start_and_r2_cleanup_preserve_chat_boundaries() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-chat-index-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let dir = root.join("db");
        let record = super::chat_autosave::ChatRecord {
            channel: "main".into(),
            sender: "Użytkownik".into(),
            text: "synthetic".into(),
            iso_time: "2026-11-03T00:00:00Z".into(),
        };
        super::chat_autosave::append(&dir, &record).unwrap();
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        let index =
            open_or_initialize_vector_index(&dir, "sparkle_vectors", 128, lease.clone()).unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(super::chat_autosave::load(&dir).unwrap(), vec![record]);
        drop(index);
        assert!(remove_storage_directory(&dir).unwrap());
        assert!(super::chat_autosave::load(&dir).unwrap().is_empty());
        drop(lease);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vector_index_first_start_and_corruption_do_not_overwrite_existing_data() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-index-start-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let dir = root.join("db");
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        let name = "sparkle_vectors";
        let index = open_or_initialize_vector_index(&dir, name, 128, lease.clone()).unwrap();
        assert_eq!(index.len(), 1);
        drop(index);
        let reopened = open_or_initialize_vector_index(&dir, name, 128, lease.clone()).unwrap();
        assert_eq!(reopened.len(), 1);
        drop(reopened);

        let graph = dir.join("sparkle_vectors.hnsw.graph");
        let data = dir.join("sparkle_vectors.hnsw.data");
        let checksum = dir.join("sparkle_vectors.checksum");
        std::fs::write(&checksum, b"corrupt").unwrap();
        let before = [&graph, &data, &checksum].map(|path| fs::read(path).unwrap());
        assert!(open_or_initialize_vector_index(&dir, name, 128, lease.clone()).is_err());
        let after = [&graph, &data, &checksum].map(|path| fs::read(path).unwrap());
        assert_eq!(before, after);
        drop(lease);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn desktop_reopens_published_generation_and_its_new_wal() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-generation-reopen-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let dir = root.join("db");
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        let index =
            open_or_initialize_vector_index(&dir, "sparkle_vectors", 128, lease.clone()).unwrap();
        let mut first = vec![0.0; 128];
        first[0] = 1.0;
        index
            .insert_with_wal(&dir, "sparkle_vectors", 100, &first)
            .unwrap();
        index.checkpoint(&dir, "sparkle_vectors").unwrap();
        let mut second = vec![0.0; 128];
        second[1] = 1.0;
        index
            .insert_with_wal(&dir, "sparkle_vectors", 101, &second)
            .unwrap();
        drop(index);
        let reopened =
            open_or_initialize_vector_index(&dir, "sparkle_vectors", 128, lease.clone()).unwrap();
        assert_eq!(reopened.len(), 3);
        assert_eq!(reopened.search(&first, 1)[0].d_id, 100);
        assert_eq!(reopened.search(&second, 1)[0].d_id, 101);
        drop(reopened);
        drop(lease);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn orphaned_wal_is_not_treated_as_an_empty_store() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-orphan-wal-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let dir = root.join("db");
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        fs::create_dir_all(&dir).unwrap();
        let wal = dir.join("sparkle_vectors.hnsw.wal");
        fs::write(&wal, b"unfinished data").unwrap();
        assert!(
            open_or_initialize_vector_index(&dir, "sparkle_vectors", 128, lease.clone()).is_err()
        );
        assert_eq!(fs::read(&wal).unwrap(), b"unfinished data");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        drop(lease);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn orphaned_staged_generation_is_not_treated_as_an_empty_store() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-orphan-stage-{unique}"));
        fs::create_dir_all(&root).unwrap();
        let dir = root.join("db");
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        fs::create_dir_all(&dir).unwrap();
        let staged = dir.join("sparkle_vectors_tmp_abcd.hnsw.graph");
        fs::write(&staged, b"partial").unwrap();
        assert!(
            open_or_initialize_vector_index(&dir, "sparkle_vectors", 128, lease.clone()).is_err()
        );
        assert_eq!(fs::read(&staged).unwrap(), b"partial");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        drop(lease);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn workspace_resolver_allows_new_files_and_rejects_escape_attempts() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let workspace =
            std::env::temp_dir().join(format!("blyskawica-workspace-path-test-{unique}"));
        fs::create_dir_all(&workspace).expect("test workspace should be created");
        let workspace = workspace
            .canonicalize()
            .expect("test workspace should resolve");
        let allowed = workspace.join("allowed.txt");
        fs::write(&allowed, "ok").expect("test file should be created");

        assert_eq!(
            resolve_workspace_relative_path(&workspace, "allowed.txt")
                .expect("relative path should resolve"),
            allowed
        );
        assert_eq!(
            resolve_workspace_relative_path(&workspace, "drafts/new-note.md")
                .expect("new nested file should resolve"),
            workspace.join("drafts").join("new-note.md")
        );
        assert!(resolve_workspace_relative_path(&workspace, "../outside.txt").is_err());
        assert!(resolve_workspace_relative_path(
            &workspace,
            allowed.to_str().expect("UTF-8 test path")
        )
        .is_err());

        fs::remove_dir_all(&workspace).expect("test workspace should be removed");
    }

    #[test]
    fn privileged_operations_require_the_declared_level() {
        assert!(require_permission_level(1, 2, "MCP").is_err());
        assert!(require_permission_level(1, 2, "wykucie narzędzia na kowadle").is_err());
        assert!(require_permission_level(1, 2, "decyzja bezpieczeństwa Aegis").is_err());
        assert!(require_permission_level(2, 3, "vault").is_err());
        assert!(require_permission_level(3, 3, "vault").is_ok());
    }

    #[test]
    fn permission_escalation_requires_confirmation_but_reduction_does_not() {
        assert!(permission_change_requires_confirmation(1, 2));
        assert!(permission_change_requires_confirmation(2, 3));
        assert!(!permission_change_requires_confirmation(2, 2));
        assert!(!permission_change_requires_confirmation(3, 1));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn non_windows_confirmation_fails_closed() {
        let orig_headless = std::env::var_os("BLY_HEADLESS");
        unsafe {
            std::env::set_var("BLY_HEADLESS", "1");
        }
        assert!(!show_confirm_dialog(
            "Podniesienie uprawnien",
            "Blyskawica Security"
        ));
        unsafe {
            if let Some(val) = orig_headless {
                std::env::set_var("BLY_HEADLESS", val);
            } else {
                std::env::remove_var("BLY_HEADLESS");
            }
        }
    }

    #[test]
    fn workspace_path_is_hidden_in_sandbox() {
        let workspace = Path::new("C:/Users/Example/private-workspace");
        assert_eq!(workspace_path_for_permission(1, workspace), None);
        assert_eq!(
            workspace_path_for_permission(2, workspace),
            Some("C:/Users/Example/private-workspace".to_string())
        );
    }

    #[test]
    fn sidecar_requires_explicit_opt_in() {
        assert!(!sidecar_is_explicitly_enabled(None));
        assert!(!sidecar_is_explicitly_enabled(Some("false")));
        assert!(!sidecar_is_explicitly_enabled(Some("enabled")));
        assert!(sidecar_is_explicitly_enabled(Some("1")));
        assert!(sidecar_is_explicitly_enabled(Some(" true ")));
    }

    #[test]
    fn storage_inventory_reports_file_size() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("blyskawica-inventory-test-{unique}"));
        fs::create_dir_all(&directory).expect("test directory should be created");
        let file_path = directory.join("artifact.bin");
        fs::write(&file_path, [1_u8, 2, 3, 4]).expect("test file should be created");

        assert_eq!(storage_inventory_stats(&file_path), (4, true));

        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn cpu_projection_needs_weights_and_returns_a_finite_vector() {
        let directory =
            std::env::temp_dir().join(format!("spore-projection-{}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("mock_weights.bin");
        assert!(super::run_projection_from_file(&path, vec![1.0; 128]).is_err());
        let weights = blyskawica_core::ewc_sleep::MlpWeights::deterministic_baseline();
        fs::write(&path, weights.to_bytes(1_024_000)).unwrap();
        let output = super::run_projection_from_file(&path, vec![1.0; 128]).unwrap();
        assert_eq!(output.len(), 128);
        assert!(output.iter().all(|v| v.is_finite()));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn recreatable_artifact_cleanup_removes_only_regular_files() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("blyskawica-cleanup-test-{unique}"));
        fs::create_dir_all(&directory).expect("test directory should be created");
        let file_path = directory.join("mock_weights.bin");
        fs::write(&file_path, [1_u8]).expect("test file should be created");

        assert!(super::remove_recreatable_weights(&file_path).is_err());
        assert_eq!(fs::read(&file_path).unwrap(), [1_u8]);
        let baseline =
            blyskawica_core::ewc_sleep::MlpWeights::deterministic_baseline().to_bytes(1_024_000);
        fs::write(&file_path, baseline).unwrap();
        let seal = blyskawica_core::ewc_sleep::seal_manifest_path(&file_path);
        fs::write(&seal, b"legacy").unwrap();
        assert!(super::remove_recreatable_weights(&file_path).is_err());
        assert!(file_path.is_file());
        fs::remove_file(seal).unwrap();
        assert!(super::remove_recreatable_weights(&file_path).unwrap());
        fs::write(&file_path, [1_u8]).unwrap();
        assert!(remove_regular_file(&file_path).expect("regular file should be removable"));
        assert!(!remove_regular_file(&file_path).expect("missing file should be harmless"));
        assert!(remove_regular_file(&directory).is_err());

        fs::remove_dir_all(&directory).expect("test directory should be removed");
    }

    #[test]
    fn derived_memory_cleanup_removes_only_a_regular_directory_tree() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("blyskawica-memory-cleanup-test-{unique}"));
        let nested_directory = directory.join("nested");
        fs::create_dir_all(&nested_directory).expect("test directory should be created");
        fs::write(directory.join("index.bin"), [1_u8]).expect("test file should be created");
        fs::write(nested_directory.join("wal.bin"), [2_u8]).expect("test file should be created");

        assert!(remove_storage_directory(&directory).expect("directory tree should be removable"));
        assert!(!directory.exists());
        assert!(
            !remove_storage_directory(&directory).expect("missing directory should be harmless")
        );

        let file_path = std::env::temp_dir().join(format!("blyskawica-memory-file-test-{unique}"));
        fs::write(&file_path, [3_u8]).expect("test file should be created");
        assert!(remove_storage_directory(&file_path).is_err());
        fs::remove_file(&file_path).expect("test file should be removed");
    }

    #[test]
    fn derived_memory_export_copies_a_regular_directory_tree() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let source = std::env::temp_dir().join(format!("blyskawica-memory-export-source-{unique}"));
        let destination =
            std::env::temp_dir().join(format!("blyskawica-memory-export-destination-{unique}"));
        let nested_directory = source.join("nested");
        fs::create_dir_all(&nested_directory).expect("source directory should be created");
        fs::write(nested_directory.join("index.bin"), [1_u8, 2_u8])
            .expect("source file should be created");

        assert!(copy_storage_directory(&source, &destination).expect("directory should export"));
        assert_eq!(
            fs::read(destination.join("nested/index.bin")).unwrap(),
            [1_u8, 2_u8]
        );
        assert!(copy_storage_directory(&source, &destination).is_err());

        fs::remove_dir_all(&source).expect("source directory should be removed");
        fs::remove_dir_all(&destination).expect("destination directory should be removed");
    }

    #[test]
    fn vault_key_sanitization_blocks_path_traversal() {
        assert_eq!(
            sanitized_vault_key("primary-key").as_deref(),
            Ok("primary-key")
        );
        assert_eq!(sanitized_vault_key("../primary"), Ok("primary".to_string()));
        assert!(sanitized_vault_key("...").is_err());
    }

    #[test]
    fn vertical_mvp_pipeline_end_to_end() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sparkle-mvp-e2e-{unique}"));
        fs::create_dir_all(&root).unwrap();

        let db_dir = root.join("db");
        let workspace = root.join("workspace");
        fs::create_dir_all(&workspace).unwrap();

        // 1. First-start vector index initialization with lease
        let lease = std::sync::Arc::new(
            blyskawica_core::vector_index::IndexLease::acquire(&root.join("sparkle-index.lock"))
                .unwrap(),
        );
        let index = open_or_initialize_vector_index(&db_dir, "sparkle_vectors", 128, lease.clone())
            .expect("open_or_initialize_vector_index should succeed on clean directory");
        assert!(!index.is_empty());

        // 2. Chat autosave persistence and restore
        let user_record = super::chat_autosave::ChatRecord {
            channel: "main".into(),
            sender: "Użytkownik".into(),
            text: "Cześć Sparkle!".into(),
            iso_time: "2026-11-05T05:00:00.000Z".into(),
        };
        let sparkle_record = super::chat_autosave::ChatRecord {
            channel: "main".into(),
            sender: "Sparkle".into(),
            text: "Witaj! Jestem gotowa do pomocy.".into(),
            iso_time: "2026-11-05T05:00:01.000Z".into(),
        };
        super::chat_autosave::append(&db_dir, &user_record).unwrap();
        super::chat_autosave::append(&db_dir, &sparkle_record).unwrap();

        let loaded = super::chat_autosave::load(&db_dir).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0], user_record);
        assert_eq!(loaded[1], sparkle_record);

        // 3. Generation gate concurrency and cancellation
        let mut gate = super::GenerationGate::default();
        let cancel_flag = gate.reserve().expect("first prompt should reserve gate");
        assert!(gate.reserve().is_err(), "concurrent prompt must be refused");
        gate.cancel()
            .expect("cancel should succeed on active prompt");
        assert!(cancel_flag.load(std::sync::atomic::Ordering::SeqCst));
        gate.release_if(&cancel_flag);
        assert!(
            gate.reserve().is_ok(),
            "gate should be available after release"
        );

        // 4. Workspace path boundaries
        let test_file = workspace.join("notes.txt");
        fs::write(&test_file, b"test content").unwrap();
        let workspace = workspace.canonicalize().unwrap();
        assert!(resolve_workspace_relative_path(&workspace, "notes.txt").is_ok());
        assert!(resolve_workspace_relative_path(&workspace, "../notes.txt").is_err());
        assert!(resolve_workspace_relative_path(&workspace, "subdir/../../outside.txt").is_err());

        // 5. Cleanup
        drop(index);
        drop(lease);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn connector_consent_and_offline_boundaries_are_enforced() {
        use std::collections::BTreeSet;
        let mut consents = BTreeSet::new();

        // 1. When online_mode is false, access is ALWAYS denied, even if consent set contains the ID
        assert!(!super::connector_access_granted(
            false,
            &consents,
            super::LEGACY_SIDECAR_STATUS_CONNECTOR_ID
        ));
        consents.insert(super::LEGACY_SIDECAR_STATUS_CONNECTOR_ID.to_string());
        assert!(!super::connector_access_granted(
            false,
            &consents,
            super::LEGACY_SIDECAR_STATUS_CONNECTOR_ID
        ));

        // 2. When online_mode is true, access is granted ONLY if consent was explicitly granted
        assert!(super::connector_access_granted(
            true,
            &consents,
            super::LEGACY_SIDECAR_STATUS_CONNECTOR_ID
        ));
        assert!(!super::connector_access_granted(
            true,
            &consents,
            "cognitive_guest"
        ));

        // 3. Implemented connectors require online_mode + explicit consent; unimplemented remain disabled
        let internet_search = super::connector_definition("internet_search")
            .expect("internet_search connector must exist");
        assert!(internet_search.can_be_enabled);
        assert!(!super::connector_access_granted(
            false,
            &consents,
            "internet_search"
        ));
        assert!(!super::connector_access_granted(
            true,
            &consents,
            "internet_search"
        ));
        let cloud_backup =
            super::connector_definition("cloud_backup").expect("cloud_backup connector must exist");
        assert!(!cloud_backup.can_be_enabled);
        let nethical_docking = super::connector_definition("nethical_docking")
            .expect("nethical_docking connector must exist");
        assert!(!nethical_docking.can_be_enabled);

        // 4. Registry JSON reflects current online_mode and consents accurately
        let reg_offline = super::connector_registry_json(false, &consents);
        assert_eq!(reg_offline["online_mode"], false);
        let connectors = reg_offline["connectors"]
            .as_array()
            .expect("connectors array");
        for c in connectors {
            assert_eq!(
                c["consented"], false,
                "connector {} reported consented=true in offline mode",
                c["id"]
            );
        }

        let reg_online = super::connector_registry_json(true, &consents);
        assert_eq!(reg_online["online_mode"], true);
        let connectors_online = reg_online["connectors"]
            .as_array()
            .expect("connectors array");
        let sidecar_entry = connectors_online
            .iter()
            .find(|c| c["id"] == super::LEGACY_SIDECAR_STATUS_CONNECTOR_ID)
            .unwrap();
        assert_eq!(sidecar_entry["consented"], true);
        let guest_entry = connectors_online
            .iter()
            .find(|c| c["id"] == "cognitive_guest")
            .unwrap();
        assert_eq!(guest_entry["can_be_enabled"], true);
        assert_eq!(guest_entry["consented"], false);
    }

    #[test]
    fn async_deep_sleep_trigger_requires_workspace_permission_and_dispatches() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        // L1 Sandbox must be denied fail-closed
        assert!(super::dispatch_async_deep_sleep(1, Some(&tx)).is_err());
        assert!(rx.try_recv().is_err());

        // L2 without running engine fails cleanly
        assert!(super::dispatch_async_deep_sleep(2, None).is_err());

        // L2 with active engine dispatches StateCommand::AsyncDeepSleep
        super::dispatch_async_deep_sleep(2, Some(&tx))
            .expect("L2 workspace level should dispatch AsyncDeepSleep");
        assert!(matches!(
            rx.try_recv().unwrap(),
            blyskawica_core::state_manager::StateCommand::AsyncDeepSleep
        ));
    }
}
