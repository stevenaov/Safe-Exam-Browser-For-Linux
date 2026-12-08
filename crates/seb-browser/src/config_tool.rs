use crate::{client_settings, config_source::load_local};
use anyhow::{anyhow, Result};
use gtk::prelude::*;
use seb_config::{
    encode_config, encode_config_for_certificate, save_seb_file, sha256_hex, AudioConfig, BrowserViewMode, BrowserWindowSettings,
    ConfigurationPurpose, FilterAction, HookedKeys, PopupPolicy, ProcessRule,
    ProxyConfig, SebConfig, UrlFilterRule, WindowPosition, WindowUrlPolicy,
};
use seb_security::SecurityReport;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

#[derive(Clone)]
struct ConfigWidgets {
    // 1. General
    start_url: gtk::Entry,
    quit_url: gtk::Entry,
    quit_url_confirm: gtk::CheckButton,
    reset_on_quit_url: gtk::CheckButton,
    allow_quit: gtk::CheckButton,
    allow_app_log: gtk::CheckButton,
    quit_pwd: gtk::Entry,
    admin_pwd: gtk::Entry,

    // 2. Archivo .seb
    purpose: gtk::ComboBoxText,
    keep_encryption: gtk::CheckButton,
    file_pwd: gtk::Entry,
    config_key: gtk::Entry,

    // 3. Interfaz (User Interface)
    view_mode: gtk::ComboBoxText,
    main_width: gtk::Entry,
    main_height: gtk::Entry,
    main_pos: gtk::ComboBoxText,
    show_taskbar: gtk::CheckButton,
    taskbar_height: gtk::SpinButton,
    show_side_menu: gtk::CheckButton,
    touch_optimized: gtk::CheckButton,
    show_time: gtk::CheckButton,
    show_reload: gtk::CheckButton,
    show_kb: gtk::CheckButton,
    show_wlan: gtk::CheckButton,
    show_log_btn: gtk::CheckButton,
    show_verificator: gtk::CheckButton,
    show_toolbar: gtk::CheckButton,
    allow_addr: gtk::CheckButton,
    main_url_policy: gtk::ComboBoxText,
    lock_color: gtk::Entry,
    audio_control: gtk::CheckButton,
    audio_mute: gtk::CheckButton,
    audio_set_vol: gtk::CheckButton,
    audio_vol: gtk::SpinButton,
    bat_low: gtk::SpinButton,
    bat_crit: gtk::SpinButton,

    // 4. Navegador (Browser)
    enable_browser: gtk::CheckButton,
    title_suffix: gtk::Entry,
    main_allow_nav: gtk::CheckButton,
    main_allow_reload: gtk::CheckButton,
    main_reload_warn: gtk::CheckButton,
    popup_policy: gtk::ComboBoxText,
    popup_foreign: gtk::CheckButton,
    add_allow_addr: gtk::CheckButton,
    add_allow_nav: gtk::CheckButton,
    add_allow_reload: gtk::CheckButton,
    add_reload_warn: gtk::CheckButton,
    add_url_policy: gtk::ComboBoxText,
    add_width: gtk::Entry,
    add_height: gtk::Entry,
    add_pos: gtk::ComboBoxText,
    allow_find: gtk::CheckButton,
    allow_zoom: gtk::CheckButton,
    allow_print: gtk::CheckButton,
    allow_spell: gtk::CheckButton,
    allow_rclick: gtk::CheckButton,
    allow_mclick: gtk::CheckButton,
    allow_dev: gtk::CheckButton,
    allow_video: gtk::CheckButton,
    allow_audio_cap: gtk::CheckButton,
    del_cache: gtk::CheckButton,
    del_cookies_start: gtk::CheckButton,
    del_cookies_end: gtk::CheckButton,
    ua_mode: gtk::ComboBoxText,
    ua_custom: gtk::Entry,
    ua_suffix: gtk::Entry,

    // 5. Down/Uploads
    allow_dl: gtk::CheckButton,
    allow_ul: gtk::CheckButton,
    allow_custom_dl_loc: gtk::CheckButton,
    show_fs_path: gtk::CheckButton,
    use_temp_dl: gtk::CheckButton,
    dl_dir: gtk::Entry,
    dl_pdf: gtk::CheckButton,
    pdf_toolbar: gtk::CheckButton,
    open_seb_cfg: gtk::CheckButton,

    // 6. Examen
    send_ck: gtk::CheckButton,
    start_url_query: gtk::CheckButton,
    restart_use_start: gtk::CheckButton,
    restart_url: gtk::Entry,
    restart_pwd: gtk::CheckButton,
    restart_txt: gtk::Entry,
    allow_reconf: gtk::CheckButton,
    reconf_url: gtk::Entry,

    // 7. Aplicaciones
    perm_store: gtk::ListStore,
    proh_store: gtk::ListStore,

    // 8. Red y Filtro
    url_filter: gtk::CheckButton,
    content_filter: gtk::CheckButton,
    url_store: gtk::ListStore,
    proxy_policy: gtk::ComboBoxText,
    http_proxy_chk: gtk::CheckButton,
    http_host: gtk::Entry,
    http_port: gtk::SpinButton,
    https_proxy_chk: gtk::CheckButton,
    https_host: gtk::Entry,
    https_port: gtk::SpinButton,
    socks_proxy_chk: gtk::CheckButton,
    socks_host: gtk::Entry,
    socks_port: gtk::SpinButton,
    bypass_list: gtk::Entry,

    // 9. Hooked Keys
    hk_esc: gtk::CheckButton,
    hk_alt_tab: gtk::CheckButton,
    hk_alt_esc: gtk::CheckButton,
    hk_alt_f4: gtk::CheckButton,
    hk_ctrl_esc: gtk::CheckButton,
    hk_prtsc: gtk::CheckButton,
    hk_super: gtk::CheckButton,
    hk_sticky: gtk::CheckButton,
    hk_f: [gtk::CheckButton; 12],

    // 10. Seguridad y Pantalla
    allow_vm: gtk::CheckButton,
    allow_mirror: gtk::CheckButton,
    disp_max: gtk::SpinButton,
    internal_only: gtk::CheckButton,
    ignore_disp_err: gtk::CheckButton,
    disp_always_on: gtk::CheckButton,
    sys_always_on: gtk::CheckButton,
    allow_capture: gtk::CheckButton,
    disable_sess_lock: gtk::CheckButton,
    clipboard: gtk::ComboBoxText,
}

