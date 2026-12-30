use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::download_options::Task;
use crate::fetch::Downloader;
use crate::hardware::{DeviceKind, HardwareInfo, HardwareProbe};
use crate::resources::{self, GIB};
use crate::settings::Settings;

const MIB: u64 = 1024 * 1024;
/// llama.cpp keeps a per-layer embedding table on disk only above this size.
const LAZY_MIN_BYTES: u64 = 4 * GIB;
const LAZY_TENSOR: &str = "per_layer_token_embd.weight";

/// The memory this computer can give a model right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitBudget {
    ram: u64,
    system: u64,
    gpu: Option<u64>,
    image_working: u64,
}

impl From<u64> for FitBudget {
    fn from(ram: u64) -> Self {
        Self {
            ram,
            system: ram - ram / 20 * 3,
            gpu: None,
            image_working: 0,
        }
    }
}

impl FitBudget {
    /// Reads the free system and GPU memory, honoring the same limits that loading a model uses.
    pub fn measure(
        settings: &Settings,
        hardware: &HardwareInfo,
        probe: &dyn HardwareProbe,
        loaded: u64,
    ) -> Self {
        let ram = hardware.ram_bytes;
        if ram == 0 {
            return Self::from(0);
        }
        let available = probe.available_memory(ram);
        let system =
            resources::budget(settings, hardware, available, loaded).unwrap_or(ram - ram / 20 * 3);
        let gpu = if hardware.select_device(settings.device).ok() == Some(DeviceKind::Gpu) {
            gpu_budget(settings, hardware, probe, loaded)
        } else {
            None
        };
        let (width, height) = if settings.adapt {
            (
                settings.image_width.min(640),
                settings.image_height.min(640),
            )
        } else {
            (settings.image_width, settings.image_height)
        };
        Self {
            ram,
            system,
            gpu,
            image_working: resources::working_bytes(width, height, settings.image_cfg),
        }
    }

    fn limit(&self, task: Task) -> u64 {
        match (task, self.gpu) {
            (Task::Embedding, _) | (_, None) => self.system,
            (_, Some(gpu)) => self.system.min(gpu),
        }
    }

    /// The weights plus the compute buffers and context cache needed to run them.
    pub fn needed(&self, weights: u64, task: Task) -> u64 {
        let buffers = (512 * MIB).min(self.ram / 16);
        let mut overhead = buffers.saturating_add(weights / 20 * 3);
        if task == Task::Image {
            overhead = overhead.max(self.image_working);
        }
        weights.saturating_add(overhead)
    }

    pub fn label(&self, weights: u64, task: Task) -> String {
        if self.ram == 0 || weights == 0 {
            return "unknown".into();
        }
        let limit = self.limit(task);
        let needed = self.needed(weights, task);
        if needed <= limit - limit / 10 {
            "fits"
        } else if needed <= limit {
            "tight"
        } else {
            "too_large"
        }
        .into()
    }

    /// Whether a lazily read embedding table could change this label.
    pub fn worth_probing(&self, weights: u64, task: Task) -> bool {
        self.ram > 0
            && weights > LAZY_MIN_BYTES
            && self.label(weights, task) != "fits"
            && weights / 3 <= self.limit(task)
    }
}

fn gpu_budget(
    settings: &Settings,
    hardware: &HardwareInfo,
    probe: &dyn HardwareProbe,
    loaded: u64,
) -> Option<u64> {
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
    let chosen = settings.gpu_id.trim();
    if hardware.gpus.len() > 1 && gpus.iter().any(|gpu| gpu.id == chosen) {
        gpus.retain(|gpu| gpu.id == chosen);
    }
    if gpus.is_empty() {
        return None;
    }
    let free = probe.available_gpu_memory();
    let (mut total, mut usable) = (0_u64, 0_u64);
    for gpu in gpus {
        let size = gpu.memory_bytes.unwrap_or(0);
        let open = free
            .iter()
            .find(|(id, _)| id == &gpu.id)
            .map_or(size, |(_, bytes)| (*bytes).min(size));
        total = total.saturating_add(size);
        usable = usable.saturating_add(open);
    }
    let margin = GIB.min(total / 8);
    Some(
        usable
            .saturating_add(loaded)
            .min(total)
            .saturating_sub(margin),
    )
}

/// Architectures whose large per-layer embedding table llama.cpp reads from disk on demand.
pub fn has_lazy_table(architecture: &str) -> bool {
    matches!(
        architecture,
        "qwen4exp" | "deepseek41" | "hy_v4_flash" | "gemma4"
    )
}

