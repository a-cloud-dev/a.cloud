import type { CallLabels } from '@/ui/CallRoom'
import type { MeetTranslator } from './messages'

export function deviceLabels(t: MeetTranslator): CallLabels['devices'] {
  return {
    microphone: t('meet.devices.microphone'),
    camera: t('meet.devices.camera'),
    speaker: t('meet.devices.speaker'),
    standard: t('meet.devices.default'),
    unnamed: { microphone: t('meet.devices.microphoneN'), camera: t('meet.devices.cameraN'), speaker: t('meet.devices.speakerN') },
  }
}

export function switchLabels(t: MeetTranslator) {
  return { micOn: t('meet.mic.on'), micOff: t('meet.mic.off'), camOn: t('meet.camera.on'), camOff: t('meet.camera.off') }
}

export function callLabels(t: MeetTranslator): CallLabels {
  return {
    ...switchLabels(t),
    screenOn: t('meet.screen.on'),
    screenOff: t('meet.screen.off'),
    handOn: t('meet.hand.on'),
    handOff: t('meet.hand.off'),
    handRaised: t('meet.handRaised'),
    reactions: t('meet.reactions'),
    people: t('meet.people'),
    peopleOne: t('meet.participants.count.one'),
    peopleOther: t('meet.participants.count.other'),
    you: t('meet.you'),
    youName: t('meet.youName'),
    presenting: t('meet.presenting'),
    pin: t('meet.pin'),
    unpin: t('meet.unpin'),
    leave: t('meet.leave'),
    close: t('meet.participants.close'),
    connecting: t('meet.status.connecting'),
    reconnecting: t('meet.status.reconnecting'),
    failedTitle: t('meet.status.failedTitle'),
    failed: t('meet.status.failed'),
    retry: t('meet.status.retry'),
    ended: t('meet.ended.title'),
    rejoin: t('meet.ended.rejoin'),
    back: t('meet.ended.home'),
    actionFailed: t('meet.status.failed'),
    settings: t('meet.settings'),
    settingsTitle: t('meet.devices.title'),
    settingsDone: t('meet.devices.done'),
    devices: deviceLabels(t),
    short: { mic: t('meet.short.mic'), camera: t('meet.short.camera'), share: t('meet.short.share'), hand: t('meet.short.hand'), react: t('meet.short.react'), people: t('meet.people'), more: t('meet.short.more'), leave: t('meet.short.leave') },
    controls: t('meet.controls'),
    more: t('meet.more'),
    audioMenu: t('meet.devices.audioMenu'),
    cameraMenu: t('meet.devices.cameraMenu'),
    fullscreenOn: t('meet.fullscreen.on'),
    fullscreenOff: t('meet.fullscreen.off'),
    alone: t('meet.alone'),
    aloneHint: t('meet.alone.hint'),
    presentingSelf: t('meet.presentingSelf'),
    weak: t('meet.weak'),
    muted: t('meet.muted'),
    joined: t('meet.person.joined'),
    leftCall: t('meet.person.left'),
    handUp: t('meet.person.hand'),
    others: t('meet.others'),
    searchPeople: t('meet.people.search'),
  }
}