impl ConfigWidgets {
    fn populate(&self, cfg: &SebConfig) {
        self.start_url.set_text(&cfg.start_url);
        self.quit_url.set_text(cfg.quit_url.as_deref().unwrap_or(""));
        self.quit_url_confirm.set_active(cfg.quit_url_confirm);
        self.reset_on_quit_url.set_active(cfg.reset_on_quit_url);
        self.allow_quit.set_active(cfg.allow_quit);
        self.allow_app_log.set_active(cfg.allow_application_log);

        self.purpose
            .set_active_id(Some(&(cfg.config_purpose as i64).to_string()));
        self.keep_encryption
            .set_active(cfg.keep_client_config_encryption);
        self.config_key.set_text(&cfg.config_key);

        self.view_mode
            .set_active_id(Some(&(cfg.browser_view_mode as i64).to_string()));
        self.main_width.set_text(&cfg.main_window.width);
        self.main_height.set_text(&cfg.main_window.height);
        self.main_pos
            .set_active_id(Some(&(cfg.main_window.position as i64).to_string()));
        self.show_taskbar.set_active(cfg.show_taskbar);
        self.taskbar_height.set_value(cfg.taskbar_height as f64);
        self.show_side_menu.set_active(cfg.show_side_menu);
        self.touch_optimized.set_active(cfg.touch_optimized);
        self.show_time.set_active(cfg.show_time);
        self.show_reload.set_active(cfg.show_reload_button);
        self.show_kb.set_active(cfg.show_input_language);
        self.show_wlan.set_active(cfg.show_wlan_control);
        self.show_log_btn.set_active(cfg.show_application_log_button);
        self.show_verificator.set_active(cfg.show_verificator_button);
        self.show_toolbar.set_active(cfg.enable_browser_toolbar);
        self.allow_addr.set_active(cfg.main_window.allow_address_bar);
        self.main_url_policy
            .set_active_id(Some(&(cfg.main_window.url_policy as i64).to_string()));
        self.lock_color.set_text(&cfg.lock_screen_color);
        self.audio_control.set_active(cfg.audio.control_enabled);
        self.audio_mute.set_active(cfg.audio.mute_audio);
        self.audio_set_vol.set_active(cfg.audio.set_initial_volume);
        self.audio_vol.set_value(cfg.audio.initial_volume as f64);
        self.bat_low.set_value((cfg.battery_threshold_low * 100.0).round());
        self.bat_crit
            .set_value((cfg.battery_threshold_critical * 100.0).round());

        self.enable_browser.set_active(cfg.enable_seb_browser);
        self.title_suffix.set_text(&cfg.window_title_suffix);
        self.main_allow_nav
            .set_active(cfg.main_window.allow_navigation);
        self.main_allow_reload
            .set_active(cfg.main_window.allow_reload);
        self.main_reload_warn
            .set_active(cfg.main_window.show_reload_warning);
        self.popup_policy
            .set_active_id(Some(&(cfg.popup_policy as i64).to_string()));
        self.popup_foreign.set_active(cfg.popup_block_foreign_host);
        self.add_allow_addr
            .set_active(cfg.additional_window.allow_address_bar);
        self.add_allow_nav
            .set_active(cfg.additional_window.allow_navigation);
        self.add_allow_reload
            .set_active(cfg.additional_window.allow_reload);
        self.add_reload_warn
            .set_active(cfg.additional_window.show_reload_warning);
        self.add_url_policy
            .set_active_id(Some(&(cfg.additional_window.url_policy as i64).to_string()));
        self.add_width.set_text(&cfg.additional_window.width);
        self.add_height.set_text(&cfg.additional_window.height);
        self.add_pos
            .set_active_id(Some(&(cfg.additional_window.position as i64).to_string()));
        self.allow_find.set_active(cfg.allow_find);
        self.allow_zoom.set_active(cfg.enable_zoom_page);
        self.allow_print.set_active(cfg.allow_print);
        self.allow_spell.set_active(cfg.allow_spell_check);
        self.allow_rclick.set_active(cfg.enable_right_mouse);
        self.allow_mclick.set_active(cfg.enable_middle_mouse);
        self.allow_dev.set_active(cfg.allow_developer_console);
        self.allow_video.set_active(cfg.allow_video_capture);
        self.allow_audio_cap.set_active(cfg.allow_audio_capture);
        self.del_cache.set_active(cfg.delete_cache_on_shutdown);
        self.del_cookies_start
            .set_active(cfg.delete_cookies_on_startup);
        self.del_cookies_end
            .set_active(cfg.delete_cookies_on_shutdown);
        self.ua_mode
            .set_active_id(Some(&cfg.user_agent_mode_desktop.to_string()));
        self.ua_custom.set_text(&cfg.custom_user_agent_desktop);
        self.ua_suffix.set_text(&cfg.user_agent_suffix);

        self.allow_dl.set_active(cfg.allow_downloads);
        self.allow_ul.set_active(cfg.allow_uploads);
        self.allow_custom_dl_loc
            .set_active(cfg.allow_custom_down_upload_location);
        self.show_fs_path
            .set_active(cfg.show_file_system_element_path);
        self.use_temp_dl.set_active(cfg.use_temp_down_upload_dir);
        self.dl_dir.set_text(&cfg.download_directory);
        self.dl_pdf.set_active(cfg.download_pdf_files);
        self.pdf_toolbar.set_active(cfg.allow_pdf_reader_toolbar);
        self.open_seb_cfg.set_active(cfg.allow_config_downloads);

        self.send_ck.set_active(cfg.send_config_key);
        self.start_url_query.set_active(cfg.use_start_url_query);
        self.restart_use_start
            .set_active(cfg.restart_exam_use_start_url);
        self.restart_url
            .set_text(cfg.restart_exam_url.as_deref().unwrap_or(""));
        self.restart_pwd
            .set_active(cfg.restart_exam_password_protected);
        self.restart_txt.set_text(&cfg.restart_exam_text);
        self.allow_reconf.set_active(cfg.allow_reconfiguration);
        self.reconf_url
            .set_text(cfg.reconfiguration_url.as_deref().unwrap_or(""));

        self.perm_store.clear();
        for p in &cfg.permitted_processes {
            self.perm_store.insert_with_values(
                None,
                &[
                    (0, &p.display_title()),
                    (1, &p.executable),
                    (2, &p.arguments.join(" ")),
                    (3, &p.autostart),
                    (4, &p.icon_in_taskbar),
                ],
            );
        }

        self.proh_store.clear();
        for p in &cfg.prohibited_processes {
            self.proh_store.insert_with_values(
                None,
                &[
                    (0, &p.executable),
                    (1, &p.description),
                    (2, &p.strong_kill),
                ],
            );
        }

        self.url_filter.set_active(cfg.enable_url_filter);
        self.content_filter.set_active(cfg.enable_content_filter);
        self.url_store.clear();
        for r in &cfg.url_filter_rules {
            let act = if r.action == FilterAction::Allow {
                "ALLOW"
            } else {
                "BLOCK"
            };
            self.url_store.insert_with_values(
                None,
                &[(0, &act), (1, &r.expression), (2, &r.regex), (3, &r.active)],
            );
        }

        self.proxy_policy
            .set_active_id(Some(&cfg.proxy.policy.to_string()));
        self.http_proxy_chk.set_active(cfg.proxy.http_enable);
        self.http_host.set_text(&cfg.proxy.http_host);
        self.http_port.set_value(cfg.proxy.http_port.max(1) as f64);
        self.https_proxy_chk.set_active(cfg.proxy.https_enable);
        self.https_host.set_text(&cfg.proxy.https_host);
        self.https_port
            .set_value(cfg.proxy.https_port.max(1) as f64);
        self.socks_proxy_chk.set_active(cfg.proxy.socks_enable);
        self.socks_host.set_text(&cfg.proxy.socks_host);
        self.socks_port
            .set_value(cfg.proxy.socks_port.max(1) as f64);
        self.bypass_list.set_text(&cfg.proxy.bypass_list.join(", "));

        let hk = &cfg.hooked_keys;
        self.hk_esc.set_active(hk.enable_esc);
        self.hk_alt_tab.set_active(hk.enable_alt_tab);
        self.hk_alt_esc.set_active(hk.enable_alt_esc);
        self.hk_alt_f4.set_active(hk.enable_alt_f4);
        self.hk_ctrl_esc.set_active(hk.enable_ctrl_esc);
        self.hk_prtsc.set_active(hk.enable_print_screen);
        self.hk_super.set_active(hk.enable_start_menu);
        self.hk_sticky.set_active(cfg.allow_sticky_keys);
        let f_vals = [
            hk.enable_f1,
            hk.enable_f2,
            hk.enable_f3,
            hk.enable_f4,
            hk.enable_f5,
            hk.enable_f6,
            hk.enable_f7,
            hk.enable_f8,
            hk.enable_f9,
            hk.enable_f10,
            hk.enable_f11,
            hk.enable_f12,
        ];
        for (chk, val) in self.hk_f.iter().zip(f_vals) {
            chk.set_active(val);
        }

        self.allow_vm.set_active(cfg.allow_virtual_machine);
        self.allow_mirror.set_active(cfg.allow_display_mirroring);
        self.disp_max
            .set_value(cfg.allowed_displays_max_number as f64);
        self.internal_only.set_active(cfg.internal_display_only);
        self.ignore_disp_err.set_active(cfg.ignore_display_error);
        self.disp_always_on.set_active(cfg.display_always_on);
        self.sys_always_on.set_active(cfg.system_always_on);
        self.allow_capture.set_active(cfg.allow_window_capture);
        self.disable_sess_lock
            .set_active(cfg.disable_session_change_lock_screen);
        self.clipboard
            .set_active_id(Some(&cfg.clipboard_policy.to_string()));
    }

