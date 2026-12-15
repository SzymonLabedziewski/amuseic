#![allow(non_camel_case_types, dead_code)]

use std::ffi::{CStr, c_char, c_double, c_int, c_long, c_void};

pub type aauth_status = c_int;
pub const AAUTH_OK: aauth_status = 0;
pub const AAUTH_INVALID_ARGUMENT: aauth_status = 1;
pub const AAUTH_INVALID_DATA: aauth_status = 2;
pub const AAUTH_BUFFER_TOO_SMALL: aauth_status = 3;
pub const AAUTH_NETWORK_ERROR: aauth_status = 4;
pub const AAUTH_AUTHENTICATION_ERROR: aauth_status = 5;
pub const AAUTH_INTERNAL_ERROR: aauth_status = 6;
pub const AAUTH_UNSUPPORTED: aauth_status = 7;

pub type aauth_device_platform = c_int;
pub const AAUTH_DEVICE_AUTOMATIC: aauth_device_platform = 0;
pub const AAUTH_DEVICE_ANDROID: aauth_device_platform = 4;

pub type aauth_session_kind = c_int;
pub const AAUTH_SESSION_ACCOUNT: aauth_session_kind = 0;
pub const AAUTH_SESSION_STORE: aauth_session_kind = 1;

pub const AAUTH_SAP_PLATFORM_ANDROID: u32 = 66;

#[repr(C)]
pub struct aauth_client {
    _private: [u8; 0],
}

#[repr(C)]
pub struct aauth_store_session {
    _private: [u8; 0],
}

#[repr(C)]
pub struct aauth_sap_session {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct aauth_client_buffer {
    pub data: *mut u8,
    pub size: usize,
}

impl Default for aauth_client_buffer {
    fn default() -> Self {
        Self {
            data: std::ptr::null_mut(),
            size: 0,
        }
    }
}

#[repr(C)]
pub struct aauth_http_request {
    pub url: *const c_char,
    pub method: *const c_char,
    pub headers_json: *const c_char,
    pub body: *const u8,
    pub body_size: usize,
}

#[repr(C)]
pub struct aauth_http_response {
    pub status: c_long,
    pub body: aauth_client_buffer,
    pub headers_json: aauth_client_buffer,
}

pub type aauth_transport_callback = Option<
    unsafe extern "C" fn(*mut c_void, *const aauth_http_request, *mut aauth_http_response) -> c_int,
>;
pub type aauth_http_observer =
    Option<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, c_long, c_double)>;
pub type aauth_clock_callback = Option<unsafe extern "C" fn(*mut c_void) -> i64>;
pub type aauth_two_factor_callback =
    Option<unsafe extern "C" fn(*mut c_void, *mut c_char, usize, *mut usize) -> c_int>;

#[repr(C)]
pub struct aauth_client_options {
    pub transport: aauth_transport_callback,
    pub observer: aauth_http_observer,
    pub clock: aauth_clock_callback,
    pub context: *mut c_void,
}

#[repr(C)]
pub struct aauth_mac_device {
    pub model: *const c_char,
    pub macos_version: *const c_char,
    pub macos_build: *const c_char,
}

#[repr(C)]
pub struct aauth_iphone_device {
    pub model: *const c_char,
    pub ios_version: *const c_char,
    pub ios_build: *const c_char,
}

#[repr(C)]
pub struct aauth_device_headers {
    pub user_agent: *const c_char,
    pub client_info: *const c_char,
}

#[repr(C)]
pub struct aauth_client_config {
    pub directory: *const c_char,
    pub options: *const aauth_client_options,
    pub platform: aauth_device_platform,
    pub mac_device: *const aauth_mac_device,
    pub iphone_device: *const aauth_iphone_device,
    pub serial_number: *const c_char,
    pub headers: *const aauth_device_headers,
    pub headers_json: *const c_char,
    pub state: *const u8,
    pub state_size: usize,
}

unsafe extern "C" {
    pub fn aauth_client_last_error() -> *const c_char;
    pub fn aauth_client_create(
        config: *const aauth_client_config,
        output: *mut *mut aauth_client,
    ) -> aauth_status;
    pub fn aauth_client_free(client: *mut aauth_client);
    pub fn aauth_client_state(
        client: *const aauth_client,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_client_session_data(
        client: *const aauth_client,
        kind: aauth_session_kind,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_client_set_session_data(
        client: *mut aauth_client,
        kind: aauth_session_kind,
        data: *const u8,
        size: usize,
    ) -> aauth_status;
    pub fn aauth_client_store_headers(
        client: *mut aauth_client,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_client_store_login(
        client: *mut aauth_client,
        email: *const c_char,
        password: *const c_char,
        callback: aauth_two_factor_callback,
        context: *mut c_void,
        output: *mut *mut aauth_store_session,
    ) -> aauth_status;
    pub fn aauth_store_session_free(session: *mut aauth_store_session);
    pub fn aauth_store_session_from_plist(
        data: *const u8,
        size: usize,
        output: *mut *mut aauth_store_session,
    ) -> aauth_status;
    pub fn aauth_store_session_plist(
        session: *const aauth_store_session,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_store_session_info(
        session: *const aauth_store_session,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_store_session_headers(
        session: *const aauth_store_session,
        url: *const c_char,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_client_store_request(
        client: *mut aauth_client,
        session: *mut aauth_store_session,
        request: *const aauth_http_request,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_client_buffer_alloc(size: usize, output: *mut aauth_client_buffer)
    -> aauth_status;
    pub fn aauth_client_buffer_free(buffer: *mut aauth_client_buffer);

    pub fn aauth_sap_last_error() -> *const c_char;
    pub fn aauth_sap_session_create(
        cert: *const u8,
        cert_size: usize,
        platform: u32,
        output: *mut *mut aauth_sap_session,
    ) -> aauth_status;
    pub fn aauth_sap_session_free(session: *mut aauth_sap_session);
    pub fn aauth_sap_session_request(
        session: *const aauth_sap_session,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
    pub fn aauth_sap_session_finish(
        session: *mut aauth_sap_session,
        reply: *const u8,
        reply_size: usize,
    ) -> aauth_status;
    pub fn aauth_sap_session_sign(
        session: *const aauth_sap_session,
        body: *const u8,
        body_size: usize,
        output: *mut aauth_client_buffer,
    ) -> aauth_status;
}

pub fn last_sap_error_message() -> String {
    unsafe {
        let ptr = aauth_sap_last_error();
        if ptr.is_null() {
            return String::new();
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

pub fn last_error_message() -> String {
    unsafe {
        let ptr = aauth_client_last_error();
        if ptr.is_null() {
            return String::new();
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

pub struct OwnedBuffer(pub aauth_client_buffer);

impl OwnedBuffer {
    pub fn as_slice(&self) -> &[u8] {
        if self.0.data.is_null() || self.0.size == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.0.data, self.0.size) }
        }
    }

    pub fn to_vec(&self) -> Vec<u8> {
        self.as_slice().to_vec()
    }
}

impl Drop for OwnedBuffer {
    fn drop(&mut self) {
        unsafe {
            aauth_client_buffer_free(&mut self.0);
        }
    }
}
