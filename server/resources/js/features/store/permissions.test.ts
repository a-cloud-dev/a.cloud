import { expect, test } from 'vitest'
import type { AdminAppView, StorePermissionView } from '@/types/api'
import { mayKeepOnDevices } from './permissions'

const asks = (capability: string): StorePermissionView => ({ permission: { capability, resource: null }, title: '', hint: '', isNew: false, isTurnedOff: true })
const version = (permissions: StorePermissionView[]): AdminAppView['versions'][number] => ({ digest: 'd', version: '1', isCurrent: false, unusable: null, blockedBy: [], permissions, connections: [] })

test('an app may have kept something on devices when any of its versions asks for it', () => {
  const drawn = asks('acloud:surface')
  const keeps = asks('acloud:device-store')

  expect(mayKeepOnDevices({ permissions: [drawn], versions: [version([drawn])] })).toBe(false)
  expect(mayKeepOnDevices({ permissions: [keeps], versions: [] })).toBe(true)
  expect(mayKeepOnDevices({ permissions: [drawn], versions: [version([drawn]), version([keeps])] })).toBe(true)
})