    fn collect(&self, base: &SebConfig) -> SebConfig {
        let mut cfg = base.clone();
        cfg.config_purpose = ConfigurationPurpose::from_i64(combo_i64(&self.purpose, 0));
        cfg.keep_client_config_encryption = self.keep_encryption.is_active();
        cfg.start_url = self.start_url.text().to_string();
        let q = self.quit_url.text().to_string();
        cfg.quit_url = if q.trim().is_empty() { None } else { Some(q) };
        cfg.quit_url_confirm = self.quit_url_confirm.is_active();
        cfg.reset_on_quit_url = self.reset_on_quit_url.is_active();
        cfg.allow_quit = self.allow_quit.is_active();
        cfg.allow_application_log = self.allow_app_log.is_active();

        let new_qpwd = self.quit_pwd.text().to_string();
        if !new_qpwd.is_empty() {
            cfg.hashed_quit_password = Some(sha256_hex(&new_qpwd));
        }
        let new_apwd = self.admin_pwd.text().to_string();
        if !new_apwd.is_empty() {
            cfg.hashed_admin_password = Some(sha256_hex(&new_apwd));
        }

        cfg.browser_view_mode = BrowserViewMode::from_i64(combo_i64(&self.view_mode, 0));
        cfg.show_taskbar = self.show_taskbar.is_active();
        cfg.taskbar_height = self.taskbar_height.value() as u32;
        cfg.show_side_menu = self.show_side_menu.is_active();
        cfg.touch_optimized = self.touch_optimized.is_active();
        cfg.show_time = self.show_time.is_active();
        cfg.show_reload_button = self.show_reload.is_active();
        cfg.show_input_language = self.show_kb.is_active();
        cfg.show_wlan_control = self.show_wlan.is_active();
        cfg.show_application_log_button = self.show_log_btn.is_active();
        cfg.show_verificator_button = self.show_verificator.is_active();
        cfg.enable_browser_toolbar = self.show_toolbar.is_active();
        let lc = self.lock_color.text().to_string();
        if !lc.trim().is_empty() {
            cfg.lock_screen_color = lc;
        }
        cfg.audio = AudioConfig {
            control_enabled: self.audio_control.is_active(),
            mute_audio: self.audio_mute.is_active(),
            set_initial_volume: self.audio_set_vol.is_active(),
            initial_volume: self.audio_vol.value() as u32,
        };
        cfg.battery_threshold_low = (self.bat_low.value() / 100.0).clamp(0.05, 0.5);
        cfg.battery_threshold_critical = (self.bat_crit.value() / 100.0).clamp(0.02, 0.3);

        cfg.enable_seb_browser = self.enable_browser.is_active();
        cfg.window_title_suffix = self.title_suffix.text().to_string();
        cfg.main_window = BrowserWindowSettings {
            allow_address_bar: self.allow_addr.is_active(),
            allow_navigation: self.main_allow_nav.is_active(),
            allow_reload: self.main_allow_reload.is_active(),
            show_reload_warning: self.main_reload_warn.is_active(),
            url_policy: WindowUrlPolicy::from_i64(combo_i64(&self.main_url_policy, 0)),
            width: self.main_width.text().to_string(),
            height: self.main_height.text().to_string(),
            position: WindowPosition::from_i64(combo_i64(&self.main_pos, 1)),
        };
        cfg.additional_window = BrowserWindowSettings {
            allow_address_bar: self.add_allow_addr.is_active(),
            allow_navigation: self.add_allow_nav.is_active(),
            allow_reload: self.add_allow_reload.is_active(),
            show_reload_warning: self.add_reload_warn.is_active(),
            url_policy: WindowUrlPolicy::from_i64(combo_i64(&self.add_url_policy, 0)),
            width: self.add_width.text().to_string(),
            height: self.add_height.text().to_string(),
            position: WindowPosition::from_i64(combo_i64(&self.add_pos, 2)),
        };
        cfg.popup_policy = PopupPolicy::from_i64(combo_i64(&self.popup_policy, 2));
        cfg.popup_block_foreign_host = self.popup_foreign.is_active();
        cfg.allow_find = self.allow_find.is_active();
        cfg.enable_zoom_page = self.allow_zoom.is_active();
        cfg.allow_print = self.allow_print.is_active();
        cfg.allow_spell_check = self.allow_spell.is_active();
        cfg.enable_right_mouse = self.allow_rclick.is_active();
        cfg.enable_middle_mouse = self.allow_mclick.is_active();
        cfg.allow_developer_console = self.allow_dev.is_active();
        cfg.allow_video_capture = self.allow_video.is_active();
        cfg.allow_audio_capture = self.allow_audio_cap.is_active();
        cfg.delete_cache_on_shutdown = self.del_cache.is_active();
        cfg.delete_cookies_on_startup = self.del_cookies_start.is_active();
        cfg.delete_cookies_on_shutdown = self.del_cookies_end.is_active();
        cfg.user_agent_mode_desktop = combo_i64(&self.ua_mode, 0);
        cfg.custom_user_agent_desktop = self.ua_custom.text().to_string();
        cfg.user_agent_suffix = self.ua_suffix.text().to_string();

        cfg.allow_downloads = self.allow_dl.is_active();
        cfg.allow_uploads = self.allow_ul.is_active();
        cfg.allow_custom_down_upload_location = self.allow_custom_dl_loc.is_active();
        cfg.show_file_system_element_path = self.show_fs_path.is_active();
        cfg.use_temp_down_upload_dir = self.use_temp_dl.is_active();
        cfg.download_directory = self.dl_dir.text().to_string();
        cfg.download_pdf_files = self.dl_pdf.is_active();
        cfg.allow_pdf_reader_toolbar = self.pdf_toolbar.is_active();
        cfg.allow_config_downloads = self.open_seb_cfg.is_active();

        cfg.send_config_key = self.send_ck.is_active();
        cfg.use_start_url_query = self.start_url_query.is_active();
        cfg.restart_exam_use_start_url = self.restart_use_start.is_active();
        let ru = self.restart_url.text().to_string();
        cfg.restart_exam_url = if ru.trim().is_empty() { None } else { Some(ru) };
        cfg.restart_exam_password_protected = self.restart_pwd.is_active();
        cfg.restart_exam_text = self.restart_txt.text().to_string();
        cfg.allow_reconfiguration = self.allow_reconf.is_active();
        let rcu = self.reconf_url.text().to_string();
        cfg.reconfiguration_url = if rcu.trim().is_empty() { None } else { Some(rcu) };

        let mut perms = Vec::new();
        self.perm_store.foreach(|model, _, iter| {
            let title: String = model.value(iter, 0).get().unwrap_or_default();
            let exec: String = model.value(iter, 1).get().unwrap_or_default();
            let args_str: String = model.value(iter, 2).get().unwrap_or_default();
            let autostart: bool = model.value(iter, 3).get().unwrap_or(false);
            let in_bar: bool = model.value(iter, 4).get().unwrap_or(true);
            let mut rule = ProcessRule::simple_permitted(&title, &exec, autostart);
            rule.icon_in_taskbar = in_bar;
            rule.arguments = args_str.split_whitespace().map(|s| s.to_string()).collect();
            perms.push(rule);
            false
        });
        cfg.permitted_processes = perms;

        let mut prohs = Vec::new();
        self.proh_store.foreach(|model, _, iter| {
            let exec: String = model.value(iter, 0).get().unwrap_or_default();
            let desc: String = model.value(iter, 1).get().unwrap_or_default();
            let strong: bool = model.value(iter, 2).get().unwrap_or(false);
            let mut rule = ProcessRule::simple_prohibited(&exec, &desc);
            rule.strong_kill = strong;
            prohs.push(rule);
            false
        });
        cfg.prohibited_processes = prohs;

        cfg.enable_url_filter = self.url_filter.is_active();
        cfg.enable_content_filter = self.content_filter.is_active();
        let mut rules = Vec::new();
        self.url_store.foreach(|model, _, iter| {
            let act_str: String = model.value(iter, 0).get().unwrap_or_default();
            let expr: String = model.value(iter, 1).get().unwrap_or_default();
            let is_regex: bool = model.value(iter, 2).get().unwrap_or(false);
            let active: bool = model.value(iter, 3).get().unwrap_or(true);
            rules.push(UrlFilterRule {
                active,
                action: if act_str.eq_ignore_ascii_case("ALLOW") {
                    FilterAction::Allow
                } else {
                    FilterAction::Block
                },
                expression: expr,
                regex: is_regex,
            });
            false
        });
        cfg.url_filter_rules = rules;

        cfg.proxy = ProxyConfig {
            policy: combo_i64(&self.proxy_policy, 0),
            http_enable: self.http_proxy_chk.is_active(),
            http_host: self.http_host.text().to_string(),
            http_port: self.http_port.value() as u16,
            https_enable: self.https_proxy_chk.is_active(),
            https_host: self.https_host.text().to_string(),
            https_port: self.https_port.value() as u16,
            socks_enable: self.socks_proxy_chk.is_active(),
            socks_host: self.socks_host.text().to_string(),
            socks_port: self.socks_port.value() as u16,
            bypass_list: self
                .bypass_list
                .text()
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        };

        cfg.allow_sticky_keys = self.hk_sticky.is_active();
        cfg.hooked_keys = HookedKeys {
            enable_esc: self.hk_esc.is_active(),
            enable_alt_tab: self.hk_alt_tab.is_active(),
            enable_alt_esc: self.hk_alt_esc.is_active(),
            enable_alt_f4: self.hk_alt_f4.is_active(),
            enable_ctrl_esc: self.hk_ctrl_esc.is_active(),
            enable_print_screen: self.hk_prtsc.is_active(),
            enable_start_menu: self.hk_super.is_active(),
            enable_f1: self.hk_f[0].is_active(),
            enable_f2: self.hk_f[1].is_active(),
            enable_f3: self.hk_f[2].is_active(),
            enable_f4: self.hk_f[3].is_active(),
            enable_f5: self.hk_f[4].is_active(),
            enable_f6: self.hk_f[5].is_active(),
            enable_f7: self.hk_f[6].is_active(),
            enable_f8: self.hk_f[7].is_active(),
            enable_f9: self.hk_f[8].is_active(),
            enable_f10: self.hk_f[9].is_active(),
            enable_f11: self.hk_f[10].is_active(),
            enable_f12: self.hk_f[11].is_active(),
        };

        cfg.allow_virtual_machine = self.allow_vm.is_active();
        cfg.allow_display_mirroring = self.allow_mirror.is_active();
        cfg.allowed_displays_max_number = self.disp_max.value() as u32;
        cfg.internal_display_only = self.internal_only.is_active();
        cfg.ignore_display_error = self.ignore_disp_err.is_active();
        cfg.display_always_on = self.disp_always_on.is_active();
        cfg.system_always_on = self.sys_always_on.is_active();
        cfg.allow_window_capture = self.allow_capture.is_active();
        cfg.disable_session_change_lock_screen = self.disable_sess_lock.is_active();
        cfg.clipboard_policy = combo_i64(&self.clipboard, 2);

        cfg.refresh_config_key();
        cfg
    }
}

