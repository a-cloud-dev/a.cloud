export class StyleSheetHost {
  private sheet: CSSStyleSheet | null = null
  private root: Document | ShadowRoot | null = null

  install(element: HTMLElement, text: string): void {
    const root = element.getRootNode()
    if (!(root instanceof Document) && !(root instanceof ShadowRoot)) return
    const sheet = new CSSStyleSheet()
    sheet.replaceSync(text)
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet]
    this.sheet = sheet
    this.root = root
  }

  remove(): void {
    const { sheet, root } = this
    if (sheet && root) root.adoptedStyleSheets = root.adoptedStyleSheets.filter((candidate) => candidate !== sheet)
    this.sheet = null
    this.root = null
  }
}
