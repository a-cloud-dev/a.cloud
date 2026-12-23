import type { Translator } from '@/i18n'
import type { CallLabels } from '@/ui/CallRoom'
import type { DevicePreviewLabels } from '@/ui/DevicePreview'

function deviceLabels(t: Translator): CallLabels['devices'] {
  return {
    microphone: t('call.devices.microphone'),
    camera: t('call.devices.camera'),
    speaker: t('call.devices.speaker'),
    standard: t('call.devices.standard'),
    unnamed: { microphone: t('call.devices.microphone'), camera: t('call.devices.camera'), speaker: t('call.devices.speaker') },
  }
}

function switchLabels(t: Translator) {
  return { micOn: t('call.mic.on'), micOff: t('call.mic.off'), camOn: t('call.camera.on'), camOff: t('call.camera.off') }
}

export function callLabels(t: Translator): CallLabels {
  return {
    ...switchLabels(t),
    screenOn: t('call.screen.on'),
    screenOff: t('call.screen.off'),
    handOn: t('call.hand.on'),
    handOff: t('call.hand.off'),
    handRaised: t('call.hand.raised'),
    peopleOne: t('call.people.one'),
    peopleOther: t('call.people.other'),
    reactions: t('call.reactions'),
    people: t('call.people'),
    you: t('call.you'),
    youName: t('call.youName'),
    presenting: t('call.presenting'),
    pin: t('call.pin'),
    unpin: t('call.unpin'),
    leave: t('call.leave'),
    close: t('call.close'),
    connecting: t('call.connecting'),
    reconnecting: t('call.reconnecting'),
    failedTitle: t('call.failedTitle'),
    failed: t('call.failed'),
    retry: t('call.retry'),
    ended: t('call.ended'),
    rejoin: t('call.rejoin'),
    back: t('call.back'),
    actionFailed: t('call.actionFailed'),
    settings: t('call.settings'),
    settingsTitle: t('call.settingsTitle'),
    settingsDone: t('call.settingsDone'),
    controls: t('call.controls'),
    more: t('call.more'),
    audioMenu: t('call.audioMenu'),
    cameraMenu: t('call.cameraMenu'),
    fullscreenOn: t('call.fullscreenOn'),
    fullscreenOff: t('call.fullscreenOff'),
    alone: t('call.alone'),
    aloneHint: t('call.aloneHint'),
    presentingSelf: t('call.presentingSelf'),
    weak: t('call.weak'),
    muted: t('call.muted'),
    joined: t('call.joined'),
    leftCall: t('call.leftCall'),
    handUp: t('call.handUp'),
    others: t('call.others'),
    searchPeople: t('call.searchPeople'),
    short: {
      mic: t('call.short.mic'),
      camera: t('call.short.camera'),
      share: t('call.short.share'),
      hand: t('call.short.hand'),
      react: t('call.short.react'),
      people: t('call.short.people'),
      more: t('call.short.more'),
      leave: t('call.short.leave'),
    },
    devices: deviceLabels(t),
  }
}

export function previewLabels(t: Translator): DevicePreviewLabels {
  return { ...switchLabels(t), name: t('call.preview.name'), you: t('call.you'), cameraOff: t('call.preview.cameraOff'), mic: t('call.short.mic'), camera: t('call.short.camera'), devices: deviceLabels(t) }
}

export const problemLabels = (t: Translator) => ({ denied: t('call.preview.denied'), unavailable: t('call.preview.unavailable') })
