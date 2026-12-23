import { Suspense, lazy, useState, type ComponentProps } from 'react'
import type RemoteRichText from './richtext.tsx'

let ready: typeof RemoteRichText | null = null

export const loadRichText = () =>
  import('./richtext.tsx').then((module) => {
    ready = module.default
    return module
  })

const Later = lazy(loadRichText)

export function RichTextPart(props: ComponentProps<typeof RemoteRichText>) {
  const [Ready] = useState(() => ready)
  if (Ready) return <Ready {...props} />
  return (
    <Suspense fallback={null}>
      <Later {...props} />
    </Suspense>
  )
}
