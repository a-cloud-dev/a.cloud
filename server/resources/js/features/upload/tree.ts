import type { PendingFile } from './runner'

export function fromFileList(files: Iterable<File>): PendingFile[] {
  return [...files].map((file) => {
    const relative = 'webkitRelativePath' in file ? file.webkitRelativePath : ''
    const parts = relative.split('/').filter(Boolean)
    return { file, dirs: parts.slice(0, -1) }
  })
}

function readFile(entry: FileSystemFileEntry): Promise<File> {
  return new Promise((resolve, reject) => entry.file(resolve, reject))
}

async function readAll(entry: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> {
  const reader = entry.createReader()
  const all: FileSystemEntry[] = []
  for (;;) {
    const batch = await new Promise<FileSystemEntry[]>((resolve, reject) => reader.readEntries(resolve, reject))
    if (batch.length === 0) return all
    all.push(...batch)
  }
}

function isFile(entry: FileSystemEntry): entry is FileSystemFileEntry {
  return entry.isFile
}

function isDirectory(entry: FileSystemEntry): entry is FileSystemDirectoryEntry {
  return entry.isDirectory
}

async function walk(entry: FileSystemEntry, dirs: readonly string[]): Promise<PendingFile[]> {
  if (isFile(entry)) return [{ file: await readFile(entry), dirs }]
  if (!isDirectory(entry)) return []
  const children = await readAll(entry)
  const nested = await Promise.all(children.map((child) => walk(child, [...dirs, entry.name])))
  return nested.flat()
}

export async function collectDropped(transfer: DataTransfer): Promise<PendingFile[]> {
  const files: File[] = []
  const folders: FileSystemEntry[] = []
  for (const item of transfer.items) {
    if (item.kind !== 'file') continue
    const entry = item.webkitGetAsEntry()
    if (!entry) return fromFileList(transfer.files)
    const file = isFile(entry) ? item.getAsFile() : null
    if (file) files.push(file)
    else folders.push(entry)
  }
  const walked = await Promise.all(folders.map((entry) => walk(entry, [])))
  return [...files.map((file) => ({ file, dirs: [] })), ...walked.flat()]
}
