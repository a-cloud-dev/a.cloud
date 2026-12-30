import { expect, test, vi } from 'vitest'
import { fromOf } from '@/ui/dom/crossing'
import { inOtherApp, linkOf, openOwn } from './linkOf.ts'
import { createSession } from './session.ts'

const planner = createSession({ id: 'planner', name: 'Planner', icon: 'calendar', nav: [], bundle: '/x.js', digest: 'x' }, () => ({ post: () => undefined, destroy: () => undefined }))

test('the address another app gave leads into that app and nowhere else', () => {
  expect(inOtherApp('planner', '/apps/letters/3?at=2#text')).toBe('/apps/letters/3?at=2#text')
  expect(inOtherApp('planner', '/apps/letters')).toBe('/apps/letters')
  for (const to of ['/3', '/apps', '/apps/planner/3', '/apps/letters/%2e%2e/admin', '/admin/users', '//other.example/apps/letters']) expect(inOtherApp('planner', to)).toBeNull()
  expect(inOtherApp('planner', '/apps/letters/../../admin')).toBeNull()
})

test('every spelling of an own address into another app is noted as a link of this one', () => {
  const { origin, host } = location
  for (const to of [`${origin}/apps/mail/?compose=new&title=My offer`, `//${host}/apps/%6dail?compose=new&title=My offer`, '/apps/mail?compose=new&title=My%20offer']) {
    const { pathname, search } = new URL(linkOf(planner, to) ?? '', origin)
    expect([pathname, fromOf(`${pathname}${search}`)]).toEqual(['/apps/mail', 'planner'])
  }
})

test('what a surface opens in an app of this cloud is a visit, anything else is not', () => {
  const follow = vi.spyOn(planner, 'follow').mockReturnValue()
  expect(openOwn(planner, `${location.origin}/apps/mail/?compose=new`)).toBe(true)
  expect(openOwn(planner, `${location.origin}/apps/planner/3`)).toBe(true)
  expect(follow.mock.calls).toEqual([['/apps/mail?compose=new'], ['/apps/planner/3']])
  expect(openOwn(planner, `${location.origin}/apps/mail/a%2F..%2Fb?compose=new`)).toBe(true)
  expect(follow).toHaveBeenCalledTimes(2)
  expect(openOwn(planner, `${location.origin}/s/abc`)).toBe(false)
  expect(openOwn(planner, 'https://example.org/apps/mail')).toBe(false)
})
