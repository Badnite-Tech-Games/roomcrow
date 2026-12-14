import { useEffect, useRef, useState } from 'react'
import { DEFAULT_LOOK, type Branding, type Look, type PairedState } from '../api'
import { t } from '../i18n'
import { RoomScreen, type Status } from '../display/RoomScreen'
import { IMAGE_TYPES, uploadImage, uploadVideo, VIDEO_TYPES } from './image'

type Props = {
  value: Look
  /** Called after edits settle (colour pickers fire on every drag step). */
  onSave: (l: Look) => void
  toast: (m: string) => void
  branding?: Branding
}

const WIDGETS: [keyof Look, string][] = [
  ['clock', 'Saat'],
  ['seconds', 'Saniye'],
  ['date', 'Tarih'],
  ['weather', 'Hava durumu'],
  ['capacity', 'Kapasite'],
  ['company', 'Logo ve şirket adı'],
  ['next', 'Sıradaki toplantı'],
  ['ring', 'Süre halkası'],
  ['timeline', 'Zaman çizelgesi'],
  ['upcoming', 'Sıradaki toplantılar'],
]
type Opt<K extends keyof Look> = [Look[K], string][]
const LAYOUTS: Opt<'layout'> = [['classic', 'Klasik'], ['centered', 'Ortalı'], ['minimal', 'Sade'], ['split', 'Bölünmüş']]
const SIZES: Opt<'font_scale'> = [['s', 'S'], ['m', 'M'], ['l', 'L'], ['xl', 'XL']]
const FONTS: Opt<'font'> = [['system', 'Sistem'], ['rounded', 'Yuvarlak'], ['serif', 'Serif'], ['mono', 'Mono'], ['condensed', 'Dar']]
const ALIGNS: Opt<'align'> = [['left', 'Sol'], ['center', 'Orta'], ['right', 'Sağ']]
const RADII: Opt<'radius'> = [['sharp', 'Keskin'], ['soft', 'Yumuşak'], ['round', 'Yuvarlak']]
const LABELS: [keyof Look, Status, string][] = [
  ['lbl_free', 'free', 'Müsait'],
  ['lbl_soon', 'soon', 'Birazdan dolu'],
  ['lbl_busy', 'busy', 'Dolu'],
]
const MEETING: [keyof Look, string][] = [
  ['m_title', 'Toplantı adı'],
  ['m_time', 'Saat aralığı'],
  ['m_organizer', 'Düzenleyen'],
  ['m_logo', 'Toplantı logosu'],
  ['m_speakers', 'Konuşmacılar'],
]
const COLORS: [Status, string][] = [
  ['free', 'Müsait'],
  ['soon', 'Birazdan dolu'],
  ['busy', 'Dolu'],
]

/** A made-up room around "now", so every option shows in the preview. */
function sample(look: Look, status: Status, branding?: Branding): PairedState {
  const n = Math.floor(Date.now() / 1000)
  const m = (x: number) => Math.floor((n + x * 60) / 300) * 300
  const busy = status === 'busy'
  const first = busy
    ? { id: 1, title: t('Çeyrek sonu değerlendirme'), organizer: t('Örnek Kişi'), starts_at: m(-20), ends_at: m(40),
        agenda: [{ m: 30, who: t('Birinci konuşmacı'), topic: t('Satış') }, { m: 30, who: t('İkinci konuşmacı'), topic: t('Plan') }] }
    : { id: 1, title: t('Haftalık ürün toplantısı'), organizer: t('Örnek Kişi'), starts_at: m(status === 'soon' ? 10 : 90), ends_at: m(status === 'soon' ? 60 : 150) }
  return {
    paired: true,
    device: { id: 'preview', name: t('Örnek') },
    room: { id: 0, name: t('Örnek oda'), capacity: 8, floor: null },
    events: [first, { id: 2, title: t('Sprint planlama'), organizer: null, starts_at: m(180), ends_at: m(240) },
      { id: 3, title: t('Tasarım eleştirisi'), organizer: null, starts_at: m(260), ends_at: m(300) }],
    override: null,
    branding: branding && { ...branding, weather: branding.weather ?? { temp: 18, code: 2, day: true, city: t('Şehir') } },
    look,
    now: n,
  }
}

const MAX_VIDEO = 25 << 20

