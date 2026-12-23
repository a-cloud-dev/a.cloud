import type { Plugin, Transaction } from 'prosemirror-state'
import type { History } from '../engine/keymap'

export type SharedEditing = { plugins: Plugin[]; history: History; isFromOthers: (tr: Transaction) => boolean }
