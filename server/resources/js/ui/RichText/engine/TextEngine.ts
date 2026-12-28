import { dropCursor } from 'prosemirror-dropcursor'
import { gapCursor } from 'prosemirror-gapcursor'
import type { Node as PmNode } from 'prosemirror-model'
import { EditorState, type Command, type Plugin, type Transaction } from 'prosemirror-state'
import { CellSelection, tableEditing } from 'prosemirror-tables'
import { EditorView } from 'prosemirror-view'
import { showPlace } from '../../dom/showPlace'
import { frame } from '../../timers'
import type { LoadedDocument } from '../model/load'
import { serializeDocument } from '../model/serialize'
import type { DocumentModel } from '../model/wire'
import { KnownReferences } from '../paste/references'
import { sanitizePastedHtml } from '../paste/sanitize'
import { commentMarks, commentMarksKey } from '../plugins/commentMarks'
import { docComments } from '../plugins/commentRanges'
import { listMarkers } from '../plugins/listMarkers'
import { toggleCheckAt } from '../commands/lists'
import { tableWidths } from '../plugins/tableWidths'
import { uniqueIds } from '../plugins/uniqueIds'
import type { StyleResolver } from '../schema/styles'
import { pageSheetText, styleSheetText } from '../schema/styleSheet'
import { measureTable, sameLayout, type TableLayout } from '../table/layout'
import { tableAt } from '../table/tableOps'
import { StyleSheetHost } from './StyleSheetHost'
import { editorClick } from './clicks'
import { typingRules } from './inputRules'
import { editingKeymaps, ownHistory, type History } from './keymap'
import { computeOutline, sameOutline, type OutlineEntry } from './outline'
import { computeToolbarState, sameToolbar, type ToolbarState } from './toolbarState'

export const FROM_OUTSIDE = 'fromOutside'

type Listener = () => void

type EngineOptions = {
  loaded: LoadedDocument
  readOnly: boolean
  tickable?: boolean
  label: string
  lang: string
  compact?: boolean
  onChange: () => void
  plugins?: Plugin[]
  history?: History
}

export class TextEngine {
  private state: EditorState
  private view: EditorView | null = null
  private toolbar: ToolbarState
  private outline: OutlineEntry[]
  private tableLayout: TableLayout | null = null
  private cancelMeasure: (() => void) | null = null
  private readonly sheet = new StyleSheetHost()
  private readonly listeners = new Set<Listener>()
  private readonly known = new KnownReferences()
  private readonly history: History

  private readOnly: boolean
  private withdrawn = false

  private label: string

  constructor(private readonly options: EngineOptions) {
    const { loaded } = options
    this.readOnly = options.readOnly
    this.label = options.label
    this.history = options.history ?? ownHistory()
    this.state = EditorState.create({ doc: loaded.doc, plugins: this.plugins() })
    this.known.remember(this.state.doc)
    this.toolbar = computeToolbarState(this.state, loaded.resolver)
    this.outline = computeOutline(this.state.doc)
  }

  private plugins(): Plugin[] {
    const own = this.options.plugins ?? []
    return [...own, ...this.history.plugins, typingRules(), ...editingKeymaps(this.history, this.options.compact), uniqueIds, commentMarks, tableWidths, listMarkers(this.options.readOnly ? { mayTick: this.mayTick, toggle: (pos) => this.exec(toggleCheckAt(pos)) } : null), tableEditing(), dropCursor({ color: 'var(--primary)' }), gapCursor()]
  }

  get resolver(): StyleResolver {
    return this.options.loaded.resolver
  }

  get lang(): string {
    return this.options.lang
  }

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  getToolbar = (): ToolbarState => this.toolbar
  getTableLayout = (): TableLayout | null => this.tableLayout
  getView = (): EditorView | null => this.view
  getState = (): EditorState => this.state
  isReadOnly = (): boolean => this.readOnly

