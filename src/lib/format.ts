import { language, t } from './i18n.ts'
export const number = (n: number) => n.toLocaleString(language)
export const date = (n: number | null) =>
  n ? new Date(n).toLocaleString(language, { dateStyle: 'short', timeStyle: 'short' }) : '—'
export function size(value: string | bigint | number, units = 'binary'): string {
  const bytes = BigInt(value)
  if (bytes < 0) return '−' + size(-bytes, units)
  const binary = units === 'binary'
  const labels = binary
    ? [t('Б'), 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB']
    : [t('Б'), 'KB', 'MB', 'GB', 'TB', 'PB', 'EB']
  const scale = binary ? 1024n : 1000n
  let factor = 1n,
    i = 0
  while (bytes >= factor * scale && i < labels.length - 1) {
    factor *= scale
    i++
  }
  return number(Number((bytes * 100n + factor / 2n) / factor) / 100) + ' ' + labels[i]
}
export function time(ms: number) {
  if (ms < 1000) return number(ms) + t(' мс')
  const n = Math.floor(ms / 1000)
  return [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60]
    .map((v) => String(v).padStart(2, '0'))
    .join(':')
}
