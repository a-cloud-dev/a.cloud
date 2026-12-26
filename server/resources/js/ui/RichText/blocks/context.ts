export type RichContext = {
  lang: string
  readOnly: boolean
}

export type PanelKind = 'info' | 'note' | 'warning' | 'success'

export type StatusColor = 'grey' | 'blue' | 'green' | 'yellow' | 'red' | 'purple'

export const STATUS_COLORS: readonly StatusColor[] = ['grey', 'blue', 'green', 'yellow', 'red', 'purple']
