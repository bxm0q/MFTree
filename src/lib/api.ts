import { invoke, Channel } from '@tauri-apps/api/core'

export type Drive = {
  root: string
  label: string
  fs: string
  total: string
  free: string
  serial: number
  fixed: boolean
  last: number | null
}
export type Progress = {
  id: number
  stage: string
  files: number
  dirs: number
  skipped: number
  invalid?: number
  unlinked?: number
  elapsed: number
  bytes: string
}
export type Summary = {
  root: string
  saved: boolean
  serial: number
  progress: Progress
}
export type Row = {
  parent: number
  id: number
  path: string
  name: string
  size: string
  dir: boolean
  modified: number | null
  ext: string
  category: string
  files: number
}
export type Page = {
  rows: Row[]
  offset: number
  total: number
  crumbs: [number, string][]
  size: string
}
export type Settings = {
  language: 'ru' | 'en' | 'uk' | 'pl'
  theme: 'light' | 'dark' | 'system'
  size_units: 'binary' | 'decimal'
  duplicate_min_bytes: number
  confirm_rescan: boolean
  confirm_history_clear: boolean
  exclusions: string[]
}
export const defaults: Settings = {
  language: 'ru',
  theme: 'dark',
  size_units: 'binary',
  duplicate_min_bytes: 1048576,
  confirm_rescan: true,
  confirm_history_clear: true,
  exclusions: [],
}
export const api = invoke
export function channel(onProgress: (p: Progress) => void) {
  const ch = new Channel<Progress>()
  ch.onmessage = onProgress
  return ch
}
