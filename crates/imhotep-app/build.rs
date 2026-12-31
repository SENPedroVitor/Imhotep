fn main() {
    // Leave room for the editor state and nested WebView2 callbacks on the UI thread.
    if std::env::var("TARGET").is_ok_and(|target| target.ends_with("windows-msvc")) {
        println!("cargo:rustc-link-arg-bin=imhotep=/STACK:16777216");
    }
}
