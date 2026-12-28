import { describe, expect, test } from 'vitest'
import { avatarLook } from '@a-cloud/ui/surface'
import { initialsOf } from '@/ui/Avatar'
import { AVATAR_SIGNALS, signalOf } from '@/ui/theme/signal'

describe('a person drawn in a surface', () => {
  test.each(['Mira Okafor', 'Jonas Weber', 'Amara Diallo', 'Kim', "Ada O'Berg (Harbour)", 'Zoë van der Berg', '港 管理'])('has the initials and the colour of the pages: %s', (name) => {
    const look = avatarLook(name)

    expect([look.initials, look.signal]).toEqual([initialsOf(name), signalOf(name, AVATAR_SIGNALS)])
  })
})