/// Herramienta gráfica completa estilo `SebWindowsConfig` (10 pestañas con cobertura total de opciones).
pub fn launch_config_tool(initial_file: Option<PathBuf>) -> Result<()> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;

    let initial_cfg = match &initial_file {
        Some(path) => load_local(path, None)?.0,
        None => client_settings::load(None)?.unwrap_or_else(default_demo_config),
    };

    if !authenticate_admin_for_config_tool(&initial_cfg)? {
        return Ok(());
    }

    let state = Rc::new(RefCell::new(initial_cfg));
    let current_path: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(initial_file));

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("SEB-Linux Configuration Tool (v0.4.0)");
    window.set_default_size(980, 680);
    window.set_icon_name(Some("preferences-system"));

    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Barra superior de acciones
    let action_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    action_bar.set_margin_top(8);
    action_bar.set_margin_bottom(8);
    action_bar.set_margin_start(12);
    action_bar.set_margin_end(12);

    let open_btn = gtk::Button::with_label("Abrir .seb...");
    let save_btn = gtk::Button::with_label("Guardar .seb...");
    let save_default_btn = gtk::Button::with_label("Guardar como defecto");
    let test_run_btn = gtk::Button::with_label("Probar en SEB-Linux");
    let audit_btn = gtk::Button::with_label("Auditar Linux");
    let status_lbl = gtk::Label::new(Some("Configuración lista"));
    status_lbl.set_xalign(1.0);

    for b in [&open_btn, &save_btn, &save_default_btn, &test_run_btn, &audit_btn] {
        action_bar.pack_start(b, false, false, 0);
    }
    action_bar.pack_end(&status_lbl, true, true, 8);
    outer.pack_start(&action_bar, false, false, 0);
    outer.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 0);

    let notebook = gtk::Notebook::new();
    notebook.set_scrollable(true);
    notebook.set_margin_top(6);
    notebook.set_margin_bottom(8);
    notebook.set_margin_start(10);
    notebook.set_margin_end(10);

    // ==================== 1. GENERAL ====================
    let general_grid = make_grid();
    let start_url = gtk::Entry::new();
    let quit_url = gtk::Entry::new();
    let quit_url_confirm = gtk::CheckButton::with_label("Pedir confirmación al visitar Quit URL (quitURLConfirm)");
    let reset_on_quit_url = gtk::CheckButton::with_label("Reiniciar sesión en lugar de salir al visitar Quit URL (quitURLRestart)");
    let allow_quit = gtk::CheckButton::with_label("Permitir salir del examen (allowQuit)");
    let allow_app_log = gtk::CheckButton::with_label("Permitir acceso al registro de la aplicación (allowApplicationLog)");
    let quit_pwd = gtk::Entry::new();
    quit_pwd.set_visibility(false);
    quit_pwd.set_placeholder_text(Some("Dejar vacío para conservar actual / sin contraseña"));
    let admin_pwd = gtk::Entry::new();
    admin_pwd.set_visibility(false);
    admin_pwd.set_placeholder_text(Some("Contraseña de administrador (LockScreen / ajustes)"));

    add_row(&general_grid, 0, "Start URL:", &start_url);
    add_row(&general_grid, 1, "Quit URL:", &quit_url);
    general_grid.attach(&quit_url_confirm, 1, 2, 1, 1);
    general_grid.attach(&reset_on_quit_url, 1, 3, 1, 1);
    general_grid.attach(&allow_quit, 1, 4, 1, 1);
    general_grid.attach(&allow_app_log, 1, 5, 1, 1);
    add_row(&general_grid, 6, "Nueva contraseña de salida:", &quit_pwd);
    add_row(&general_grid, 7, "Nueva contraseña admin:", &admin_pwd);
    notebook.append_page(&wrap_tab_scroll(&general_grid), Some(&gtk::Label::new(Some("General"))));

    // ==================== 2. ARCHIVO .SEB ====================
    let cfg_file_grid = make_grid();
    let purpose = gtk::ComboBoxText::new();
    purpose.append(Some("0"), "0 — Iniciar un examen (sesión temporal)");
    purpose.append(Some("1"), "1 — Configurar el cliente (guarda en SebClientSettings.seb)");
    let keep_encryption =
        gtk::CheckButton::with_label("Conservar cifrado al configurar cliente (clientConfigKeepEncryption)");
    let file_pwd = gtk::Entry::new();
    file_pwd.set_visibility(false);
    file_pwd.set_placeholder_text(Some("Vacío = sin cifrar (plnd) | Texto = RNCryptor AES-256"));
    let config_key = gtk::Entry::new();
    config_key.set_editable(false);
    let client_path_lbl = gtk::Label::new(Some(&format!(
        "Configuración local del cliente: {}",
        client_settings::path().display()
    )));
    client_path_lbl.set_xalign(0.0);
    let reset_client_btn = gtk::Button::with_label("Restablecer configuración local del cliente (Reset)");

    add_row(&cfg_file_grid, 0, "Propósito (sebConfigPurpose):", &purpose);
    cfg_file_grid.attach(&keep_encryption, 1, 1, 1, 1);
    add_row(&cfg_file_grid, 2, "Contraseña cifrado .seb:", &file_pwd);
    add_row(&cfg_file_grid, 3, "Config Key (SHA-256):", &config_key);
    cfg_file_grid.attach(&client_path_lbl, 0, 4, 2, 1);
    cfg_file_grid.attach(&reset_client_btn, 1, 5, 1, 1);
    notebook.append_page(&wrap_tab_scroll(&cfg_file_grid), Some(&gtk::Label::new(Some("Archivo .seb"))));

    // ==================== 3. INTERFAZ ====================
    let ui_box = make_vbox();
    ui_box.pack_start(&section_label("Modo de ventana principal"), false, false, 0);
    let ui_win_grid = make_compact_grid();
    let view_mode = gtk::ComboBoxText::new();
    view_mode.append(Some("0"), "Modo ventana (respeta tamaño y posición)");
    view_mode.append(Some("1"), "Modo pantalla completa (Fullscreen)");
    let main_width = gtk::Entry::new();
    main_width.set_placeholder_text(Some("100% o píxeles (ej: 1200)"));
    let main_height = gtk::Entry::new();
    main_height.set_placeholder_text(Some("100% o píxeles (ej: 800)"));
    let main_pos = position_combo();
    add_row(&ui_win_grid, 0, "Modo de vista (browserViewMode):", &view_mode);
    add_row(&ui_win_grid, 1, "Ancho ventana principal:", &main_width);
    add_row(&ui_win_grid, 2, "Alto ventana principal:", &main_height);
    add_row(&ui_win_grid, 3, "Posición ventana principal:", &main_pos);
    ui_box.pack_start(&ui_win_grid, false, false, 2);

    ui_box.pack_start(&section_label("Barra de tareas y Centro de acciones"), false, false, 4);
    let show_taskbar = gtk::CheckButton::with_label("Mostrar barra de tareas inferior (showTaskBar)");
    let show_side_menu = gtk::CheckButton::with_label("Habilitar panel lateral Action Center (showSideMenu)");
    let touch_optimized = gtk::CheckButton::with_label("Modo táctil / botones grandes (touchOptimized)");
    let show_time = gtk::CheckButton::with_label("Mostrar reloj (showTime)");
    let show_reload = gtk::CheckButton::with_label("Mostrar botón Recargar en barra del navegador (showReloadButton)");
    let show_kb = gtk::CheckButton::with_label("Mostrar selector de idioma de teclado (showInputLanguage)");
    let show_wlan = gtk::CheckButton::with_label("Mostrar control de red / Wi-Fi (allowWlan)");
    let show_log_btn = gtk::CheckButton::with_label("Mostrar botón de registro en barra de tareas (showApplicationLogButton)");
    let show_verificator = gtk::CheckButton::with_label("Mostrar botón verificador QR (showQRVerifyButton)");
    let show_toolbar = gtk::CheckButton::with_label("Mostrar barra superior del navegador (enableBrowserWindowToolbar)");
    let allow_addr = gtk::CheckButton::with_label("Mostrar y permitir editar barra de direcciones (browserWindowAllowAddressBar)");

    let tb_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let taskbar_height = gtk::SpinButton::with_range(32.0, 80.0, 2.0);
    tb_row.pack_start(&gtk::Label::new(Some("Altura barra de tareas (px):")), false, false, 0);
    tb_row.pack_start(&taskbar_height, false, false, 0);

    let url_pol_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let main_url_policy = url_policy_combo();
    url_pol_row.pack_start(&gtk::Label::new(Some("Mostrar URL en título (browserWindowShowURL):")), false, false, 0);
    url_pol_row.pack_start(&main_url_policy, false, false, 0);

    let lock_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let lock_color = gtk::Entry::new();
    lock_color.set_width_chars(12);
    lock_row.pack_start(&gtk::Label::new(Some("Color fondo LockScreen (hex):")), false, false, 0);
    lock_row.pack_start(&lock_color, false, false, 0);

    for w in [
        &show_taskbar,
        &show_side_menu,
        &touch_optimized,
        &show_time,
        &show_reload,
        &show_kb,
        &show_wlan,
        &show_log_btn,
        &show_verificator,
        &show_toolbar,
        &allow_addr,
    ] {
        ui_box.pack_start(w, false, false, 0);
    }
    ui_box.pack_start(&tb_row, false, false, 2);
    ui_box.pack_start(&url_pol_row, false, false, 2);
    ui_box.pack_start(&lock_row, false, false, 2);

    ui_box.pack_start(&section_label("Audio y Batería"), false, false, 4);
    let audio_control = gtk::CheckButton::with_label("Mostrar control de audio en barra/panel (audioControlEnabled)");
    let audio_mute = gtk::CheckButton::with_label("Silenciar audio al iniciar SEB (audioMute)");
    let audio_set_vol = gtk::CheckButton::with_label("Establecer volumen inicial (audioSetVolumeLevel)");
    let audio_vol_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let audio_vol = gtk::SpinButton::with_range(0.0, 100.0, 5.0);
    audio_vol_row.pack_start(&gtk::Label::new(Some("Volumen inicial (%):")), false, false, 0);
    audio_vol_row.pack_start(&audio_vol, false, false, 0);

    let bat_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let bat_low = gtk::SpinButton::with_range(5.0, 50.0, 1.0);
    let bat_crit = gtk::SpinButton::with_range(2.0, 30.0, 1.0);
    bat_row.pack_start(&gtk::Label::new(Some("Umbral batería baja (%):")), false, false, 0);
    bat_row.pack_start(&bat_low, false, false, 0);
    bat_row.pack_start(&gtk::Label::new(Some("Crítica (%):")), false, false, 8);
    bat_row.pack_start(&bat_crit, false, false, 0);

    ui_box.pack_start(&audio_control, false, false, 0);
    ui_box.pack_start(&audio_mute, false, false, 0);
    ui_box.pack_start(&audio_set_vol, false, false, 0);
    ui_box.pack_start(&audio_vol_row, false, false, 2);
    ui_box.pack_start(&bat_row, false, false, 2);
    notebook.append_page(&wrap_tab_scroll(&ui_box), Some(&gtk::Label::new(Some("Interfaz"))));

    // ==================== 4. NAVEGADOR ====================
    let browser_box = make_vbox();
    let enable_browser = gtk::CheckButton::with_label("Habilitar navegador SEB integrado (enableSebBrowser)");
    let main_allow_nav = gtk::CheckButton::with_label("Ventana principal: permitir Atrás / Adelante (allowBrowsingBackForward)");
    let main_allow_reload = gtk::CheckButton::with_label("Ventana principal: permitir recargar página (browserWindowAllowReload)");
    let main_reload_warn = gtk::CheckButton::with_label("Ventana principal: mostrar confirmación antes de recargar (showReloadWarning)");
    let title_suf_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title_suffix = gtk::Entry::new();
    title_suffix.set_hexpand(true);
    title_suf_row.pack_start(&gtk::Label::new(Some("Sufijo de título de ventana:")), false, false, 0);
    title_suf_row.pack_start(&title_suffix, true, true, 0);

    browser_box.pack_start(&section_label("Ventana principal"), false, false, 0);
    for w in [&enable_browser, &main_allow_nav, &main_allow_reload, &main_reload_warn] {
        browser_box.pack_start(w, false, false, 0);
    }
    browser_box.pack_start(&title_suf_row, false, false, 2);

    browser_box.pack_start(&section_label("Ventanas adicionales (Popups / enlaces nueva ventana)"), false, false, 4);
    let popup_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let popup_policy = gtk::ComboBoxText::new();
    popup_policy.append(Some("0"), "Bloquear nuevas ventanas");
    popup_policy.append(Some("1"), "Abrir en la misma ventana");
    popup_policy.append(Some("2"), "Abrir en ventana adicional de SEB");
    popup_row.pack_start(&gtk::Label::new(Some("Política de enlaces en nueva ventana:")), false, false, 0);
    popup_row.pack_start(&popup_policy, false, false, 0);
    let popup_foreign = gtk::CheckButton::with_label("Bloquear nuevas ventanas hacia otros dominios");
    let add_allow_addr = gtk::CheckButton::with_label("Ventanas adicionales: mostrar barra de direcciones");
    let add_allow_nav = gtk::CheckButton::with_label("Ventanas adicionales: permitir Atrás / Adelante");
    let add_allow_reload = gtk::CheckButton::with_label("Ventanas adicionales: permitir recargar");
    let add_reload_warn = gtk::CheckButton::with_label("Ventanas adicionales: confirmar antes de recargar");
    let add_grid = make_compact_grid();
    let add_url_policy = url_policy_combo();
    let add_width = gtk::Entry::new();
    let add_height = gtk::Entry::new();
    let add_pos = position_combo();
    add_row(&add_grid, 0, "Mostrar URL en ventana adicional:", &add_url_policy);
    add_row(&add_grid, 1, "Ancho ventana adicional:", &add_width);
    add_row(&add_grid, 2, "Alto ventana adicional:", &add_height);
    add_row(&add_grid, 3, "Posición ventana adicional:", &add_pos);

    browser_box.pack_start(&popup_row, false, false, 2);
    for w in [&popup_foreign, &add_allow_addr, &add_allow_nav, &add_allow_reload, &add_reload_warn] {
        browser_box.pack_start(w, false, false, 0);
    }
    browser_box.pack_start(&add_grid, false, false, 2);

    browser_box.pack_start(&section_label("Funciones, Privacidad y User-Agent"), false, false, 4);
    let allow_find = gtk::CheckButton::with_label("Permitir buscar en página (Ctrl+F / allowFind)");
    let allow_zoom = gtk::CheckButton::with_label("Permitir zoom de página (enableZoomPage)");
    let allow_print = gtk::CheckButton::with_label("Permitir imprimir (Ctrl+P / allowPrint)");
    let allow_spell = gtk::CheckButton::with_label("Permitir corrector ortográfico (allowSpellCheck)");
    let allow_rclick = gtk::CheckButton::with_label("Permitir clic derecho / menú contextual (enableRightMouse)");
    let allow_mclick = gtk::CheckButton::with_label("Permitir botón central del ratón (enableMiddleMouse)");
    let allow_dev = gtk::CheckButton::with_label("Permitir consola de desarrollador (allowDeveloperConsole)");
    let allow_video = gtk::CheckButton::with_label("Permitir acceso a cámara web (allowVideoCapture)");
    let allow_audio_cap = gtk::CheckButton::with_label("Permitir acceso a micrófono (allowAudioCapture)");
    let del_cache = gtk::CheckButton::with_label("Borrar caché al cerrar (removeBrowserProfile)");
    let del_cookies_start = gtk::CheckButton::with_label("Borrar cookies al iniciar sesión");
    let del_cookies_end = gtk::CheckButton::with_label("Borrar cookies al finalizar sesión");

    for w in [
        &allow_find,
        &allow_zoom,
        &allow_print,
        &allow_spell,
        &allow_rclick,
        &allow_mclick,
        &allow_dev,
        &allow_video,
        &allow_audio_cap,
        &del_cache,
        &del_cookies_start,
        &del_cookies_end,
    ] {
        browser_box.pack_start(w, false, false, 0);
    }

    let ua_grid = make_compact_grid();
    let ua_mode = gtk::ComboBoxText::new();
    ua_mode.append(Some("0"), "User-Agent por defecto de SEB-Linux");
    ua_mode.append(Some("1"), "User-Agent personalizado");
    let ua_custom = gtk::Entry::new();
    let ua_suffix = gtk::Entry::new();
    add_row(&ua_grid, 0, "Modo User-Agent:", &ua_mode);
    add_row(&ua_grid, 1, "User-Agent personalizado:", &ua_custom);
    add_row(&ua_grid, 2, "Sufijo User-Agent (browserUserAgent):", &ua_suffix);
    browser_box.pack_start(&ua_grid, false, false, 2);
    notebook.append_page(&wrap_tab_scroll(&browser_box), Some(&gtk::Label::new(Some("Navegador"))));

    // ==================== 5. DOWN/UPLOADS ====================
    let dl_box = make_vbox();
    let allow_dl = gtk::CheckButton::with_label("Permitir descargas de archivos (allowDownloads)");
    let allow_ul = gtk::CheckButton::with_label("Permitir subida de archivos (allowUploads)");
    let allow_custom_dl_loc = gtk::CheckButton::with_label("Permitir elegir carpeta al descargar (allowCustomDownUploadLocation)");
    let show_fs_path = gtk::CheckButton::with_label("Mostrar rutas de sistema en diálogos de archivo");
    let use_temp_dl = gtk::CheckButton::with_label("Usar directorio temporal para descargas/subidas");
    let dl_pdf = gtk::CheckButton::with_label("Descargar archivos PDF automáticamente (downloadPDFFiles)");
    let pdf_toolbar = gtk::CheckButton::with_label("Mostrar barra del lector PDF (allowPDFReaderToolbar)");
    let open_seb_cfg = gtk::CheckButton::with_label("Permitir descargar y abrir enlaces .seb (downloadAndOpenSebConfig)");
    let dl_dir_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let dl_dir = gtk::Entry::new();
    dl_dir.set_hexpand(true);
    dl_dir_row.pack_start(&gtk::Label::new(Some("Carpeta de descargas:")), false, false, 0);
    dl_dir_row.pack_start(&dl_dir, true, true, 0);

    for w in [
        &allow_dl,
        &allow_ul,
        &allow_custom_dl_loc,
        &show_fs_path,
        &use_temp_dl,
        &dl_pdf,
        &pdf_toolbar,
        &open_seb_cfg,
    ] {
        dl_box.pack_start(w, false, false, 0);
    }
    dl_box.pack_start(&dl_dir_row, false, false, 6);
    notebook.append_page(&wrap_tab_scroll(&dl_box), Some(&gtk::Label::new(Some("Down/Uploads"))));

    // ==================== 6. EXAMEN ====================
    let exam_grid = make_grid();
    let send_ck = gtk::CheckButton::with_label("Enviar Config Key (sendBrowserExamKey)");
    let start_url_query = gtk::CheckButton::with_label("Conservar parámetros query en Start URL (startURLAppendQueryParameter)");
    let restart_use_start = gtk::CheckButton::with_label("Botón Inicio vuelve a Start URL (restartExamUseStartURL)");
    let restart_url = gtk::Entry::new();
    let restart_pwd = gtk::CheckButton::with_label("Proteger botón Inicio/Reiniciar con contraseña");
    let restart_txt = gtk::Entry::new();
    let allow_reconf = gtk::CheckButton::with_label("Permitir reconfiguración en caliente (examSessionReconfigureAllow)");
    let reconf_url = gtk::Entry::new();

    exam_grid.attach(&send_ck, 1, 0, 1, 1);
    exam_grid.attach(&start_url_query, 1, 1, 1, 1);
    exam_grid.attach(&restart_use_start, 1, 2, 1, 1);
    add_row(&exam_grid, 3, "URL de reinicio (Home):", &restart_url);
    exam_grid.attach(&restart_pwd, 1, 4, 1, 1);
    add_row(&exam_grid, 5, "Mensaje de reinicio:", &restart_txt);
    exam_grid.attach(&allow_reconf, 1, 6, 1, 1);
    add_row(&exam_grid, 7, "URL de reconfiguración:", &reconf_url);
    notebook.append_page(&wrap_tab_scroll(&exam_grid), Some(&gtk::Label::new(Some("Examen"))));

    // ==================== 7. APLICACIONES ====================
    let apps_box = make_vbox();
    let perm_store = gtk::ListStore::new(&[
        String::static_type(),
        String::static_type(),
        String::static_type(),
        bool::static_type(),
        bool::static_type(),
    ]);
    let perm_tree = make_tree_view(
        &perm_store,
        &["Título", "Ejecutable", "Argumentos", "Autostart", "En barra"],
    );
    let perm_btns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let add_perm_btn = gtk::Button::with_label("+ Añadir permitida");
    let del_perm_btn = gtk::Button::with_label("Eliminar seleccionada");
    perm_btns.pack_start(&gtk::Label::new(Some("Aplicaciones permitidas:")), false, false, 0);
    perm_btns.pack_end(&del_perm_btn, false, false, 0);
    perm_btns.pack_end(&add_perm_btn, false, false, 0);

    let proh_store = gtk::ListStore::new(&[
        String::static_type(),
        String::static_type(),
        bool::static_type(),
    ]);
    let proh_tree = make_tree_view(&proh_store, &["Ejecutable", "Descripción", "Strong Kill"]);
    let proh_btns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let add_proh_btn = gtk::Button::with_label("+ Añadir prohibido");
    let del_proh_btn = gtk::Button::with_label("Eliminar seleccionado");
    proh_btns.pack_start(&gtk::Label::new(Some("Procesos prohibidos:")), false, false, 0);
    proh_btns.pack_end(&del_proh_btn, false, false, 0);
    proh_btns.pack_end(&add_proh_btn, false, false, 0);

    apps_box.pack_start(&perm_btns, false, false, 0);
    apps_box.pack_start(&wrap_scroll(&perm_tree, 160), true, true, 0);
    apps_box.pack_start(&proh_btns, false, false, 4);
    apps_box.pack_start(&wrap_scroll(&proh_tree, 160), true, true, 0);
    notebook.append_page(&apps_box, Some(&gtk::Label::new(Some("Aplicaciones"))));

    // ==================== 8. RED Y FILTRO ====================
    let net_box = make_vbox();
    let url_filter = gtk::CheckButton::with_label("Activar filtro de URLs (URLFilterEnable)");
    let content_filter = gtk::CheckButton::with_label("Filtrar también subrecursos incrustados (URLFilterEnableContentFilter)");

    let url_store = gtk::ListStore::new(&[
        String::static_type(),
        String::static_type(),
        bool::static_type(),
        bool::static_type(),
    ]);
    let url_tree = make_tree_view(&url_store, &["Acción", "Expresión URL", "Regex", "Activa"]);
    let url_btns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let add_url_btn = gtk::Button::with_label("+ Añadir regla");
    let del_url_btn = gtk::Button::with_label("Eliminar regla");
    url_btns.pack_start(&url_filter, false, false, 0);
    url_btns.pack_end(&del_url_btn, false, false, 0);
    url_btns.pack_end(&add_url_btn, false, false, 0);

    let proxy_grid = make_compact_grid();
    let proxy_policy = gtk::ComboBoxText::new();
    proxy_policy.append(Some("0"), "Usar proxy del sistema");
    proxy_policy.append(Some("1"), "Usar proxy personalizado de SEB");
    let http_proxy_chk = gtk::CheckButton::with_label("HTTP Proxy:");
    let http_host = gtk::Entry::new();
    let http_port = gtk::SpinButton::with_range(1.0, 65535.0, 1.0);
    let https_proxy_chk = gtk::CheckButton::with_label("HTTPS Proxy:");
    let https_host = gtk::Entry::new();
    let https_port = gtk::SpinButton::with_range(1.0, 65535.0, 1.0);
    let socks_proxy_chk = gtk::CheckButton::with_label("SOCKS Proxy:");
    let socks_host = gtk::Entry::new();
    let socks_port = gtk::SpinButton::with_range(1.0, 65535.0, 1.0);
    let bypass_list = gtk::Entry::new();
    bypass_list.set_placeholder_text(Some("127.0.0.1, localhost (separados por coma)"));

    add_row(&proxy_grid, 0, "Política de Proxy:", &proxy_policy);
    proxy_grid.attach(&http_proxy_chk, 0, 1, 1, 1);
    proxy_grid.attach(&host_port_box(&http_host, &http_port), 1, 1, 1, 1);
    proxy_grid.attach(&https_proxy_chk, 0, 2, 1, 1);
    proxy_grid.attach(&host_port_box(&https_host, &https_port), 1, 2, 1, 1);
    proxy_grid.attach(&socks_proxy_chk, 0, 3, 1, 1);
    proxy_grid.attach(&host_port_box(&socks_host, &socks_port), 1, 3, 1, 1);
    add_row(&proxy_grid, 4, "Excepciones (bypass):", &bypass_list);

    net_box.pack_start(&url_btns, false, false, 0);
    net_box.pack_start(&content_filter, false, false, 0);
    net_box.pack_start(&wrap_scroll(&url_tree, 150), true, true, 0);
    net_box.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 4);
    net_box.pack_start(&proxy_grid, false, false, 0);
    notebook.append_page(&wrap_tab_scroll(&net_box), Some(&gtk::Label::new(Some("Red y Filtro"))));

    // ==================== 9. HOOKED KEYS ====================
    let keys_grid = make_grid();
    let hk_esc = gtk::CheckButton::with_label("Permitir Esc");
    let hk_alt_tab = gtk::CheckButton::with_label("Permitir Alt+Tab");
    let hk_alt_esc = gtk::CheckButton::with_label("Permitir Alt+Esc");
    let hk_alt_f4 = gtk::CheckButton::with_label("Permitir Alt+F4");
    let hk_ctrl_esc = gtk::CheckButton::with_label("Permitir Ctrl+Esc");
    let hk_prtsc = gtk::CheckButton::with_label("Permitir PrintScreen");
    let hk_super = gtk::CheckButton::with_label("Permitir tecla Super/Inicio");
    let hk_sticky = gtk::CheckButton::with_label("Permitir Sticky Keys (accesibilidad)");
    let hk_f = [
        gtk::CheckButton::with_label("F1"),
        gtk::CheckButton::with_label("F2"),
        gtk::CheckButton::with_label("F3"),
        gtk::CheckButton::with_label("F4"),
        gtk::CheckButton::with_label("F5 (Recargar)"),
        gtk::CheckButton::with_label("F6"),
        gtk::CheckButton::with_label("F7"),
        gtk::CheckButton::with_label("F8"),
        gtk::CheckButton::with_label("F9"),
        gtk::CheckButton::with_label("F10"),
        gtk::CheckButton::with_label("F11"),
        gtk::CheckButton::with_label("F12"),
    ];

    keys_grid.attach(&hk_esc, 0, 0, 1, 1);
    keys_grid.attach(&hk_alt_tab, 0, 1, 1, 1);
    keys_grid.attach(&hk_alt_esc, 0, 2, 1, 1);
    keys_grid.attach(&hk_alt_f4, 0, 3, 1, 1);
    keys_grid.attach(&hk_ctrl_esc, 0, 4, 1, 1);
    keys_grid.attach(&hk_prtsc, 0, 5, 1, 1);
    keys_grid.attach(&hk_super, 0, 6, 1, 1);
    keys_grid.attach(&hk_sticky, 0, 7, 1, 1);
    for (idx, chk) in hk_f.iter().enumerate() {
        let col = 1 + (idx / 6) as i32;
        let row = (idx % 6) as i32;
        keys_grid.attach(chk, col, row, 1, 1);
    }
    notebook.append_page(&wrap_tab_scroll(&keys_grid), Some(&gtk::Label::new(Some("Hooked Keys"))));

    // ==================== 10. SEGURIDAD Y PANTALLA ====================
    let sec_box = make_vbox();
    let allow_vm = gtk::CheckButton::with_label("Permitir ejecución en máquina virtual / WSL (allowVirtualMachine)");
    let allow_mirror = gtk::CheckButton::with_label("Permitir duplicado de pantallas (allowDisplayMirroring)");
    let internal_only = gtk::CheckButton::with_label("Exigir únicamente pantalla integrada de laptop (allowedDisplayBuiltinEnforce)");
    let ignore_disp_err = gtk::CheckButton::with_label("Ignorar errores de validación de monitores (allowedDisplaysIgnoreFailure)");
    let disp_always_on = gtk::CheckButton::with_label("Mantener pantalla siempre encendida (displayAlwaysOn)");
    let sys_always_on = gtk::CheckButton::with_label("Evitar suspensión del sistema durante el examen (systemAlwaysOn)");
    let allow_capture = gtk::CheckButton::with_label("Permitir compartir pantalla / captura de ventana (allowScreenSharing)");
    let disable_sess_lock = gtk::CheckButton::with_label("Desactivar LockScreen en cambio de sesión (disableSessionChangeLockScreen)");

    let disp_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let disp_max = gtk::SpinButton::with_range(1.0, 4.0, 1.0);
    disp_row.pack_start(&gtk::Label::new(Some("Máximo de pantallas permitidas:")), false, false, 0);
    disp_row.pack_start(&disp_max, false, false, 0);

    let clip_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let clipboard = gtk::ComboBoxText::new();
    clipboard.append(Some("0"), "0 — Permitir portapapeles normal");
    clipboard.append(Some("1"), "1 — Bloquear portapapeles completamente");
    clipboard.append(Some("2"), "2 — Portapapeles aislado (limpia al iniciar y salir)");
    clip_row.pack_start(&gtk::Label::new(Some("Política de portapapeles (clipboardPolicy):")), false, false, 0);
    clip_row.pack_start(&clipboard, false, false, 0);

    for w in [
        &allow_vm,
        &allow_mirror,
        &internal_only,
        &ignore_disp_err,
        &disp_always_on,
        &sys_always_on,
        &allow_capture,
        &disable_sess_lock,
    ] {
        sec_box.pack_start(w, false, false, 0);
    }
    sec_box.pack_start(&disp_row, false, false, 4);
    sec_box.pack_start(&clip_row, false, false, 4);
    notebook.append_page(&wrap_tab_scroll(&sec_box), Some(&gtk::Label::new(Some("Seguridad"))));

    outer.pack_start(&notebook, true, true, 0);
    window.add(&outer);

    let widgets = Rc::new(ConfigWidgets {
        start_url,
        quit_url,
        quit_url_confirm,
        reset_on_quit_url,
        allow_quit,
        allow_app_log,
        quit_pwd,
        admin_pwd,
        purpose,
        keep_encryption,
        file_pwd,
        config_key,
        view_mode,
        main_width,
        main_height,
        main_pos,
        show_taskbar,
        taskbar_height,
        show_side_menu,
        touch_optimized,
        show_time,
        show_reload,
        show_kb,
        show_wlan,
        show_log_btn,
        show_verificator,
        show_toolbar,
        allow_addr,
        main_url_policy,
        lock_color,
        audio_control,
        audio_mute,
        audio_set_vol,
        audio_vol,
        bat_low,
        bat_crit,
        enable_browser,
        title_suffix,
        main_allow_nav,
        main_allow_reload,
        main_reload_warn,
        popup_policy,
        popup_foreign,
        add_allow_addr,
        add_allow_nav,
        add_allow_reload,
        add_reload_warn,
        add_url_policy,
        add_width,
        add_height,
        add_pos,
        allow_find,
        allow_zoom,
        allow_print,
        allow_spell,
        allow_rclick,
        allow_mclick,
        allow_dev,
        allow_video,
        allow_audio_cap,
        del_cache,
        del_cookies_start,
        del_cookies_end,
        ua_mode,
        ua_custom,
        ua_suffix,
        allow_dl,
        allow_ul,
        allow_custom_dl_loc,
        show_fs_path,
        use_temp_dl,
        dl_dir,
        dl_pdf,
        pdf_toolbar,
        open_seb_cfg,
        send_ck,
        start_url_query,
        restart_use_start,
        restart_url,
        restart_pwd,
        restart_txt,
        allow_reconf,
        reconf_url,
        perm_store: perm_store.clone(),
        proh_store: proh_store.clone(),
        url_filter,
        content_filter,
        url_store: url_store.clone(),
        proxy_policy,
        http_proxy_chk,
        http_host,
        http_port,
        https_proxy_chk,
        https_host,
        https_port,
        socks_proxy_chk,
        socks_host,
        socks_port,
        bypass_list,
        hk_esc,
        hk_alt_tab,
        hk_alt_esc,
        hk_alt_f4,
        hk_ctrl_esc,
        hk_prtsc,
        hk_super,
        hk_sticky,
        hk_f,
        allow_vm,
        allow_mirror,
        disp_max,
        internal_only,
        ignore_disp_err,
        disp_always_on,
        sys_always_on,
        allow_capture,
        disable_sess_lock,
        clipboard,
    });

    widgets.populate(&state.borrow());

    // Tablas interactivas
    {
        let win = window.clone();
        let store = perm_store.clone();
        add_perm_btn.connect_clicked(move |_| {
            if let Some(rule) = prompt_add_permitted(&win) {
                store.insert_with_values(
                    None,
                    &[
                        (0, &rule.title),
                        (1, &rule.executable),
                        (2, &rule.arguments.join(" ")),
                        (3, &rule.autostart),
                        (4, &rule.icon_in_taskbar),
                    ],
                );
            }
        });
    }
    wire_delete_selected(&del_perm_btn, &perm_tree, &perm_store);

    {
        let win = window.clone();
        let store = proh_store.clone();
        add_proh_btn.connect_clicked(move |_| {
            if let Some(rule) = prompt_add_prohibited(&win) {
                store.insert_with_values(
                    None,
                    &[
                        (0, &rule.executable),
                        (1, &rule.description),
                        (2, &rule.strong_kill),
                    ],
                );
            }
        });
    }
    wire_delete_selected(&del_proh_btn, &proh_tree, &proh_store);

    {
        let win = window.clone();
        let store = url_store.clone();
        add_url_btn.connect_clicked(move |_| {
            if let Some(rule) = prompt_add_url_rule(&win) {
                let act = if rule.action == FilterAction::Allow {
                    "ALLOW"
                } else {
                    "BLOCK"
                };
                store.insert_with_values(
                    None,
                    &[
                        (0, &act),
                        (1, &rule.expression),
                        (2, &rule.regex),
                        (3, &rule.active),
                    ],
                );
            }
        });
    }
    wire_delete_selected(&del_url_btn, &url_tree, &url_store);

    // Botón Restablecer cliente (Reset Utility integrado)
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let w = Rc::clone(&widgets);
        let status = status_lbl.clone();
        reset_client_btn.connect_clicked(move |_| {
            let dlg = gtk::MessageDialog::new(
                Some(&win),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Question,
                gtk::ButtonsType::YesNo,
                "¿Seguro que deseas eliminar la configuración guardada del cliente (SebClientSettings.seb) y volver a los valores predeterminados?",
            );
            dlg.set_title("Restablecer cliente SEB-Linux");
            let resp = dlg.run();
            dlg.close();
            if resp == gtk::ResponseType::Yes {
                if let Err(error) = client_settings::reset() {
                    show_error(&win, &format!("No se pudo restablecer: {error:#}"));
                    return;
                }
                let demo = default_demo_config();
                w.populate(&demo);
                *st.borrow_mut() = demo;
                status.set_text("Configuración local del cliente restablecida");
            }
        });
    }

    // Botón Abrir .seb
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let cur_path = Rc::clone(&current_path);
        let w = Rc::clone(&widgets);
        let status = status_lbl.clone();

        open_btn.connect_clicked(move |_| {
            let chooser = gtk::FileChooserDialog::with_buttons(
                Some("Abrir archivo .seb"),
                Some(&win),
                gtk::FileChooserAction::Open,
                &[
                    ("Cancelar", gtk::ResponseType::Cancel),
                    ("Abrir", gtk::ResponseType::Accept),
                ],
            );
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Archivos Safe Exam Browser (*.seb)"));
            filter.add_pattern("*.seb");
            chooser.add_filter(filter);

            if chooser.run() == gtk::ResponseType::Accept {
                if let Some(path) = chooser.filename() {
                    chooser.close();
                    match load_local(&path, None) {
                        Ok((cfg, _)) => {
                            if authenticate_admin_for_config_tool(&cfg).unwrap_or(false) {
                                w.populate(&cfg);
                                *st.borrow_mut() = cfg;
                                status.set_text(&format!("Cargado: {}", path.display()));
                                *cur_path.borrow_mut() = Some(path);
                            }
                        }
                        Err(err) => show_error(&win, &format!("No se pudo abrir: {err}")),
                    }
                    return;
                }
            }
            chooser.close();
        });
    }

    // Botón Guardar .seb
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let w = Rc::clone(&widgets);
        let cur_path = Rc::clone(&current_path);
        let status = status_lbl.clone();

        save_btn.connect_clicked(move |_| {
            let cfg = w.collect(&st.borrow());
            *st.borrow_mut() = cfg.clone();

            let chooser = gtk::FileChooserDialog::with_buttons(
                Some("Guardar archivo .seb"),
                Some(&win),
                gtk::FileChooserAction::Save,
                &[
                    ("Cancelar", gtk::ResponseType::Cancel),
                    ("Guardar", gtk::ResponseType::Accept),
                ],
            );
            chooser.set_do_overwrite_confirmation(true);
            let certificate = gtk::FileChooserButton::new("Certificado X.509 (opcional)", gtk::FileChooserAction::Open);
            let certificate_filter = gtk::FileFilter::new();
            certificate_filter.set_name(Some("Certificado público RSA (.cer, .crt, .pem o .der)"));
            for pattern in ["*.cer", "*.crt", "*.pem", "*.der"] {
                certificate_filter.add_pattern(pattern);
            }
            certificate.add_filter(certificate_filter);
            let certificate_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            certificate_row.pack_start(&gtk::Label::new(Some("Cifrar con certificado")), false, false, 0);
            certificate_row.pack_start(&certificate, true, true, 0);
            certificate_row.show_all();
            chooser.set_extra_widget(&certificate_row);
            if let Some(ref existing) = *cur_path.borrow() {
                chooser.set_filename(existing);
            } else {
                chooser.set_current_name("examen.seb");
            }

            if chooser.run() == gtk::ResponseType::Accept {
                if let Some(path) = chooser.filename() {
                    let certificate_path = certificate.filename();
                    chooser.close();
                    let pwd = w.file_pwd.text().to_string();
                    let pwd_opt = if pwd.is_empty() { None } else { Some(pwd.as_str()) };
                    let save = || -> Result<String> {
                        if let Some(certificate_path) = certificate_path {
                            use std::io::Write;
                            let certificate = std::fs::read(certificate_path)?;
                            let (encrypted, key) = encode_config_for_certificate(&cfg, &certificate, pwd_opt)?;
                            let parent = path.parent().ok_or_else(|| anyhow!("ruta de salida inválida"))?;
                            let mut staged = tempfile::NamedTempFile::new_in(parent)?;
                            staged.write_all(&encrypted)?;
                            staged.as_file().sync_all()?;
                            staged.persist(&path)?;
                            Ok(key)
                        } else {
                            Ok(save_seb_file(&path, &cfg, pwd_opt)?)
                        }
                    };
                    match save() {
                        Ok(ck) => {
                            w.config_key.set_text(&ck);
                            status.set_text(&format!("Guardado: {}", path.display()));
                            *cur_path.borrow_mut() = Some(path);
                        }
                        Err(err) => show_error(&win, &format!("Error al guardar: {err}")),
                    }
                    return;
                }
            }
            chooser.close();
        });
    }

    // Botón Guardar como defecto
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let w = Rc::clone(&widgets);
        let status = status_lbl.clone();
        save_default_btn.connect_clicked(move |_| {
            let cfg = w.collect(&st.borrow());
            *st.borrow_mut() = cfg.clone();
            let save = || -> Result<String> {
                let (bytes, config_key) = encode_config(&cfg, None)?;
                client_settings::replace(&bytes)?;
                Ok(config_key)
            };
            match save() {
                Ok(ck) => {
                    w.config_key.set_text(&ck);
                    status.set_text(&format!("Defecto guardado: {}", client_settings::path().display()));
                }
                Err(err) => show_error(&win, &format!("No se pudo guardar: {err}")),
            }
        });
    }

    // Botón Probar en SEB-Linux (--dev-mode)
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let w = Rc::clone(&widgets);
        let status = status_lbl.clone();
        test_run_btn.connect_clicked(move |_| {
            let cfg = w.collect(&st.borrow());
            *st.borrow_mut() = cfg.clone();
            let temp = match tempfile::tempdir() {
                Ok(temp) => temp,
                Err(error) => {
                    show_error(&win, &format!("Error preparando prueba: {error}"));
                    return;
                }
            };
            let tmp_path = temp.path().join("preview.seb");
            if let Err(err) = save_seb_file(&tmp_path, &cfg, None) {
                show_error(&win, &format!("Error preparando prueba: {err}"));
                return;
            }
            let browser_bin = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("seb-browser")))
                .filter(|p| p.exists())
                .unwrap_or_else(|| PathBuf::from("seb-browser"));

            match Command::new(&browser_bin)
                .arg("--dev-mode")
                .arg(&tmp_path)
                .spawn()
            {
                Ok(mut child) => {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                        drop(temp);
                    });
                    status.set_text("SEB-Linux abierto en modo prueba");
                }
                Err(err) => show_error(&win, &format!("No se pudo lanzar seb-browser: {err}")),
            }
        });
    }

    // Botón Auditar Linux
    {
        let win = window.clone();
        let st = Rc::clone(&state);
        let w = Rc::clone(&widgets);
        audit_btn.connect_clicked(move |_| {
            let cfg = w.collect(&st.borrow());
            let rep = SecurityReport::audit(&cfg, false);
            let msg = format!(
                "Estado: {}\nSesión: {} (kiosco: {}, pantallas: {})\nVirtualización: {}\nProcesos prohibidos: {}\n\nViolaciones:\n{}\n\nAdvertencias:\n{}",
                if rep.passed { "APROBADO" } else { "BLOQUEADO" },
                rep.display.session_type,
                if rep.display.kiosk_compositor_detected { "sí" } else { "no" },
                rep.display.connected_displays,
                rep.vm.detected_vendor.as_deref().unwrap_or("ninguna"),
                rep.prohibited_processes.len(),
                if rep.violations.is_empty() { "Ninguna".into() } else { rep.violations.join("\n") },
                if rep.warnings.is_empty() { "Ninguna".into() } else { rep.warnings.join("\n") },
            );
            let dlg = gtk::MessageDialog::new(
                Some(&win),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Info,
                gtk::ButtonsType::Ok,
                &msg,
            );
            dlg.set_title("Auditoría de seguridad Linux");
            dlg.run();
            dlg.close();
        });
    }

    window.connect_delete_event(|_, _| {
        gtk::main_quit();
        gtk::glib::Propagation::Proceed
    });

    window.show_all();
    gtk::main();
    Ok(())
}

