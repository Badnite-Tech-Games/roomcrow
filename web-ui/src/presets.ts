// Door-screen notices, classifications and wayfinding presets. Keys mirror server/src/presets.rs.
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, type LucideIcon } from 'lucide-react'
import { ICON_LIB } from './iconlib'

export type Tone = 'info' | 'ok' | 'warn' | 'danger' | 'neutral'
export type Lang2 = 'tr' | 'en'

export type NoticeDef = { key: string; icon: string; tone: Tone; tr: string; en: string; param?: 'time' }

export const NOTICES: NoticeDef[] = [
  { key: 'wifi', icon: 'Wifi', tone: 'info', tr: 'Wi-Fi bilgisi', en: 'Wi-Fi details' },
  { key: 'catering', icon: 'Utensils', tone: 'ok', tr: 'İkram', en: 'Catering', param: 'time' },
  { key: 'break', icon: 'Coffee', tone: 'ok', tr: 'Mola', en: 'Break', param: 'time' },
  { key: 'no_phone', icon: 'PhoneOff', tone: 'warn', tr: 'Telefon kullanılmaz', en: 'No phones' },
  { key: 'no_recording', icon: 'VideoOff', tone: 'danger', tr: 'Ses ve görüntü kaydı alınmaz', en: 'No audio/video recording' },
  { key: 'no_photo', icon: 'CameraOff', tone: 'danger', tr: 'Fotoğraf çekilmez', en: 'No photography' },
  { key: 'silence', icon: 'VolumeX', tone: 'warn', tr: 'Lütfen sessiz olun', en: 'Quiet, please' },
  { key: 'do_not_disturb', icon: 'BellOff', tone: 'danger', tr: 'Rahatsız etmeyin', en: 'Do not disturb' },
  { key: 'door_closed', icon: 'DoorClosed', tone: 'danger', tr: 'Kapı kapalı, girilmez', en: 'Door closed, no entry' },
  { key: 'video_call', icon: 'Video', tone: 'info', tr: 'Görüntülü görüşme sürüyor', en: 'Video call in progress' },
  { key: 'interpreter', icon: 'Languages', tone: 'info', tr: 'Simultane çeviri', en: 'Simultaneous interpretation' },
  { key: 'hybrid', icon: 'Users', tone: 'info', tr: 'Hibrit toplantı', en: 'Hybrid meeting' },
  { key: 'private', icon: 'EyeOff', tone: 'danger', tr: 'Özel toplantı: içerik gizli', en: 'Private meeting: content hidden' },
  { key: 'nda', icon: 'FileLock', tone: 'danger', tr: 'Gizlilik sözleşmesi kapsamında', en: 'Under NDA' },
  { key: 'security_check', icon: 'ShieldCheck', tone: 'warn', tr: 'Kimlik kontrolü', en: 'ID check' },
  { key: 'no_laptop', icon: 'LaptopMinimal', tone: 'warn', tr: 'Dizüstü bilgisayar kullanılmaz', en: 'No laptops' },
  { key: 'clean_desk', icon: 'Eraser', tone: 'neutral', tr: 'Masayı boş bırakın', en: 'Clear desk policy' },
  { key: 'cleaning', icon: 'SprayCan', tone: 'neutral', tr: 'Temizlik saati', en: 'Cleaning', param: 'time' },
  { key: 'setup', icon: 'Wrench', tone: 'neutral', tr: 'Oda hazırlığı', en: 'Room set-up', param: 'time' },
  { key: 'no_food', icon: 'UtensilsCrossed', tone: 'warn', tr: 'Yiyecek ve içecek tüketilmez', en: 'No food or drink' },
  { key: 'no_entry_late', icon: 'Hourglass', tone: 'warn', tr: 'Başladıktan sonra girilmez', en: 'No entry once started' },
  { key: 'badge', icon: 'IdCard', tone: 'info', tr: 'Yaka kartı takın', en: 'Wear your badge' },
  { key: 'visitors', icon: 'ConciergeBell', tone: 'info', tr: 'Ziyaretçi var', en: 'Visitors present' },
  { key: 'livestream', icon: 'Radio', tone: 'info', tr: 'Canlı yayın', en: 'Live stream' },
  { key: 'whiteboard_clear', icon: 'Presentation', tone: 'neutral', tr: 'Tahtayı silmeyin', en: 'Do not erase the board' },
  { key: 'sanitize', icon: 'SprayCan', tone: 'neutral', tr: 'Dezenfekte edildi', en: 'Sanitised' },
  { key: 'device_check', icon: 'Router', tone: 'warn', tr: 'Cihaz kontrolü', en: 'Device check' },
  { key: 'vip', icon: 'Crown', tone: 'info', tr: 'Üst düzey misafir', en: 'VIP guest' },
  { key: 'overflow', icon: 'Users', tone: 'warn', tr: 'Oda dolu, ek kişi alınmaz', en: 'Room at capacity' },
]

