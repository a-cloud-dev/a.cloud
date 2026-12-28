import type { PartProps } from './part.ts'

export function AttachmentsPlace({ node: { props } }: PartProps<'Attachments'>) {
  if (props.as === 'rows') return <div className="self-stretch divide-y divide-transparent rounded-md border border-border">{props.files.map(({ id }) => <div key={id} className="h-row" />)}</div>
  return (
    <div className="grid self-stretch grid-cols-[repeat(auto-fill,minmax(min(10rem,100%),1fr))] gap-3">
      {props.files.map(({ id }) => (
        <div key={id} className="rounded-md border border-border">
          <div className="aspect-4/3" />
          <div className="h-15" />
        </div>
      ))}
    </div>
  )
}