fn combo_i64(combo: &gtk::ComboBoxText, default: i64) -> i64 {
    combo
        .active_id()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(default)
}

fn position_combo() -> gtk::ComboBoxText {
    let c = gtk::ComboBoxText::new();
    c.append(Some("0"), "Izquierda");
    c.append(Some("1"), "Centro");
    c.append(Some("2"), "Derecha");
    c
}

fn url_policy_combo() -> gtk::ComboBoxText {
    let c = gtk::ComboBoxText::new();
    c.append(Some("0"), "0 — Nunca");
    c.append(Some("1"), "1 — Solo en error de carga");
    c.append(Some("2"), "2 — Antes de cargar el título");
    c.append(Some("3"), "3 — Siempre");
    c
}

fn section_label(text: &str) -> gtk::Label {
    let lbl = gtk::Label::new(None);
    lbl.set_markup(&format!("<b>{text}</b>"));
    lbl.set_xalign(0.0);
    lbl.set_margin_top(6);
    lbl
}

fn authenticate_admin_for_config_tool(cfg: &SebConfig) -> Result<bool> {
    if cfg.hashed_admin_password.is_none() {
        return Ok(true);
    }
    for attempt in 1..=5 {
        let msg = if attempt == 1 {
            "Esta configuración está protegida con contraseña de administrador.\nIngresa la contraseña para ver o editar los ajustes:"
        } else {
            "Contraseña incorrecta. Intenta de nuevo:"
        };
        let Some(pwd) = crate::browser::prompt_admin_password(
            "SEB-Linux Configuration Tool — Autenticación",
            msg,
        )?
        else {
            return Ok(false);
        };
        if cfg.verify_admin_password(&pwd) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn default_demo_config() -> SebConfig {
    let dict = SebConfig::build_sample_plist("http://127.0.0.1:8765", None);
    SebConfig::from_dictionary(&dict).expect("sample plist válido")
}

fn make_tree_view(store: &gtk::ListStore, headers: &[&str]) -> gtk::TreeView {
    let tv = gtk::TreeView::with_model(store);
    for (idx, title) in headers.iter().enumerate() {
        let col = gtk::TreeViewColumn::new();
        col.set_title(title);
        col.set_resizable(true);
        let cell = gtk::CellRendererText::new();
        gtk::prelude::TreeViewColumnExt::pack_start(&col, &cell, true);
        gtk::prelude::TreeViewColumnExt::add_attribute(&col, &cell, "text", idx as i32);
        tv.append_column(&col);
    }
    tv
}

fn wire_delete_selected(btn: &gtk::Button, tree: &gtk::TreeView, store: &gtk::ListStore) {
    let tv = tree.clone();
    let st = store.clone();
    btn.connect_clicked(move |_| {
        if let Some((_, iter)) = tv.selection().selected() {
            st.remove(&iter);
        }
    });
}

fn prompt_add_permitted(parent: &gtk::Window) -> Option<ProcessRule> {
    let dlg = gtk::Dialog::with_buttons(
        Some("Añadir aplicación permitida"),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Añadir", gtk::ResponseType::Accept),
        ],
    );
    let grid = make_grid();
    let title_e = gtk::Entry::new();
    title_e.set_placeholder_text(Some("Ej: Zoom o Calculadora"));
    let exec_e = gtk::Entry::new();
    exec_e.set_placeholder_text(Some("Ej: zoom, gnome-calculator"));
    let args_e = gtk::Entry::new();
    args_e.set_placeholder_text(Some("Opcional"));
    let auto_chk = gtk::CheckButton::with_label("Iniciar automáticamente al abrir SEB (autostart)");
    let bar_chk = gtk::CheckButton::with_label("Mostrar botón en la barra inferior");
    bar_chk.set_active(true);

    add_row(&grid, 0, "Título:", &title_e);
    add_row(&grid, 1, "Ejecutable:", &exec_e);
    add_row(&grid, 2, "Argumentos:", &args_e);
    grid.attach(&auto_chk, 1, 3, 1, 1);
    grid.attach(&bar_chk, 1, 4, 1, 1);
    dlg.content_area().add(&grid);
    dlg.show_all();

    let resp = dlg.run();
    let title = title_e.text().to_string();
    let exec = exec_e.text().to_string();
    let args: Vec<String> = args_e
        .text()
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    let autostart = auto_chk.is_active();
    let in_bar = bar_chk.is_active();
    dlg.close();

    if resp == gtk::ResponseType::Accept && !exec.trim().is_empty() {
        let display = if title.trim().is_empty() { &exec } else { &title };
        let mut rule = ProcessRule::simple_permitted(display, exec.trim(), autostart);
        rule.arguments = args;
        rule.icon_in_taskbar = in_bar;
        Some(rule)
    } else {
        None
    }
}

fn prompt_add_prohibited(parent: &gtk::Window) -> Option<ProcessRule> {
    let dlg = gtk::Dialog::with_buttons(
        Some("Añadir proceso prohibido"),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Añadir", gtk::ResponseType::Accept),
        ],
    );
    let grid = make_grid();
    let exec_e = gtk::Entry::new();
    exec_e.set_placeholder_text(Some("Ej: obs, discord, anydesk"));
    let desc_e = gtk::Entry::new();
    desc_e.set_placeholder_text(Some("Descripción opcional"));
    let strong_chk = gtk::CheckButton::with_label("Cierre forzado (SIGKILL / strongKill)");

    add_row(&grid, 0, "Ejecutable:", &exec_e);
    add_row(&grid, 1, "Descripción:", &desc_e);
    grid.attach(&strong_chk, 1, 2, 1, 1);
    dlg.content_area().add(&grid);
    dlg.show_all();

    let resp = dlg.run();
    let exec = exec_e.text().to_string();
    let desc = desc_e.text().to_string();
    let strong = strong_chk.is_active();
    dlg.close();

    if resp == gtk::ResponseType::Accept && !exec.trim().is_empty() {
        let mut rule = ProcessRule::simple_prohibited(
            exec.trim(),
            if desc.trim().is_empty() { exec.trim() } else { desc.trim() },
        );
        rule.strong_kill = strong;
        Some(rule)
    } else {
        None
    }
}

