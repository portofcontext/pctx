Go shim exposing the TypeScript native checker over a two-function C ABI.

    char* tsgo_check(const char* request_json);  // returns malloc'd JSON, caller frees
    void  tsgo_free(char* ptr);

Request/response JSON shapes are defined in `../src/ffi.rs` (`CheckRequest`, `CheckResponse`).
Lib `.d.ts` files come from the checker's embedded bundled libs; no files are read from disk.
Cap the Go heap with `debug.SetMemoryLimit` on first call.
