import { http } from '@inertiajs/react'
import type { PluginMail } from '@/types/api'

export type MailAddress = { plugin: string; message: string }

const path = ({ plugin, message }: MailAddress) => `/plugin-mail/${encodeURIComponent(plugin)}/${encodeURIComponent(message)}`

async function answered(method: 'get' | 'post', url: string, data?: { forSender: boolean }): Promise<PluginMail> {
  const response = await http.getClient().request({ method, url, data, headers: { Accept: 'application/json' } })
  const mail: PluginMail = JSON.parse(String(response.data))
  return mail
}

export const loadMail = (address: MailAddress) => answered('get', path(address))

export const allowMailPictures = (address: MailAddress, forSender: boolean) => answered('post', `${path(address)}/pictures`, { forSender })
