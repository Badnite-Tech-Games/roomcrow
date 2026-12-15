import { Cloud, CloudDrizzle, CloudFog, CloudLightning, CloudMoon, CloudRain, CloudSnow, CloudSun, Moon, Sun, Wifi } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { Branding, Ev, Look, PairedState, Weather } from '../api'
import { DEFAULT_LOOK } from '../api'
import { setCustom, type CustomDef } from '../presets'
import { fmtDay } from '../api'
import QRCode from 'qrcode'
import { locale, t } from '../i18n'
import { classification, notice, way } from './marks'

/** Extra per-meeting data the server may send; every field is optional. */
type Ext = {
  speakers?: string[]
  notices?: string[]
  classification?: string | null
  show_agenda?: boolean
  notice_note?: string
  wifi?: string | null
  timeline?: { t?: string; title?: string }[] | null
}
type Cfg = { work_start?: string; work_end?: string; time_fmt?: string; quick_minutes?: number; custom_notices?: CustomDef[]; custom_ways?: CustomDef[] }
type RoomX = { wayfinding?: { k: string; a: string }[]; default_notices?: string[] }
type Wifi = { ssid: string; password: string } | null
const ext = (e?: Ev) => (e ?? {}) as Ev & Ext

export type Status = 'free' | 'soon' | 'busy'

/** "Soon" = next meeting starts within 15 minutes. */
export function analyze(events: Ev[], nowS: number) {
  const sorted = [...events].sort((a, b) => a.starts_at - b.starts_at)
  const current = sorted.find((e) => e.starts_at <= nowS && e.ends_at > nowS)
  const next = sorted.find((e) => e.starts_at > nowS)
  const status: Status = current ? 'busy' : next && next.starts_at - nowS <= 15 * 60 ? 'soon' : 'free'
  return { current, next, status, sorted }
}

/** Clock style of the screen being drawn (renders are synchronous, so a module value is safe). */
let hc: 'h23' | 'h12' = 'h23'
const fmtTime = (sec: number, seconds = false) =>
  new Date(sec * 1000).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit', second: seconds ? '2-digit' : undefined, hourCycle: hc } as Intl.DateTimeFormatOptions)

const LABEL: Record<Status, string> = { free: 'Müsait', soon: 'Birazdan dolu', busy: 'Dolu' }
const BOOK_OPTIONS = [15, 30, 60]

/** Mixes a #rrggbb colour toward white (f > 0) or black (f < 0). */
function shade(hex: string, f: number, alpha = 1) {
  const n = parseInt(hex.slice(1), 16)
  const mix = (c: number) => Math.round(f > 0 ? c + (255 - c) * f : c * (1 + f))
  return `rgba(${mix(n >> 16)},${mix((n >> 8) & 255)},${mix(n & 255)},${alpha})`
}

/** Status background from the look: tinted photo, flat colour or the default glow. */
export function toneStyle(l: Look, status: Status): React.CSSProperties {
  const c = l[status]
  if (l.bg && !l.bg_video) {
    const tint = shade(c, 0, l.tint / 100)
    return { background: `linear-gradient(${tint}, ${tint}), url(/api/assets/${l.bg}) center / cover` }
  }
  if (l.style === 'solid') return { background: c }
  return { background: `radial-gradient(130% 100% at 0% 0%, ${shade(c, 0.22)} 0%, ${c} 50%, ${shade(c, -0.4)} 100%)` }
}

/** The meeting's flow (talks, breaks, catering) on the clock: items with `from`/`to` run at those times
 *  (on the meeting's day, or the next one past midnight); older items run back to back from the start. */
export function flow(ev: Ev, nowS: number) {
  const d = new Date(ev.starts_at * 1000)
  const startMin = d.getHours() * 60 + d.getMinutes()
  const midnight = ev.starts_at - startMin * 60 - d.getSeconds()
  const clock = (x: string) => {
    const m = Number(x.slice(0, 2)) * 60 + Number(x.slice(3, 5))
    return midnight + (m < startMin - 60 ? m + 1440 : m) * 60
  }
  let at = ev.starts_at
  const items = (ev.agenda ?? []).map((s) => {
    const from = s.from && s.to ? clock(s.from) : at
    let end = s.from && s.to ? clock(s.to) : from + s.m * 60
    if (end <= from) end += 86400
    at = end
    return { s, from, end: Math.min(end, ev.ends_at) }
  }).filter((x) => x.from < ev.ends_at).sort((a, b) => a.from - b.from)
  const cur = items.find((x) => x.from <= nowS && nowS < x.end)
  const next = items.find((x) => x.from > nowS)
  return { items, cur, next }
}