fn prompt_add_url_rule(parent: &gtk::Window) -> Option<UrlFilterRule> {
    let dlg = gtk::Dialog::with_buttons(
        Some("Añadir regla de filtro URL"),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Añadir", gtk::ResponseType::Accept),
        ],
    );
    let grid = make_grid();
    let action_combo = gtk::ComboBoxText::new();
    action_combo.append(Some("ALLOW"), "ALLOW (Permitir)");
    action_combo.append(Some("BLOCK"), "BLOCK (Bloquear)");
    action_combo.set_active_id(Some("ALLOW"));
    let expr_e = gtk::Entry::new();
    expr_e.set_placeholder_text(Some("Ej: http://127.0.0.1:8765/*"));
    let regex_chk = gtk::CheckButton::with_label("Usar expresión regular (Regex)");

    add_row(&grid, 0, "Acción:", &action_combo);
    add_row(&grid, 1, "Expresión:", &expr_e);
    grid.attach(&regex_chk, 1, 2, 1, 1);
    dlg.content_area().add(&grid);
    dlg.show_all();

    let resp = dlg.run();
    let act = action_combo
        .active_id()
        .map(|s| s.to_string())
        .unwrap_or_else(|| "ALLOW".into());
    let expr = expr_e.text().to_string();
    let is_regex = regex_chk.is_active();
    dlg.close();

    if resp == gtk::ResponseType::Accept && !expr.trim().is_empty() {
        Some(UrlFilterRule {
            active: true,
            action: if act == "ALLOW" {
                FilterAction::Allow
            } else {
                FilterAction::Block
            },
            expression: expr.trim().to_string(),
            regex: is_regex,
        })
    } else {
        None
    }
}

