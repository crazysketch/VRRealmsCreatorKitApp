// No console window next to the app in a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started by the app itself for one Workshop change: do it and leave, with no window.
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--workshop" {
        std::process::exit(vrrealms_creator_kit_lib::workshop_child(&args[2]));
    }
    vrrealms_creator_kit_lib::run()
}
