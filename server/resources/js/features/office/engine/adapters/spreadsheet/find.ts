import type { EngineSession } from '@/ui/editor/engine/session'
import { recordOf } from '@/ui/editor/model/formatState'

type Scope = { sheet: number; revision: number }
type Options = { what: string; matchCase: boolean; wholeCell: boolean; within: 'sheet'; all: true }

export function findScope(session: EngineSession): Scope | null {
  const { sheet, revision } = recordOf(session.view())
  return typeof sheet === 'number' && typeof revision === 'number' ? { sheet, revision } : null
}

export function sameFindScope(a: Scope | null, b: Scope | null): boolean {
  return a !== null && b !== null && a.sheet === b.sheet && a.revision === b.revision
}

export async function replaceInScope(session: EngineSession, scope: Scope | null, options: Options, replacement: string): Promise<number | null> {
  await session.settled()
  if (!sameFindScope(scope, findScope(session))) return null
  const count = recordOf(await session.query('edit.find', options)).count
  await session.settled()
  if (!sameFindScope(scope, findScope(session))) return null
  if (typeof count !== 'number' || count === 0) return 0
  const ok = await session.run('edit.replace', { ...options, with: replacement })
  const replaced = recordOf(session.outcome()?.result).replaced
  return ok && typeof replaced === 'number' ? replaced : null
}