fn read_u32<R: Read>(file: &mut R) -> Option<u32> {
    let mut buf = [0_u8; 4];
    file.read_exact(&mut buf).ok()?;
    Some(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(file: &mut R) -> Option<u64> {
    let mut buf = [0_u8; 8];
    file.read_exact(&mut buf).ok()?;
    Some(u64::from_le_bytes(buf))
}

fn skip<R: Seek>(file: &mut R, count: u64) -> Option<()> {
    file.seek_relative(i64::try_from(count).ok()?).ok()?;
    Some(())
}

fn read_name<R: Read>(file: &mut R) -> Option<String> {
    let len = read_u64(file)?;
    if len > 4096 {
        return None;
    }
    let mut buf = vec![0_u8; len as usize];
    file.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn width(kind: u32) -> Option<u64> {
    match kind {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn skip_value<R: Read + Seek>(file: &mut R, kind: u32) -> Option<()> {
    if let Some(size) = width(kind) {
        return skip(file, size);
    }
    match kind {
        8 => {
            let len = read_u64(file)?;
            skip(file, len)
        }
        9 => {
            let item = read_u32(file)?;
            let count = read_u64(file)?;
            if count > 2_000_000 || item == 9 {
                return None;
            }
            if let Some(size) = width(item) {
                return skip(file, count * size);
            }
            for _ in 0..count {
                skip_value(file, item)?;
            }
            Some(())
        }
        _ => None,
    }
}

struct Header {
    architecture: String,
    table: u64,
}

/// Reads a GGUF header and measures its per-layer embedding table.
fn read_header<R: Read + Seek>(file: &mut R, file_size: u64) -> Option<Header> {
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" || read_u32(file)? < 2 {
        return None;
    }
    let tensors = read_u64(file)?;
    let entries = read_u64(file)?;
    if tensors > 100_000 || entries > 10_000 {
        return None;
    }
    let mut architecture = String::new();
    let mut alignment = 32_u64;
    for _ in 0..entries {
        let key = read_name(file)?;
        let kind = read_u32(file)?;
        match (key.as_str(), kind) {
            ("general.architecture", 8) => architecture = read_name(file)?,
            ("general.alignment", 4) => alignment = u64::from(read_u32(file)?).max(1),
            _ => skip_value(file, kind)?,
        }
    }
    let mut offsets = Vec::with_capacity(tensors as usize);
    let mut table_at = None;
    for _ in 0..tensors {
        let name = read_name(file)?;
        let dims = read_u32(file)?;
        if dims > 8 {
            return None;
        }
        skip(file, u64::from(dims) * 8 + 4)?;
        let offset = read_u64(file)?;
        if name == LAZY_TENSOR {
            table_at = Some(offset);
        }
        offsets.push(offset);
    }
    let table = match table_at {
        Some(start) => {
            let header_end = file.stream_position().ok()?;
            let data = header_end.div_ceil(alignment).saturating_mul(alignment);
            let end = offsets
                .iter()
                .copied()
                .filter(|offset| *offset > start)
                .min()
                .unwrap_or(file_size.saturating_sub(data));
            end.saturating_sub(start)
        }
        None => 0,
    };
    Some(Header {
        architecture,
        table: if table > LAZY_MIN_BYTES { table } else { 0 },
    })
}

static LOCAL_TABLES: Mutex<Option<HashMap<(PathBuf, u64), u64>>> = Mutex::new(None);
static REMOTE_TABLES: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

fn local_header(path: &Path, size: u64) -> Option<Header> {
    let file = File::open(path).ok()?;
    read_header(&mut BufReader::with_capacity(256 * 1024, file), size)
}

/// Bytes of an installed GGUF model that stay on disk instead of being held in memory.
pub fn local_lazy_bytes(path: &Path) -> u64 {
    lazy_bytes_over(path, LAZY_MIN_BYTES)
}

fn lazy_bytes_over(path: &Path, minimum: u64) -> u64 {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return 0;
    };
    let Some(size) = std::fs::metadata(path)
        .ok()
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
    else {
        return 0;
    };
    let shards = shard_paths(path, name);
    let total: u64 = shards.iter().map(|(_, bytes)| bytes).sum();
    if total <= minimum {
        return 0;
    }
    let key = (path.to_path_buf(), size ^ total.rotate_left(1));
    if let Some(found) = cached(&LOCAL_TABLES, &key) {
        return found;
    }
    let found = match local_header(path, size) {
        Some(first) if has_lazy_table(&first.architecture) => shards
            .iter()
            .skip(1)
            .filter_map(|(shard, bytes)| local_header(shard, *bytes))
            .map(|header| header.table)
            .fold(first.table, u64::max),
        _ => 0,
    };
    remember(&LOCAL_TABLES, key, found);
    found
}

fn shard_paths(path: &Path, name: &str) -> Vec<(PathBuf, u64)> {
    let measure = |file: PathBuf| {
        let bytes = std::fs::metadata(&file).map(|meta| meta.len()).unwrap_or(0);
        (file, bytes)
    };
    match crate::download_options::shard_of(name) {
        Some((stem, 1, count)) => (1..=count)
            .map(|index| {
                measure(path.with_file_name(format!("{stem}-{index:05}-of-{count:05}.gguf")))
            })
            .collect(),
        _ => vec![measure(path.to_path_buf())],
    }
}

fn cached<K: std::hash::Hash + Eq>(cache: &Mutex<Option<HashMap<K, u64>>>, key: &K) -> Option<u64> {
    cache.lock().ok()?.as_ref()?.get(key).copied()
}

fn remember<K: std::hash::Hash + Eq>(cache: &Mutex<Option<HashMap<K, u64>>>, key: K, value: u64) {
    if let Ok(mut cache) = cache.lock() {
        cache.get_or_insert_with(HashMap::new).insert(key, value);
    }
}

fn remote_table(client: &dyn Downloader, url: &str, size: u64, first: u64) -> Option<u64> {
    if let Some(found) = cached(&REMOTE_TABLES, &url.to_string()) {
        return Some(found);
    }
    for length in [first, 16 * MIB, 48 * MIB] {
        let bytes = client.get_prefix(url, length).ok()?;
        if let Some(header) = read_header(&mut Cursor::new(&bytes), size) {
            remember(&REMOTE_TABLES, url.to_string(), header.table);
            return Some(header.table);
        }
        if (bytes.len() as u64) < length {
            return None;
        }
    }
    None
}

/// Bytes of a model on Hugging Face that llama.cpp would read from disk on demand.
pub fn remote_lazy_bytes(client: &dyn Downloader, files: &[(String, u64)]) -> u64 {
    let Some(((url, size), rest)) = files.split_first() else {
        return 0;
    };
    for (shard, bytes) in rest {
        match remote_table(client, shard, *bytes, 256 * 1024) {
            Some(table) if table > 0 => return table,
            Some(_) => {}
            None => return 0,
        }
    }
    remote_table(client, url, *size, 12 * MIB).unwrap_or(0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::error::{Error, Result};
    use crate::hardware::GpuInfo;

    fn text(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(&(value.len() as u64).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }

    /// A GGUF header whose per-layer table spans `table` bytes before another tensor.
    pub(crate) fn gguf(architecture: &str, table: u64, entries: bool) -> Vec<u8> {
        let mut out = b"GGUF".to_vec();
        out.extend_from_slice(&3_u32.to_le_bytes());
        out.extend_from_slice(&2_u64.to_le_bytes());
        out.extend_from_slice(&(if entries { 6_u64 } else { 0 }).to_le_bytes());
        if entries {
            text(&mut out, "general.architecture");
            out.extend_from_slice(&8_u32.to_le_bytes());
            text(&mut out, architecture);
            text(&mut out, "general.alignment");
            out.extend_from_slice(&4_u32.to_le_bytes());
            out.extend_from_slice(&32_u32.to_le_bytes());
            text(&mut out, "name");
            out.extend_from_slice(&8_u32.to_le_bytes());
            text(&mut out, "x");
            text(&mut out, "flag");
            out.extend_from_slice(&7_u32.to_le_bytes());
            out.push(1);
            text(&mut out, "tokens");
            out.extend_from_slice(&9_u32.to_le_bytes());
            out.extend_from_slice(&8_u32.to_le_bytes());
            out.extend_from_slice(&2_u64.to_le_bytes());
            text(&mut out, "a");
            text(&mut out, "b");
            text(&mut out, "ids");
            out.extend_from_slice(&9_u32.to_le_bytes());
            out.extend_from_slice(&4_u32.to_le_bytes());
            out.extend_from_slice(&1_u64.to_le_bytes());
            out.extend_from_slice(&1_u32.to_le_bytes());
        }
        for (name, offset) in [(LAZY_TENSOR, 0), ("token_embd.weight", table)] {
            text(&mut out, name);
            out.extend_from_slice(&1_u32.to_le_bytes());
            out.extend_from_slice(&1_u64.to_le_bytes());
            out.extend_from_slice(&8_u32.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        out
    }

    struct Probe {
        ram: Option<u64>,
        gpu: Vec<(String, u64)>,
    }

    impl HardwareProbe for Probe {
        fn os(&self) -> String {
            "windows".into()
        }
        fn arch(&self) -> String {
            "x86_64".into()
        }
        fn sysctl(&self, _key: &str) -> Option<String> {
            None
        }
        fn displays_json(&self) -> Option<String> {
            None
        }
        fn available_memory(&self, _total: u64) -> Option<u64> {
            self.ram
        }
        fn available_gpu_memory(&self) -> Vec<(String, u64)> {
            self.gpu.clone()
        }
    }

    fn gpu(id: &str, size: u64) -> GpuInfo {
        GpuInfo {
            name: "NVIDIA GeForce RTX 5090".into(),
            metal: false,
            cores: None,
            id: id.into(),
            memory_bytes: Some(size),
        }
    }

    fn pc(gpus: Vec<GpuInfo>) -> HardwareInfo {
        HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "test".into(),
            cpu_cores: 16,
            ram_bytes: 635 * GIB / 10,
            apple_silicon: false,
            gpu: gpus.first().cloned(),
            gpus,
        }
    }

    #[test]
    fn fits_only_models_that_free_memory_and_the_gpu_can_hold() {
        let card = 319 * GIB / 10;
        let hardware = pc(vec![gpu("0", card)]);
        let probe = Probe {
            ram: Some(317 * GIB / 10),
            gpu: vec![("0".into(), card - 13 * GIB / 10)],
        };
        let mut settings = Settings::default();
        let budget = FitBudget::measure(&settings, &hardware, &probe, 0);
        assert_eq!(
            budget.system,
            317 * GIB / 10 - resources::desktop_reserve(hardware.ram_bytes)
        );
        assert_eq!(budget.label(27_900_000_000, Task::Chat), "too_large");
        assert_eq!(budget.label(18 * GIB, Task::Chat), "fits");
        assert_eq!(budget.label(20 * GIB, Task::Chat), "tight");
        assert_eq!(budget.label(24 * GIB, Task::Chat), "too_large");
        assert_eq!(budget.label(0, Task::Chat), "unknown");
        assert!(budget.worth_probing(30 * GIB, Task::Chat));
        assert!(!budget.worth_probing(10 * GIB, Task::Chat));
        assert!(!budget.worth_probing(200 * GIB, Task::Chat));
        assert!(budget.needed(GIB, Task::Image) > budget.needed(GIB, Task::Chat));

        let small = pc(vec![gpu("0", 8 * GIB)]);
        let budget = FitBudget::measure(
            &settings,
            &small,
            &Probe {
                ram: None,
                gpu: vec![],
            },
            0,
        );
        assert_eq!(budget.label(10 * GIB, Task::Chat), "too_large");
        assert_eq!(budget.label(10 * GIB, Task::Embedding), "fits");
        let reclaimed = FitBudget::measure(&settings, &small, &probe, 4 * GIB);
        assert_eq!(reclaimed.gpu, Some(7 * GIB));

        settings.device = crate::hardware::DeviceChoice::Cpu;
        settings.adapt = false;
        let budget = FitBudget::measure(&settings, &small, &probe, 0);
        assert_eq!(budget.gpu, None);
        assert_eq!(budget.label(10 * GIB, Task::Chat), "fits");
    }

    #[test]
    fn chooses_the_gpu_memory_in_use() {
        let mut settings = Settings::default();
        let probe = Probe {
            ram: None,
            gpu: vec![],
        };
        let mut hardware = pc(vec![gpu("0", 8 * GIB), gpu("1", 16 * GIB)]);
        assert_eq!(
            FitBudget::measure(&settings, &hardware, &probe, 0).gpu,
            Some(23 * GIB)
        );
        settings.gpu_id = "0".into();
        assert_eq!(
            FitBudget::measure(&settings, &hardware, &probe, 0).gpu,
            Some(7 * GIB)
        );
        hardware.gpus.clear();
        assert_eq!(
            FitBudget::measure(&settings, &hardware, &probe, 0).gpu,
            Some(7 * GIB)
        );
        hardware.gpu.as_mut().unwrap().memory_bytes = None;
        settings.guardrails = "nonsense".into();
        let budget = FitBudget::measure(&settings, &hardware, &probe, 0);
        assert_eq!(budget.gpu, None);
        assert_eq!(budget.system, FitBudget::from(hardware.ram_bytes).system);
        hardware.ram_bytes = 0;
        assert_eq!(
            FitBudget::measure(&settings, &hardware, &probe, 0),
            FitBudget::from(0)
        );
        let unified = FitBudget::from(32 * GIB);
        assert_eq!(unified.label(GIB, Task::Chat), "fits");
    }

    #[test]
    fn measures_tables_left_on_disk() {
        let header =
            read_header(&mut Cursor::new(gguf("qwen4exp", 10 * GIB, true)), 30 * GIB).unwrap();
        assert_eq!(header.architecture, "qwen4exp");
        assert_eq!(header.table, 10 * GIB);
        let small = read_header(&mut Cursor::new(gguf("gemma4", GIB, true)), 30 * GIB).unwrap();
        assert_eq!(small.table, 0);
        assert!(read_header(&mut Cursor::new(b"nope"), 4).is_none());

        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, bytes: Vec<u8>| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let single = write("single.gguf", gguf("qwen4exp", 10 * GIB, true));
        assert_eq!(lazy_bytes_over(&single, 0), 10 * GIB);
        assert_eq!(lazy_bytes_over(&single, 0), 10 * GIB);
        let other = write("other.gguf", gguf("llama", 10 * GIB, true));
        assert_eq!(lazy_bytes_over(&other, 0), 0);
        let split = write("s-00001-of-00002.gguf", gguf("qwen4exp", 1, true));
        write("s-00002-of-00002.gguf", gguf("", 8 * GIB, false));
        assert_eq!(lazy_bytes_over(&split, 0), 8 * GIB);
        assert_eq!(local_lazy_bytes(&single), 0);
        assert_eq!(local_lazy_bytes(dir.path()), 0);
        assert_eq!(local_lazy_bytes(Path::new("/")), 0);
    }

    struct Prefixes(HashMap<String, Vec<u8>>);

    impl Downloader for Prefixes {
        fn download(&self, _url: &str, _dest: &Path) -> Result<u64> {
            Err(Error::msg("unused"))
        }
        fn get_prefix(&self, url: &str, length: u64) -> Result<Vec<u8>> {
            let mut bytes = self
                .0
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg("missing"))?;
            bytes.truncate(length as usize);
            Ok(bytes)
        }
    }

    #[test]
    fn reads_remote_tables() {
        let mut long = gguf("qwen4exp", 6 * GIB, true);
        let split_at = long.len() - 10;
        let mut padded = long[..24].to_vec();
        padded[16..24].copy_from_slice(&7_u64.to_le_bytes());
        text(&mut padded, "padding");
        padded.extend_from_slice(&9_u32.to_le_bytes());
        padded.extend_from_slice(&4_u32.to_le_bytes());
        padded.extend_from_slice(&(100_000_u64).to_le_bytes());
        padded.extend(vec![0; 400_000]);
        padded.extend_from_slice(&long[24..]);
        long.truncate(split_at);
        let client = Prefixes(HashMap::from([
            ("t:first".into(), gguf("qwen4exp", 1, true)),
            ("t:second".into(), gguf("", 8 * GIB, false)),
            ("t:padded".into(), padded),
            ("t:short".into(), long),
        ]));
        let files = |names: &[&str]| -> Vec<(String, u64)> {
            names
                .iter()
                .map(|name| (name.to_string(), 30 * GIB))
                .collect()
        };
        assert_eq!(
            remote_lazy_bytes(&client, &files(&["t:first", "t:second"])),
            8 * GIB
        );
        assert_eq!(
            remote_lazy_bytes(&client, &files(&["t:first", "t:second"])),
            8 * GIB
        );
        assert_eq!(
            remote_lazy_bytes(&client, &files(&["t:first", "t:padded"])),
            6 * GIB
        );
        assert_eq!(remote_lazy_bytes(&client, &files(&["t:padded"])), 6 * GIB);
        assert_eq!(remote_lazy_bytes(&client, &files(&["t:short"])), 0);
        assert_eq!(
            remote_lazy_bytes(&client, &files(&["t:first", "t:none"])),
            0
        );
        assert_eq!(remote_lazy_bytes(&client, &[]), 0);
    }
}
