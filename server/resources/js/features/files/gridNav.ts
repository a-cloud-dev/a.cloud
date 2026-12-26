type NavKey = 'ArrowUp' | 'ArrowDown' | 'ArrowLeft' | 'ArrowRight' | 'Home' | 'End' | 'PageUp' | 'PageDown'

const NAV_KEYS: readonly string[] = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown']

export function isNavKey(key: string): key is NavKey {
  return NAV_KEYS.includes(key)
}

export function nextIndex(current: number, key: NavKey, count: number, columns: number, pageSize: number): number {
  if (count === 0) return -1
  const last = count - 1
  const clamp = (value: number) => Math.min(last, Math.max(0, value))
  if (current < 0) return key === 'End' ? last : 0
  switch (key) {
    case 'ArrowDown':
      return columns === 1 ? clamp(current + 1) : current + columns > last ? current : current + columns
    case 'ArrowUp':
      return columns === 1 ? clamp(current - 1) : current - columns < 0 ? current : current - columns
    case 'ArrowRight':
      return columns === 1 ? current : clamp(current + 1)
    case 'ArrowLeft':
      return columns === 1 ? current : clamp(current - 1)
    case 'Home':
      return 0
    case 'End':
      return last
    case 'PageDown':
      return clamp(current + pageSize * columns)
    case 'PageUp':
      return clamp(current - pageSize * columns)
  }
}

export function nextTileIndex(current: number, key: NavKey, folders: number, files: number, columns: number, pageSize: number): number {
  const count = folders + files
  if (count === 0) return -1
  const last = count - 1
  const clamp = (value: number) => Math.min(last, Math.max(0, value))
  if (current < 0) return key === 'End' ? last : 0
  const inFolders = current < folders
  const offset = inFolders ? current : current - folders
  const sectionCount = inFolders ? folders : files
  const column = offset % columns
  const lastRowStart = Math.floor((sectionCount - 1) / columns) * columns
  switch (key) {
    case 'ArrowRight':
      return clamp(current + 1)
    case 'ArrowLeft':
      return clamp(current - 1)
    case 'ArrowDown': {
      if (offset + columns < sectionCount) return current + columns
      if (offset < lastRowStart) return (inFolders ? 0 : folders) + sectionCount - 1
      if (inFolders && files > 0) return folders + Math.min(column, files - 1)
      return current
    }
    case 'ArrowUp': {
      if (offset - columns >= 0) return current - columns
      if (!inFolders && folders > 0) {
        const previousLast = Math.floor((folders - 1) / columns) * columns
        return Math.min(previousLast + column, folders - 1)
      }
      return current
    }
    case 'Home':
      return 0
    case 'End':
      return last
    case 'PageDown':
      return clamp(current + pageSize * columns)
    case 'PageUp':
      return clamp(current - pageSize * columns)
  }
}