type Props = {
  state: PairedState
  now: number
  onBook?: (minutes: number) => void
  onEnd?: (eventId: number) => void
  pending?: boolean
}

/** Pure render of a door screen. Sized in container units so the panel's live preview is pixel-identical. */
export function RoomScreen({ state, now, onBook, onEnd, pending }: Props) {
  const nowS = Math.floor(now / 1000)
  const look = { ...DEFAULT_LOOK, ...state.look }
  const cfg = ((state.branding as { cfg?: Cfg } | undefined)?.cfg ?? {}) as Cfg
  hc = look.h24 && cfg.time_fmt !== '12' ? 'h23' : 'h12'
  setCustom(cfg)
  const align = look.layout === 'centered' && look.align === 'left' ? 'center' : look.align
  const cls = `rs lay-${look.layout} fs-${look.font_scale} ff-${look.font} al-${align} rd-${look.radius}`
  const top = (title: string, sub?: string) => <TopBar branding={state.branding} look={look} title={title} sub={sub} nowS={nowS} />

  if (state.override) {
    return (
      <div className={`screen tone-ov ${cls}`}>
        {top(state.room?.name ?? state.device.name)}
        <div className="ov-body">
          <div className="ov-eyebrow">
            <span className="ov-dot" /> {t('Duyuru')}
          </div>
          <p className="ov-msg">{state.override}</p>
        </div>
      </div>
    )
  }

  if (!state.room) {
    return (
      <div className={`screen tone-idle ${cls}`}>
        {top(state.device.name)}
        <div className="scr-body">
          <div className="scr-main">
            <div className="scr-status small">{t('Oda atanmadı')}</div>
            <div className="scr-sub">{t('Bu ekranı yönetim panelinden bir odaya atayın.')}</div>
          </div>
        </div>
      </div>
    )
  }

  const { current, next, status, sorted } = analyze(state.events, nowS)
  const room = state.room as typeof state.room & RoomX
  const focus = ext(current ?? (status === 'soon' ? next : undefined))
  // The meeting's own guest network if it picked one, else the default network.
  const wifis = (state as { wifis?: { id: string; ssid: string; password: string }[] }).wifis ?? []
  // A picked network that is gone shows nothing rather than the default one.
  const wifi = focus.wifi ? wifis.find((w) => w.id === focus.wifi) ?? null : ((state as { wifi?: Wifi }).wifi ?? null)
  const mark = focus.classification || null
  const notices = [...new Set([...(focus.notices ?? []), ...(room.default_notices ?? [])])].map(notice).filter((n) => !n.gone)
  // Wi-Fi is a card of its own in the side column, not a chip: it carries a QR and a password.
  const showWifi = !!wifi && notices.some((n) => n.key === 'wifi')
  // The minimal layout has no side column: the card then sits under the notices.
  const wifiSide = showWifi && look.layout !== 'minimal'
  const priv = !!mark || notices.some((n) => n.key === 'private')
  const hot = notices.filter((n) => n.hot)
  const agenda = focus.show_agenda ? (focus.timeline ?? []).filter((x) => x.t && x.title) : []
  const way3 = (room.wayfinding ?? []).slice(0, 4)
  const quick = cfg.quick_minutes && [15, 30, 45, 60, 90, 120].includes(cfg.quick_minutes) ? cfg.quick_minutes : 0
  const fits = [...new Set([...BOOK_OPTIONS, quick])].filter((m) => m > 0).sort((a, b) => a - b).filter((m) => !next || nowS + m * 60 <= next.starts_at)
  const cap = look.capacity && state.room.capacity ? t('{n} kişilik', { n: state.room.capacity }) : undefined
  // Leave out the next meeting only where the screen already names it.
  const nextShown = status === 'soon' || (!!current && look.timeline)
  const upcoming = sorted.filter((e) => e.starts_at > nowS && !(nextShown && e === next)).slice(0, look.upcoming_n)
  // A speaker card needs room: the status word shrinks to make it.
  const dense = !!current && look.m_speakers && !!current.agenda?.length

  const showUp = look.upcoming && !agenda.length && look.upcoming_n > 0 && upcoming.length > 0
  const hasRing = !!(current || (status === 'soon' && next)) && look.ring
  const side = hasRing || agenda.length > 0 || showUp || wifiSide
  const rich = hot.length > 0 || agenda.length > 0 || notices.length > 0 || !!ext(current).speakers?.length

  let ring: { pct: number; value: number; caption: string } | null = null
  if (current) {
    ring = {
      pct: (nowS - current.starts_at) / (current.ends_at - current.starts_at),
      value: Math.ceil((current.ends_at - nowS) / 60),
      caption: t('dk kaldı'),
    }
  } else if (status === 'soon' && next) {
    const mins = Math.ceil((next.starts_at - nowS) / 60)
    ring = { pct: 1 - mins / 15, value: mins, caption: t('dk sonra') }
  }

  return (
    <div className={`screen tone-${status} ${cls}${look.note ? ' has-note' : ''}${dense ? ' dense' : ''}${look.bg_video && look.bg ? ' has-video' : ''}${mark ? ' has-cls' : ''}${hot.length ? ' hot' : ''}${agenda.length ? ' has-agenda' : ''}${side ? '' : ' no-side'}${rich ? ' rich' : ''}${way3.length ? ' has-way' : ''}`} style={toneStyle(look, status)}>
      {look.bg_video && look.bg && <VideoBg id={look.bg} tint={shade(look[status], 0, look.tint / 100)} />}
      {mark && <Marking cls={mark} />}
      {top(state.room.name, cap)}
      {way3.length > 0 && (
        <div className="scr-way">
          {way3.map((w, i) => {
            const x = way(w.k, w.a)
            const arrowFirst = w.a === 'left' || w.a === 'down'
            return (
              <div key={i} className="way">
                {arrowFirst && <x.Arrow />}
                <x.Icon className="way-i" />
                <span>{x.label}</span>
                {!arrowFirst && <x.Arrow />}
              </div>
            )
          })}
        </div>
      )}

      <div className="scr-body">
      <div className="scr-main" key={status}>
        {hot.map((n) => (
          <div key={n.key} className="scr-hot">
            <n.Icon /> {n.label}
          </div>
        ))}
        <div className="scr-status">{look[`lbl_${status}` as const] || t(LABEL[status])}</div>
        {current ? (
          <Meeting ev={current} look={look} nowS={nowS} priv={priv} />
        ) : status === 'soon' && next ? (
          <Meeting ev={next} look={look} nowS={nowS} soon priv={priv} />
        ) : (
          <div className="scr-sub">{!look.next ? null : next ? t('Sıradaki toplantı {t}', { t: fmtTime(next.starts_at) }) : t('Bugün başka toplantı yok')}</div>
        )}
        <Notices items={notices.filter((n) => !n.hot && n.key !== 'private' && !(n.key === 'wifi' && showWifi))} note={focus.notice_note} />
        {showWifi && !wifiSide && <WifiCard wifi={wifi!} />}
      </div>

      {side && (
        <div className="scr-side">
      {ring && look.ring && <Ring {...ring} />}

      {wifiSide && <WifiCard wifi={wifi!} />}

      {agenda.length > 0 && <Agenda items={agenda} nowS={nowS} />}

      {showUp && (
        <div className="scr-upcoming">
          <span>{t('Sıradaki toplantılar')}</span>
          {upcoming.map((e) => (
            <div key={e.id}>
              <b>{fmtTime(e.starts_at)}</b>
              <i>{e.title}</i>
            </div>
          ))}
        </div>
      )}
        </div>
      )}
      </div>

      {(onBook || onEnd) && (
        <div className="scr-actions">
          {current
            ? onEnd && (
                <button className="pill solid" disabled={pending} onClick={() => onEnd(current.id)}>
                  {t('Erken bitir')}
                </button>
              )
            : onBook &&
              fits.length > 0 && (
                <>
                  <span className="scr-actions-label">{t('Şimdi ayır')}</span>
                  {fits.map((m) => (
                    <button key={m} className="pill" disabled={pending} onClick={() => onBook(m)}>
                      {t('{m} dk', { m })}
                    </button>
                  ))}
                </>
              )}
        </div>
      )}

      {look.timeline && <Timeline work={[cfg.work_start, cfg.work_end]} events={sorted} nowS={nowS} next={current && look.next ? next : undefined} />}
      {look.note && <div className="scr-note">{look.note}</div>}
    </div>
  )
}

