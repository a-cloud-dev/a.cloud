import { useDeferredValue } from 'react'
import { titleOf, type ChartProps } from './types'

export function ChartTable({ label, x, series, target, average, format }: ChartProps) {
  const ready = useDeferredValue(true, false)
  const columns = target ? [...series, { id: 'target', ...target }] : series
  if (!ready) return null
  return (
    <div className="sr-only">
      <table>
        <caption>{label}</caption>
        <thead>
          <tr>
            <th scope="col">{x.title}</th>
            {columns.map((column, at) => (
              <th key={at} scope="col">
                {column.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {x.labels.map((_, at) => (
            <tr key={at}>
              <th scope="row">{titleOf(x, at)}</th>
              {columns.map((column, index) => {
                const value = column.values[at] ?? null
                return <td key={index}>{value === null ? '' : format(value)}</td>
              })}
            </tr>
          ))}
        </tbody>
        {average ? (
          <tfoot>
            <tr>
              <th scope="row">{average.label}</th>
              <td colSpan={columns.length}>{format(average.value)}</td>
            </tr>
          </tfoot>
        ) : null}
      </table>
    </div>
  )
}
