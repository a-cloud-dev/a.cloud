import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import * as lucide from 'lucide-react'
import { describe, expect, test } from 'vitest'
import { Icon, glyph, type LucideIcon } from './Icon'
import { drawnIcons, emptyIcons, renderWithTheme, visibleWords } from './iconAudit'

const sources = [fileURLToPath(new URL('..', import.meta.url)), fileURLToPath(new URL('../../dev', import.meta.url))]
const exported: Record<string, unknown> = lucide
const self = fileURLToPath(import.meta.url)

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry)
    if (statSync(path).isDirectory()) return files(path)
    return /\.tsx?$/.test(path) ? [path] : []
  })
}

function imported(): Set<string> {
  const found = new Set<string>()
  for (const path of sources.flatMap(files)) {
    for (const match of readFileSync(path, 'utf8').matchAll(/import\s*\{([^}]*)\}\s*from\s*'lucide-react'/g)) {
      for (const part of match[1].split(',')) if (part.trim() && !part.includes('type ') && part.trim() !== 'createLucideIcon') found.add(part.trim())
    }
  }
  return found
}

function isIcon(value: unknown): value is LucideIcon {
  return typeof value === 'object' && value !== null && '$$typeof' in value
}

describe('icons', () => {
  test('every Lucide icon the sources import exists and draws a shape', () => {
    const names = [...imported()]
    expect(names.length).toBeGreaterThan(100)
    for (const name of names) {
      const icon = exported[name]
      expect(isIcon(icon), name).toBe(true)
      if (!isIcon(icon)) continue
      const html = renderWithTheme(<Icon icon={icon} />)
      expect(drawnIcons(html), name).toHaveLength(1)
      expect(emptyIcons(html), name).toEqual([])
    }
  })

  test('no source still uses the removed Material icon registry', () => {
    for (const path of sources.flatMap(files).filter((file) => file !== self)) {
      const code = readFileSync(path, 'utf8')
      expect(code.includes('registerIcons(') || code.includes("from '@/ui/icons'") || code.includes('material-symbols'), path).toBe(false)
    }
  })

  test('an icon draws with the shared stroke and the current colour', () => {
    const html = renderWithTheme(<Icon icon={lucide.FolderIcon} size={16} />)
    expect(html).toContain('stroke-width="1.75"')
    expect(html).toContain('stroke="currentColor"')
    expect(html).toContain('width="16"')
  })

  test('the types of a file have marks of different colours', () => {
    const colours = ['document', 'pdf', 'presentation', 'spreadsheet'].map((type) => /<path[^>]*fill="(#\w+)"/.exec(readFileSync(fileURLToPath(new URL(`./marks/${type}.svg`, import.meta.url)), 'utf8'))?.[1])
    expect(new Set(colours).size).toBe(4)
    expect(colours[1]).toBe('#D3203A')
  })

  test('glyph draws an svg and never returns text', () => {
    const html = renderWithTheme(<>{glyph(lucide.LayoutGridIcon)}</>)
    expect(drawnIcons(html)).toHaveLength(1)
    expect(visibleWords(html)).toEqual([])
    expect(glyph(undefined)).toBeNull()
  })
})
