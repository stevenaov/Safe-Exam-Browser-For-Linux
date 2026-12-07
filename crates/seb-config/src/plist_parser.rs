use crate::url_filter::{FilterAction, UrlFilterRule};
use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("el contenido plist no es válido: {0}")]
    InvalidPlist(#[from] plist::Error),
    #[error("la raíz del archivo .seb debe ser un diccionario plist")]
    RootNotDictionary,
    #[error("falta la clave obligatoria `startURL` o no es válida")]
    MissingStartUrl,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessRule {
    pub active: bool,
    pub executable: String,
    pub original_name: String,
    pub title: String,
    pub description: String,
    pub path: String,
    pub arguments: Vec<String>,
    pub autostart: bool,
    pub icon_in_taskbar: bool,
    pub run_in_background: bool,
    pub strong_kill: bool,
    pub os: i64,
}

impl ProcessRule {
    pub fn simple_prohibited(executable: &str, description: &str) -> Self {
        Self {
            active: true,
            executable: executable.to_string(),
            original_name: executable.to_string(),
            title: executable.to_string(),
            description: description.to_string(),
            path: String::new(),
            arguments: Vec::new(),
            autostart: false,
            icon_in_taskbar: false,
            run_in_background: false,
            strong_kill: false,
            os: 1,
        }
    }

    pub fn simple_permitted(title: &str, executable: &str, autostart: bool) -> Self {
        Self {
            active: true,
            executable: executable.to_string(),
            original_name: executable.to_string(),
            title: title.to_string(),
            description: title.to_string(),
            path: String::new(),
            arguments: Vec::new(),
            autostart,
            icon_in_taskbar: true,
            run_in_background: false,
            strong_kill: false,
            os: 1,
        }
    }

    pub fn display_title(&self) -> &str {
        if !self.title.trim().is_empty() {
            &self.title
        } else if !self.description.trim().is_empty() {
            &self.description
        } else {
            &self.executable
        }
    }
}

/// Propósito del archivo `.seb` (`sebConfigPurpose` en SEB oficial).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfigurationPurpose {
    /// 0 = Iniciar un examen (sesión temporal, no sobrescribe cliente)
    StartingExam = 0,
    /// 1 = Configurar cliente (guarda permanentemente en SebClientSettings.seb)
    ConfigureClient = 1,
}

impl ConfigurationPurpose {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::ConfigureClient,
            _ => Self::StartingExam,
        }
    }
}

/// Modo de ventana principal (`browserViewMode` en SEB oficial).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowserViewMode {
    /// 0 = Modo ventana (respeta ancho/alto/posición)
    Windowed = 0,
    /// 1 = Pantalla completa
    Fullscreen = 1,
}

impl BrowserViewMode {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Fullscreen,
            _ => Self::Windowed,
        }
    }
}

/// Posicionamiento horizontal de ventana (`mainBrowserWindowPositioning` / `newBrowserWindowByLinkPositioning`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowPosition {
    Left = 0,
    Center = 1,
    Right = 2,
}

impl WindowPosition {
    pub fn from_i64(v: i64) -> Self {
        match v {
            0 => Self::Left,
            2 => Self::Right,
            _ => Self::Center,
        }
    }
}

/// Política de visibilidad de URL en título/errores (`browserWindowShowURL` / `newBrowserWindowShowURL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowUrlPolicy {
    Never = 0,
    LoadError = 1,
    BeforeTitle = 2,
    Always = 3,
}

impl WindowUrlPolicy {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::LoadError,
            2 => Self::BeforeTitle,
            3 => Self::Always,
            _ => Self::Never,
        }
    }

    pub fn can_show_on_error(self) -> bool {
        matches!(self, Self::LoadError | Self::BeforeTitle | Self::Always)
    }
}

/// Ajustes por ventana de navegador (Ventana Principal y Ventanas Adicionales).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserWindowSettings {
    pub allow_address_bar: bool,
    pub allow_navigation: bool,
    pub allow_reload: bool,
    pub show_reload_warning: bool,
    pub url_policy: WindowUrlPolicy,
    pub width: String,
    pub height: String,
    pub position: WindowPosition,
}

impl BrowserWindowSettings {
    pub fn default_main() -> Self {
        Self {
            allow_address_bar: false,
            allow_navigation: false,
            allow_reload: true,
            show_reload_warning: true,
            url_policy: WindowUrlPolicy::Never,
            width: "100%".into(),
            height: "100%".into(),
            position: WindowPosition::Center,
        }
    }

    pub fn default_additional() -> Self {
        Self {
            allow_address_bar: false,
            allow_navigation: true,
            allow_reload: true,
            show_reload_warning: false,
            url_policy: WindowUrlPolicy::Never,
            width: "50%".into(),
            height: "100%".into(),
            position: WindowPosition::Right,
        }
    }

    /// Calcula el tamaño en píxeles a partir de un valor porcentual (`"50%"`) o absoluto (`"1000"`).
    pub fn resolve_dimension(spec: &str, screen_px: i32, fallback: i32) -> i32 {
        let trimmed = spec.trim();
        if let Some(pct_str) = trimmed.strip_suffix('%') {
            if let Ok(pct) = pct_str.trim().parse::<i32>() {
                if pct > 0 {
                    return ((screen_px as i64 * pct.clamp(10, 100) as i64) / 100) as i32;
                }
            }
        } else if let Ok(abs) = trimmed.parse::<i32>() {
            if abs > 0 {
                return abs.min(screen_px).max(320);
            }
        }
        fallback
    }
}

/// Políticas de ventanas emergentes (`newBrowserWindowByLinkPolicy` en SEB oficial).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopupPolicy {
    /// 0 = Bloquear enlaces que abren nueva ventana
    Block = 0,
    /// 1 = Abrir en la misma ventana
    OpenInSameWindow = 1,
    /// 2 = Abrir en una ventana adicional de SEB
    OpenInNewWindow = 2,
}

impl PopupPolicy {
    pub fn from_i64(v: i64) -> Self {
        match v {
            0 => Self::Block,
            1 => Self::OpenInSameWindow,
            _ => Self::OpenInNewWindow,
        }
    }
}

