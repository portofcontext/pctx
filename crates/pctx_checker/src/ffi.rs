//! Raw FFI to the Go shim (built by `build.rs`) plus the JSON request/response types.

use serde::{Deserialize, Serialize};

use crate::CheckError;

/// One in-memory source file handed to the checker.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceFile {
    /// Absolute virtual file name, e.g. `/sdk.d.ts`.
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CheckRequest {
    /// Root files. All are type checked; diagnostics are returned for every file.
    pub(crate) files: Vec<SourceFile>,
    /// Compiler options, as tsconfig `compilerOptions` JSON.
    pub(crate) compiler_options: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RawDiagnostic {
    /// File the diagnostic belongs to (`None` for global diagnostics).
    pub(crate) file: Option<String>,
    /// 1-indexed.
    pub(crate) line: Option<u32>,
    /// 1-indexed.
    pub(crate) column: Option<u32>,
    pub(crate) code: u32,
    /// `"error" | "warning" | "suggestion" | "message"`
    pub(crate) category: String,
    /// Flattened message chain.
    pub(crate) message: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CheckResponse {
    pub(crate) diagnostics: Option<Vec<RawDiagnostic>>,
    /// Set if the shim itself failed (bad request, recovered panic).
    pub(crate) error: Option<String>,
}

unsafe extern "C" {
    fn tsgo_check(request_json: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    fn tsgo_free(ptr: *mut std::ffi::c_char);
}

/// Go registers its library startup hook in `.ctors`, which MinGW runs and the MSVC runtime
/// doesn't, so without this the Go runtime never starts and the first call hangs
/// (golang/go#20982). `.CRT$XCU` is where the MSVC runtime looks for initializers.
#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
#[used]
#[unsafe(link_section = ".CRT$XCU")]
static GO_INIT: unsafe extern "C" fn() = {
    unsafe extern "C" {
        fn _rt0_amd64_windows_lib();
    }
    _rt0_amd64_windows_lib
};

/// Run one check through the shim. Thread-safe; the Go side handles concurrency.
pub(crate) fn check(request: &CheckRequest) -> Result<CheckResponse, CheckError> {
    // Keeps the object that holds GO_INIT in the link.
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    std::hint::black_box(&GO_INIT);

    let json = serde_json::to_string(request).map_err(|e| CheckError::Internal(e.to_string()))?;
    // serde_json escapes NUL in strings, so the request never contains an interior NUL.
    let request = std::ffi::CString::new(json).map_err(|e| CheckError::Internal(e.to_string()))?;
    // SAFETY: the shim returns a NUL-terminated C string that we free with `tsgo_free`.
    let bytes = unsafe {
        let ptr = tsgo_check(request.as_ptr());
        let bytes = std::ffi::CStr::from_ptr(ptr).to_bytes().to_vec();
        tsgo_free(ptr);
        bytes
    };
    serde_json::from_slice(&bytes).map_err(|e| CheckError::Internal(e.to_string()))
}
