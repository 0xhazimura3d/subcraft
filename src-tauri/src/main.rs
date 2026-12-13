// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    {
        // AppImages bundle WebKitGTK from the build host, whose DMABUF renderer aborts
        // (SIGABRT in WebKitWebProcess) when talking to newer host Mesa/GBM drivers on
        // distros like Fedora/Arch Wayland. Disable DMABUF cleanly inside AppImages
        // before GTK/WebKit initializes unless the user explicitly overrides it.
        if std::env::var_os("APPIMAGE").is_some()
            && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }

    subcraft_lib::run()
}
