import { createContext, use, type ReactNode } from 'react'
import ReactMarkdown, { type Components } from 'react-markdown'
import { TextLink } from './TextLink'

const Source = createContext('')

function SourcedLink({ href, children }: { href?: string; children?: ReactNode }) {
  return <TextLink href={href} from={use(Source)}>{children}</TextLink>
}

const components: Components = {
  a: ({ href, children }) => <SourcedLink href={href}>{children}</SourcedLink>,
  h1: ({ children }) => <h1 className="mt-6 mb-3 text-xl font-semibold first:mt-0">{children}</h1>,
  h2: ({ children }) => <h2 className="mt-5 mb-2 text-lg font-semibold first:mt-0">{children}</h2>,
  h3: ({ children }) => <h3 className="mt-4 mb-2 text-md font-semibold first:mt-0">{children}</h3>,
  h4: ({ children }) => <h4 className="mt-3 mb-1 text-base font-semibold">{children}</h4>,
  p: ({ children }) => <p className="my-2 leading-relaxed">{children}</p>,
  ul: ({ children }) => <ul className="my-2 list-disc pl-6">{children}</ul>,
  ol: ({ children }) => <ol className="my-2 list-decimal pl-6">{children}</ol>,
  blockquote: ({ children }) => <blockquote className="my-2 border-l-2 border-border pl-3 text-muted-foreground">{children}</blockquote>,
  pre: ({ children }) => <pre className="scroll-thin my-3 overflow-auto rounded-md bg-muted p-3 font-mono text-sm">{children}</pre>,
  code: ({ children, className }) => <code className={className ?? 'rounded-sm bg-muted px-1 font-mono text-sm'}>{children}</code>,
  hr: () => <hr className="my-4 border-border" />,
  table: ({ children }) => <table className="my-3 w-full border-collapse text-sm">{children}</table>,
  th: ({ children }) => <th className="border border-border bg-muted px-2 py-1 text-left font-medium">{children}</th>,
  td: ({ children }) => <td className="border border-border px-2 py-1">{children}</td>,
  img: ({ alt }) => <span className="text-muted-foreground">{alt}</span>,
}

export function Markdown({ text, from }: { text: string; from: string }) {
  return (
    <Source value={from}>
      <ReactMarkdown components={components}>{text}</ReactMarkdown>
    </Source>
  )
}
