//! Conversation models sized to this computer's memory and GPU.

use serde::{Deserialize, Serialize};

use crate::download_options::Task;
use crate::hardware::{DeviceKind, HardwareInfo};
use crate::model_fit::FitBudget;
use crate::resources::{self, GIB};
use crate::settings::Settings;

pub const TIERS: [&str; 3] = ["comfortable", "balanced", "most"];

/// The share of the usable memory, in percent, that each tier may take.
const SHARES: [u64; 3] = [30, 60, 90];

/// Assumed when the computer does not report its memory.
const UNKNOWN_RAM: u64 = 8 * GIB;

/// Without a GPU, larger models answer too slowly for conversation.
const CPU_LIMIT: u64 = 16 * GIB;

/// The memory a conversation model can count on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub ram_bytes: u64,
    pub gpu: Option<String>,
    pub gpu_bytes: Option<u64>,
    pub budget_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub tier: String,
    pub model_id: String,
    /// The memory this model needs while it runs.
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationPicks {
    pub machine: Machine,
    pub picks: Vec<Pick>,
}

impl Machine {
    pub fn measure(settings: &Settings, hardware: &HardwareInfo, metal: Option<u64>) -> Self {
        let mut hardware = hardware.clone();
        if hardware.ram_bytes == 0 {
            hardware.ram_bytes = UNKNOWN_RAM;
        }
        let ram = hardware.ram_bytes;
        let system = resources::budget(settings, &hardware, None, 0)
            .unwrap_or(ram / 100 * 85)
            .min(ram);
        let on_gpu = hardware.select_device(settings.device).ok() == Some(DeviceKind::Gpu);
        let gpu = hardware
            .gpu
            .as_ref()
            .filter(|_| on_gpu)
            .map(|gpu| gpu.name.clone());
        let gpu_bytes = if !on_gpu {
            None
        } else if hardware.apple_silicon {
            Some(
                metal
                    .filter(|bytes| *bytes > 0)
                    .unwrap_or(if ram <= 36 * GIB {
                        ram / 3 * 2
                    } else {
                        ram / 4 * 3
                    })
                    .min(ram),
            )
        } else {
            dedicated(&hardware, settings.gpu_id.trim())
        };
        let budget_bytes = match gpu_bytes {
            Some(bytes) => system.min(bytes),
            None => system.min(CPU_LIMIT),
        };
        Self {
            ram_bytes: ram,
            gpu,
            gpu_bytes,
            budget_bytes,
        }
    }

    /// The memory a loaded model and its context may use. A model too large for the GPU
    /// shares the system memory.
    pub fn usable_memory(
        settings: &Settings,
        hardware: &HardwareInfo,
        metal: Option<u64>,
        weights: u64,
    ) -> u64 {
        let machine = Self::measure(settings, hardware, metal);
        let mut hardware = hardware.clone();
        hardware.ram_bytes = machine.ram_bytes;
        let ram = hardware.ram_bytes;
        let system = resources::budget(settings, &hardware, None, 0)
            .unwrap_or(ram / 100 * 85)
            .min(ram);
        match machine.gpu_bytes {
            Some(gpu) if weights < gpu => system.min(gpu),
            _ => system,
        }
    }

    pub fn needed(&self, weights: u64) -> u64 {
        FitBudget::from(self.ram_bytes).needed(weights, Task::Chat)
    }

    /// Picks three distinct models, smallest first. `candidates` holds ids and the bytes each keeps in memory.
    pub fn picks(&self, candidates: &[(String, u64)]) -> ConversationPicks {
        let mut sorted: Vec<(&str, u64)> = candidates
            .iter()
            .map(|(id, weights)| (id.as_str(), self.needed(*weights)))
            .collect();
        sorted.sort_by_key(|(_, needed)| *needed);
        let mut chosen = [0_usize; 3];
        if sorted.len() >= 3 {
            let mut ceiling = sorted.len();
            for tier in (0..3).rev() {
                let limit = self.budget_bytes / 100 * SHARES[tier];
                let fits = sorted[..ceiling]
                    .iter()
                    .rposition(|(_, needed)| *needed <= limit)
                    .unwrap_or(0);
                chosen[tier] = fits.max(tier);
                ceiling = chosen[tier];
            }
        }
        let picks = TIERS
            .iter()
            .zip(chosen)
            .filter(|_| sorted.len() >= 3)
            .map(|(tier, index)| Pick {
                tier: (*tier).into(),
                model_id: sorted[index].0.into(),
                memory_bytes: sorted[index].1,
            })
            .collect();
        ConversationPicks {
            machine: self.clone(),
            picks,
        }
    }
}