export const ICONS: Record<string, LucideIcon> = ICON_LIB

// ---------- custom notices and signs (Settings > Door displays), keys start with `x_` ----------

export type CustomDef = { key: string; icon: string; tone?: Tone; tr: string; en: string }
let customNotices: NoticeDef[] = []
let customWays: WayKind[] = []
let rawCustom: { custom_notices: CustomDef[]; custom_ways: CustomDef[] } = { custom_notices: [], custom_ways: [] }
export type WifiNet = { id: string; name: string; ssid: string; password: string }
let wifiNets: WifiNet[] = []
/** Fills the custom catalogue from the server's settings (panel) or the door state (screen). */
export function setCustom(cfg: { custom_notices?: CustomDef[]; custom_ways?: CustomDef[]; wifi_extra?: WifiNet[] } | undefined) {
  rawCustom = { custom_notices: cfg?.custom_notices ?? [], custom_ways: cfg?.custom_ways ?? [] }
  wifiNets = cfg?.wifi_extra ?? []
  const fill = (d: CustomDef) => ({ ...d, tr: d.tr || d.en, en: d.en || d.tr })
  customNotices = (cfg?.custom_notices ?? []).map((d) => ({ ...fill(d), tone: d.tone ?? 'info' }))
  customWays = (cfg?.custom_ways ?? []).map(fill)
}
export const allNotices = () => [...NOTICES, ...customNotices]
export const allWays = () => [...WAY_KINDS, ...customWays]
/** The stored custom lists as the server keeps them (for adding one from a picker). */
export const customLists = () => rawCustom
/** Extra guest networks a meeting can pick (panel only). */
export const extraWifis = () => wifiNets

export const noticeDef = (key: string) => allNotices().find((n) => n.key === key.split('@')[0])
/** "catering@12:30" -> { key: 'catering', param: '12:30' } */
export const parseNotice = (s: string) => {
  const [key, param] = s.split('@')
  return { key, param: param || '' }
}
export const noticeLabel = (s: string, lang: Lang2) => {
  const { key, param } = parseNotice(s)
  const d = noticeDef(key)
  return d ? `${d[lang]}${param ? ` ${param}` : ''}` : key
}

// ---------- classifications ----------

export type Region = 'tr' | 'global' | 'nato' | 'corp'
export type ClassColor = 'green' | 'blue' | 'yellow' | 'orange' | 'red' | 'darkred'
export type ClassDef = { key: string; region: Region; tr: string; en: string; color: ClassColor }

export const CLASS_STYLE: Record<ClassColor, { bg: string; fg: string; border: string }> = {
  green: { bg: '#1f8a3f', fg: '#ffffff', border: '#14632c' },
  blue: { bg: '#1f5fc4', fg: '#ffffff', border: '#143f86' },
  yellow: { bg: '#f2c200', fg: '#1b1500', border: '#a88400' },
  orange: { bg: '#e8700a', fg: '#ffffff', border: '#a84e00' },
  red: { bg: '#d02b20', fg: '#ffffff', border: '#8f1a12' },
  darkred: { bg: '#6e0b0b', fg: '#ffffff', border: '#ff5a4d' },
}

