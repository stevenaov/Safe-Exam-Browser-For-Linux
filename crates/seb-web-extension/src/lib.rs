#![cfg(target_os = "linux")]

use glib::{ffi::GVariant, gobject_ffi::GObject, prelude::*, translate::*};
use seb_config::{compute_config_key_hash, UrlFilterEngine, WebPolicy};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    rc::Rc,
};
use url::Url;

// WebKitGTK 4.1 does not share the GTK3 Rust UI bindings for its web-process APIs.
// Connect the two GObject signals via GLib and bind only the remaining C functions.
#[link(name = "webkit2gtk-4.1")]
extern "C" {
    fn webkit_uri_request_get_uri(request: *mut GObject) -> *const c_char;
    fn webkit_uri_request_get_http_headers(request: *mut GObject) -> *mut SoupMessageHeaders;
    fn webkit_script_world_get_default() -> *mut GObject;
    fn webkit_frame_is_main_frame(frame: *mut GObject) -> glib::ffi::gboolean;
    fn webkit_frame_get_uri(frame: *mut GObject) -> *const c_char;
    fn webkit_frame_get_js_context(frame: *mut GObject) -> *mut GObject;
}

#[link(name = "javascriptcoregtk-4.1")]
extern "C" {
    fn jsc_context_evaluate(
        context: *mut GObject,
        code: *const c_char,
        length: isize,
    ) -> *mut GObject;
    fn jsc_context_set_value(context: *mut GObject, name: *const c_char, value: *mut GObject);
    fn jsc_value_new_functionv(
        context: *mut GObject,
        name: *const c_char,
        callback: Option<unsafe extern "C" fn(*const c_char, *mut c_void) -> *mut c_char>,
        user_data: *mut c_void,
        destroy_notify: glib::ffi::GDestroyNotify,
        return_type: glib::ffi::GType,
        n_parameters: u32,
        parameter_types: *mut glib::ffi::GType,
    ) -> *mut GObject;
}

#[repr(C)]
struct SoupMessageHeaders {
    _private: [u8; 0],
}

#[link(name = "soup-3.0")]
extern "C" {
    fn soup_message_headers_remove(headers: *mut SoupMessageHeaders, name: *const c_char);
    fn soup_message_headers_replace(
        headers: *mut SoupMessageHeaders,
        name: *const c_char,
        value: *const c_char,
    );
}

struct RequestPolicy {
    config_key: Option<(String, String)>,
    send_config_key: bool,
    content_filter: Option<UrlFilterEngine>,
}

impl RequestPolicy {
    fn from_settings(settings: WebPolicy) -> Self {
        Self {
            config_key: settings
                .exam_origin
                .map(|origin| (origin, settings.config_key)),
            send_config_key: settings.send_config_key,
            content_filter: settings
                .content_rules
                .map(|rules| UrlFilterEngine::new(true, &rules)),
        }
    }

    fn handle(&self, request: &glib::Object) -> bool {
        // The URI and headers are borrowed from the live WebKitURIRequest and used only here.
        let uri = unsafe { webkit_uri_request_get_uri(request.as_ptr()) };
        if uri.is_null() {
            return false;
        }
        let Ok(raw) = unsafe { CStr::from_ptr(uri) }.to_str() else {
            return self.content_filter.is_some();
        };
        let url = Url::parse(raw);
        let is_inline = url
            .as_ref()
            .is_ok_and(|url| matches!(url.scheme(), "data" | "blob"));
        if self
            .content_filter
            .as_ref()
            .is_some_and(|filter| !is_inline && !filter.is_allowed(raw))
        {
            return true;
        }

        if self.send_config_key {
            let headers = unsafe { webkit_uri_request_get_http_headers(request.as_ptr()) };
            if !headers.is_null() {
                let name = c"X-SafeExamBrowser-ConfigKeyHash";
                // WebKit emits send-request again on redirects. Clear any previous value
                // before deciding if the new URL belongs to the configured exam origin.
                unsafe { soup_message_headers_remove(headers, name.as_ptr()) };
                if let Some(hash) = self.config_hash(raw, url.ok().as_ref()) {
                    if let Ok(hash) = CString::new(hash) {
                        unsafe {
                            soup_message_headers_replace(headers, name.as_ptr(), hash.as_ptr())
                        };
                    }
                }
            }
        }
        false
    }

    fn config_hash(&self, raw_url: &str, url: Option<&Url>) -> Option<String> {
        let (origin, key) = self.config_key.as_ref()?;
        (url?.origin().ascii_serialization() == *origin)
            .then(|| compute_config_key_hash(raw_url, key))
    }

