use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::thread::{self, JoinHandle};

use iced::advanced::graphics::text::font_system;
use iced::wgpu::{Backends, Instance, InstanceDescriptor};

const BACKEND: &str = "WGPU_BACKEND";
const DRIVERS: &str = "VK_DRIVER_FILES";

/// Loading every installed Vulkan driver and OpenGL takes about 100 ms, so this keeps only the
/// Vulkan drivers for the GPUs in this machine. Leaves the defaults when unsure.
///
/// # Safety
/// Changes environment variables, so no other thread may be running.
pub unsafe fn select_drivers() {
    if [BACKEND, DRIVERS, "VK_ICD_FILENAMES"]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
    {
        return;
    }
    if let Some(drivers) = drivers_for(&gpu_vendors(), &installed_drivers()) {
        unsafe {
            std::env::set_var(BACKEND, "vulkan");
            std::env::set_var(DRIVERS, drivers);
        }
    }
}

/// Loads fonts and the GPU driver while the monitors are being captured.
pub fn warm_up() -> JoinHandle<Instance> {
    thread::spawn(|| {
        thread::spawn(font_system);
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::from_env().unwrap_or(Backends::all()),
            ..InstanceDescriptor::default()
        });
        if std::env::var_os(DRIVERS).is_some()
            && instance.enumerate_adapters(Backends::VULKAN).is_empty()
        {
            restart_with_all_drivers();
        }
        instance
    })
}

fn restart_with_all_drivers() {
    if let Ok(exe) = std::env::current_exe() {
        let error = Command::new(exe)
            .env(BACKEND, "vulkan,gl")
            .env_remove(DRIVERS)
            .exec();
        eprintln!("Failed to restart with all GPU drivers: {error}");
    }
}

fn gpu_vendors() -> Vec<String> {
    let Ok(devices) = std::fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    devices
        .flatten()
        .filter_map(|device| std::fs::read_to_string(device.path().join("device/vendor")).ok())
        .map(|vendor| vendor.trim().to_string())
        .collect()
}

fn installed_drivers() -> Vec<PathBuf> {
    ["/etc/vulkan/icd.d", "/usr/share/vulkan/icd.d"]
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|files| files.flatten().map(|file| file.path()))
        .collect()
}

/// `None` unless every GPU is known and has a driver.
pub fn drivers_for(vendors: &[String], installed: &[PathBuf]) -> Option<String> {
    let mut selected = Vec::new();
    for vendor in vendors {
        let names: &[&str] = match vendor.as_str() {
            "0x8086" => &["intel"],
            "0x1002" => &["radeon", "amd"],
            "0x10de" => &["nvidia", "nouveau"],
            _ => return None,
        };
        let matching: Vec<_> = installed
            .iter()
            .filter(|path| {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                names.iter().any(|name| file.starts_with(name))
            })
            .filter_map(|path| path.to_str().map(str::to_string))
            .collect();
        if matching.is_empty() {
            return None;
        }
        selected.extend(matching);
    }
    selected.sort();
    selected.dedup();
    (!selected.is_empty()).then(|| selected.join(":"))
}
