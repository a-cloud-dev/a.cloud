import type { FormFields } from '@/ui/FormDialog'

const GIGABYTE = 1000 ** 3

function bytesFromGigabytes(text: string): number | null {
  const value = Number(text)
  if (text.trim() === '' || !Number.isFinite(value) || value < 0) return null
  return Math.round(value * GIGABYTE)
}

export const folderOf = ({ name, quota }: FormFields) => ({ name, quotaBytes: bytesFromGigabytes(String(quota ?? '')) })

export function gigabytesFromBytes(bytes: number | null): string {
  return bytes === null ? '' : String(Math.round((bytes / GIGABYTE) * 100) / 100)
}
