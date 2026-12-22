import type { CallLabels } from './types'

export function fill(template: string, values: Record<string, string>): string {
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => values[name] ?? whole)
}

export function peopleText(labels: CallLabels, count: number): string {
  return fill(count === 1 ? labels.peopleOne : labels.peopleOther, { n: String(count) })
}
