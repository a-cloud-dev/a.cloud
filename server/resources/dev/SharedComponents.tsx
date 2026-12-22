import { useState, type ReactNode } from 'react'
import { TreeDemo } from './TreeDemo'
import { ScheduleDemo } from './ScheduleDemo'
import { AccessDemo } from './AccessDemo'
import { CropperDemo } from './CropperDemo'

function Part({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section aria-label={name} className="grid min-w-0 content-start gap-2 rounded-md border border-border p-4">
      <h2 className="text-sm font-medium">{name}</h2>
      {children}
    </section>
  )
}

export function SharedComponents({ isGerman }: { isGerman: boolean }) {
  const [log, setLog] = useState<readonly string[]>([])
  const say = (name: string, value: unknown) => setLog((lines) => [`${name} ${JSON.stringify(value)}`, ...lines].slice(0, 6))
  return (
    <main className="grid gap-4 p-4 md:grid-cols-2">
      <Part name="SortableTree"><TreeDemo isGerman={isGerman} say={say} /></Part>
      <Part name="Callbacks"><ol role="log" className="m-0 list-none p-0 font-mono text-xs">{log.map((line, index) => <li key={`${log.length - index}:${line}`} className="truncate">{line}</li>)}</ol></Part>
      <Part name="ScheduleGrid"><ScheduleDemo isGerman={isGerman} say={say} /></Part>
      <Part name="AccessDialog"><AccessDemo isGerman={isGerman} say={say} /></Part>
      <Part name="ImageCropper"><CropperDemo isGerman={isGerman} say={say} /></Part>
    </main>
  )
}
