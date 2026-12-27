import type { ScheduleLane } from './types'

export function PeopleHead({ people }: { people: readonly ScheduleLane[] }) {
  return people.map(({ key, name, note }) => (
    <div key={key} role="columnheader" className="flex min-w-0 flex-col border-l border-border px-2 py-1.5">
      <span className="truncate text-sm font-medium" title={name}>{name}</span>
      {note ? <span className="truncate text-xs text-muted-foreground">{note}</span> : null}
    </div>
  ))
}
