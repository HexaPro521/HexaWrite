//! Chooses the graphics system: Vulkan, DirectX 12 or Metal, on the fastest GPU.

use eframe::egui_wgpu::{SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{self, Backend, Backends, DeviceType};
use std::sync::Arc;

/// Backends to try, in order. OpenGL is only for computers where no modern
/// system works. Trying one at a time halves the start-up time compared with
/// loading them all. Vulkan comes before DirectX 12 because it started faster,
/// drew faster and used less memory when measured for HexaGrid.
/// The variable WGPU_BACKEND (dx12, vulkan, metal, gl) overrides the choice.
pub fn attempts() -> Vec<Backends> {
    if let Some(b) = Backends::from_env() {
        return vec![b];
    }
    if cfg!(windows) {
        vec![Backends::VULKAN, Backends::DX12, Backends::all()]
    } else if cfg!(target_os = "macos") {
        vec![Backends::METAL]
    } else {
        vec![Backends::VULKAN, Backends::all()]
    }
}

/// Lower is better: real GPUs before software, then the faster kind of GPU,
/// then the more modern system.
fn rank(device: DeviceType, backend: Backend) -> (u8, u8) {
    let d = match device {
        DeviceType::DiscreteGpu => 0,
        DeviceType::IntegratedGpu => 1,
        DeviceType::VirtualGpu => 2,
        DeviceType::Other => 3,
        DeviceType::Cpu => 4,
    };
    let b = match backend {
        Backend::Metal | Backend::Vulkan => 0,
        Backend::Dx12 => 1,
        _ => 2,
    };
    (d, b)
}

/// `last`: accept software drawing, because nothing else is left to try.
pub fn config(backends: Backends, last: bool) -> WgpuConfiguration {
    let mut new = WgpuSetupCreateNew::without_display_handle();
    new.instance_descriptor.backends = backends;
    new.native_adapter_selector = Some(Arc::new(move |list, surface| {
        list.iter()
            .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
            .map(|a| (rank(a.get_info().device_type, a.get_info().backend), a))
            .filter(|(r, _)| last || r.0 < 4)
            .min_by_key(|(r, _)| *r)
            .map(|(_, a)| a.clone())
            .ok_or_else(|| "no suitable graphics device".to_string())
    }));
    WgpuConfiguration {
        // One queued frame: typing shows up on the screen as soon as possible.
        surface: SurfaceConfig::LOW_LATENCY,
        wgpu_setup: WgpuSetup::CreateNew(new),
        ..Default::default()
    }
}

/// For the Help window, such as "NVIDIA GeForce RTX 4070, DirectX 12".
pub fn describe(i: &wgpu::AdapterInfo) -> String {
    let b = match i.backend {
        Backend::Dx12 => "DirectX 12",
        Backend::Vulkan => "Vulkan",
        Backend::Metal => "Metal",
        Backend::Gl if cfg!(target_arch = "wasm32") => "WebGL",
        Backend::Gl => "OpenGL",
        Backend::BrowserWebGpu => "WebGPU",
        _ => "other",
    };
    // Browsers often hide the name.
    if i.name.is_empty() { b.into() } else { format!("{}, {b}", i.name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_fast_gpus_and_modern_systems() {
        let r = rank;
        assert!(r(DeviceType::DiscreteGpu, Backend::Dx12) < r(DeviceType::IntegratedGpu, Backend::Vulkan));
        assert!(r(DeviceType::DiscreteGpu, Backend::Vulkan) < r(DeviceType::DiscreteGpu, Backend::Dx12));
        // An old GPU with OpenGL beats Vulkan on the processor.
        assert!(r(DeviceType::Other, Backend::Gl) < r(DeviceType::Cpu, Backend::Vulkan));
    }
}
