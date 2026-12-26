import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import type { OutgoingServerView } from '@/types/api'
import { SendingView } from './SendingView'

const STORED: OutgoingServerView = { host: 'email-smtp.eu-central-1.amazonaws.com', port: 587, username: 'AKIAEXAMPLE', hasPassword: true, sender: 'cloud@example.org' }

test('without a server the page says that nothing can be sent and offers no test', () => {
  const markup = renderToStaticMarkup(<SendingView server={null} />)
  expect(markup).toContain('Off: nothing can be sent.')
  expect(markup).toContain('Sender address')
  expect(markup).not.toContain('Send a test message to')
  expect(markup).not.toContain('Remove')
})

test('a stored server shows its address, keeps the password hidden and offers test and removal', () => {
  const markup = renderToStaticMarkup(<SendingView server={STORED} />)
  expect(markup).toContain('On: messages go out through email-smtp.eu-central-1.amazonaws.com.')
  expect(markup).toContain('value="email-smtp.eu-central-1.amazonaws.com"')
  expect(markup).toContain('value="cloud@example.org"')
  expect(markup).toContain('Stored. Leave empty to keep it.')
  expect(markup).toContain('Send a test message to')
  expect(markup).toContain('Remove')
})
