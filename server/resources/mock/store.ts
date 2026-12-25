import type { FileEntry } from '../js/types/api.ts'

const USER = { id: 1, username: 'anna', displayName: 'Anna Weber', email: 'anna.weber@example.com', isAdmin: true, usage: { used: 1_048_576, trashed: 0, quota: null } }
const OTHER = { ...USER, id: 2, username: 'ben', displayName: 'Ben Keller', email: 'ben.keller@example.com', isAdmin: false }
export const USERS = [USER, OTHER]
export const PASSWORD = 'admin'

const OWNER = { id: USER.id, username: USER.username, displayName: USER.displayName }
const FOLDER = 'inode/directory'
const HOUR = 3600
const now = (): number => Math.floor(Date.now() / 1000)

function entry(id: number, name: string, mime: string, size: number): FileEntry {
  const at = now() - id * HOUR
  return {
    id,
    name,
    isDir: mime === FOLDER,
    size,
    mime,
    etag: `${id}-${at}`,
    modifiedAt: at,
    createdAt: at,
    trashedAt: null,
    owner: OWNER,
    modifiedBy: null,
    canEdit: true,
    canDelete: true,
    canShare: true,
    isMount: false,
    isStarred: false,
    isShared: false,
    hasThumbnail: false,
    place: { kind: 'root', id: null, name: 'My files' },
  }
}

export const rootFolder = (): FileEntry => entry(1, 'My files', FOLDER, 0)

export const rootEntries = (): FileEntry[] => [
  entry(2, 'Documents', FOLDER, 0),
  entry(3, 'Photos', FOLDER, 0),
  entry(4, 'Q3 report.pdf', 'application/pdf', 48_000),
  entry(5, 'Meeting notes.txt', 'text/plain', 1200),
]