/** The meeting in focus: logo, title, time, organizer and the speaker on now, each optional. */
function Meeting({ ev, look, nowS, soon, priv }: { ev: Ev; look: Look; nowS: number; soon?: boolean; priv?: boolean }) {
  if (priv) return null
  const fl = look.m_speakers && !soon ? flow(ev, nowS) : null
  const cur = fl?.cur && !fl.cur.s.kind ? fl.cur : undefined
  const nextTalk = fl?.items.find((x) => x.from >= (cur?.end ?? Infinity) && !x.s.kind)
  const sp = cur ? { now: cur.s, until: cur.end, next: nextTalk?.s } : null
  const time = soon ? t('Başlangıç {t}', { t: fmtTime(ev.starts_at) }) : `${fmtTime(ev.starts_at)} – ${fmtTime(ev.ends_at)}`
  const line = [look.m_time && time, look.m_organizer && ev.organizer].filter(Boolean).join(' · ')
  return (
    <div className="scr-sub card">
      {(look.m_title || (look.m_logo && ev.logo)) && (
        <strong>
          {look.m_logo && ev.logo && <img className="scr-evlogo" src={`/api/assets/${ev.logo}`} alt="" />}
          {look.m_title && ev.title}
        </strong>
      )}
      {line}
      {look.m_speakers && !!ext(ev).speakers?.length && (
        <div className="scr-spk">
          <span>{t('Konuşmacılar')}</span>
          {ext(ev).speakers!.slice(0, 3).map((n) => (
            <i key={n}>
              <b>{initials(n)}</b>
              {n}
            </i>
          ))}
          {ext(ev).speakers!.length > 3 && <i>+{ext(ev).speakers!.length - 3}</i>}
        </div>
      )}
      {sp && (
        <div className="scr-speaker">
          <b>{t('Şimdi')}</b> {sp.now.who}
          {sp.now.topic ? ` · ${sp.now.topic}` : ''} <small>{t('Bitiş {t}', { t: fmtTime(sp.until) })}</small>
          {sp.next && (
            <div className="scr-speaker-next">
              {t('Sonra')}: {sp.next.who}
              {sp.next.topic ? ` · ${sp.next.topic}` : ''}
            </div>
          )}
        </div>
      )}
      {fl && fl.items.some((x) => x.s.kind) && <Flow ev={ev} fl={fl} nowS={nowS} />}
    </div>
  )
}

