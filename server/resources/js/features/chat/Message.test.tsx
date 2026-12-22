import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { ChatContext, type MessageContext } from './context'
import { messageOf, memberOf, reactionOf } from './fixtures'
import { MessageRow } from './Message'
import { MessageActions, menuEntries } from './MessageActions'
import { chatTranslator } from './messages'

const t = chatTranslator('en')
const context: MessageContext = { t, roomId: '!room', members: [memberOf('Anna Weber', 'anna')], canSend: true, threadRoot: null, onReply: () => undefined, onEdit: () => undefined, onSave: () => undefined }

function render(messages: ReturnType<typeof messageOf>[]): string {
  return renderToStaticMarkup(
    <ChatContext value={context}>
      {messages.map((message, index) => (
        <MessageRow key={message.id} message={message} first={index === 0} />
      ))}
    </ChatContext>,
  )
}

function toolbar(canSend = true): string {
  return renderToStaticMarkup(
    <ChatContext value={{ ...context, canSend }}>
      <MessageActions message={messageOf()} />
    </ChatContext>,
  )
}

describe('Message', () => {
  test('own messages offer edit and delete, other people messages do not', () => {
    const labels = { edit: 'Edit', remove: 'Delete', save: 'Save to Files…' }
    const run = { edit: () => undefined, remove: () => undefined, save: () => undefined }
    expect(menuEntries(messageOf({ own: true }), labels, run).map((entry) => entry.id)).toEqual(['edit', 'delete'])
    expect(menuEntries(messageOf({ own: false }), labels, run)).toEqual([])
    expect(menuEntries(messageOf({ own: true, kind: 'image', media: { id: 'm', name: 'a.png', mime: 'image/png', size: 1, image: true } }), labels, run).map((entry) => entry.id)).toEqual(['save', 'delete'])
    expect(menuEntries(messageOf({ own: false, media: { id: 'm', name: 'a.pdf', mime: 'application/pdf', size: 1, image: false } }), labels, run).map((entry) => entry.id)).toEqual(['save'])
    expect(menuEntries(messageOf({ own: true, redacted: true }), labels, run)).toEqual([])
  })

  test('the hover toolbar has react, reply and thread buttons', () => {
    const html = toolbar()
    expect(html).toContain('aria-label="Add reaction"')
    expect(html).toContain('aria-label="Reply"')
    expect(html).toContain('aria-label="Reply in thread"')
  })

  test('without send rights there is no toolbar', () => {
    expect(toolbar(false)).toBe('')
    expect(toolbar()).toContain('role="toolbar"')
  })

  test('edited messages are marked, deleted ones are replaced by a notice', () => {
    expect(render([messageOf({ edited: true })])).toContain('(edited)')
    const gone = render([messageOf({ redacted: true, body: 'secret' })])
    expect(gone).toContain('This message was deleted.')
    expect(gone).not.toContain('secret')
  })

  test('reactions show as pressed toggles with counts and a reply count opens the thread', () => {
    const html = render([messageOf({ reactions: [reactionOf('👍', 2, true, ['Anna'])], threadReplies: 3 })])
    expect(html).toContain('aria-pressed="true"')
    expect(html).toContain('3 replies')
  })

  test('mentions of you are highlighted and links stay safe', () => {
    const html = render([messageOf({ body: 'Hi @Anna Weber https://example.test', mentionsMe: true })])
    expect(html).toContain('data-mention="true"')
    expect(html).toContain('rel="noopener noreferrer"')
  })

  test('encrypted messages show a lock instead of text', () => {
    expect(render([messageOf({ encrypted: true, body: '' })])).toContain('End-to-end encrypted')
  })

  test('a shared file shows as a chip that links to Files with its role', () => {
    const html = render([messageOf({ file: { id: 42, name: 'Roadmap.docx', role: 'editor', access: { state: 'available' }, masked: false } })])
    expect(html).toContain('href="/files/42"')
    expect(html).toContain('Roadmap.docx')
    expect(html).toContain('Editor')
  })

  test('only the first message of a group shows the sender', () => {
    const html = render([messageOf({ senderName: 'Anna Weber' }), messageOf({ senderName: 'Anna Weber' })])
    expect(html.match(/<time/g)).toHaveLength(1)
  })
})
