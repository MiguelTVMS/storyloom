use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Cpu,
    Gpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceChoice {
    Auto,
    Cpu,
    Gpu,
}

impl DeviceChoice {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            other => Err(Error::msg(format!("unknown device choice: {other}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub metal: bool,
    pub cores: Option<u32>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub memory_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub os: String,
    pub arch: String,
    pub cpu_brand: String,
    pub cpu_cores: u32,
    pub ram_bytes: u64,
    pub apple_silicon: bool,
    pub gpu: Option<GpuInfo>,
    #[serde(default)]
    pub gpus: Vec<GpuInfo>,
}

impl HardwareInfo {
    pub fn gpu_available(&self) -> bool {
        self.gpu
            .as_ref()
            .is_some_and(|gpu| gpu.metal || !gpu.name.is_empty())
    }

    pub fn select_device(&self, choice: DeviceChoice) -> Result<DeviceKind> {
        match choice {
            DeviceChoice::Cpu => Ok(DeviceKind::Cpu),
            DeviceChoice::Gpu => {
                if self.gpu_available() {
                    Ok(DeviceKind::Gpu)
                } else {
                    Err(Error::msg(
                        "GPU override requested, but no GPU was detected",
                    ))
                }
            }
            DeviceChoice::Auto => {
                if self.gpu_available() {
                    Ok(DeviceKind::Gpu)
                } else {
                    Ok(DeviceKind::Cpu)
                }
            }
        }
    }
}

pub trait HardwareProbe: Send + Sync {
    fn os(&self) -> String;
    fn arch(&self) -> String;
    fn sysctl(&self, key: &str) -> Option<String>;
    fn displays_json(&self) -> Option<String>;

    fn available_memory(&self, _total: u64) -> Option<u64> {
        None
    }

    /// Free dedicated memory of each GPU, by GPU id.
    fn available_gpu_memory(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    /// The share of unified memory that a Mac's GPU may use.
    fn metal_working_set(&self) -> Option<u64> {
        None
    }
}

pub struct SystemProbe;

impl HardwareProbe for SystemProbe {
    fn os(&self) -> String {
        std::env::consts::OS.to_string()
    }

    fn arch(&self) -> String {
        std::env::consts::ARCH.to_string()
    }

    fn sysctl(&self, key: &str) -> Option<String> {
        #[cfg(target_os = "linux")]
        match key {
            "hw.memsize" => {
                return crate::machine_stats::parse_linux_memory(
                    &std::fs::read_to_string("/proc/meminfo").ok()?,
                )
                .1
                .map(|n| n.to_string())
            }
            "hw.logicalcpu" => {
                return std::thread::available_parallelism()
                    .ok()
                    .map(|n| n.to_string())
            }
            _ => {}
        }
        sysctl_value(key)
    }

    fn displays_json(&self) -> Option<String> {
        // system_profiler is expensive. Apple silicon has a fixed integrated GPU.
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            static DISPLAYS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
            DISPLAYS.get_or_init(displays_json).clone()
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        displays_json()
    }

    fn available_memory(&self, total: u64) -> Option<u64> {
        crate::resources::available_memory(total)
    }

    fn available_gpu_memory(&self) -> Vec<(String, u64)> {
        #[cfg(windows)]
        {
            command_stdout(
                "nvidia-smi",
                &[
                    "--query-gpu=index,memory.free",
                    "--format=csv,noheader,nounits",
                ],
            )
            .map(|text| parse_nvidia_free_memory(&text))
            .unwrap_or_default()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }

    fn metal_working_set(&self) -> Option<u64> {
        metal_working_set()
    }
}

#[cfg(target_os = "macos")]
fn metal_working_set() -> Option<u64> {
    use std::ffi::{c_char, c_void};
    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> *mut c_void;
    }
    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_release(object: *mut c_void);
    }
    static SIZE: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| unsafe {
        let device = MTLCreateSystemDefaultDevice();
        if device.is_null() {
            return None;
        }
        let send: extern "C" fn(*mut c_void, *mut c_void) -> u64 =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let size = send(
            device,
            sel_registerName(c"recommendedMaxWorkingSetSize".as_ptr()),
        );
        objc_release(device);
        (size > 0).then_some(size)
    })
}

#[cfg(not(target_os = "macos"))]
fn metal_working_set() -> Option<u64> {
    None
}

pub fn parse_nvidia_free_memory(text: &str) -> Vec<(String, u64)> {
    text.lines()
        .filter_map(|line| {
            let (id, free) = line.split_once(',')?;
            let mib = free.trim().parse::<u64>().ok()?;
            Some((id.trim().to_string(), mib.saturating_mul(1024 * 1024)))
        })
        .collect()
}

pub fn detect(probe: &dyn HardwareProbe) -> HardwareInfo {
    let os = probe.os();
    let arch = probe.arch();
    let mut cpu_brand = probe
        .sysctl("machdep.cpu.brand_string")
        .or_else(|| probe.sysctl("hw.model"))
        .unwrap_or_else(|| "unknown CPU".to_string());
    let mut cpu_cores = probe
        .sysctl("hw.logicalcpu")
        .or_else(|| probe.sysctl("hw.ncpu"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let mut ram_bytes = probe
        .sysctl("hw.memsize")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if os == "windows" {
        if let Some(brand) = windows_cpu_brand() {
            cpu_brand = brand;
        }
        if let Some(cores) = windows_cpu_cores() {
            cpu_cores = cores;
        }
        if let Some(ram) = windows_ram_bytes() {
            ram_bytes = ram;
        }
    }
    let apple_silicon = os == "macos"
        && (arch == "aarch64"
            || probe.sysctl("hw.optional.arm64").as_deref() == Some("1")
            || cpu_brand.to_ascii_lowercase().contains("apple"));
    let gpus = detect_gpus(probe, &os, apple_silicon, &cpu_brand);
    let gpu = preferred_gpu(&gpus);

    HardwareInfo {
        os,
        arch,
        cpu_brand,
        cpu_cores,
        ram_bytes,
        apple_silicon,
        gpu,
        gpus,
    }
}

pub fn preferred_gpu(gpus: &[GpuInfo]) -> Option<GpuInfo> {
    gpus.iter()
        .max_by_key(|gpu| {
            let nvidia = gpu.name.to_ascii_lowercase().contains("nvidia") as u64;
            (nvidia, gpu.memory_bytes.unwrap_or(0))
        })
        .cloned()
}

fn detect_gpus(
    probe: &dyn HardwareProbe,
    os: &str,
    apple_silicon: bool,
    cpu_brand: &str,
) -> Vec<GpuInfo> {
    if let Some(json) = probe.displays_json() {
        let mut gpus = parse_displays_gpus(&json);
        if !gpus.is_empty() {
            // Metal cannot be pinned to one GPU, so a Mac keeps its first display GPU.
            if os == "macos" {
                gpus.truncate(1);
            }
            return gpus;
        }
    }
    if apple_silicon {
        return vec![GpuInfo {
            name: cpu_brand.to_string(),
            metal: true,
            cores: None,
            id: "0".into(),
            memory_bytes: None,
        }];
    }
    if os == "windows" {
        return detect_windows_gpus();
    }
    Vec::new()
}

#[cfg(windows)]
fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn windows_cpu_brand() -> Option<String> {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        static BRAND: OnceLock<Option<String>> = OnceLock::new();
        BRAND.get_or_init(read_windows_cpu_brand).clone()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn read_windows_cpu_brand() -> Option<String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let subkey: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "ProcessorNameString\0".encode_utf16().collect();
    let mut buffer = [0u16; 256];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size < 2 {
        return None;
    }
    let chars = (size as usize / 2).saturating_sub(1);
    let text = String::from_utf16_lossy(&buffer[..chars])
        .trim()
        .to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn windows_cpu_cores() -> Option<u32> {
    #[cfg(windows)]
    {
        std::thread::available_parallelism()
            .ok()
            .map(|cores| cores.get() as u32)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn windows_ram_bytes() -> Option<u64> {
    windows_memory().map(|(_, total)| total)
}

pub fn windows_memory() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            dwMemoryLoad: 0,
            ullTotalPhys: 0,
            ullAvailPhys: 0,
            ullTotalPageFile: 0,
            ullAvailPageFile: 0,
            ullTotalVirtual: 0,
            ullAvailVirtual: 0,
            ullAvailExtendedVirtual: 0,
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 || status.ullTotalPhys == 0 {
            None
        } else {
            Some((status.ullAvailPhys, status.ullTotalPhys))
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn windows_cpu_ticks() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;
        let mut idle = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = idle;
        let mut user = idle;
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        let idle = filetime_ticks(idle);
        let kernel = filetime_ticks(kernel);
        let user = filetime_ticks(user);
        Some((idle, kernel.saturating_add(user)))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn filetime_ticks(value: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    ((value.dwHighDateTime as u64) << 32) | u64::from(value.dwLowDateTime)
}

pub fn parse_nvidia_smi(text: &str) -> Option<GpuInfo> {
    preferred_gpu(&parse_nvidia_gpus(text))
}

pub fn parse_nvidia_gpus(text: &str) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    for (order, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        let (id, name, memory) =
            if parts.len() >= 3 && parts[0].chars().all(|ch| ch.is_ascii_digit()) {
                (parts[0].to_string(), parts[1].to_string(), parts[2])
            } else if parts.len() >= 2 {
                (order.to_string(), parts[0].to_string(), parts[1])
            } else if parts.len() == 1 && !parts[0].is_empty() {
                (order.to_string(), parts[0].to_string(), "")
            } else {
                continue;
            };
        if name.is_empty() {
            continue;
        }
        let memory_mib = memory
            .split_whitespace()
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        gpus.push(GpuInfo {
            name,
            metal: false,
            cores: None,
            id,
            memory_bytes: (memory_mib > 0).then_some(memory_mib.saturating_mul(1024 * 1024)),
        });
    }
    gpus
}

pub fn parse_windows_video_controllers(text: &str) -> Option<GpuInfo> {
    preferred_gpu(&parse_windows_gpus(text))
}

pub fn parse_windows_gpus(text: &str) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    for line in text.lines() {
        let name = line.trim();
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.contains("parsec") || lower.contains("virtual") || lower.contains("basic display")
        {
            continue;
        }
        let id = gpus.len().to_string();
        gpus.push(GpuInfo {
            name: name.to_string(),
            metal: false,
            cores: None,
            id,
            memory_bytes: None,
        });
    }
    let nvidia: Vec<GpuInfo> = gpus
        .iter()
        .filter(|gpu| gpu.name.to_ascii_lowercase().contains("nvidia"))
        .cloned()
        .collect();
    if nvidia.is_empty() {
        gpus
    } else {
        nvidia
    }
}

fn detect_windows_gpus() -> Vec<GpuInfo> {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        static GPUS: OnceLock<Vec<GpuInfo>> = OnceLock::new();
        GPUS.get_or_init(read_windows_gpus).clone()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn read_windows_gpus() -> Vec<GpuInfo> {
    if let Some(text) = command_stdout(
        "nvidia-smi",
        &[
            "--query-gpu=index,name,memory.total",
            "--format=csv,noheader,nounits",
        ],
    ) {
        let gpus = parse_nvidia_gpus(&text);
        if !gpus.is_empty() {
            return gpus;
        }
    }
    command_stdout(
        "powershell",
        &[
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
        ],
    )
    .map(|text| parse_windows_gpus(&text))
    .unwrap_or_default()
}

pub fn gpu_launch_env(
    settings: &crate::settings::Settings,
    device: DeviceKind,
) -> Vec<(String, String)> {
    if device != DeviceKind::Gpu {
        return Vec::new();
    }
    let id = settings.gpu_id.trim();
    if id.is_empty() {
        return Vec::new();
    }
    let hardware = detect(&SystemProbe);
    if hardware.gpus.len() < 2 || !hardware.gpus.iter().any(|gpu| gpu.id == id) {
        return Vec::new();
    }
    vec![
        ("CUDA_VISIBLE_DEVICES".into(), id.to_string()),
        ("GGML_VK_VISIBLE_DEVICES".into(), id.to_string()),
    ]
}

pub fn parse_displays_json(json: &str) -> Option<GpuInfo> {
    parse_displays_gpus(json).into_iter().next()
}

pub fn parse_displays_gpus(json: &str) -> Vec<GpuInfo> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(displays) = value
        .get("SPDisplaysDataType")
        .and_then(|item| item.as_array())
    else {
        return Vec::new();
    };
    displays
        .iter()
        .enumerate()
        .map(|(index, display)| {
            let name = display
                .get("sppci_model")
                .or_else(|| display.get("_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("GPU")
                .to_string();
            let metal = display
                .get("spdisplays_mtlgpufamilysupport")
                .and_then(|v| v.as_str())
                .map(|v| v.to_ascii_lowercase().contains("metal"))
                .unwrap_or(true);
            let cores = display
                .get("sppci_cores")
                .and_then(|v| v.as_str())
                .and_then(|v| v.parse().ok());
            GpuInfo {
                name,
                metal,
                cores,
                id: index.to_string(),
                memory_bytes: None,
            }
        })
        .collect()
}

fn sysctl_value(key: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("sysctl")
            .args(["-n", key])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = key;
        None
    }
}

fn displays_json() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("system_profiler")
            .args(["SPDisplaysDataType", "-json"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&output.stdout).to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct FakeProbe {
        os: String,
        arch: String,
        sysctl: HashMap<String, String>,
        displays: Option<String>,
    }

    impl HardwareProbe for FakeProbe {
        fn os(&self) -> String {
            self.os.clone()
        }
        fn arch(&self) -> String {
            self.arch.clone()
        }
        fn sysctl(&self, key: &str) -> Option<String> {
            self.sysctl.get(key).cloned()
        }
        fn displays_json(&self) -> Option<String> {
            self.displays.clone()
        }
    }

    fn apple_probe() -> FakeProbe {
        let mut sysctl = HashMap::new();
        sysctl.insert("machdep.cpu.brand_string".into(), "Apple M5 Max".into());
        sysctl.insert("hw.logicalcpu".into(), "18".into());
        sysctl.insert("hw.memsize".into(), "137438953472".into());
        sysctl.insert("hw.optional.arm64".into(), "1".into());
        FakeProbe {
            os: "macos".into(),
            arch: "aarch64".into(),
            sysctl,
            displays: Some(
                r#"{
                  "SPDisplaysDataType": [
                    {
                      "sppci_model": "Apple M5 Max",
                      "spdisplays_mtlgpufamilysupport": "Metal 4",
                      "sppci_cores": "40"
                    }
                  ]
                }"#
                .into(),
            ),
        }
    }

    #[test]
    fn detects_apple_silicon_gpu() {
        let info = detect(&apple_probe());
        assert!(info.apple_silicon);
        assert_eq!(info.cpu_cores, 18);
        assert_eq!(info.ram_bytes, 137438953472);
        let gpu = info.gpu.clone().expect("gpu");
        assert_eq!(gpu.name, "Apple M5 Max");
        assert!(gpu.metal);
        assert_eq!(gpu.cores, Some(40));
        assert_eq!(
            info.select_device(DeviceChoice::Auto).unwrap(),
            DeviceKind::Gpu
        );
        assert_eq!(
            info.select_device(DeviceChoice::Gpu).unwrap(),
            DeviceKind::Gpu
        );
    }

    #[test]
    fn falls_back_to_apple_gpu_when_profiler_missing() {
        let mut probe = apple_probe();
        probe.displays = None;
        let info = detect(&probe);
        let gpu = info.gpu.clone().expect("gpu");
        assert!(gpu.metal);
        assert_eq!(gpu.name, "Apple M5 Max");
    }

    #[test]
    fn cpu_only_machine_selects_cpu() {
        let probe = FakeProbe {
            os: "linux".into(),
            arch: "x86_64".into(),
            sysctl: HashMap::new(),
            displays: None,
        };
        let info = detect(&probe);
        assert!(!info.apple_silicon);
        assert!(info.gpu.is_none());
        assert_eq!(
            info.select_device(DeviceChoice::Auto).unwrap(),
            DeviceKind::Cpu
        );
        assert!(info.select_device(DeviceChoice::Gpu).is_err());
        assert_eq!(
            info.select_device(DeviceChoice::Cpu).unwrap(),
            DeviceKind::Cpu
        );
    }

    #[test]
    fn parses_device_choice_and_rejects_unknown() {
        assert_eq!(DeviceChoice::parse("AUTO").unwrap(), DeviceChoice::Auto);
        assert_eq!(DeviceChoice::parse("gpu").unwrap(), DeviceChoice::Gpu);
        assert_eq!(DeviceChoice::parse("cpu").unwrap(), DeviceChoice::Cpu);
        assert!(DeviceChoice::parse("tpu").is_err());
    }

    #[test]
    fn parse_displays_json_rejects_invalid() {
        assert!(parse_displays_json("not-json").is_none());
        assert!(parse_displays_json("{}").is_none());
        assert!(parse_displays_json(r#"{"SPDisplaysDataType":[]}"#).is_none());
    }

    #[test]
    fn uses_ncpu_and_hw_model_fallbacks() {
        let mut sysctl = HashMap::new();
        sysctl.insert("hw.model".into(), "MacBookPro".into());
        sysctl.insert("hw.ncpu".into(), "8".into());
        let probe = FakeProbe {
            os: "macos".into(),
            arch: "x86_64".into(),
            sysctl,
            displays: Some(r#"{"SPDisplaysDataType":[{"_name":"Intel UHD","spdisplays_mtlgpufamilysupport":"Metal"}]}"#.into()),
        };
        let info = detect(&probe);
        assert_eq!(info.cpu_brand, "MacBookPro");
        assert_eq!(info.cpu_cores, 8);
        assert!(!info.apple_silicon);
        assert_eq!(info.gpu.unwrap().name, "Intel UHD");
    }

    #[test]
    fn live_probe_returns_current_os() {
        let probe = SystemProbe;
        assert!(!probe.os().is_empty());
        assert!(!probe.arch().is_empty());
        let info = detect(&probe);
        assert!(!info.os.is_empty());
        #[cfg(target_os = "macos")]
        {
            assert!(probe.sysctl("hw.ncpu").is_some());
            assert!(probe.displays_json().is_some());
            assert!(info.ram_bytes > 0);
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert!(probe.sysctl("hw.ncpu").is_none());
            assert!(probe.displays_json().is_none());
        }
        #[cfg(windows)]
        {
            assert!(info.ram_bytes > 0);
            assert!(info.cpu_cores >= 1);
            assert_ne!(info.cpu_brand, "unknown CPU");
            let gpu = info.gpu.expect("windows gpu");
            assert!(!gpu.name.is_empty());
            assert!(!gpu.metal);
            assert!(!info.gpus.is_empty());
            assert!(info.gpus.iter().any(|item| item.name == gpu.name));
        }
    }

    #[test]
    fn parses_nvidia_smi_and_windows_adapters() {
        let gpu = parse_nvidia_smi("NVIDIA GeForce RTX 5090, 32607\n").unwrap();
        assert_eq!(gpu.name, "NVIDIA GeForce RTX 5090");
        let bigger = parse_nvidia_smi("NVIDIA A, 100\nNVIDIA B, 200\n").unwrap();
        assert_eq!(bigger.name, "NVIDIA B");
        let listed = parse_nvidia_gpus("0, NVIDIA A, 100\n1, NVIDIA B, 200\n");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].id, "1");
        assert_eq!(listed[1].memory_bytes, Some(200 * 1024 * 1024));
        assert!(parse_nvidia_smi("").is_none());
        assert_eq!(
            parse_nvidia_free_memory("0, 100\n1, [N/A]\nbroken\n"),
            vec![("0".to_string(), 100 * 1024 * 1024)]
        );
        let _ = SystemProbe.available_gpu_memory();
        let _ = SystemProbe.metal_working_set();
        assert_eq!(apple_probe().metal_working_set(), None);
        assert!(apple_probe().available_gpu_memory().is_empty());
        assert_eq!(
            parse_windows_gpus("Parsec Virtual Display Adapter\nAMD Radeon(TM) Graphics\n").len(),
            1
        );
        let settings = crate::settings::Settings::default();
        assert!(gpu_launch_env(&settings, DeviceKind::Cpu).is_empty());
        assert!(gpu_launch_env(&settings, DeviceKind::Gpu).is_empty());
        let mut chosen = settings;
        chosen.gpu_id = "0".into();
        let launched = gpu_launch_env(&chosen, DeviceKind::Gpu);
        if detect(&SystemProbe).gpus.len() < 2 {
            assert!(launched.is_empty());
        } else {
            assert!(launched
                .iter()
                .any(|(key, value)| key == "CUDA_VISIBLE_DEVICES" && value == "0"));
        }
        let picked = parse_windows_video_controllers(
            "Parsec Virtual Display Adapter\nAMD Radeon(TM) Graphics\nNVIDIA GeForce RTX 5090\n",
        )
        .unwrap();
        assert_eq!(picked.name, "NVIDIA GeForce RTX 5090");
        let amd = parse_windows_video_controllers("AMD Radeon(TM) Graphics\n").unwrap();
        assert_eq!(amd.name, "AMD Radeon(TM) Graphics");
        assert!(parse_windows_video_controllers("Parsec Virtual Display Adapter\n").is_none());
    }
}