const flowLabel = (s: { kind?: string; who: string; topic?: string | null }) =>
  s.kind ? notice(s.kind).label + (s.topic ? ` · ${s.topic}` : '') : s.who + (s.topic ? ` · ${s.topic}` : '')
const left = (sec: number) => {
  const m = Math.max(1, Math.ceil(sec / 60))
  return m >= 60 ? t('{h} sa {m} dk', { h: Math.floor(m / 60), m: m % 60 }) : t('{m} dk', { m })
}

/** The meeting's flow as a band: a bar per item over the meeting's length, what runs now and how long it has
 *  left, and when the next one (a break, catering...) starts. */
function Flow({ ev, fl, nowS }: { ev: Ev; fl: ReturnType<typeof flow>; nowS: number }) {
  const len = Math.max(1, ev.ends_at - ev.starts_at)
  const pct = (x: number) => `${(Math.min(Math.max(x - ev.starts_at, 0), len) / len) * 100}%`
  const { cur, next } = fl
  return (
    <div className="scr-flow">
      <div className="scr-flow-bar">
        {fl.items.map((x, i) => {
          const N = x.s.kind ? notice(x.s.kind) : null
          return (
            <i
              key={i}
              className={`${x.s.kind ? `k-${N?.tone ?? 'info'}` : 'k-talk'}${x === cur ? ' on' : x.end <= nowS ? ' past' : ''}`}
              style={{ left: pct(x.from), width: `calc(${pct(x.end)} - ${pct(x.from)})` }}
              title={flowLabel(x.s)}
            />
          )
        })}
        <b style={{ left: pct(nowS) }} />
      </div>
      <div className="scr-flow-cap">
        {cur && (
          <span className="on">
            {flowLabel(cur.s)} <small>{t('bitişine {d}', { d: left(cur.end - nowS) })}</small>
          </span>
        )}
        {next && (
          <span>
            {t('Sırada')}: {flowLabel(next.s)} {fmtTime(next.from)} <small>{t('{d} sonra', { d: left(next.from - nowS) })}</small>
          </span>
        )}
      </div>
    </div>
  )
}