export function AppearanceEditor({ value, onSave, toast, branding }: Props) {
  const [look, setLook] = useState<Look>({ ...DEFAULT_LOOK, ...value })
  const [status, setStatus] = useState<Status>('busy')
  const [busy, setBusy] = useState(false)
  const fileRef = useRef<HTMLInputElement>(null)
  const videoRef = useRef<HTMLInputElement>(null)
  const [tab, setTab] = useState<'color' | 'image' | 'video'>(() => (value.bg ? (value.bg_video ? 'video' : 'image') : 'color'))
  const timer = useRef<number | undefined>(undefined)
  const latest = useRef(look)
  const pending = useRef(false)
  const saveRef = useRef(onSave)
  saveRef.current = onSave
  // shortcut: saves are not queued, so two PUTs in flight could land out of order; fine on a LAN with debounced edits, queue them if it shows up.
  // Leaving the page sends an edit that is still waiting instead of dropping it.
  useEffect(
    () => () => {
      clearTimeout(timer.current)
      if (pending.current) saveRef.current(latest.current)
    },
    [],
  )

  const change = (patch: Partial<Look>, wait = 0) => {
    const next = { ...latest.current, ...patch }
    latest.current = next
    pending.current = true
    setLook(next)
    clearTimeout(timer.current)
    timer.current = window.setTimeout(() => {
      pending.current = false
      saveRef.current(next)
    }, wait)
  }

  const pickTab = (k: 'color' | 'image' | 'video') => {
    setTab(k)
    if (look.bg && (k === 'color' || (k === 'video') !== look.bg_video)) change({ bg: null, bg_video: false })
  }

  const pickVideo = async (f: File) => {
    setBusy(true)
    try {
      if (f.size > MAX_VIDEO) throw new Error(t('Video en fazla 25 MB olabilir'))
      change({ bg: await uploadVideo(f), bg_video: true })
    } catch (e) {
      toast(e instanceof Error ? e.message : t('Yüklenemedi'))
    } finally {
      setBusy(false)
    }
  }

  const seg = <K extends keyof Look>(k: K, opts: Opt<K>) => (
    <div className="segmented">
      {opts.map(([v, label]) => (
        <button key={String(v)} className={look[k] === v ? 'on' : ''} onClick={() => change({ [k]: v } as Partial<Look>)}>
          {t(label)}
        </button>
      ))}
    </div>
  )

  const pickBg = async (f: File) => {
    setBusy(true)
    try {
      change({ bg: await uploadImage(f, 'photo'), bg_video: false })
    } catch (e) {
      toast(e instanceof Error ? e.message : t('Yüklenemedi'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <div className="look-preview">
        <div className="bezel">
          <div className="mirror">
            <RoomScreen state={sample(look, status, branding)} now={Date.now()} />
          </div>
        </div>
        <div className="segmented" role="tablist">
          {COLORS.map(([s, label]) => (
            <button key={s} role="tab" aria-selected={status === s} className={status === s ? 'on' : ''} onClick={() => setStatus(s)}>
              {t(label)}
            </button>
          ))}
        </div>
      </div>

      <div className="group">
        {COLORS.map(([s, label]) => (
          <label key={s} className="row">
            <span>{t(label)}</span>
            <input type="color" className="color-well" value={look[s]} onChange={(e) => change({ [s]: e.target.value }, 400)} />
          </label>
        ))}
        <label className="row">
          <span>{t('Zemin')}</span>
          <select className="popup" value={look.style} onChange={(e) => change({ style: e.target.value as Look['style'] })}>
            <option value="gradient">{t('Işıltılı')}</option>
            <option value="solid">{t('Düz renk')}</option>
          </select>
        </label>
        <div className="row">
          <span>{t('Arka plan')}</span>
          <div className="segmented">
            {([['color', 'Renk'], ['image', 'Görsel'], ['video', 'Video']] as const).map(([k, label]) => (
              <button key={k} className={tab === k ? 'on' : ''} onClick={() => pickTab(k)}>
                {t(label)}
              </button>
            ))}
          </div>
        </div>
        {tab !== 'color' && (
          <div className="row">
            {look.bg ? (
              tab === 'video' ? (
                <video className="bg-thumb" src={`/api/assets/${look.bg}#t=0.1`} muted preload="metadata" />
              ) : (
                <img className="bg-thumb" src={`/api/assets/${look.bg}`} alt="" />
              )
            ) : (
              <span className="group-foot">{tab === 'video' ? t('MP4 ya da WebM, en fazla 25 MB; sessiz döngüde oynar.') : t('Fotoğraf yükleyin.')}</span>
            )}
            <input
              ref={fileRef}
              type="file"
              hidden
              accept={IMAGE_TYPES}
              onChange={(e) => {
                const f = e.target.files?.[0]
                if (f) pickBg(f)
                e.target.value = ''
              }}
            />
            <input
              ref={videoRef}
              type="file"
              hidden
              accept={VIDEO_TYPES}
              onChange={(e) => {
                const f = e.target.files?.[0]
                if (f) pickVideo(f)
                e.target.value = ''
              }}
            />
            {look.bg && (
              <button className="btn small" onClick={() => change({ bg: null, bg_video: false })}>
                {t('Kaldır')}
              </button>
            )}
            <button className="btn small" disabled={busy} onClick={() => (tab === 'video' ? videoRef : fileRef).current?.click()}>
              {look.bg ? t('Değiştir') : t('Yükle')}
            </button>
          </div>
        )}
        {look.bg && (
          <label className="row slider-row">
            <span>{t('Renk yoğunluğu')}</span>
            <input
              type="range"
              min={20}
              max={95}
              value={look.tint}
              style={{ '--p': `${((look.tint - 20) / 75) * 100}%` } as React.CSSProperties}
              onChange={(e) => change({ tint: Number(e.target.value) }, 400)}
            />
            <span className="slider-val">{look.tint}</span>
          </label>
        )}
      </div>
      <p className="group-foot">{t('Görsel, durum rengiyle boyanarak zemine yerleşir; yazılar okunur kalsın diye yoğunluğu yüksek tutun.')}</p>

      <h3 className="group-title">{t('Yerleşim')}</h3>
      <div className="group">
        <div className="row">
          <span>{t('Düzen')}</span>
          {seg('layout', LAYOUTS)}
        </div>
        <div className="row">
          <span>{t('Hizalama')}</span>
          {seg('align', ALIGNS)}
        </div>
        <div className="row">
          <span>{t('Köşe yuvarlaklığı')}</span>
          {seg('radius', RADII)}
        </div>
      </div>

      <h3 className="group-title">{t('Yazı')}</h3>
      <div className="group">
        <div className="row">
          <span>{t('Yazı boyutu')}</span>
          {seg('font_scale', SIZES)}
        </div>
        <label className="row">
          <span>{t('Yazı tipi')}</span>
          <select className="popup" value={look.font} onChange={(e) => change({ font: e.target.value as Look['font'] })}>
            {FONTS.map(([v, label]) => (
              <option key={v} value={v}>
                {t(label)}
              </option>
            ))}
          </select>
        </label>
        <label className="row">
          <span>{t('24 saat biçimi')}</span>
          <input type="checkbox" className="switch" checked={look.h24} onChange={(e) => change({ h24: e.target.checked })} />
        </label>
        {LABELS.map(([k, s, label]) => (
          <label key={k} className="row">
            <span>{t('Yazı')}: {t(label)}</span>
            <input
              className="inline-input"
              maxLength={20}
              placeholder={t(label)}
              value={look[k] as string}
              onFocus={() => setStatus(s)}
              onChange={(e) => change({ [k]: e.target.value }, 600)}
            />
          </label>
        ))}
      </div>
      <p className="group-foot">{t('Durum yazılarını boş bırakırsanız ekran diline göre varsayılan yazı kullanılır.')}</p>

      <h3 className="group-title">{t('Ekranda')}</h3>
      <div className="group">
        {WIDGETS.map(([k, label]) => (
          <label key={k} className="row">
            <span>{t(label)}</span>
            <input type="checkbox" className="switch" checked={look[k] as boolean} onChange={(e) => change({ [k]: e.target.checked })} />
          </label>
        ))}
        <label className="row">
          <span>{t('Alt bilgi')}</span>
          <input
            className="inline-input"
            maxLength={140}
            placeholder={t('Örn. Misafir Wi-Fi: Konuk')}
            value={look.note}
            onChange={(e) => change({ note: e.target.value }, 800)}
          />
        </label>
        <div className="row">
          <span>{t('Listede toplantı sayısı')}</span>
          <select className="popup" value={look.upcoming_n} onChange={(e) => change({ upcoming_n: Number(e.target.value) })}>
            {[0, 1, 2, 3, 4, 5].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </div>
      </div>

      <h3 className="group-title">{t('Toplantı bilgileri')}</h3>
      <div className="group">
        {MEETING.map(([k, label]) => (
          <label key={k} className="row">
            <span>{t(label)}</span>
            <input type="checkbox" className="switch" checked={look[k] as boolean} onChange={(e) => change({ [k]: e.target.checked })} />
          </label>
        ))}
      </div>
      <p className="group-foot">{t('Logo ve konuşmacılar, toplantıya eklendiyse görünür.')}</p>

      <div className="group">
        <button className="row button" onClick={() => change({ ...DEFAULT_LOOK })}>
          {t('Varsayılan görünüme dön')}
        </button>
      </div>
    </>
  )
}