fn host_port_box(host: &gtk::Entry, port: &gtk::SpinButton) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    host.set_hexpand(true);
    host.set_placeholder_text(Some("host o IP"));
    b.pack_start(host, true, true, 0);
    b.pack_start(&gtk::Label::new(Some(":")), false, false, 0);
    b.pack_start(port, false, false, 0);
    b
}

fn make_grid() -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(12);
    grid.set_margin_top(14);
    grid.set_margin_bottom(14);
    grid.set_margin_start(14);
    grid.set_margin_end(14);
    grid
}

fn make_compact_grid() -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(10);
    grid.set_margin_top(4);
    grid.set_margin_bottom(4);
    grid
}

fn make_vbox() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.set_margin_top(12);
    b.set_margin_bottom(12);
    b.set_margin_start(14);
    b.set_margin_end(14);
    b
}

fn add_row(grid: &gtk::Grid, row: i32, label: &str, widget: &impl IsA<gtk::Widget>) {
    let lbl = gtk::Label::new(Some(label));
    lbl.set_xalign(1.0);
    widget.set_hexpand(true);
    grid.attach(&lbl, 0, row, 1, 1);
    grid.attach(widget, 1, row, 1, 1);
}

fn wrap_scroll(widget: &impl IsA<gtk::Widget>, min_height: i32) -> gtk::ScrolledWindow {
    let sc = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sc.set_shadow_type(gtk::ShadowType::In);
    sc.set_min_content_height(min_height);
    sc.add(widget);
    sc
}

fn wrap_tab_scroll(widget: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let sc = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sc.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sc.add(widget);
    sc
}

fn show_error(parent: &gtk::Window, msg: &str) {
    let dlg = gtk::MessageDialog::new(
        Some(parent),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Error,
        gtk::ButtonsType::Ok,
        msg,
    );
    dlg.run();
    dlg.close();
}
