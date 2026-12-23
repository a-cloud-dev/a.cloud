import { useAnswer } from './hooks/useAnswer'
import { RichDocument, type RichBlock } from './RichDocument'

export type MailBodyTexts = { hidden: string; show: string; always: string; cut: string; quoted: string; loading: string; failed: string }

export type MailContent = { blocks: unknown; remotePictures: number; showsPictures: boolean; sender: string; isCut: boolean }

export type MailBodyProps = {
  message: string
  load: () => Promise<MailContent>
  allow: (forSender: boolean) => Promise<MailContent>
  texts: MailBodyTexts
}

const isBlock = (value: unknown): value is RichBlock => typeof value === 'object' && value !== null && 'kind' in value && typeof value.kind === 'string'

const blocksOf = (value: unknown): RichBlock[] => (Array.isArray(value) ? value.filter(isBlock) : [])

export function MailBody({ message, load, allow, texts }: MailBodyProps) {
  const { value: mail, failed, replace } = useAnswer(message, load)
  return (
    <div className="flex min-w-0 flex-col gap-2">
      {failed ? (
        <p role="alert" className="text-sm text-muted-foreground">
          {texts.failed}
        </p>
      ) : null}
      {mail ? (
        <RichDocument
          blocks={blocksOf(mail.blocks)}
          images={{ count: mail.remotePictures, shown: mail.showsPictures, proxy: '' }}
          onShowRemote={() => replace(() => allow(false))}
          onAlwaysShowRemote={mail.sender ? () => replace(() => allow(true)) : undefined}
          cut={mail.isCut}
          texts={texts}
        />
      ) : failed ? null : (
        <p role="status" className="text-sm text-subtle">
          {texts.loading}
        </p>
      )}
    </div>
  )
}
