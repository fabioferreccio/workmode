fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows" || system == "linux") {
        tauri_build::build();
    }
}
