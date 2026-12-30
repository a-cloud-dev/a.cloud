import { useEffect, useEffectEvent, useState, useSyncExternalStore } from 'react'
import type { FileBarValue } from '@a-cloud/ui/filebar'
import type { TreeNode } from '@a-cloud/ui/check'
import { createFileState, type BarAction, type BarItem, type OpenPage } from '@/ui/fileBar/state'
import { useT } from '@/i18n'
import { useAppPage } from '@/ui/appBar'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { targetOf } from '@/ui/dom/outside'
import { chooseItem, isBegin, type MenuItem } from './actions.tsx'
import { followLink, linkOf } from './linkOf.ts'
import { useTree } from './part.ts'
import type { Session } from './session.ts'
import { useCopy } from './useCopy.ts'
import { useBegin, type BeginEntry } from './useBegin.ts'

type Barred = Extract<TreeNode, { type: 'Begin' | 'Button' | 'IconButton' | 'Menu' }>
type Header = Extract<TreeNode, { type: 'AppHeader' }>
type Told = { action: BarAction; values: [string, FileBarValue][]; run: Map<string, () => void> }

export const isBarred = (node: TreeNode): node is Barred => node.type === 'Begin' || node.type === 'Button' || node.type === 'IconButton' || node.type === 'Menu'

export function barredOf(session: Session, header: Header | undefined, { phone, fill }: { phone: boolean; fill: boolean }): { start: Barred[]; end: Barred[] } {
  const nodes = (header?.children ?? []).flatMap((child) => (typeof child === 'number' ? (session.node(child) ?? []) : []))
  const edge = phone ? -1 : nodes.findIndex((node) => node.type === 'Spacer')
  return { start: fill ? nodes.slice(0, Math.max(0, edge)).filter(isBarred) : [], end: nodes.slice(edge + 1).filter(isBarred) }
}

const value = (disabled: boolean | undefined, pressed?: boolean, count?: number): FileBarValue => ({ ...(disabled && { disabled }), ...(pressed !== undefined && { pressed }), ...(count && { count }) })

export function useTold(session: Session) {
  const copy = useCopy(session)
  const isUploading = useSyncExternalStore(session.uploads.subscribe, session.uploads.count) > 0
  const t = useT()
  const beginning = useBegin(session)
  const begun = ({ id, label, icon }: BeginEntry): BarItem => ({ id, label, icon })
  return (node: Barred): Told | null => {
    const id = String(node.id)
    const press = () => void (node.events.includes('press') && session.emit(node.id, 'press', null))
    if (node.type === 'Begin') {
      const { what, label, with: given, variant = 'outlined', disabled } = node.props
      const entries = beginning.entries(id, { what, with: given })
      const [only] = entries
      if (!only) return null
      const isOne = what !== undefined && label === undefined
      const action: BarAction = isOne ? { id, label: only.label, variant: variant === 'quiet' ? 'text' : variant } : { id, label: label ?? t('begin.menu'), variant: 'outlined', items: entries.map(begun) }
      return { action, values: [[id, value(disabled)]], run: new Map(isOne ? [[id, only.run]] : entries.map((entry) => [entry.id, entry.run])) }
    }
    if (node.type === 'Menu') {
      const { label, icon, items } = node.props
      const named = (item: string) => `${id}:${item}`
      const begins = new Map(items.filter(isBegin).map((item) => [item.id, beginning.entries(named(item.id), item.begin)]))
      const every = items.flatMap((item) => (isBegin(item) ? [] : [item, ...(item.items ?? [])])).filter((item): item is MenuItem => !isBegin(item))
      const still = ({ label, icon, danger, separator, keys, signal, signalLabel, ...item }: MenuItem): BarItem => ({ href: linkOf(session, item.to) ?? undefined, id: named(item.id), label, icon, danger, separator, keys, signal, signalLabel, items: item.items?.filter((one): one is MenuItem => !isBegin(one)).map(still) })
      const choose = chooseItem(session, node.id, node.events, copy)
      return {
        action: { id, label, icon, variant: 'outlined', items: items.flatMap((item) => (isBegin(item) ? (begins.get(item.id) ?? []).map(begun) : [still(item)])) },
        values: every.map((item) => [named(item.id), value(item.disabled, item.checked)]),
        run: new Map([...every.map((item): [string, () => void] => [named(item.id), () => choose(item)]), ...[...begins.values()].flat().map((entry): [string, () => void] => [entry.id, entry.run])]),
      }
    }
    const href = linkOf(session, node.props.to)
    const link = href === null ? {} : { href, target: targetOf(href) }
    if (node.type === 'Button') {
      const variant = node.props.variant === 'quiet' ? 'text' : (node.props.variant ?? 'outlined')
      const label = node.children.filter((child) => typeof child === 'string').join('')
      const isOff = node.props.disabled || (isUploading && variant !== 'text')
      return { action: { id, label, variant, ...link }, values: [[id, value(isOff)]], run: new Map([[id, () => (href === null ? press() : followLink(session, href))]]) }
    }
    const { icon, label, pressed, disabled, copy: given, count } = node.props
    const run = () => {
      if (given !== undefined) void copy(given)
      if (href === null) press()
      else followLink(session, href)
    }
    return { action: { id, label, icon, fills: true, ...link }, values: [[id, value(disabled, pressed, count)]], run: new Map([[id, run]]) }
  }
}

function withMain(actions: readonly BarAction[]): BarAction[] {
  const words = actions.filter((action) => action.icon === undefined && action.items === undefined && action.variant !== 'danger')
  const main = words.find((action) => action.variant === 'filled') ?? words[0]
  return actions.map((action) => (action === main ? { ...action, main: true } : action))
}

type Props = { session: Session; header?: Header; fill: boolean; title?: string; back?: OpenPage['back'] }

export function PageActions({ session, header, fill, title, back }: Props) {
  useTree(session)
  const [state] = useState(() => createFileState())
  const tell = useTold(session)
  const barred = barredOf(session, header, { phone: useIsPhone(), fill })
  const [start, end] = [barred.start.flatMap((node) => tell(node) ?? []), barred.end.flatMap((node) => tell(node) ?? [])]
  const told = [...start, ...end]
  const values = Object.fromEntries(told.flatMap((one) => one.values))
  const run = new Map(told.flatMap((one) => [...one.run]))
  const written = JSON.stringify(values)
  const take = useEffectEvent(() => state.take({ title: title ?? '', values }))
  useEffect(() => take(), [written])
  const isEmpty = told.length === 0 && title === undefined && back === undefined
  useAppPage(isEmpty ? null : { state, title, colour: title === undefined ? undefined : header?.props.colour, back, start: start.map((one) => one.action), end: withMain(end.map((one) => one.action)), press: (id) => run.get(id)?.() })
  return null
}