/** Logo (or company name) beside the room; weather and clock on the right. */
function TopBar({ branding, look, title, sub, nowS }: { branding?: Branding; look: Look; title: string; sub?: string; nowS: number }) {
  return (
    <div className="scr-top">
      <div className="scr-left">
        {!look.company ? null : branding?.logo ? (
          <img className={`scr-logo${branding.logo_mono ? ' mono' : ''}`} src={`/api/branding/logo?v=${branding.logo}`} alt={branding.company ?? ''} />
        ) : (
          branding?.company && <div className="scr-company">{branding.company}</div>
        )}
        <div className="scr-room">
          {title}
          {sub && <small>{sub}</small>}
        </div>
      </div>
      <div className="scr-right">
        {look.weather && branding?.weather && <WeatherChip w={branding.weather} />}
        {(look.clock || look.date) && (
          <div className="scr-clock">
            {look.clock && fmtTime(nowS, look.seconds)}
            {look.date && (look.clock ? <small>{fmtDay(nowS)}</small> : fmtDay(nowS))}
          </div>
        )}
      </div>
    </div>
  )
}

/** WMO weather codes as used by Open-Meteo. */
function weatherIcon({ code, day }: Weather) {
  if (code === 0) return day ? Sun : Moon
  if (code <= 2) return day ? CloudSun : CloudMoon
  if (code === 3) return Cloud
  if (code <= 48) return CloudFog
  if (code <= 57) return CloudDrizzle
  if (code <= 67 || (code >= 80 && code <= 82)) return CloudRain
  if (code <= 77 || code === 85 || code === 86) return CloudSnow
  if (code >= 95) return CloudLightning
  return Cloud
}

function WeatherChip({ w }: { w: Weather }) {
  const Icon = weatherIcon(w)
  return (
    <div className="scr-weather">
      <Icon strokeWidth={1.75} />
      <div>
        {w.temp}°<small>{w.city}</small>
      </div>
    </div>
  )
}

function Ring({ pct, value, caption }: { pct: number; value: number; caption: string }) {
  const r = 44
  const c = 2 * Math.PI * r
  const p = Math.min(1, Math.max(0, pct))
  return (
    <div className="scr-ring" aria-label={`${value} ${caption}`}>
      <svg viewBox="0 0 100 100">
        <defs>
          <linearGradient id="rcRing" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor="#fff" />
            <stop offset="1" stopColor="#fff" stopOpacity="0.55" />
          </linearGradient>
        </defs>
        <circle cx="50" cy="50" r={r} className="ring-bg" />
        <circle cx="50" cy="50" r={r} className="ring-fg" strokeDasharray={c} strokeDashoffset={c * (1 - p)} />
      </svg>
      <div className="ring-label">
        <b>{value}</b>
        <span>{caption}</span>
      </div>
    </div>
  )
}

/** The working day as a track; the window stretches so "now" is always visible. */
function Timeline({ events, nowS, next, work }: { events: Ev[]; nowS: number; next?: Ev; work: (string | undefined)[] }) {
  const d = new Date(nowS * 1000)
  const h = d.getHours()
  // The working day from the settings; the window stretches so "now" always shows.
  const hh = (v: string | undefined, d: number) => (v && /^\d{1,2}:\d{2}$/.test(v) ? Number(v.split(':')[0]) + (Number(v.split(':')[1]) > 0 ? 0.5 : 0) : d)
  const startH = Math.max(0, Math.min(Math.floor(hh(work[0], 8)), h - 1))
  const endH = Math.min(24, Math.max(Math.ceil(hh(work[1], 20)), h + 2))
  const day0 = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 1000
  const from = day0 + startH * 3600
  const span = (endH - startH) * 3600
  const pos = (t: number) => `${(Math.min(Math.max(t - from, 0), span) / span) * 100}%`
  const hours = Array.from({ length: endH - startH + 1 }, (_, i) => startH + i).filter((x) => x % 2 === 0)

  return (
    <div className="scr-timeline">
      {next && (
        <div className="tl-next">
          {t('Sıradaki')} · {fmtTime(next.starts_at)} {next.title}
        </div>
      )}
      <div className="tl-track">
        {events
          .filter((e) => e.ends_at > from && e.starts_at < from + span)
          .map((e) => (
            <div
              key={e.id}
              className={`tl-block${e.ends_at <= nowS ? ' past' : ''}`}
              style={{ left: pos(e.starts_at), width: `calc(${pos(e.ends_at)} - ${pos(e.starts_at)})` }}
            />
          ))}
        {hours.map((x) => (
          <i key={x} className="tl-tick" style={{ left: `${((x - startH) / (endH - startH)) * 100}%` }} />
        ))}
        <div className="tl-now" style={{ left: pos(nowS) }} />
      </div>
      <div className="tl-hours">
        {hours.map((x) => (
          <span key={x} style={{ left: `${((x - startH) / (endH - startH)) * 100}%` }}>
            {String(x).padStart(2, '0')}
          </span>
        ))}
      </div>
    </div>
  )
}

