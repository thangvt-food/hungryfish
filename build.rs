fn main() {
    // Tauri embeds frontendDist at compile time, so edits under ui/ must re-run this
    // script or the binary keeps serving the previous snapshot of the frontend.
    println!("cargo:rerun-if-changed=ui");
    tauri_build::build()
}
