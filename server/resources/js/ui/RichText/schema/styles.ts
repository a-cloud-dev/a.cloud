import type { Align, DocDefaults, DocStyle, Indent, RunFormat, Spacing } from '../model/wire'

type ResolvedParagraph = {
  align: Align | null
  indent: Indent | null
  spacing: Spacing | null
  run: RunFormat
}

export const FALLBACK_DEFAULTS: DocDefaults = { fontFamily: 'Arial', fontSize: 11, paragraph: { spacing: { before: 0, after: 0, line: 1.15, lineRule: 'auto' } } }

const BUILTIN_STYLES: readonly DocStyle[] = [
  { id: 'Normal', name: 'Normal', kind: 'paragraph', basedOn: null, paragraph: {}, run: {} },
  { id: 'Title', name: 'Title', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 0, after: 3 } }, run: { fontSize: 26 } },
  { id: 'Subtitle', name: 'Subtitle', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 0, after: 16 } }, run: { fontSize: 15, color: '#666666' } },
  { id: 'Heading1', name: 'heading 1', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 20, after: 6 } }, run: { fontSize: 20 } },
  { id: 'Heading2', name: 'heading 2', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 18, after: 6 } }, run: { fontSize: 16 } },
  { id: 'Heading3', name: 'heading 3', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 16, after: 4 } }, run: { fontSize: 14, color: '#434343' } },
  { id: 'Heading4', name: 'heading 4', kind: 'paragraph', basedOn: 'Normal', paragraph: { spacing: { before: 14, after: 4 } }, run: { fontSize: 12, color: '#666666' } },
]

export function mergeStyles(fromFile: readonly DocStyle[]): DocStyle[] {
  const known = new Set(fromFile.map((style) => style.id))
  return [...fromFile, ...BUILTIN_STYLES.filter((style) => !known.has(style.id))]
}

export class StyleResolver {
  private readonly byId: ReadonlyMap<string, DocStyle>
  private readonly cache = new Map<string, ResolvedParagraph>()

  constructor(
    styles: readonly DocStyle[],
    readonly defaults: DocDefaults,
  ) {
    this.byId = new Map(styles.map((style) => [style.id, style]))
  }

  resolve(styleId: string | null | undefined, level: number | null): ResolvedParagraph {
    const key = `${styleId ?? ''}|${level ?? ''}`
    const hit = this.cache.get(key)
    if (hit) return hit
    const resolved = this.compute(styleId ?? (level ? `Heading${level}` : 'Normal'))
    this.cache.set(key, resolved)
    return resolved
  }

  private compute(styleId: string): ResolvedParagraph {
    const chain: DocStyle[] = []
    const seen = new Set<string>()
    for (let id: string | null = styleId; id && !seen.has(id); ) {
      seen.add(id)
      const style = this.byId.get(id)
      if (!style) break
      chain.unshift(style)
      id = style.basedOn
    }
    const out: ResolvedParagraph = { align: null, indent: null, spacing: this.defaults.paragraph.spacing ?? null, run: {} }
    for (const style of chain) {
      out.align = style.paragraph.align ?? out.align
      out.indent = style.paragraph.indent ?? out.indent
      out.spacing = style.paragraph.spacing ? { ...out.spacing, ...style.paragraph.spacing } : out.spacing
      out.run = { ...out.run, ...style.run }
    }
    return out
  }

  styleIds(): string[] {
    return [...this.byId.keys()]
  }

  styleNamed(name: string): DocStyle | null {
    const wanted = name.toLowerCase()
    for (const style of this.byId.values()) if (style.name.toLowerCase() === wanted || style.id.toLowerCase() === wanted) return style
    return null
  }
}
