//! Compiler & runtime frontend `"HTML + EvernightLanguage"` (`evernight_web`).
//!
//! Mengompilasi AST EvernightLanguage (`.eve`) ke JavaScript ES2022 dengan paritas
//! semantik penuh terhadap VM, membundel impor berkas relatif, memproses dokumen
//! HTML berisi `<script type="text/evernight">` / `<style type="text/evernight">`,
//! serta menyediakan pustaka browser murni Bahasa Indonesia (`dom`, `gaya`, `kanvas`, `animasi`).

pub mod bundler;
pub mod html;
pub mod runtime;
pub mod transpiler;

pub use bundler::{bundle_file, bundle_source, bundle_source_with_opts, BundleOutput};
pub use html::{proses_berkas_html, proses_html, HtmlProcessOptions, HtmlProcessOutput};
pub use runtime::{rakit_runtime, RuntimeOptions};
pub use transpiler::{
    is_builtin_frontend_module, transpile_ast, transpile_source, TranspileOptions, TranspileOutput,
};