  setReadOnly(readOnly: boolean): void {
    if (this.readOnly === readOnly) return
    this.readOnly = readOnly
    this.withdrawn = readOnly
    if (readOnly) this.getView()?.dom.setAttribute('tabindex', '0')
    this.redraw()
  }
  setLabel(label: string): void {
    if (this.label === label) return
    this.label = label
    this.redraw()
  }
  mayTick = (): boolean => !this.options.readOnly || this.options.tickable === true

  private notifyAll(): void {
    this.listeners.forEach((listener) => listener())
  }

  setActiveComment(id: string | null): void {
    this.apply(this.state.tr.setMeta(commentMarksKey, { active: id }).setMeta('addToHistory', false))
  }

  attach = (element: HTMLElement | null): (() => void) | undefined => {
    if (!element) return undefined
    const view = new EditorView(element, {
      state: this.state,
      editable: () => !this.readOnly,
      transformPastedHTML: (html) => sanitizePastedHtml(html, this.known),
      dispatchTransaction: (tr) => this.apply(tr),
      attributes: () => ({ role: 'textbox', 'aria-multiline': 'true', 'aria-label': this.label, lang: this.options.lang, spellcheck: 'true', ...(this.withdrawn ? { tabindex: '0', 'aria-readonly': 'true' } : {}) }),
      handleDOMEvents: {
        mousedown: (editorView, event) => editorClick(this, editorView, event),
      },
    })
    this.view = view
    if (view.state !== this.state) view.updateState(this.state)
    this.sheet.install(element, this.sheetText())
    return () => {
      view.destroy()
      this.sheet.remove()
      this.view = null
    }
  }

  private apply(tr: Transaction, silent = false): void {
    const before = this.state
    const next = before.apply(tr)
    this.state = next
    this.view?.updateState(next)
    let notify = false
    if (tr.docChanged) {
      this.known.remember(next.doc)
      if (!silent && next.doc !== before.doc) this.options.onChange()
      const outline = computeOutline(next.doc)
      if (!sameOutline(outline, this.outline)) {
        this.outline = outline
        notify = true
      }
    }
    if (tr.getMeta(commentMarksKey) || (tr.selectionSet && (before.selection instanceof CellSelection || next.selection instanceof CellSelection))) notify = true
    const toolbar = computeToolbarState(next, this.resolver)
    if (!sameToolbar(toolbar, this.toolbar)) {
      this.toolbar = toolbar
      notify = true
    }
    if (notify) this.notifyAll()
    this.scheduleTableMeasure(next)
  }

  private scheduleTableMeasure(state: EditorState): void {
    if (tableAt(state) === null && this.tableLayout === null) return
    this.cancelMeasure?.()
    this.cancelMeasure = frame(() => {
      this.cancelMeasure = null
      const layout = this.view ? measureTable(this.view) : null
      if (sameLayout(layout, this.tableLayout)) return
      this.tableLayout = layout
      this.notifyAll()
    })
  }

  focus(): void {
    if (this.view && !this.view.hasFocus()) this.view.focus()
  }

  begin(): void {
    this.focus()
    if (this.view) showPlace(this.view.dom)
  }

  exec(command: Command): boolean {
    const ran = command(this.state, (tr) => this.apply(tr), this.view ?? undefined)
    this.focus()
    return ran
  }

  undo = (): boolean => this.exec(this.history.undo)
  redo = (): boolean => this.exec(this.history.redo)

  redraw(): void {
    this.apply(this.state.tr.setMeta('addToHistory', false))
  }

  replaceDocument(doc: PmNode): void {
    this.apply(this.state.tr.replaceWith(0, this.state.doc.content.size, doc.content).setMeta('addToHistory', false).setMeta(FROM_OUTSIDE, true), true)
  }

  private sheetText(): string {
    const { compact, loaded } = this.options
    return compact ? styleSheetText(this.resolver) : pageSheetText(this.resolver, loaded.page)
  }

  model(): DocumentModel {
    const { styles, defaults, page, rest } = this.options.loaded
    return serializeDocument(this.state.doc, { styles, defaults, page, rest: { ...rest, headers: rest.headers ?? [], comments: docComments(this.state.doc) } })
  }
}
