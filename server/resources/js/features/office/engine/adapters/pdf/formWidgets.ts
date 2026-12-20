import type { PdfField, FieldWidget } from './types'

export type NamedWidget = { key: string; field: PdfField; widget: FieldWidget }
const FILLABLE = new Set(['text', 'checkbox', 'radio', 'combo', 'list'])

export function widgetsInReadingOrder(fields: readonly PdfField[]): NamedWidget[] {
  return fields.flatMap((field) => field.widgets.flatMap((widget, index) => {
    if (!FILLABLE.has(field.kind) || (field.kind === 'radio' && !widget.on)) return []
    return [{ key: JSON.stringify([field.name, index]), field, widget }]
  })).sort((a, b) => a.widget.page - b.widget.page || a.widget.y - b.widget.y || a.widget.x - b.widget.x)
}

export function editableTabStops(widgets: readonly NamedWidget[], readOnly: boolean): NamedWidget[] {
  if (readOnly) return []
  const editable = widgets.filter(({ field }) => !field.readOnly)
  const radios = new Map<string, NamedWidget>()
  for (const entry of editable) {
    if (entry.field.kind !== 'radio') continue
    const known = radios.get(entry.field.name)
    if (!known || entry.field.value[0] === entry.widget.on) radios.set(entry.field.name, entry)
  }
  return editable.filter((entry) => entry.field.kind !== 'radio' || radios.get(entry.field.name) === entry)
}

export function nextWidget(stops: readonly NamedWidget[], current: NamedWidget, direction: 1 | -1): NamedWidget | undefined {
  const match = stops.findIndex(({ key, field }) => key === current.key || (current.field.kind === 'radio' && field.name === current.field.name))
  if (match >= 0) return stops[match + direction]
  return undefined
}
