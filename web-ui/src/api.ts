import { locale, t } from './i18n'

export class ApiError extends Error {
  status: number
  constructor(status: number, msg: string) {
    super(t(msg)) // server errors are Turkish source strings, translated like the UI
    this.status = status
  }
}

export async function api<T = any>(path: string, opts: { method?: string; body?: unknown; token?: string } = {}): Promise<T> {
  const hasBody = opts.body !== undefined
  const r = await fetch(path, {
    method: opts.method ?? (hasBody ? 'POST' : 'GET'),
    headers: {
      ...(hasBody ? { 'Content-Type': 'application/json' } : {}),
      ...(opts.token ? { Authorization: `Bearer ${opts.token}` } : {}),
    },
    body: hasBody ? JSON.stringify(opts.body) : undefined,
    credentials: 'same-origin',
  })
  const data = await r.json().catch(() => ({}))
  if (!r.ok) throw new ApiError(r.status, data.error ?? r.statusText)
  return data
}

export const wsUrl = (p: string) => `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}${p}`

export type Room = {
  id: number
  name: string
  capacity: number | null
  floor: string | null
  wayfinding?: { k: string; a: string }[]
  default_notices?: string[]
}
export type Pending = { id: string; platform: string; code: string; expires: number; created_at: number }
/** Meeting flow item: a talk (no kind) or a break / catering / other notice; `from`/`to` are HH:MM. */
export type Slot = { m: number; who: string; topic?: string | null; from?: string; to?: string; kind?: string }
export type Ev = {
  id: number
  title: string
  organizer: string | null
  starts_at: number
  ends_at: number
  logo?: number | null
  agenda?: Slot[] | null
  speakers?: string[]
  /** preset keys, timed ones as 'catering@12:30' */
  notices?: string[]
  classification?: string | null
  show_agenda?: boolean
  /** clock-time programme (the door agenda); `agenda` above is the timed speaker slots */
  timeline?: { t: string; title: string }[]
  notice_note?: string | null
  /** extra guest network id for this meeting; null = default network */
  wifi?: string | null
}
export type SchedEv = Ev & { room_id: number }
/** Door-screen appearance; mirrors server/src/look.rs. */
export type Look = {
  free: string
  soon: string
  busy: string
  style: 'gradient' | 'solid'
  bg: number | null
  /** Set by the server: `bg` is a video. */
  bg_video: boolean
  tint: number
  clock: boolean
  date: boolean
  weather: boolean
  capacity: boolean
  timeline: boolean
  upcoming: boolean
  note: string
  m_title: boolean
  m_time: boolean
  m_organizer: boolean
  m_logo: boolean
  m_speakers: boolean
  layout: 'classic' | 'centered' | 'minimal' | 'split'
  font_scale: 's' | 'm' | 'l' | 'xl'
  font: 'system' | 'rounded' | 'serif' | 'mono' | 'condensed'
  h24: boolean
  seconds: boolean
  company: boolean
  next: boolean
  ring: boolean
  upcoming_n: number
  align: 'left' | 'center' | 'right'
  radius: 'sharp' | 'soft' | 'round'
  lbl_free: string
  lbl_soon: string
  lbl_busy: string
}
export const DEFAULT_LOOK: Look = {
  free: '#178a42',
  soon: '#e07c00',
  busy: '#d02b20',
  style: 'gradient',
  bg: null,
  bg_video: false,
  tint: 70,
  clock: true,
  date: true,
  weather: true,
  capacity: true,
  timeline: true,
  upcoming: false,
  note: '',
  m_title: true,
  m_time: true,
  m_organizer: true,
  m_logo: true,
  m_speakers: true,
  layout: 'classic',
  font_scale: 'm',
  font: 'system',
  h24: true,
  seconds: false,
  company: true,
  next: true,
  ring: true,
  upcoming_n: 3,
  align: 'left',
  radius: 'soft',
  lbl_free: '',
  lbl_soon: '',
  lbl_busy: '',
}
export type Health = {
  v?: string
  ua?: string
  w?: number
  h?: number
  up?: number
  mem?: number | null
  bat?: number | null
  chg?: boolean | null
  err?: string | null
  errs?: number
  os?: string
  model?: string
  app?: string
  ip?: string
}
export type DeviceRow = {
  id: string
  name: string
  platform: string
  room_id: number | null
  room_name: string | null
  last_seen: number | null
  override_msg: string | null
  health: string | null
  connected_at: number | null
  reconnects_24h: number
  errors_24h: number
  rtt_ms: number | null
  online: boolean
  /** A `roomcrow --screen` agent (Linux/Windows) is attached and takes native commands. */
  agent?: boolean
}
export type Weather = { temp: number; code: number; day: boolean; city: string }
export type Branding = { company: string | null; logo: number | null; logo_mono: boolean; display_lang?: 'tr' | 'en'; weather: Weather | null }
export type PairedState = {
  paired: true
  device: { id: string; name: string }
  room: Room | null
  events: Ev[]
  override: string | null
  branding?: Branding
  look?: Look
  now: number
}
export type DisplayState = { paired: false; pairing: { code: string; expires: number }; lang?: 'tr' | 'en'; now: number } | PairedState

// Formatters follow the current language (en-GB: 24-hour clock, day before month).
export const fmtTime = (sec: number) => new Date(sec * 1000).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' })
export const fmtDateTime = (sec: number) =>
  new Date(sec * 1000).toLocaleString(locale(), { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' })
export function fmtDuration(sec: number) {
  const d = Math.floor(sec / 86400)
  const h = Math.floor((sec % 86400) / 3600)
  const m = Math.floor((sec % 3600) / 60)
  return d ? t('{d} g {h} sa', { d, h }) : h ? t('{h} sa {m} dk', { h, m }) : t('{m} dk', { m })
}
export const fmtDay = (sec: number) => new Date(sec * 1000).toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long' })
