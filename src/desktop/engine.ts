// Typed wrappers around the Tauri commands of src-tauri/src/lib.rs.
import { invoke, isTauri } from '@tauri-apps/api/core'

export interface EngineInfo {
  name: string
  version: string
}

/** Engine name and version, or null when running in a plain browser (vite dev). */
export async function engineInfo(): Promise<EngineInfo | null> {
  if (!isTauri()) return null
  return invoke<EngineInfo>('engine_info')
}
