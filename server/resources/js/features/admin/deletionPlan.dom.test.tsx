import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { DeletionPlanView } from '@/types/api'
import { answerErrors, answerWith, draw, startPage } from '@/test-page'
import { DeletionPlan } from './DeletionPlan'

const PLAN: DeletionPlanView = { files: 7, folders: 2, bytes: 10, trashedBytes: 0, versionBytes: 0, links: 1, sharedWithOthers: 0, appTokens: 0, retentionDays: 30 }

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const said = () => document.body.textContent ?? ''

const answers = (...sent: (DeletionPlanView | 'refused')[]) =>
  answerWith(() => {
    const next = sent.shift()
    return next === undefined ? answerErrors({}) : next === 'refused' ? { status: 500, data: '{}' } : { status: 200, data: JSON.stringify(next) }
  })

test('a plan that cannot be read says so and leaves the dialog standing', async () => {
  answers('refused')
  await draw(<DeletionPlan id={41} />)
  await settle()

  expect(document.querySelector('[role="alert"]')?.textContent).toBe('Something went wrong. Please try again.')
})

test('each opening counts again', async () => {
  answers(PLAN, { ...PLAN, files: 9 })
  await draw(<DeletionPlan id={42} />)
  await settle()
  expect(said()).toContain('7 files')
  await draw(<DeletionPlan key="again" id={42} />)
  await settle()

  expect(said()).toContain('9 files')
})
