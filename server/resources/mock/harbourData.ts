const PEOPLE = { PN: 'Pia Nord', JW: 'Jonas Weber', SR: 'Sofia Rossi', LM: 'Lena Maier' }

type Issue = { key: string; column: string; type: 'story' | 'task' | 'bug'; person: keyof typeof PEOPLE; title: string; priority: 'medium' | 'low' | 'lowest'; points: number; epic: string; label?: { name: string; signal: 'amber' | 'green' | 'orange' } }

const issue = (key: string, column: string, type: Issue['type'], person: Issue['person'], title: string, priority: Issue['priority'], points: number, epic: string, label?: Issue['label']): Issue => ({ key, column, type, person, title, priority, points, epic, label })

const ISSUES: readonly Issue[] = [
  issue('HAR-4', 'todo', 'story', 'PN', 'Print the list of arrivals', 'medium', 3, 'Pilot launch', { name: 'ports', signal: 'amber' }),
  issue('HAR-5', 'todo', 'story', 'JW', 'Offline copy of the tide tables', 'medium', 5, 'Tide tables'),
  issue('HAR-6', 'todo', 'task', 'SR', 'Translate the onboarding', 'medium', 2, 'Pilot launch'),
  issue('HAR-7', 'doing', 'story', 'JW', 'Show berth changes live', 'low', 8, 'Berth search'),
  issue('HAR-8', 'doing', 'bug', 'PN', 'Arrivals are shown twice after a reload', 'lowest', 2, 'Berth search', { name: 'regression', signal: 'green' }),
  issue('HAR-10', 'done', 'story', 'JW', 'Berth search answers in under 50 ms', 'medium', 5, 'Berth search'),
  issue('HAR-11', 'done', 'story', 'PN', 'Tide data for Ostby, Lunden and Vik', 'medium', 3, 'Tide tables'),
  issue('HAR-9', 'done', 'task', 'LM', 'New app icon', 'medium', 1, 'Pilot launch', { name: 'design', signal: 'orange' }),
  issue('HAR-12', 'done', 'task', 'SR', 'Training slides', 'medium', 2, 'Pilot launch'),
]

export const harbourBoard = () => ({ project: { name: 'Harbour app', colour: '#4f5bd5' }, sprint: 'Sprint 12', issues: ISSUES.map((entry) => ({ ...entry, person: PEOPLE[entry.person] })) })
