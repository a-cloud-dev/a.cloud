import { toEntry, visibleTo } from './entries.ts'
import type { Store, User } from './store.ts'

function waiting(now: number) {
  return [
    { kind: 'shared', id: 'w2', fileId: 12, name: 'Preisliste 2027.xlsx', by: 'Lea Hoffmann', at: Math.floor(now / 1000) - 3600, isDir: false },
    { kind: 'notice', id: 'w3', noticeKind: 'new_device', details: { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile Safari/604.1', address: '84.130.12.5' }, at: Math.floor(now / 1000) - 7200 },
  ]
}

export function agendaOf(state: string, now: number) {
  if (state === 'new' || state === 'free') return []
  const nine = new Date(now).setHours(9, 0, 0, 0)
  return [
    { app: 'contacts', title: 'Lea Hoffmann', detail: 'Geburtstag, wird 40', href: '/apps/contacts/c/1', startsAt: null, isOngoing: false },
    { app: 'calendar', title: 'Planung Sommerfest', detail: 'Raum 3', href: '/apps/calendar', startsAt: nine / 1000, isOngoing: false },
  ]
}

export function homeOf(store: Store, user: User, state: string, now: number) {
  const german: Record<string, string> = { 'Q3 report.pdf': 'Quartalsbericht Q3.pdf', 'Budget 2027.csv': 'Budget 2027.xlsx', 'Meeting notes.txt': 'Besprechungsnotizen.docx', 'Roadmap.pptx': 'Roadmap Kundentag.pptx', 'Cover.svg': 'Titelbild Sommerfest.jpg', 'Forecast.xlsx': 'Prognose 2027.xlsx', 'Handbook.md': 'Mitarbeiterhandbuch.pdf', 'NDA Acme.pdf': 'Vertraulichkeitsvereinbarung.pdf' }
  const recent = visibleTo(store, user)
    .filter((node) => !node.isDir && node.generated !== true && german[node.name] !== undefined)
    .sort((a, b) => b.modifiedAt - a.modifiedAt)
    .slice(0, 8)
    .map((node) => ({ ...toEntry(store, user, node), name: german[node.name] ?? node.name }))
  if (state === 'new') return {}
  if (state === 'free') return { recent }
  const base = { waiting: waiting(now), recent }
  if (state === 'admin') return { ...base, notes: [{ kind: 'backup_old', details: { days: '9' } }] }
  return base
}
