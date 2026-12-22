import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { DockWindow, type DockWindowProps } from './DockWindow'

const none = () => undefined

const render = (props: Partial<DockWindowProps>) =>
  renderToStaticMarkup(
    <DockWindow label="Compose" title="Plans" onClose={none} onMinimize={none} onEnlarge={none} texts={{ minimize: 'Minimize', enlarge: 'Enlarge', close: 'Save and close' }} footer="Send" {...props}>
      The text
    </DockWindow>,
  )

describe('DockWindow', () => {
  test('a minimized window keeps its title and hides text and footer', () => {
    const html = render({ minimized: true })
    expect(html).toContain('Plans')
    expect(html).not.toContain('The text')
    expect(html).not.toContain('<footer')
    expect(render({})).toContain('The text')
  })

  test('a busy window cannot be closed', () => {
    expect(render({ busy: true })).toContain('disabled=""')
    expect(render({})).not.toContain('disabled=""')
  })
})
