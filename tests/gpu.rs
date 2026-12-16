use std::path::PathBuf;

use jscd_shot::platform::gpu::drivers_for;

const INTEL: &str = "0x8086";
const AMD: &str = "0x1002";
const NVIDIA: &str = "0x10de";
const VIRTUAL: &str = "0x1af4";

fn select(vendors: &[&str], installed: &[&str]) -> Option<String> {
    let vendors: Vec<String> = vendors.iter().map(|v| v.to_string()).collect();
    let installed: Vec<PathBuf> = installed.iter().map(PathBuf::from).collect();
    drivers_for(&vendors, &installed)
}

#[test]
fn keeps_only_drivers_for_the_gpus_present() {
    let installed = [
        "/icd.d/intel_hasvk_icd.x86_64.json",
        "/icd.d/intel_icd.x86_64.json",
        "/icd.d/lvp_icd.x86_64.json",
        "/icd.d/nvidia_icd.json",
        "/icd.d/radeon_icd.x86_64.json",
    ];
    let intel = "/icd.d/intel_hasvk_icd.x86_64.json:/icd.d/intel_icd.x86_64.json";
    assert_eq!(select(&[INTEL, INTEL], &installed).unwrap(), intel);
    assert_eq!(
        select(&[INTEL, NVIDIA], &installed).unwrap(),
        format!("{intel}:/icd.d/nvidia_icd.json")
    );
    assert_eq!(
        select(&[AMD], &installed).unwrap(),
        "/icd.d/radeon_icd.x86_64.json"
    );
}

#[test]
fn keeps_the_defaults_when_unsure() {
    let installed = ["/icd.d/intel_icd.x86_64.json"];
    assert_eq!(select(&[], &installed), None);
    assert_eq!(select(&[VIRTUAL], &installed), None);
    assert_eq!(select(&[INTEL, VIRTUAL], &installed), None);
    assert_eq!(select(&[INTEL, NVIDIA], &installed), None);
}
