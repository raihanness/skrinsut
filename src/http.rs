//! One short-lived WinHTTP session per request. Never follow redirects:
//! uploads carry credentials and the release check only needs Location.
use crate::wide;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

// Drop the request before its parent handles.
pub struct Response {
    request: Handle,
    _connection: Handle,
    _session: Handle,
    pub status: u32,
}
impl Response {
    pub fn location(&self) -> Option<String> {
        let mut buf = [0u16; 512];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        unsafe {
            if WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
                null_mut(),
            ) == 0
            {
                return None;
            }
        }
        String::from_utf16(&buf[..bytes as usize / 2]).ok()
    }
    pub fn read(&self, result: &mut [u8]) -> Option<usize> {
        let mut used = 0;
        while used < result.len() {
            let mut n = 0;
            unsafe {
                if WinHttpReadData(
                    self.request.0,
                    result[used..].as_mut_ptr().cast(),
                    (result.len() - used) as u32,
                    &mut n,
                ) == 0
                {
                    return None;
                }
            }
            if n == 0 {
                break;
            }
            used += n as usize;
        }
        Some(used)
    }
}
pub fn request(
    host: &str,
    port: u16,
    tls: bool,
    route: &str,
    post: Option<(&str, &[u8])>,
) -> Option<Response> {
    let (method, headers, bytes, send, receive) = match post {
        Some((headers, bytes)) => ("POST", wide(headers), bytes, 20000, 25000),
        None => ("HEAD", Vec::new(), &[][..], 5000, 5000),
    };
    unsafe {
        let agent = wide(if post.is_some() {
            concat!("Skrinsut/", env!("CARGO_PKG_VERSION"))
        } else {
            "Skrinsut"
        });
        let policy = if tls {
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        } else {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        };
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), policy, null(), null(), 0))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, send, receive) == 0 {
            return None;
        }
        let connection = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
        let route = wide(route);
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            wide(method).as_ptr(),
            route.as_ptr(),
            null(),
            null(),
            null(),
            if tls { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        let redirect = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&redirect as *const u32).cast(),
            4,
        ) == 0
        {
            return None;
        }
        let length = bytes.len() as u32;
        if WinHttpSendRequest(
            req.0,
            if headers.is_empty() {
                null()
            } else {
                headers.as_ptr()
            },
            headers.len().saturating_sub(1) as u32,
            if bytes.is_empty() {
                null()
            } else {
                bytes.as_ptr().cast()
            },
            length,
            length,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        ) == 0
        {
            return None;
        }
        Some(Response {
            request: req,
            _connection: connection,
            _session: session,
            status,
        })
    }
}
