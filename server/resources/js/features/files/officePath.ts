import type { FileEntry } from '@/types/api'

export function officePath(entry: Pick<FileEntry, 'id' | 'name' | 'isDir'>): string | null {
  if (entry.isDir) return null
  if (/\.(docx|docm|xlsx|xlsm|pptx|pptm|pdf)$/i.test(entry.name)) {
    return `/office/${entry.id}`
  }
  return null
}
