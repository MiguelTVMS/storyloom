import { fill } from "./i18n.js";

export function formatRailMemory(bytes, locale) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "—";
  const gb = bytes / 1024 ** 3;
  const digits = gb >= 10 ? 0 : 1;
  return `${gb.toLocaleString(locale, { maximumFractionDigits: digits, minimumFractionDigits: 0 })} GB`;
}

export function memoryCircleView(stats, copy, locale) {
  const source = stats || {};
  const loaded = Number(source.loaded_models) || 0;
  const modelBytes = Number(source.model_memory_bytes) || 0;
  if (loaded <= 0 && modelBytes <= 0) {
    return { hidden: true, share: 0, label: "" };
  }
  const total = Number(source.total_memory_bytes) || 0;
  const free = Number(source.free_memory_bytes) || 0;
  const share = total > 0 ? Math.max(0, Math.min(100, (modelBytes / total) * 100)) : 0;
  const used = formatRailMemory(modelBytes, locale);
  const available = formatRailMemory(free, locale);
  return {
    hidden: false,
    share,
    label: fill(copy.modelMemoryDetail, { used, available }),
  };
}

export function railStatViews(stats, copy, locale) {
  const source = stats || {};
  const free = formatRailMemory(source.free_memory_bytes, locale);
  const total = formatRailMemory(source.total_memory_bytes, locale);
  const app = "app_cpu_percent" in source;
  const cpu = percentText(app ? source.app_cpu_percent : source.cpu_percent);
  const bytes = source.app_memory_bytes;
  const ram = bytes > 0 && bytes < 1024 ** 3 ? Math.ceil(bytes / 1024 ** 2) + " MB" : formatRailMemory(bytes, locale);
  const gpu = percentText(source.gpu_percent);
  const loaded = Number.isFinite(source.loaded_models) ? String(source.loaded_models) : "0";
  const names = (source.loaded_model_ids || []).filter(Boolean);
  return [
    {
      id: "memory",
      label: app ? copy.appRam : copy.railMemory,
      value: app ? ram : free,
      detail: app ? (bytes == null ? copy.railUnavailable : copy.appRamDetail) : source.free_memory_bytes
        ? fill(copy.railMemoryDetail, { free, total })
        : copy.railUnavailable,
    },
    {
      id: "cpu",
      label: app ? copy.appCpu : copy.railCpu,
      value: cpu,
      detail: app ? (source.app_cpu_percent == null ? copy.railUnavailable : copy.appCpuDetail) : source.cpu_percent == null
        ? copy.railUnavailable
        : fill(copy.railCpuDetail, {
          cpu,
          user: formatPart(source.cpu_user_percent, locale),
          system: formatPart(source.cpu_system_percent, locale),
        }),
    },
    {
      id: "gpu",
      label: copy.systemGpu,
      value: gpu,
      detail: source.gpu_percent == null
        ? copy.railGpuUnavailable
        : fill(copy.railGpuDetail, { gpu: source.gpu_name || copy.railGpu, usage: gpu }),
    },
    {
      id: "models",
      label: copy.railModels,
      value: loaded,
      detail: names.length ? fill(copy.railModelsDetail, { models: names.join(", ") }) : copy.railModelsNone,
    },
  ];
}

export function railStatSummary(view, copy) {
  return fill(copy.railStatSummary, { label: view.label, value: view.value, detail: view.detail });
}

function percentText(value) {
  if (!Number.isFinite(value)) return "—";
  return `${Math.max(0, Math.min(100, Math.round(value)))}%`;
}

function formatPart(value, locale) {
  if (!Number.isFinite(value)) return "—";
  return `${value.toLocaleString(locale, { maximumFractionDigits: 1 })}%`;
}

// One minute of machine readings at the three-second polling interval.
export function appendRailSample(history, stats) {
  const app = "app_cpu_percent" in stats;
  const bytes = app ? stats.app_memory_bytes : stats.free_memory_bytes;
  const total = stats.total_memory_bytes;
  return [...history.slice(-19), {
    memory: total > 0 && Number.isFinite(bytes) ? 100 * bytes / total : null,
    cpu: app ? stats.app_cpu_percent : stats.cpu_percent,
    gpu: stats.gpu_percent,
  }];
}

export function railTrend(history, metric) {
  let connected = false;
  return history.map((sample, index) => {
    const value = sample[metric];
    if (!Number.isFinite(value)) {
      connected = false;
      return "";
    }
    const x = 58 - (history.length - 1 - index) * 3;
    const y = 17 - Math.round(Math.max(0, Math.min(100, value)) * 0.16);
    const segment = connected ? `L${x} ${y}` : `M${x} ${y}h0`;
    connected = true;
    return segment;
  }).join("");
}
