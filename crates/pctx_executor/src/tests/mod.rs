use std::sync::Once;

static INIT_CRYPTO: Once = Once::new();

/// Initialize rustls crypto provider for tests that use network operations
#[allow(dead_code)]
pub(crate) fn init_rustls_crypto() {
    INIT_CRYPTO.call_once(|| {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

mod callback_usage;
mod concurrent_execute;
mod default_export_capture;
mod diagnostic_filtering;
mod mcp_client_usage;
mod module_loading;
mod output_capture;
mod runtime_execution;
mod runtime_globals;
mod runtime_semantics;
mod timeout;
mod type_checking;
