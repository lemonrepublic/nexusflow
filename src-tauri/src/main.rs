#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod workflow;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![workflow::run_workflow])
        .run(tauri::generate_context!())
        .expect("error while running NexusFlow");
}