    fn initialize_page_api(self: &Rc<Self>, frame: &glib::Object) {
        // Only the exam's top-level document receives the URL-bound Config Key.
        let frame = frame.as_ptr();
        if unsafe { webkit_frame_is_main_frame(frame) } == 0 {
            return;
        }
        let uri = unsafe { webkit_frame_get_uri(frame) };
        if uri.is_null() {
            return;
        }
        let Ok(uri) = unsafe { CStr::from_ptr(uri) }.to_str() else {
            return;
        };
        if self
            .config_hash(uri, Url::parse(uri).ok().as_ref())
            .is_none()
        {
            return;
        }
        let context = unsafe { webkit_frame_get_js_context(frame) };
        if context.is_null() {
            return;
        }

        let mut string_type = glib::Type::STRING.into_glib();
        let name = c"__sebLinuxConfigHash";
        // JavaScriptCore owns a reference to the policy until the function is collected.
        let function = unsafe {
            jsc_value_new_functionv(
                context,
                name.as_ptr(),
                Some(hash_for_javascript),
                Rc::into_raw(Rc::clone(self)).cast_mut().cast(),
                Some(drop_policy),
                string_type,
                1,
                &mut string_type,
            )
        };
        if function.is_null() {
            return;
        }
        unsafe {
            jsc_context_set_value(context, name.as_ptr(), function);
            glib::gobject_ffi::g_object_unref(function);
        }

        let code = concat!(
            r#"(() => {
            const configHash = window.__sebLinuxConfigHash;
            const location = window.location;
            delete window.__sebLinuxConfigHash;
            Object.defineProperty(window, "SafeExamBrowser", {
                value: Object.freeze({
                    version: "SEB_Linux_"#,
            env!("CARGO_PKG_VERSION"),
            r#"",
                    security: Object.freeze({
                        get configKey() { return configHash(location.href); },
                        updateKeys(callback) { if (typeof callback === "function") callback(); }
                    })
                })
            });
        })();"#
        );
        let result =
            unsafe { jsc_context_evaluate(context, code.as_ptr().cast(), code.len() as isize) };
        if !result.is_null() {
            unsafe { glib::gobject_ffi::g_object_unref(result) };
        }
    }
}

unsafe extern "C" fn hash_for_javascript(uri: *const c_char, data: *mut c_void) -> *mut c_char {
    if uri.is_null() {
        return std::ptr::null_mut();
    }
    let policy = &*data.cast::<RequestPolicy>();
    let Ok(uri) = CStr::from_ptr(uri).to_str() else {
        return std::ptr::null_mut();
    };
    let Some(hash) = policy.config_hash(uri, Url::parse(uri).ok().as_ref()) else {
        return std::ptr::null_mut();
    };
    // The JSC string marshaller owns and frees the GLib-allocated result.
    let hash = CString::new(hash).expect("hex digest contains no NUL");
    glib::ffi::g_strdup(hash.as_ptr())
}

unsafe extern "C" fn drop_policy(data: *mut c_void) {
    drop(Rc::from_raw(data.cast::<RequestPolicy>()));
}

/// # Safety
/// WebKit calls this with a valid WebKitWebExtension and an optional GVariant.
#[no_mangle]
pub unsafe extern "C" fn webkit_web_extension_initialize_with_user_data(
    extension: *mut GObject,
    user_data: *mut GVariant,
) {
    if extension.is_null() || user_data.is_null() {
        return;
    }
    let variant: Borrowed<glib::Variant> = from_glib_borrow(user_data);
    let Some(json) = variant.str() else {
        return;
    };
    let Ok(settings) = serde_json::from_str::<WebPolicy>(json) else {
        return;
    };
    let policy = Rc::new(RequestPolicy::from_settings(settings));
    let extension: Borrowed<glib::Object> = from_glib_borrow(extension);
    let page_policy = Rc::clone(&policy);
    extension.connect_local("page-created", false, move |values| {
        let page = values[1]
            .get::<glib::Object>()
            .expect("WebKit supplies the new page");
        let policy = Rc::clone(&page_policy);
        page.connect_local("send-request", false, move |values| {
            let request = values[1]
                .get::<glib::Object>()
                .expect("WebKit supplies the URI request");
            Some(policy.handle(&request).to_value())
        });
        None
    });
    let world: Borrowed<glib::Object> = from_glib_borrow(webkit_script_world_get_default());
    world.connect_local("window-object-cleared", false, move |values| {
        let frame = values[2]
            .get::<glib::Object>()
            .expect("WebKit supplies the script frame");
        policy.initialize_page_api(&frame);
        None
    });
}