fn dedicated(hardware: &HardwareInfo, chosen: &str) -> Option<u64> {
    let mut gpus: Vec<_> = hardware
        .gpus
        .iter()
        .filter(|gpu| gpu.memory_bytes.unwrap_or(0) > 0)
        .collect();
    if gpus.is_empty() {
        gpus.extend(
            hardware
                .gpu
                .iter()
                .filter(|gpu| gpu.memory_bytes.unwrap_or(0) > 0),
        );
    }
    if hardware.gpus.len() > 1 && gpus.iter().any(|gpu| gpu.id == chosen) {
        gpus.retain(|gpu| gpu.id == chosen);
    }
    let total = gpus
        .iter()
        .map(|gpu| gpu.memory_bytes.unwrap_or(0))
        .fold(0_u64, u64::saturating_add);
    (total > 0).then(|| total - GIB.min(total / 8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{DeviceChoice, GpuInfo};

    fn gpu(id: &str, memory: Option<u64>) -> GpuInfo {
        GpuInfo {
            name: format!("GPU {id}"),
            metal: false,
            cores: None,
            id: id.into(),
            memory_bytes: memory,
        }
    }

    fn machine(ram: u64, apple: bool, gpus: Vec<GpuInfo>) -> HardwareInfo {
        HardwareInfo {
            os: if apple { "macos" } else { "windows" }.into(),
            arch: "x86_64".into(),
            cpu_brand: "test".into(),
            cpu_cores: 8,
            ram_bytes: ram,
            apple_silicon: apple,
            gpu: gpus.first().cloned(),
            gpus,
        }
    }

    #[test]
    fn measures_ram_and_gpu_memory() {
        let mut settings = Settings::default();
        let mac = machine(128 * GIB, true, vec![gpu("0", None)]);
        let measured = Machine::measure(&settings, &mac, Some(100 * GIB));
        assert_eq!(measured.budget_bytes, 100 * GIB);
        assert_eq!(
            Machine::usable_memory(&settings, &mac, Some(100 * GIB), GIB),
            100 * GIB
        );
        assert_eq!(
            Machine::usable_memory(&settings, &mac, Some(100 * GIB), 100 * GIB),
            128 * GIB / 100 * 85
        );
        assert_eq!(measured.gpu.as_deref(), Some("GPU 0"));
        assert_eq!(
            Machine::measure(&settings, &mac, None).gpu_bytes,
            Some(96 * GIB)
        );
        let small = machine(16 * GIB, true, vec![gpu("0", None)]);
        assert_eq!(
            Machine::measure(&settings, &small, Some(0)).gpu_bytes,
            Some(16 * GIB / 3 * 2)
        );

        let mut pc = machine(
            64 * GIB,
            false,
            vec![gpu("0", Some(8 * GIB)), gpu("1", Some(16 * GIB))],
        );
        assert_eq!(
            Machine::measure(&settings, &pc, None).budget_bytes,
            23 * GIB
        );
        settings.gpu_id = "0".into();
        assert_eq!(Machine::measure(&settings, &pc, None).budget_bytes, 7 * GIB);
        pc.gpus.clear();
        assert_eq!(Machine::measure(&settings, &pc, None).budget_bytes, 7 * GIB);
        settings.device = DeviceChoice::Cpu;
        let cpu = Machine::measure(&settings, &pc, None);
        assert_eq!(
            (cpu.gpu, cpu.gpu_bytes, cpu.budget_bytes),
            (None, None, CPU_LIMIT)
        );

        settings.device = DeviceChoice::Auto;
        settings.guardrails = "nonsense".into();
        let unknown = Machine::measure(&settings, &machine(0, false, vec![gpu("0", None)]), None);
        assert_eq!(unknown.ram_bytes, UNKNOWN_RAM);
        assert_eq!(unknown.budget_bytes, UNKNOWN_RAM / 100 * 85);
    }

    #[test]
    fn picks_three_growing_models_that_fit() {
        let candidates: Vec<(String, u64)> = [1, 2, 4, 8, 16, 32, 64]
            .iter()
            .rev()
            .map(|size| (size.to_string(), size * GIB))
            .collect();
        let sized = |budget: u64| Machine {
            ram_bytes: budget * 2,
            gpu: None,
            gpu_bytes: None,
            budget_bytes: budget,
        };
        let ids = |picks: &ConversationPicks| {
            picks
                .picks
                .iter()
                .map(|pick| pick.model_id.clone())
                .collect::<Vec<_>>()
        };
        let picks = sized(100 * GIB).picks(&candidates);
        assert_eq!(ids(&picks), ["16", "32", "64"]);
        assert_eq!(
            picks
                .picks
                .iter()
                .map(|pick| pick.tier.as_str())
                .collect::<Vec<_>>(),
            TIERS
        );
        assert!(picks.picks.iter().all(|pick| pick.memory_bytes <= 90 * GIB));
        assert_eq!(ids(&sized(GIB).picks(&candidates)), ["1", "2", "4"]);
        assert_eq!(
            ids(&sized(1000 * GIB).picks(&candidates)),
            ["16", "32", "64"]
        );
        assert!(sized(GIB).picks(&candidates[..2]).picks.is_empty());
    }
}
