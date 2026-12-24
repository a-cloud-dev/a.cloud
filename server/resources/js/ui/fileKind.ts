import type { FileType } from '@a-cloud/ui/filebar'
import type { LucideIcon } from './Icon'
import type { Signal } from './theme/signal'
import { DRAWN_ICONS } from './drawnIcons'
import { CodeIcon, FileArchiveIcon, FileAudioIcon, FileIcon, FileTextIcon, FilmIcon, FolderIcon, ImageIcon } from 'lucide-react'

export type FileKind =
  | 'folder'
  | 'pdf'
  | 'doc'
  | 'sheet'
  | 'slides'
  | 'image'
  | 'video'
  | 'audio'
  | 'archive'
  | 'code'
  | 'text'
  | 'file'

const BY_EXTENSION: Record<string, FileKind> = {
  pdf: 'pdf',
  doc: 'doc',
  docx: 'doc',
  odt: 'doc',
  rtf: 'doc',
  xls: 'sheet',
  xlsx: 'sheet',
  ods: 'sheet',
  csv: 'sheet',
  ppt: 'slides',
  pptx: 'slides',
  odp: 'slides',
  zip: 'archive',
  gz: 'archive',
  tar: 'archive',
  '7z': 'archive',
  rar: 'archive',
  js: 'code',
  ts: 'code',
  tsx: 'code',
  json: 'code',
  rs: 'code',
  py: 'code',
  html: 'code',
  css: 'code',
  sh: 'code',
  yml: 'code',
  yaml: 'code',
  toml: 'code',
  txt: 'text',
  md: 'text',
  log: 'text',
  png: 'image',
  jpg: 'image',
  jpeg: 'image',
  gif: 'image',
  webp: 'image',
  svg: 'image',
  heic: 'image',
  mp4: 'video',
  mov: 'video',
  webm: 'video',
  mp3: 'audio',
  wav: 'audio',
  m4a: 'audio',
}

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

export function fileKind(mime: string, name: string, isDir: boolean): FileKind {
  if (isDir) return 'folder'
  if (mime.startsWith('image/')) return 'image'
  if (mime.startsWith('video/')) return 'video'
  if (mime.startsWith('audio/')) return 'audio'
  if (mime === 'application/pdf') return 'pdf'
  const byName = BY_EXTENSION[extensionOf(name)]
  if (byName) return byName
  if (mime.startsWith('text/')) return 'text'
  return 'file'
}

export const KIND_ICON: Record<FileKind, LucideIcon> = {
  folder: FolderIcon,
  pdf: DRAWN_ICONS.pdf,
  doc: DRAWN_ICONS.document,
  sheet: DRAWN_ICONS.spreadsheet,
  slides: DRAWN_ICONS.presentation,
  image: ImageIcon,
  video: FilmIcon,
  audio: FileAudioIcon,
  archive: FileArchiveIcon,
  code: CodeIcon,
  text: FileTextIcon,
  file: FileIcon,
}

export const KIND_SIGNAL: Record<FileKind, Signal> = {
  folder: 'blue',
  pdf: 'red',
  doc: 'blue',
  sheet: 'green',
  slides: 'orange',
  image: 'violet',
  video: 'pink',
  audio: 'teal',
  archive: 'amber',
  code: 'indigo',
  text: 'gray',
  file: 'gray',
}

export const FILE_TYPE_KIND: Record<FileType, FileKind> = { document: 'doc', spreadsheet: 'sheet', presentation: 'slides', pdf: 'pdf', picture: 'image', file: 'file' }
