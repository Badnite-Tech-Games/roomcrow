import { Cloud, CloudDrizzle, CloudFog, CloudLightning, CloudMoon, CloudRain, CloudSnow, CloudSun, Moon, Sun } from 'lucide-react'
import type { Branding, Ev, PairedState, Weather } from '../api'
import { fmtDay, fmtTime } from '../api'
import { t } from '../i18n'

export type Status = 'free' | 'soon' | 'busy'

/** "Soon" = next meeting starts within 15 minutes. */
export function analyze(events: Ev[], nowS: number) {
  const sorted = [...events].sort((a, b) => a.starts_at - b.starts_at)
  const current = sorted.find((e) => e.starts_at <= nowS && e.ends_at > nowS)
  const next = sorted.find((e) => e.starts_at > nowS)
  const status: Status = current ? 'busy' : next && next.starts_at - nowS <= 15 * 60 ? 'soon' : 'free'
  return { current, next, status, sorted }
}

const LABEL: Record<Status, string> = { free: 'Müsait', soon: 'Birazdan dolu', busy: 'Dolu' }
const BOOK_OPTIONS = [15, 30, 60]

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
  const top = (title: string, sub?: string) => <TopBar branding={state.branding} title={title} sub={sub} nowS={nowS} />

  if (state.override) {
    return (
      <div className="screen tone-ov">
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
      <div className="screen tone-idle">
        {top(state.device.name)}
        <div className="scr-main">
          <div className="scr-status small">{t('Oda atanmadı')}</div>
          <div className="scr-sub">{t('Bu ekranı yönetim panelinden bir odaya atayın.')}</div>
        </div>
      </div>
    )
  }

  const { current, next, status, sorted } = analyze(state.events, nowS)
  const fits = BOOK_OPTIONS.filter((m) => !next || nowS + m * 60 <= next.starts_at)
  const cap = state.room.capacity ? t('{n} kişilik', { n: state.room.capacity }) : undefined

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
    <div className={`screen tone-${status}`}>
      {top(state.room.name, cap)}

      <div className="scr-main">
        <div className="scr-status">{t(LABEL[status])}</div>
        {current ? (
          <div className="scr-sub">
            <strong>{current.title}</strong>
            {[current.organizer, t('Bitiş {t}', { t: fmtTime(current.ends_at) })].filter(Boolean).join(' · ')}
          </div>
        ) : status === 'soon' && next ? (
          <div className="scr-sub">
            <strong>{next.title}</strong>
            {t('Başlangıç {t}', { t: fmtTime(next.starts_at) })}
          </div>
        ) : (
          <div className="scr-sub">{next ? t('Sonraki toplantı {t}', { t: fmtTime(next.starts_at) }) : t('Bugün başka toplantı yok')}</div>
        )}
      </div>

      {ring && <Ring {...ring} />}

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

      <Timeline events={sorted} nowS={nowS} next={current ? next : undefined} />
    </div>
  )
}

/** Logo (or company name) beside the room; weather and clock on the right. */
function TopBar({ branding, title, sub, nowS }: { branding?: Branding; title: string; sub?: string; nowS: number }) {
  return (
    <div className="scr-top">
      <div className="scr-left">
        {branding?.logo ? (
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
        {branding?.weather && <WeatherChip w={branding.weather} />}
        <div className="scr-clock">
          {fmtTime(nowS)}
          <small>{fmtDay(nowS)}</small>
        </div>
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
function Timeline({ events, nowS, next }: { events: Ev[]; nowS: number; next?: Ev }) {
  const d = new Date(nowS * 1000)
  const h = d.getHours()
  const startH = Math.max(0, Math.min(8, h - 1))
  const endH = Math.min(24, Math.max(20, h + 2))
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
