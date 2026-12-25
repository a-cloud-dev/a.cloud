import type { Node as PmNode } from 'prosemirror-model'
import { compactModel } from '../engine/compact'
import type { SharedEditing } from '../collab/shared'
import type { TextEngine } from '../engine/TextEngine'
import { createRichEngine, type RichEngine } from '../engine/richEngine'
import type { RichTextLabels } from '../labels'
import { readNode } from '../model/load'
import { serializeNode } from '../model/serialize'
import type { DocNode } from '../model/wire'
import { appBlocks, type AppBlock } from '../plugins/appBlocks'
import { headingAddresses } from '../plugins/headings'
import { documentGuard } from './guard'
import { embeddedOnly, imageSources, type RichTextImage } from './images'
import { repairDocument } from './repair'
import { createMeasure, excessOf, type Measure } from './size'
import { validateDocument, type Problem } from './validate'

const MAX_UNCONFIRMED = 64

export type SessionInput = {
  value: DocNode | null
  readOnly: boolean
  tickable?: boolean
  labels: RichTextLabels
  lang: string
  onNavigate: (href: string) => void
  shared?: SharedEditing
}

type Handlers = { passage?: (id: number) => void; change: (value: DocNode | null) => void; refuse: (problem: Problem) => void }

function isEmptyDocument(doc: PmNode): boolean {
  const first = doc.firstChild
  return doc.childCount === 1 && first?.type.name === 'paragraph' && first.content.size === 0 && !first.attrs.list
}

export class RichTextSession {
  readonly rich: RichEngine | null
  problem: Problem | null = null
  private images: readonly RichTextImage[] = []
  private blocks: readonly AppBlock[] = []
  private received: PmNode | null = null
  private unconfirmed: PmNode[] = []
  private readonly measure: Measure
  private readonly watchers = new Set<() => void>()
  private handlers: Handlers = { change: () => undefined, refuse: () => undefined }

  constructor(input: SessionInput) {
    const { labels, shared } = input
    const judged = shared ? repairDocument : undefined
    this.measure = createMeasure(judged)
    this.rich = createRichEngine({
      model: compactModel(this.accept(input.value)),
      label: labels.editor,
      lang: input.lang,
      readOnly: input.readOnly,
      tickable: input.tickable,
      compact: true,
      context: { tocTitle: labels.toc, childrenTitle: '', plainCode: labels['code.plain'] },
      media: embeddedOnly,
      plugins: [...(shared?.plugins ?? []), documentGuard({ measure: this.measure, refused: (problem) => this.handlers.refuse(problem), isFromOthers: shared?.isFromOthers, judged }), imageSources(() => this.images), appBlocks(() => this.blocks), headingAddresses],
      history: shared?.history,
      onAnchor: (id) => this.handlers.passage?.(id),
      onChange: () => this.emit(),
      onNavigate: input.onNavigate,
    })
    if (this.rich === null) this.problem = 'invalid'
    else this.received = this.rich.engine.getState().doc
  }

  private accept(value: DocNode | null): DocNode | null {
    if (value === null) return null
    const verdict = validateDocument(value)
    this.problem = verdict.ok ? null : verdict.problem
    return verdict.ok ? verdict.doc : null
  }

  private emit(): void {
    const doc = this.rich?.engine.getState().doc
    if (!doc) return
    this.watchers.forEach((watcher) => watcher())
    this.unconfirmed = [...this.unconfirmed.slice(1 - MAX_UNCONFIRMED), doc]
    this.handlers.change(this.value())
  }

  watch = (watcher: () => void): (() => void) => {
    this.watchers.add(watcher)
    return () => this.watchers.delete(watcher)
  }

  excess = (): number | null => (this.rich ? excessOf(this.measure(this.rich.engine.getState().doc)) : null)

  value(doc = this.rich?.engine.getState().doc): DocNode | null {
    return !doc || isEmptyDocument(doc) ? null : serializeNode(doc)
  }

  listen(handlers: Handlers): void {
    this.handlers = handlers
  }

  offer(blocks: readonly AppBlock[]): void {
    this.blocks = blocks
    this.rich?.engine.redraw()
  }

  show(images: readonly RichTextImage[]): void {
    this.images = images
    this.rich?.engine.redraw()
  }

  found = (): Problem | null => this.problem

  receive(value: DocNode | null): Problem | null {
    this.take(value)
    this.watchers.forEach((watcher) => watcher())
    return this.problem
  }

  private take(value: DocNode | null): void {
    const doc = this.accept(value)
    const next = this.problem || !this.rich ? null : this.parse(this.rich.engine, doc)
    if (!next || !this.rich) return
    const same = (other: PmNode) => next.eq(other) || (isEmptyDocument(next) && isEmptyDocument(other))
    const repeated = this.received !== null && same(this.received)
    this.received = next
    if (repeated) return
    const echo = this.unconfirmed.findIndex(same)
    this.unconfirmed = echo >= 0 ? this.unconfirmed.slice(echo + 1) : []
    if (echo < 0 && !same(this.rich.engine.getState().doc)) this.rich.engine.replaceDocument(next)
  }

  private parse(engine: TextEngine, doc: DocNode | null): PmNode | null {
    try {
      return readNode(engine.getState().schema, compactModel(doc).doc, [])
    } catch {
      this.problem = 'invalid'
      return null
    }
  }
}
