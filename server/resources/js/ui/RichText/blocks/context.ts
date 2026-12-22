export type ChildLink = { href: string; title: string; emoji: string }

export type RichContext = {
  lang: string
  readOnly: boolean
  tocTitle: string
  childrenTitle: string
  plainCode: string
  children: () => readonly ChildLink[]
}

export type PanelKind = 'info' | 'note' | 'warning' | 'success'

export type StatusColor = 'grey' | 'blue' | 'green' | 'yellow' | 'red' | 'purple'

export const STATUS_COLORS: readonly StatusColor[] = ['grey', 'blue', 'green', 'yellow', 'red', 'purple']
