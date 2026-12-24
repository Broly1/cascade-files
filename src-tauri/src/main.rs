// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The AppImage mounts at a new path on every launch, so GStreamer rescans
    // all bundled plugins each time. The AppImage's startup script also asks for
    // one scanner process per plugin, which freezes the page for seconds: share one.
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPDIR").is_some() {
        // SAFETY: nothing else is running yet; no other thread reads the environment.
        unsafe { std::env::set_var("GST_REGISTRY_REUSE_PLUGIN_SCANNER", "yes") };
    }
    // With the WebKit of the Flatpak runtime (2.54), icons drawn by the GPU turn into
    // pieces of other pictures, so far seen on COSMIC in a virtual machine: draw on
    // the CPU there. Setting the variable by hand, even to 0, still wins.
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/.flatpak-info").exists()
        && std::env::var_os("WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_none()
    {
        // SAFETY: as above.
        unsafe { std::env::set_var("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1") };
    }
    cascade_files_lib::run()
}