/// Configuración de audio (`Keys.Audio` + `audioControlEnabled`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioConfig {
    pub control_enabled: bool,
    pub mute_audio: bool,
    pub set_initial_volume: bool,
    pub initial_volume: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            control_enabled: true,
            mute_audio: false,
            set_initial_volume: false,
            initial_volume: 25,
        }
    }
}

/// Teclas controladas individualmente (`Keys.Keyboard` en SEB oficial).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookedKeys {
    pub enable_esc: bool,
    pub enable_alt_tab: bool,
    pub enable_alt_esc: bool,
    pub enable_alt_f4: bool,
    pub enable_ctrl_esc: bool,
    pub enable_print_screen: bool,
    pub enable_start_menu: bool,
    pub enable_f1: bool,
    pub enable_f2: bool,
    pub enable_f3: bool,
    pub enable_f4: bool,
    pub enable_f5: bool,
    pub enable_f6: bool,
    pub enable_f7: bool,
    pub enable_f8: bool,
    pub enable_f9: bool,
    pub enable_f10: bool,
    pub enable_f11: bool,
    pub enable_f12: bool,
}

impl Default for HookedKeys {
    fn default() -> Self {
        // Valores por defecto idénticos a `DataValues.cs` en SEB Windows 3.x.
        Self {
            enable_esc: true,
            enable_alt_tab: true,
            enable_alt_esc: false,
            enable_alt_f4: false,
            enable_ctrl_esc: false,
            enable_print_screen: false,
            enable_start_menu: false,
            enable_f1: true,
            enable_f2: true,
            enable_f3: true,
            enable_f4: true,
            enable_f5: true,
            enable_f6: true,
            enable_f7: true,
            enable_f8: true,
            enable_f9: true,
            enable_f10: true,
            enable_f11: true,
            enable_f12: true,
        }
    }
}

/// Configuración de Proxy (`Keys.Browser.Proxy` en SEB oficial).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProxyConfig {
    /// 0 = Usar proxy del sistema, 1 = Usar proxy personalizado de SEB
    pub policy: i64,
    pub http_enable: bool,
    pub http_host: String,
    pub http_port: u16,
    pub https_enable: bool,
    pub https_host: String,
    pub https_port: u16,
    pub socks_enable: bool,
    pub socks_host: String,
    pub socks_port: u16,
    pub bypass_list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SebConfig {
    // === General & Config File ===
    pub config_purpose: ConfigurationPurpose,
    pub keep_client_config_encryption: bool,
    pub start_url: String,
    pub use_start_url_query: bool,
    pub quit_url: Option<String>,
    pub quit_url_confirm: bool,
    pub reset_on_quit_url: bool,
    pub restart_exam_url: Option<String>,
    pub restart_exam_use_start_url: bool,
    pub restart_exam_password_protected: bool,
    pub restart_exam_text: String,
    pub allow_quit: bool,
    pub allow_reconfiguration: bool,
    pub reconfiguration_url: Option<String>,
    pub hashed_quit_password: Option<String>,
    pub hashed_admin_password: Option<String>,

    // === User Interface, Taskbar & Action Center ===
    pub show_taskbar: bool,
    pub taskbar_height: u32,
    pub show_side_menu: bool,
    pub touch_optimized: bool,
    pub show_time: bool,
    pub show_reload_button: bool,
    pub show_input_language: bool,
    pub show_wlan_control: bool,
    pub allow_application_log: bool,
    pub show_application_log_button: bool,
    pub show_verificator_button: bool,
    pub enable_browser_toolbar: bool,
    pub lock_screen_color: String,
    pub audio: AudioConfig,
    pub battery_threshold_low: f64,
    pub battery_threshold_critical: f64,

    // === Browser (Main & Additional Windows + Features) ===
    pub enable_seb_browser: bool,
    pub browser_view_mode: BrowserViewMode,
    pub main_window: BrowserWindowSettings,
    pub additional_window: BrowserWindowSettings,
    pub window_title_suffix: String,
    pub user_agent_mode_desktop: i64,
    pub custom_user_agent_desktop: String,
    pub user_agent_suffix: String,
    pub allow_find: bool,
    pub enable_zoom_page: bool,
    pub allow_developer_console: bool,
    pub allow_print: bool,
    pub allow_spell_check: bool,
    pub enable_right_mouse: bool,
    pub enable_middle_mouse: bool,
    pub allow_video_capture: bool,
    pub allow_audio_capture: bool,
    pub delete_cache_on_shutdown: bool,
    pub delete_cookies_on_startup: bool,
    pub delete_cookies_on_shutdown: bool,
    pub popup_policy: PopupPolicy,
    pub popup_block_foreign_host: bool,

    // === Down/Uploads ===
    pub allow_downloads: bool,
    pub allow_uploads: bool,
    pub allow_custom_down_upload_location: bool,
    pub show_file_system_element_path: bool,
    pub download_directory: String,
    pub use_temp_down_upload_dir: bool,
    pub download_pdf_files: bool,
    pub allow_pdf_reader_toolbar: bool,
    pub allow_config_downloads: bool,

    // === Security, Display, System & Hooked Keys ===
    pub allow_virtual_machine: bool,
    pub allow_display_mirroring: bool,
    pub allowed_displays_max_number: u32,
    pub internal_display_only: bool,
    pub ignore_display_error: bool,
    pub display_always_on: bool,
    pub system_always_on: bool,
    pub allow_window_capture: bool,
    pub disable_session_change_lock_screen: bool,
    pub allow_sticky_keys: bool,
    pub clipboard_policy: i64,
    pub hooked_keys: HookedKeys,

    // === Network: URL Filter & Proxies ===
    pub enable_url_filter: bool,
    pub enable_content_filter: bool,
    pub url_filter_rules: Vec<UrlFilterRule>,
    pub proxy: ProxyConfig,

    // === Applications ===
    pub prohibited_processes: Vec<ProcessRule>,
    pub permitted_processes: Vec<ProcessRule>,

    // === Exam / Config Key ===
    pub send_config_key: bool,
    pub config_key: String,
}

impl SebConfig {
    /// Regla oficial de `SecurityDataMapper.cs`: el botón de log en la barra de tareas
    /// solo se muestra si `allowApplicationLog == true` y `showApplicationLogButton == true`.
    pub fn show_log_in_taskbar(&self) -> bool {
        self.allow_application_log && self.show_application_log_button
    }

