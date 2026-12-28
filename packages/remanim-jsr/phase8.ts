// v1.0.3 — mirror konstanta GPU headless + preset kualitas render.
// Pure-TS dan dependency-free: nilai di bawah hanya konstanta/metadata
// agar klien TS selaras dengan native addon & CLI `remanim`.
// (Dipecah dari mod.ts — verbatim.)

/** Preset kualitas render — padanan enum `QualityPreset` di remanim-render
 * dan flag `-ql/-qm/-qh/-qk` ManimCE (CLI). */
export type QualityPreset = "low" | "medium" | "high" | "ultra";

/** Resolusi frame per preset — mirror `QualityPreset::frame_size`.
 * low=854x480, medium=1280x720, high=1920x1080, ultra=3840x2160 (UHD). */
export function qualityPresetFrameSize(preset: QualityPreset): Readonly<{ width: number; height: number }> {
  switch (preset) {
    case "low": return { width: 854, height: 480 };    // -ql
    case "medium": return { width: 1280, height: 720 }; // -qm
    case "high": return { width: 1920, height: 1080 };  // -qh (default)
    case "ultra": return { width: 3840, height: 2160 }; // -qk (4K UHD)
  }
}

/** FPS render per preset — mirror `QualityPreset::fps` (15/30/60/60). */
export function qualityPresetFps(preset: QualityPreset): number {
  switch (preset) {
    case "low": return 15;
    case "medium": return 30;
    case "high":
    case "ultra": return 60;
  }
}

/** Backend GPU headless yang dikenal ReManim. Urutan probe sama dengan
 * `remanim gpu-probe` / `dispatch::resolve(Auto)`: OpenGL dulu, lalu
 * Vulkan; tanpa GPU → fallback CPU raster (tiny-skia). */
export const GPU_BACKENDS = ["OpenGL", "Vulkan"] as const;
export type GpuBackendName = (typeof GPU_BACKENDS)[number];

/** Bentuk ringkasan device GPU — mirror `GpuDeviceInfo` di remanim-gpu.
 * Probe GPU nyata hanya ada di native addon (`gpuBackendNames`/
 * `gpuProbeCount`) dan CLI (`remanim gpu-probe`); di TS bentuk ini dipakai
 * untuk data yang dioper dari native/CLI. */
export interface GpuDeviceSummary {
  backend: GpuBackendName;
  /** Mis. "OpenGL 4.6 (EGL surfaceless)" atau "Vulkan 1.3". */
  apiVersion: string;
  vendor: string;
  deviceName: string;
  /** "" bila driver tidak melaporkan versi. */
  driverVersion: string;
}

/** Satu-baris ringkasan device — mirror `GpuDeviceInfo::summary()`. */
export function gpuDeviceSummaryLine(d: GpuDeviceSummary): string {
  const drv = d.driverVersion ? ` driver=\${d.driverVersion}` : "";
  return `\${d.backend} | \${d.apiVersion} | \${d.vendor} / \${d.deviceName}\${drv}`;
}

/** kEvalNote — evaluator K embedded ("kmini": lexer → parser → compiler
 * bytecode → VM stack murni Rust) TIDAK ada di JSR/pure TS. Ia hanya
 * tersedia di native addon (`kEvalStr`) dan CLI (`remanim prog k ...`).
 * Jangan mengaku evaluator program bisa dijalankan dari package ini. */
export const K_EVAL_NOTE =
  "Evaluator K (kmini) hanya tersedia di native addon (kEvalStr) dan CLI " +
  "(remanim prog k ...); JSR tidak menyertakan evaluator program.";