export const CLASSIFICATIONS: ClassDef[] = [
  { key: 'tr_tasnif_disi', region: 'tr', tr: 'TASNİF DIŞI', en: 'UNCLASSIFIED (TR)', color: 'green' },
  { key: 'tr_hizmete_ozel', region: 'tr', tr: 'HİZMETE ÖZEL', en: 'RESTRICTED (TR)', color: 'yellow' },
  { key: 'tr_ozel', region: 'tr', tr: 'ÖZEL', en: 'CONFIDENTIAL (TR)', color: 'orange' },
  { key: 'tr_gizli', region: 'tr', tr: 'GİZLİ', en: 'SECRET (TR)', color: 'red' },
  { key: 'tr_cok_gizli', region: 'tr', tr: 'ÇOK GİZLİ', en: 'TOP SECRET (TR)', color: 'darkred' },
  { key: 'unclassified', region: 'global', tr: 'TASNİF DIŞI (UNCLASSIFIED)', en: 'UNCLASSIFIED', color: 'green' },
  { key: 'official', region: 'global', tr: 'RESMİ KULLANIM (OFFICIAL)', en: 'FOR OFFICIAL USE ONLY', color: 'blue' },
  { key: 'restricted', region: 'global', tr: 'HİZMETE ÖZEL (RESTRICTED)', en: 'RESTRICTED', color: 'yellow' },
  { key: 'confidential', region: 'global', tr: 'ÖZEL (CONFIDENTIAL)', en: 'CONFIDENTIAL', color: 'orange' },
  { key: 'secret', region: 'global', tr: 'GİZLİ (SECRET)', en: 'SECRET', color: 'red' },
  { key: 'top_secret', region: 'global', tr: 'ÇOK GİZLİ (TOP SECRET)', en: 'TOP SECRET', color: 'darkred' },
  { key: 'nato_unclassified', region: 'nato', tr: 'NATO TASNİF DIŞI', en: 'NATO UNCLASSIFIED', color: 'green' },
  { key: 'nato_restricted', region: 'nato', tr: 'NATO HİZMETE ÖZEL', en: 'NATO RESTRICTED', color: 'yellow' },
  { key: 'nato_confidential', region: 'nato', tr: 'NATO ÖZEL', en: 'NATO CONFIDENTIAL', color: 'orange' },
  { key: 'nato_secret', region: 'nato', tr: 'NATO GİZLİ', en: 'NATO SECRET', color: 'red' },
  { key: 'cosmic_top_secret', region: 'nato', tr: 'NATO ÇOK GİZLİ (COSMIC)', en: 'COSMIC TOP SECRET', color: 'darkred' },
  { key: 'internal', region: 'corp', tr: 'KURUM İÇİ', en: 'INTERNAL', color: 'blue' },
  { key: 'company_confidential', region: 'corp', tr: 'KURUMA ÖZEL', en: 'COMPANY CONFIDENTIAL', color: 'orange' },
  { key: 'strictly_confidential', region: 'corp', tr: 'KESİNLİKLE GİZLİ', en: 'STRICTLY CONFIDENTIAL', color: 'red' },
]

export const classDef = (key: string | null | undefined) => CLASSIFICATIONS.find((c) => c.key === key)
export const classLabel = (key: string, lang: Lang2) => classDef(key)?.[lang] ?? key
/** Regions offered in the editor: Turkish UI sees TR + NATO + corporate, English UI global + NATO + corporate. */
export const classesFor = (lang: Lang2) => CLASSIFICATIONS.filter((c) => c.region === 'nato' || c.region === 'corp' || c.region === (lang === 'tr' ? 'tr' : 'global'))

// ---------- wayfinding ----------

export type WayKind = { key: string; icon: string; tr: string; en: string }
export const WAY_KINDS: WayKind[] = [
  { key: 'entry', icon: 'LogIn', tr: 'Giriş', en: 'Entrance' },
  { key: 'exit', icon: 'LogOut', tr: 'Çıkış', en: 'Exit' },
  { key: 'emergency', icon: 'TriangleAlert', tr: 'Acil çıkış', en: 'Emergency exit' },
  { key: 'restroom', icon: 'Toilet', tr: 'Tuvalet', en: 'Toilets' },
  { key: 'elevator', icon: 'ArrowUpDown', tr: 'Asansör', en: 'Lift' },
  { key: 'stairs', icon: 'Footprints', tr: 'Merdiven', en: 'Stairs' },
  { key: 'reception', icon: 'ConciergeBell', tr: 'Danışma', en: 'Reception' },
  { key: 'cafeteria', icon: 'Utensils', tr: 'Kafeterya', en: 'Cafeteria' },
  { key: 'prayer', icon: 'Church', tr: 'Mescit', en: 'Prayer room' },
  { key: 'parking', icon: 'Car', tr: 'Otopark', en: 'Car park' },
  { key: 'wifi_zone', icon: 'Wifi', tr: 'Wi-Fi alanı', en: 'Wi-Fi zone' },
]
export const WAY_DIRS: { key: string; icon: LucideIcon; tr: string; en: string }[] = [
  { key: 'left', icon: ArrowLeft, tr: 'Sol', en: 'Left' },
  { key: 'straight', icon: ArrowUp, tr: 'Düz', en: 'Straight' },
  { key: 'right', icon: ArrowRight, tr: 'Sağ', en: 'Right' },
  { key: 'up', icon: ArrowUp, tr: 'Yukarı', en: 'Up' },
  { key: 'down', icon: ArrowDown, tr: 'Aşağı', en: 'Down' },
]
export const wayKind = (k: string) => allWays().find((w) => w.key === k)
export type WayPoint = { k: string; a: string }