    /// Regla oficial de `SecurityDataMapper.cs`: el acceso al log en Action Center
    /// solo se muestra si `allowApplicationLog == true`.
    pub fn show_log_in_action_center(&self) -> bool {
        self.allow_application_log
    }

    /// Indica si la ventana principal debe mostrar el botón Inicio/Reiniciar examen.
    pub fn show_home_button(&self) -> bool {
        self.restart_exam_use_start_url || self.restart_exam_url.is_some()
    }

    /// Calcula el User-Agent efectivo según la configuración de SEB.
    pub fn effective_user_agent(&self) -> String {
        let base = if self.user_agent_mode_desktop == 1
            && !self.custom_user_agent_desktop.trim().is_empty()
        {
            self.custom_user_agent_desktop.trim().to_string()
        } else {
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) SEB-Linux/0.4.0"
                .to_string()
        };

        let suffix = self.user_agent_suffix.trim();
        if suffix.is_empty() {
            base
        } else {
            format!("{base} {suffix}")
        }
    }

    pub fn parse_plist_bytes(bytes: &[u8]) -> Result<Self, ParseError> {
        let value = plist::from_bytes::<Value>(bytes)?;
        let dict = value.as_dictionary().ok_or(ParseError::RootNotDictionary)?;
        Self::from_dictionary(dict)
    }

    pub fn from_dictionary(dict: &Dictionary) -> Result<Self, ParseError> {
        let start_url = get_string(dict, "startURL")
            .filter(|s| !s.trim().is_empty())
            .ok_or(ParseError::MissingStartUrl)?;

        let config_key = crate::config_key::compute_config_key(dict);

        let hooked_keys = HookedKeys {
            enable_esc: get_bool(dict, "enableEsc", true),
            enable_alt_tab: get_bool(dict, "enableAltTab", true),
            enable_alt_esc: get_bool(dict, "enableAltEsc", false),
            enable_alt_f4: get_bool(dict, "enableAltF4", false),
            enable_ctrl_esc: get_bool(dict, "enableCtrlEsc", false),
            enable_print_screen: get_bool(dict, "enablePrintScreen", false),
            enable_start_menu: get_bool(dict, "enableStartMenu", false),
            enable_f1: get_bool(dict, "enableF1", true),
            enable_f2: get_bool(dict, "enableF2", true),
            enable_f3: get_bool(dict, "enableF3", true),
            enable_f4: get_bool(dict, "enableF4", true),
            enable_f5: get_bool(dict, "enableF5", true),
            enable_f6: get_bool(dict, "enableF6", true),
            enable_f7: get_bool(dict, "enableF7", true),
            enable_f8: get_bool(dict, "enableF8", true),
            enable_f9: get_bool(dict, "enableF9", true),
            enable_f10: get_bool(dict, "enableF10", true),
            enable_f11: get_bool(dict, "enableF11", true),
            enable_f12: get_bool(dict, "enableF12", true),
        };

        let audio = AudioConfig {
            control_enabled: get_bool(dict, "audioControlEnabled", true),
            mute_audio: get_bool(dict, "audioMute", false),
            set_initial_volume: get_bool(dict, "audioSetVolumeLevel", false),
            initial_volume: get_u32(dict, "audioVolumeLevel", 25).min(100),
        };

        let main_window = BrowserWindowSettings {
            allow_address_bar: get_bool(dict, "browserWindowAllowAddressBar", false),
            allow_navigation: get_bool(dict, "allowBrowsingBackForward", false),
            allow_reload: get_bool(dict, "browserWindowAllowReload", true),
            show_reload_warning: get_bool(dict, "showReloadWarning", true),
            url_policy: WindowUrlPolicy::from_i64(get_i64(dict, "browserWindowShowURL", 0)),
            width: get_string(dict, "mainBrowserWindowWidth")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "100%".into()),
            height: get_string(dict, "mainBrowserWindowHeight")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "100%".into()),
            position: WindowPosition::from_i64(get_i64(dict, "mainBrowserWindowPositioning", 1)),
        };

        let additional_window = BrowserWindowSettings {
            allow_address_bar: get_bool(dict, "newBrowserWindowAllowAddressBar", false),
            allow_navigation: get_bool(dict, "newBrowserWindowNavigation", true),
            allow_reload: get_bool(dict, "newBrowserWindowAllowReload", true),
            show_reload_warning: get_bool(dict, "newBrowserWindowShowReloadWarning", false),
            url_policy: WindowUrlPolicy::from_i64(get_i64(dict, "newBrowserWindowShowURL", 0)),
            width: get_string(dict, "newBrowserWindowByLinkWidth")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "50%".into()),
            height: get_string(dict, "newBrowserWindowByLinkHeight")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "100%".into()),
            position: WindowPosition::from_i64(get_i64(dict, "newBrowserWindowByLinkPositioning", 2)),
        };

        let proxy = parse_proxy(dict);

        Ok(Self {
            config_purpose: ConfigurationPurpose::from_i64(get_i64(dict, "sebConfigPurpose", 0)),
            keep_client_config_encryption: get_bool(dict, "clientConfigKeepEncryption", true),
            start_url,
            use_start_url_query: get_bool(dict, "startURLAppendQueryParameter", false),
            quit_url: get_string(dict, "quitURL").filter(|s| !s.trim().is_empty()),
            quit_url_confirm: get_bool(dict, "quitURLConfirm", true),
            reset_on_quit_url: get_bool(dict, "quitURLRestart", false),
            restart_exam_url: get_string(dict, "restartExamURL").filter(|s| !s.trim().is_empty()),
            restart_exam_use_start_url: get_bool(dict, "restartExamUseStartURL", false),
            restart_exam_password_protected: get_bool(dict, "restartExamPasswordProtected", false),
            restart_exam_text: get_string(dict, "restartExamText").unwrap_or_default(),
            allow_quit: get_bool(dict, "allowQuit", true),
            allow_reconfiguration: get_bool(dict, "examSessionReconfigureAllow", false),
            reconfiguration_url: get_string(dict, "examSessionReconfigureConfigURL")
                .filter(|s| !s.trim().is_empty()),
            hashed_quit_password: get_string(dict, "hashedQuitPassword")
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_ascii_lowercase()),
            hashed_admin_password: get_string(dict, "hashedAdminPassword")
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_ascii_lowercase()),

            show_taskbar: get_bool(dict, "showTaskBar", true),
            taskbar_height: get_u32(dict, "taskBarHeight", 40).clamp(32, 80),
            show_side_menu: get_bool(dict, "showSideMenu", true),
            touch_optimized: get_bool(dict, "touchOptimized", false),
            show_time: get_bool(dict, "showTime", true),
            show_reload_button: get_bool(dict, "showReloadButton", true),
            show_input_language: get_bool(dict, "showInputLanguage", true),
            show_wlan_control: get_bool(dict, "allowWlan", false),
            allow_application_log: get_bool(dict, "allowApplicationLog", false),
            show_application_log_button: get_bool(dict, "showApplicationLogButton", false),
            show_verificator_button: get_bool(dict, "showQRVerifyButton", false),
            enable_browser_toolbar: get_bool(dict, "enableBrowserWindowToolbar", false),
            lock_screen_color: get_string(dict, "lockScreenBackgroundColor")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "#b91c1c".into()),
            audio,
            battery_threshold_low: get_f64(dict, "batteryChargeThresholdLow", 0.2).clamp(0.05, 0.5),
            battery_threshold_critical: get_f64(dict, "batteryChargeThresholdCritical", 0.1)
                .clamp(0.02, 0.3),

            enable_seb_browser: get_bool(dict, "enableSebBrowser", true),
            browser_view_mode: BrowserViewMode::from_i64(get_i64(dict, "browserViewMode", 0)),
            main_window,
            additional_window,
            window_title_suffix: get_string(dict, "browserWindowTitleSuffix").unwrap_or_default(),
            user_agent_mode_desktop: get_i64(dict, "browserUserAgentWinDesktopMode", 0),
            custom_user_agent_desktop: get_string(dict, "browserUserAgentWinDesktopModeCustom")
                .unwrap_or_default(),
            user_agent_suffix: get_string(dict, "browserUserAgent").unwrap_or_default(),
            allow_find: get_bool(dict, "allowFind", true),
            enable_zoom_page: get_bool(dict, "enableZoomPage", true),
            allow_developer_console: get_bool(dict, "allowDeveloperConsole", false),
            allow_print: get_bool(dict, "allowPrint", false),
            allow_spell_check: get_bool(dict, "allowSpellCheck", false),
            enable_right_mouse: get_bool(dict, "enableRightMouse", true),
            enable_middle_mouse: get_bool(dict, "enableMiddleMouse", false),
            allow_video_capture: get_bool(dict, "allowVideoCapture", true),
            allow_audio_capture: get_bool(dict, "allowAudioCapture", true),
            delete_cache_on_shutdown: get_bool(dict, "removeBrowserProfile", true),
            delete_cookies_on_startup: get_bool(dict, "examSessionClearCookiesOnStart", true),
            delete_cookies_on_shutdown: get_bool(dict, "examSessionClearCookiesOnEnd", true),
            popup_policy: PopupPolicy::from_i64(get_i64(dict, "newBrowserWindowByLinkPolicy", 2)),
            popup_block_foreign_host: get_bool(dict, "newBrowserWindowByLinkBlockForeign", false),

            allow_downloads: get_bool(dict, "allowDownloads", true),
            allow_uploads: get_bool(dict, "allowUploads", false),
            allow_custom_down_upload_location: get_bool(dict, "allowCustomDownUploadLocation", false),
            show_file_system_element_path: get_bool(dict, "browserShowFileSystemElementPath", true),
            download_directory: get_string(dict, "downloadDirectoryWin")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "/tmp/seb-downloads".into()),
            use_temp_down_upload_dir: get_bool(dict, "useTemporaryDownUploadDirectory", false),
            download_pdf_files: get_bool(dict, "downloadPDFFiles", false),
            allow_pdf_reader_toolbar: get_bool(dict, "allowPDFReaderToolbar", false),
            allow_config_downloads: get_bool(dict, "downloadAndOpenSebConfig", true),

            allow_virtual_machine: get_bool(dict, "allowVirtualMachine", false),
            allow_display_mirroring: get_bool(dict, "allowDisplayMirroring", false),
            allowed_displays_max_number: get_u32(dict, "allowedDisplaysMaxNumber", 1),
            internal_display_only: get_bool(dict, "allowedDisplayBuiltinEnforce", false),
            ignore_display_error: get_bool(dict, "allowedDisplaysIgnoreFailure", false),
            display_always_on: get_bool(dict, "displayAlwaysOn", true),
            system_always_on: get_bool(dict, "systemAlwaysOn", true),
            allow_window_capture: get_bool(dict, "allowScreenSharing", false),
            disable_session_change_lock_screen: get_bool(
                dict,
                "disableSessionChangeLockScreen",
                false,
            ),
            allow_sticky_keys: get_bool(dict, "allowStickyKeys", false),
            clipboard_policy: get_i64(dict, "clipboardPolicy", 2),
            hooked_keys,

            enable_url_filter: get_bool(dict, "URLFilterEnable", false),
            enable_content_filter: get_bool(dict, "URLFilterEnableContentFilter", false),
            url_filter_rules: parse_url_filter_rules(dict),
            proxy,

            prohibited_processes: parse_process_rules(dict, "prohibitedProcesses"),
            permitted_processes: parse_process_rules(dict, "permittedProcesses"),

            send_config_key: get_bool(dict, "sendBrowserExamKey", false),
            config_key,
        })
    }

    pub fn to_dictionary(&self) -> Dictionary {
        let mut root = Dictionary::new();
        root.insert("originatorVersion".into(), Value::String("SEB-Linux 0.4.0".into()));
        root.insert(
            "sebConfigPurpose".into(),
            Value::Integer((self.config_purpose as i64).into()),
        );
        root.insert(
            "clientConfigKeepEncryption".into(),
            Value::Boolean(self.keep_client_config_encryption),
        );
        root.insert("startURL".into(), Value::String(self.start_url.clone()));
        root.insert(
            "startURLAppendQueryParameter".into(),
            Value::Boolean(self.use_start_url_query),
        );
        insert_opt_str(&mut root, "quitURL", &self.quit_url);
        root.insert("quitURLConfirm".into(), Value::Boolean(self.quit_url_confirm));
        root.insert("quitURLRestart".into(), Value::Boolean(self.reset_on_quit_url));
        insert_opt_str(&mut root, "restartExamURL", &self.restart_exam_url);
        root.insert(
            "restartExamUseStartURL".into(),
            Value::Boolean(self.restart_exam_use_start_url),
        );
        root.insert(
            "restartExamPasswordProtected".into(),
            Value::Boolean(self.restart_exam_password_protected),
        );
        if !self.restart_exam_text.is_empty() {
            root.insert(
                "restartExamText".into(),
                Value::String(self.restart_exam_text.clone()),
            );
        }
        root.insert("allowQuit".into(), Value::Boolean(self.allow_quit));
        root.insert(
            "examSessionReconfigureAllow".into(),
            Value::Boolean(self.allow_reconfiguration),
        );
        insert_opt_str(
            &mut root,
            "examSessionReconfigureConfigURL",
            &self.reconfiguration_url,
        );
        insert_opt_str(&mut root, "hashedQuitPassword", &self.hashed_quit_password);
        insert_opt_str(&mut root, "hashedAdminPassword", &self.hashed_admin_password);

        // User Interface & Audio
        root.insert("showTaskBar".into(), Value::Boolean(self.show_taskbar));
        root.insert(
            "taskBarHeight".into(),
            Value::Integer((self.taskbar_height as u64).into()),
        );
        root.insert("showSideMenu".into(), Value::Boolean(self.show_side_menu));
        root.insert("touchOptimized".into(), Value::Boolean(self.touch_optimized));
        root.insert("showTime".into(), Value::Boolean(self.show_time));
        root.insert(
            "showReloadButton".into(),
            Value::Boolean(self.show_reload_button),
        );
        root.insert(
            "showInputLanguage".into(),
            Value::Boolean(self.show_input_language),
        );
        root.insert("allowWlan".into(), Value::Boolean(self.show_wlan_control));
        root.insert(
            "allowApplicationLog".into(),
            Value::Boolean(self.allow_application_log),
        );
        root.insert(
            "showApplicationLogButton".into(),
            Value::Boolean(self.show_application_log_button),
        );
        root.insert(
            "showQRVerifyButton".into(),
            Value::Boolean(self.show_verificator_button),
        );
        root.insert(
            "enableBrowserWindowToolbar".into(),
            Value::Boolean(self.enable_browser_toolbar),
        );
        root.insert(
            "lockScreenBackgroundColor".into(),
            Value::String(self.lock_screen_color.clone()),
        );
        root.insert(
            "audioControlEnabled".into(),
            Value::Boolean(self.audio.control_enabled),
        );
        root.insert("audioMute".into(), Value::Boolean(self.audio.mute_audio));
        root.insert(
            "audioSetVolumeLevel".into(),
            Value::Boolean(self.audio.set_initial_volume),
        );
        root.insert(
            "audioVolumeLevel".into(),
            Value::Integer((self.audio.initial_volume as u64).into()),
        );
        root.insert(
            "batteryChargeThresholdLow".into(),
            Value::Real(self.battery_threshold_low),
        );
        root.insert(
            "batteryChargeThresholdCritical".into(),
            Value::Real(self.battery_threshold_critical),
        );

        // Browser & Windows
        root.insert(
            "enableSebBrowser".into(),
            Value::Boolean(self.enable_seb_browser),
        );
        root.insert(
            "browserViewMode".into(),
            Value::Integer((self.browser_view_mode as i64).into()),
        );

        // Main Window
        root.insert(
            "browserWindowAllowAddressBar".into(),
            Value::Boolean(self.main_window.allow_address_bar),
        );
        root.insert(
            "allowBrowsingBackForward".into(),
            Value::Boolean(self.main_window.allow_navigation),
        );
        root.insert(
            "browserWindowAllowReload".into(),
            Value::Boolean(self.main_window.allow_reload),
        );
        root.insert(
            "showReloadWarning".into(),
            Value::Boolean(self.main_window.show_reload_warning),
        );
        root.insert(
            "browserWindowShowURL".into(),
            Value::Integer((self.main_window.url_policy as i64).into()),
        );
        root.insert(
            "mainBrowserWindowWidth".into(),
            Value::String(self.main_window.width.clone()),
        );
        root.insert(
            "mainBrowserWindowHeight".into(),
            Value::String(self.main_window.height.clone()),
        );
        root.insert(
            "mainBrowserWindowPositioning".into(),
            Value::Integer((self.main_window.position as i64).into()),
        );

        // Additional Window
        root.insert(
            "newBrowserWindowAllowAddressBar".into(),
            Value::Boolean(self.additional_window.allow_address_bar),
        );
        root.insert(
            "newBrowserWindowNavigation".into(),
            Value::Boolean(self.additional_window.allow_navigation),
        );
        root.insert(
            "newBrowserWindowAllowReload".into(),
            Value::Boolean(self.additional_window.allow_reload),
        );
        root.insert(
            "newBrowserWindowShowReloadWarning".into(),
            Value::Boolean(self.additional_window.show_reload_warning),
        );
        root.insert(
            "newBrowserWindowShowURL".into(),
            Value::Integer((self.additional_window.url_policy as i64).into()),
        );
        root.insert(
            "newBrowserWindowByLinkWidth".into(),
            Value::String(self.additional_window.width.clone()),
        );
        root.insert(
            "newBrowserWindowByLinkHeight".into(),
            Value::String(self.additional_window.height.clone()),
        );
        root.insert(
            "newBrowserWindowByLinkPositioning".into(),
            Value::Integer((self.additional_window.position as i64).into()),
        );

        if !self.window_title_suffix.is_empty() {
            root.insert(
                "browserWindowTitleSuffix".into(),
                Value::String(self.window_title_suffix.clone()),
            );
        }
        root.insert(
            "browserUserAgentWinDesktopMode".into(),
            Value::Integer(self.user_agent_mode_desktop.into()),
        );
        if !self.custom_user_agent_desktop.is_empty() {
            root.insert(
                "browserUserAgentWinDesktopModeCustom".into(),
                Value::String(self.custom_user_agent_desktop.clone()),
            );
        }
        if !self.user_agent_suffix.is_empty() {
            root.insert(
                "browserUserAgent".into(),
                Value::String(self.user_agent_suffix.clone()),
            );
        }
        root.insert("allowFind".into(), Value::Boolean(self.allow_find));
        root.insert(
            "enableZoomPage".into(),
            Value::Boolean(self.enable_zoom_page),
        );
        root.insert(
            "allowDeveloperConsole".into(),
            Value::Boolean(self.allow_developer_console),
        );
        root.insert("allowPrint".into(), Value::Boolean(self.allow_print));
        root.insert(
            "allowSpellCheck".into(),
            Value::Boolean(self.allow_spell_check),
        );
        root.insert(
            "enableRightMouse".into(),
            Value::Boolean(self.enable_right_mouse),
        );
        root.insert(
            "enableMiddleMouse".into(),
            Value::Boolean(self.enable_middle_mouse),
        );
        root.insert(
            "allowVideoCapture".into(),
            Value::Boolean(self.allow_video_capture),
        );
        root.insert(
            "allowAudioCapture".into(),
            Value::Boolean(self.allow_audio_capture),
        );
        root.insert(
            "removeBrowserProfile".into(),
            Value::Boolean(self.delete_cache_on_shutdown),
        );
        root.insert(
            "examSessionClearCookiesOnStart".into(),
            Value::Boolean(self.delete_cookies_on_startup),
        );
        root.insert(
            "examSessionClearCookiesOnEnd".into(),
            Value::Boolean(self.delete_cookies_on_shutdown),
        );
        root.insert(
            "newBrowserWindowByLinkPolicy".into(),
            Value::Integer((self.popup_policy as i64).into()),
        );
        root.insert(
            "newBrowserWindowByLinkBlockForeign".into(),
            Value::Boolean(self.popup_block_foreign_host),
        );

        // Down/Uploads
        root.insert(
            "allowDownloads".into(),
            Value::Boolean(self.allow_downloads),
        );
        root.insert("allowUploads".into(), Value::Boolean(self.allow_uploads));
        root.insert(
            "allowCustomDownUploadLocation".into(),
            Value::Boolean(self.allow_custom_down_upload_location),
        );
        root.insert(
            "browserShowFileSystemElementPath".into(),
            Value::Boolean(self.show_file_system_element_path),
        );
        root.insert(
            "downloadDirectoryWin".into(),
            Value::String(self.download_directory.clone()),
        );
        root.insert(
            "useTemporaryDownUploadDirectory".into(),
            Value::Boolean(self.use_temp_down_upload_dir),
        );
        root.insert(
            "downloadPDFFiles".into(),
            Value::Boolean(self.download_pdf_files),
        );
        root.insert(
            "allowPDFReaderToolbar".into(),
            Value::Boolean(self.allow_pdf_reader_toolbar),
        );
        root.insert(
            "downloadAndOpenSebConfig".into(),
            Value::Boolean(self.allow_config_downloads),
        );

        // Security, Display & System
        root.insert(
            "allowVirtualMachine".into(),
            Value::Boolean(self.allow_virtual_machine),
        );
        root.insert(
            "allowDisplayMirroring".into(),
            Value::Boolean(self.allow_display_mirroring),
        );
        root.insert(
            "allowedDisplaysMaxNumber".into(),
            Value::Integer((self.allowed_displays_max_number as u64).into()),
        );
        root.insert(
            "allowedDisplayBuiltinEnforce".into(),
            Value::Boolean(self.internal_display_only),
        );
        root.insert(
            "allowedDisplaysIgnoreFailure".into(),
            Value::Boolean(self.ignore_display_error),
        );
        root.insert(
            "displayAlwaysOn".into(),
            Value::Boolean(self.display_always_on),
        );
        root.insert(
            "systemAlwaysOn".into(),
            Value::Boolean(self.system_always_on),
        );
        root.insert(
            "allowScreenSharing".into(),
            Value::Boolean(self.allow_window_capture),
        );
        root.insert(
            "disableSessionChangeLockScreen".into(),
            Value::Boolean(self.disable_session_change_lock_screen),
        );
        root.insert(
            "allowStickyKeys".into(),
            Value::Boolean(self.allow_sticky_keys),
        );
        root.insert(
            "clipboardPolicy".into(),
            Value::Integer(self.clipboard_policy.into()),
        );

        // Hooked Keys
        let hk = &self.hooked_keys;
        root.insert("enableEsc".into(), Value::Boolean(hk.enable_esc));
        root.insert("enableAltTab".into(), Value::Boolean(hk.enable_alt_tab));
        root.insert("enableAltEsc".into(), Value::Boolean(hk.enable_alt_esc));
        root.insert("enableAltF4".into(), Value::Boolean(hk.enable_alt_f4));
        root.insert("enableCtrlEsc".into(), Value::Boolean(hk.enable_ctrl_esc));
        root.insert(
            "enablePrintScreen".into(),
            Value::Boolean(hk.enable_print_screen),
        );
        root.insert(
            "enableStartMenu".into(),
            Value::Boolean(hk.enable_start_menu),
        );
        root.insert("enableF1".into(), Value::Boolean(hk.enable_f1));
        root.insert("enableF2".into(), Value::Boolean(hk.enable_f2));
        root.insert("enableF3".into(), Value::Boolean(hk.enable_f3));
        root.insert("enableF4".into(), Value::Boolean(hk.enable_f4));
        root.insert("enableF5".into(), Value::Boolean(hk.enable_f5));
        root.insert("enableF6".into(), Value::Boolean(hk.enable_f6));
        root.insert("enableF7".into(), Value::Boolean(hk.enable_f7));
        root.insert("enableF8".into(), Value::Boolean(hk.enable_f8));
        root.insert("enableF9".into(), Value::Boolean(hk.enable_f9));
        root.insert("enableF10".into(), Value::Boolean(hk.enable_f10));
        root.insert("enableF11".into(), Value::Boolean(hk.enable_f11));
        root.insert("enableF12".into(), Value::Boolean(hk.enable_f12));

        // Proxies
        root.insert(
            "proxySettingsPolicy".into(),
            Value::Integer(self.proxy.policy.into()),
        );
        let mut proxies = Dictionary::new();
        proxies.insert("HTTPEnable".into(), Value::Boolean(self.proxy.http_enable));
        proxies.insert(
            "HTTPProxy".into(),
            Value::String(self.proxy.http_host.clone()),
        );
        proxies.insert(
            "HTTPPort".into(),
            Value::Integer((self.proxy.http_port as u64).into()),
        );
        proxies.insert(
            "HTTPSEnable".into(),
            Value::Boolean(self.proxy.https_enable),
        );
        proxies.insert(
            "HTTPSProxy".into(),
            Value::String(self.proxy.https_host.clone()),
        );
        proxies.insert(
            "HTTPSPort".into(),
            Value::Integer((self.proxy.https_port as u64).into()),
        );
        proxies.insert(
            "SOCKSEnable".into(),
            Value::Boolean(self.proxy.socks_enable),
        );
        proxies.insert(
            "SOCKSProxy".into(),
            Value::String(self.proxy.socks_host.clone()),
        );
        proxies.insert(
            "SOCKSPort".into(),
            Value::Integer((self.proxy.socks_port as u64).into()),
        );
        proxies.insert(
            "ExceptionsList".into(),
            Value::Array(
                self.proxy
                    .bypass_list
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
        root.insert("proxies".into(), Value::Dictionary(proxies));

        // URL Filter
        root.insert(
            "URLFilterEnable".into(),
            Value::Boolean(self.enable_url_filter),
        );
        root.insert(
            "URLFilterEnableContentFilter".into(),
            Value::Boolean(self.enable_content_filter),
        );
        let url_rules: Vec<Value> = self
            .url_filter_rules
            .iter()
            .map(|r| {
                let mut d = Dictionary::new();
                d.insert("active".into(), Value::Boolean(r.active));
                d.insert(
                    "action".into(),
                    Value::Integer(if r.action == FilterAction::Allow { 1 } else { 0 }.into()),
                );
                d.insert("expression".into(), Value::String(r.expression.clone()));
                d.insert("regex".into(), Value::Boolean(r.regex));
                Value::Dictionary(d)
            })
            .collect();
        root.insert("URLFilterRules".into(), Value::Array(url_rules));

        // Applications
        root.insert(
            "prohibitedProcesses".into(),
            Value::Array(serialize_process_rules(&self.prohibited_processes)),
        );
        root.insert(
            "permittedProcesses".into(),
            Value::Array(serialize_process_rules(&self.permitted_processes)),
        );
        root.insert(
            "sendBrowserExamKey".into(),
            Value::Boolean(self.send_config_key),
        );

        root
    }

    pub fn refresh_config_key(&mut self) {
        let dict = self.to_dictionary();
        self.config_key = crate::config_key::compute_config_key(&dict);
    }

    pub fn verify_quit_password(&self, candidate: &str) -> bool {
        match &self.hashed_quit_password {
            None => self.allow_quit,
            Some(expected_hex) => sha256_hex(candidate) == *expected_hex,
        }
    }

    pub fn verify_admin_password(&self, candidate: &str) -> bool {
        match &self.hashed_admin_password {
            Some(expected_hex) => sha256_hex(candidate) == *expected_hex,
            None => self.verify_quit_password(candidate),
        }
    }

    pub fn build_sample_plist(start_url: &str, quit_password: Option<&str>) -> Dictionary {
        let origin_glob = format!("{}*", start_url.trim_end_matches('/'));
        let mut cfg = Self {
            config_purpose: ConfigurationPurpose::StartingExam,
            keep_client_config_encryption: true,
            start_url: start_url.to_string(),
            use_start_url_query: false,
            quit_url: None,
            quit_url_confirm: true,
            reset_on_quit_url: false,
            restart_exam_url: None,
            restart_exam_use_start_url: true,
            restart_exam_password_protected: false,
            restart_exam_text: String::new(),
            allow_quit: true,
            allow_reconfiguration: false,
            reconfiguration_url: None,
            hashed_quit_password: quit_password.map(sha256_hex),
            hashed_admin_password: None,
            show_taskbar: true,
            taskbar_height: 40,
            show_side_menu: true,
            touch_optimized: false,
            show_time: true,
            show_reload_button: true,
            show_input_language: true,
            show_wlan_control: true,
            allow_application_log: true,
            show_application_log_button: false,
            show_verificator_button: false,
            enable_browser_toolbar: true,
            lock_screen_color: "#b91c1c".into(),
            audio: AudioConfig::default(),
            battery_threshold_low: 0.2,
            battery_threshold_critical: 0.1,
            enable_seb_browser: true,
            browser_view_mode: BrowserViewMode::Windowed,
            main_window: BrowserWindowSettings::default_main(),
            additional_window: BrowserWindowSettings::default_additional(),
            window_title_suffix: String::new(),
            user_agent_mode_desktop: 0,
            custom_user_agent_desktop: String::new(),
            user_agent_suffix: String::new(),
            allow_find: true,
            enable_zoom_page: true,
            allow_developer_console: false,
            allow_print: false,
            allow_spell_check: false,
            enable_right_mouse: false,
            enable_middle_mouse: false,
            allow_video_capture: true,
            allow_audio_capture: true,
            delete_cache_on_shutdown: true,
            delete_cookies_on_startup: true,
            delete_cookies_on_shutdown: true,
            popup_policy: PopupPolicy::OpenInNewWindow,
            popup_block_foreign_host: true,
            allow_downloads: false,
            allow_uploads: true,
            allow_custom_down_upload_location: false,
            show_file_system_element_path: true,
            download_directory: "/tmp/seb-downloads".into(),
            use_temp_down_upload_dir: true,
            download_pdf_files: false,
            allow_pdf_reader_toolbar: false,
            allow_config_downloads: true,
            allow_virtual_machine: false,
            allow_display_mirroring: false,
            allowed_displays_max_number: 1,
            internal_display_only: false,
            ignore_display_error: false,
            display_always_on: true,
            system_always_on: true,
            allow_window_capture: false,
            disable_session_change_lock_screen: false,
            allow_sticky_keys: false,
            clipboard_policy: 2,
            hooked_keys: HookedKeys::default(),
            enable_url_filter: true,
            enable_content_filter: false,
            url_filter_rules: vec![UrlFilterRule {
                active: true,
                action: FilterAction::Allow,
                expression: origin_glob,
                regex: false,
            }],
            proxy: ProxyConfig::default(),
            prohibited_processes: vec![
                ProcessRule::simple_prohibited("obs", "OBS Studio"),
                ProcessRule::simple_prohibited("discord", "Discord"),
                ProcessRule::simple_prohibited("telegram-desktop", "Telegram"),
                ProcessRule::simple_prohibited("flameshot", "Flameshot"),
                ProcessRule::simple_prohibited("spectacle", "Spectacle"),
            ],
            permitted_processes: vec![ProcessRule::simple_permitted(
                "Calculadora",
                "gnome-calculator",
                false,
            )],
            send_config_key: true,
            config_key: String::new(),
        };
        cfg.refresh_config_key();
        cfg.to_dictionary()
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

fn insert_opt_str(dict: &mut Dictionary, key: &str, value: &Option<String>) {
    if let Some(ref s) = value {
        if !s.trim().is_empty() {
            dict.insert(key.into(), Value::String(s.clone()));
        }
    }
}

fn get_string(dict: &Dictionary, key: &str) -> Option<String> {
    dict.get(key)
        .and_then(|v| v.as_string())
        .map(|s| s.to_string())
}

fn get_bool(dict: &Dictionary, key: &str, default: bool) -> bool {
    dict.get(key).and_then(|v| v.as_boolean()).unwrap_or(default)
}

fn get_u32(dict: &Dictionary, key: &str, default: u32) -> u32 {
    dict.get(key)
        .and_then(|v| v.as_unsigned_integer())
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(default)
}

fn get_i64(dict: &Dictionary, key: &str, default: i64) -> i64 {
    dict.get(key)
        .and_then(|v| v.as_signed_integer())
        .unwrap_or(default)
}

fn get_f64(dict: &Dictionary, key: &str, default: f64) -> f64 {
    dict.get(key)
        .and_then(|v| {
            v.as_real()
                .or_else(|| v.as_signed_integer().map(|n| n as f64))
        })
        .unwrap_or(default)
}

fn parse_proxy(dict: &Dictionary) -> ProxyConfig {
    let policy = get_i64(dict, "proxySettingsPolicy", 0);
    let Some(p) = dict.get("proxies").and_then(|v| v.as_dictionary()) else {
        return ProxyConfig {
            policy,
            ..Default::default()
        };
    };

    let bypass_list = p
        .get("ExceptionsList")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_string().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    ProxyConfig {
        policy,
        http_enable: get_bool(p, "HTTPEnable", false),
        http_host: get_string(p, "HTTPProxy").unwrap_or_default(),
        http_port: get_u32(p, "HTTPPort", 8080) as u16,
        https_enable: get_bool(p, "HTTPSEnable", false),
        https_host: get_string(p, "HTTPSProxy").unwrap_or_default(),
        https_port: get_u32(p, "HTTPSPort", 8080) as u16,
        socks_enable: get_bool(p, "SOCKSEnable", false),
        socks_host: get_string(p, "SOCKSProxy").unwrap_or_default(),
        socks_port: get_u32(p, "SOCKSPort", 1080) as u16,
        bypass_list,
    }
}

fn parse_url_filter_rules(dict: &Dictionary) -> Vec<UrlFilterRule> {
    let Some(arr) = dict.get("URLFilterRules").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| item.as_dictionary())
        .map(|d| {
            let action_num = d
                .get("action")
                .and_then(|v| v.as_signed_integer())
                .unwrap_or(0);
            UrlFilterRule {
                active: get_bool(d, "active", true),
                action: if action_num == 1 {
                    FilterAction::Allow
                } else {
                    FilterAction::Block
                },
                expression: get_string(d, "expression").unwrap_or_default(),
                regex: get_bool(d, "regex", false),
            }
        })
        .collect()
}

fn parse_process_rules(dict: &Dictionary, key: &str) -> Vec<ProcessRule> {
    let Some(arr) = dict.get(key).and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| item.as_dictionary())
        .filter_map(|d| {
            let executable = get_string(d, "executable").unwrap_or_default();
            let original_name = get_string(d, "originalName").unwrap_or_default();
            if executable.trim().is_empty() && original_name.trim().is_empty() {
                return None;
            }
            let arguments = d
                .get("arguments")
                .and_then(|v| v.as_array())
                .map(|args| {
                    args.iter()
                        .filter_map(|item| item.as_dictionary())
                        .filter(|ad| get_bool(ad, "active", true))
                        .filter_map(|ad| get_string(ad, "argument"))
                        .collect()
                })
                .unwrap_or_default();

            Some(ProcessRule {
                active: get_bool(d, "active", true),
                executable,
                original_name,
                title: get_string(d, "title").unwrap_or_default(),
                description: get_string(d, "description").unwrap_or_default(),
                path: get_string(d, "path").unwrap_or_default(),
                arguments,
                autostart: get_bool(d, "autostart", false),
                icon_in_taskbar: get_bool(d, "iconInTaskbar", true),
                run_in_background: get_bool(d, "runInBackground", false),
                strong_kill: get_bool(d, "strongKill", false),
                os: get_i64(d, "os", 1),
            })
        })
        .collect()
}

fn serialize_process_rules(rules: &[ProcessRule]) -> Vec<Value> {
    rules
        .iter()
        .map(|r| {
            let mut d = Dictionary::new();
            d.insert("active".into(), Value::Boolean(r.active));
            d.insert("executable".into(), Value::String(r.executable.clone()));
            d.insert(
                "originalName".into(),
                Value::String(r.original_name.clone()),
            );
            d.insert("title".into(), Value::String(r.title.clone()));
            d.insert("description".into(), Value::String(r.description.clone()));
            d.insert("path".into(), Value::String(r.path.clone()));
            d.insert("autostart".into(), Value::Boolean(r.autostart));
            d.insert("iconInTaskbar".into(), Value::Boolean(r.icon_in_taskbar));
            d.insert("runInBackground".into(), Value::Boolean(r.run_in_background));
            d.insert("strongKill".into(), Value::Boolean(r.strong_kill));
            d.insert("os".into(), Value::Integer(r.os.into()));
            let args: Vec<Value> = r
                .arguments
                .iter()
                .map(|a| {
                    let mut ad = Dictionary::new();
                    ad.insert("active".into(), Value::Boolean(true));
                    ad.insert("argument".into(), Value::String(a.clone()));
                    Value::Dictionary(ad)
                })
                .collect();
            d.insert("arguments".into(), Value::Array(args));
            Value::Dictionary(d)
        })
        .collect()
}
