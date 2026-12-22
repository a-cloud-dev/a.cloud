import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Composer } from './Composer'
import { chatTranslator } from './messages'
import { memberOf, messageOf } from './fixtures'

const t = chatTranslator('en')
const members = [memberOf('Anna Weber', 'anna')]
const none = () => undefined

function render(overrides: Partial<Parameters<typeof Composer>[0]> = {}): string {
  return renderToStaticMarkup(<Composer roomId="!room" roomName="Design" members={members} t={t} reply={null} edit={null} onClear={none} {...overrides} />)
}

describe('Composer', () => {
  test('a writable room shows the room name as placeholder and an enabled field', () => {
    const html = render()
    expect(html).toContain('placeholder="Message Design"')
    expect(html).not.toContain('disabled=""><')
    expect(html).toContain('aria-label="Send"')
  })

  test('a room you cannot write in disables the field and says why', () => {
    const html = render({ disabled: true })
    expect(html).toContain('placeholder="You cannot write in this room."')
    expect(html).toMatch(/<textarea[^>]*disabled/)
  })

  test('replying shows who you answer and editing starts with the old text', () => {
    expect(render({ reply: messageOf({ senderName: 'Anna Weber', body: 'Lunch?' }) })).toContain('Replying to Anna Weber')
    const edited = render({ edit: messageOf({ body: 'old text', own: true }) })
    expect(edited).toContain('Editing message')
    expect(edited).toContain('old text')
  })
})
