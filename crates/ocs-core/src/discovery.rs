//! Device detection, ported from lib/discovery.sh.

use crate::cmd;
use crate::modules::{Device, ModuleSpec};

/// What kind of machine this is.
///
/// The chassis decides: anything that is not a fixed machine counts as a
/// laptop, and a failed detection counts as a laptop too. The touchpad
/// settings are harmless on a desktop, so over-applying is the safe direction.
pub fn current_device() -> Device {
    let chassis = cmd::capture("hostnamectl", &["chassis"])
        .map(|value| value.trim().to_string())
        .unwrap_or_default();

    match chassis.as_str() {
        "desktop" | "server" | "mini" | "stick" | "vm" | "container" => Device::Desktop,
        _ => Device::Laptop,
    }
}

/// Does the module apply to this machine?
pub fn module_applies_here(module: &ModuleSpec) -> bool {
    match module.device {
        Device::Both => true,
        other => other == current_device(),
    }
}
