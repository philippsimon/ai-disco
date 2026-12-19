fn main() {
    // The YouTube windows (#183) may call only the `ytap` commands; the
    // inlined plugin gets its own permissions for that (capabilities/youtube.json).
    tauri_build::try_build(tauri_build::Attributes::new().plugin(
        "ytap",
        tauri_build::InlinedPlugin::new().commands(&["chunk", "report", "captions"]),
    ))
    .expect("failed to run tauri-build");
}