/** Looping muted background video under a tint; any failure leaves the gradient behind it. */
function VideoBg({ id, tint }: { id: number; tint: string }) {
  const [failed, setFailed] = useState(false)
  const ref = useRef<HTMLVideoElement>(null)
  useEffect(() => {
    const v = ref.current
    if (!v) return
    v.muted = true
    const sync = () => (document.hidden ? v.pause() : v.play()?.catch(() => {}))
    document.addEventListener('visibilitychange', sync)
    return () => document.removeEventListener('visibilitychange', sync)
  }, [failed])
  if (failed) return null
  return (
    <>
      <video ref={ref} className="scr-video" src={`/api/assets/${id}`} autoPlay muted loop playsInline preload="auto" onError={() => setFailed(true)} />
      <div className="scr-tint" style={{ background: tint }} />
    </>
  )
}

const initials = (n: string) =>
  n
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]!.toUpperCase())
    .join('')

/** Security-style marking across top and bottom, in the marking's own colours. */
function Marking({ cls }: { cls: string }) {
  const c = classification(cls)
  const st = { background: c.bg, color: c.fg }
  return (
    <>
      <div className="scr-cls top" style={st}>{c.label}</div>
      <div className="scr-cls bot" style={st}>{c.label}</div>
    </>
  )
}

function Notices({ items, note }: { items: ReturnType<typeof notice>[]; note?: string }) {
  if (!items.length && !note) return null
  return (
    <div className="scr-notices">
      {items.map((n) => (
        <div key={n.key} className="nt">
          <n.Icon />
          <span>{n.label}</span>
          {n.time && <b>{n.time}</b>}
        </div>
      ))}
      {note && <div className="nt-note">{note}</div>}
    </div>
  )
}

/** Network name and password in text, plus a join-by-camera QR (the qrcode package is already bundled). */
function WifiCard({ wifi }: { wifi: { ssid: string; password: string } }) {
  const [qr, setQr] = useState('')
  const esc = (x: string) => x.replace(/([\\;,:"])/g, '\\$1')
  useEffect(() => {
    QRCode.toDataURL(`WIFI:T:WPA;S:${esc(wifi.ssid)};P:${esc(wifi.password)};;`, { margin: 0, width: 200 }).then(setQr, () => setQr(''))
  }, [wifi.ssid, wifi.password])
  return (
    <div className="scr-wifi">
      {qr && <img src={qr} alt="" />}
      <div>
        <span>
          <Wifi /> {wifi.ssid}
        </span>
        <b>{wifi.password}</b>
      </div>
    </div>
  )
}

/** Agenda of the running meeting; the item whose start has passed last is highlighted. */
function Agenda({ items, nowS }: { items: { t?: string; title?: string }[]; nowS: number }) {
  const d = new Date(nowS * 1000)
  const mins = d.getHours() * 60 + d.getMinutes()
  const at = (x: string) => Number(x.slice(0, 2)) * 60 + Number(x.slice(3, 5))
  let cur = -1
  items.forEach((x, i) => at(x.t!) <= mins && (cur = i))
  return (
    <div className="scr-agenda">
      <span>{t('Gündem')}</span>
      {items.slice(0, 6).map((x, i) => (
        <div key={i} className={i === cur ? 'on' : i < cur ? 'past' : ''}>
          <b>{x.t}</b>
          <i>{x.title}</i>
        </div>
      ))}
    </div>
  )
}
