import { useEffect, useState } from 'react'
import { Check } from 'lucide-react'
import { api, fmtDuration, fmtTime, type DeviceRow, type Health, type SchedEv } from '../api'
import { locale, t } from '../i18n'
import type { Data, Page } from './Admin'
import { HowTo } from './Devices'

type Issue = { text: string; level: 'bad' | 'warn' }

function parse(h: string | null): Health {
  try {
    return h ? JSON.parse(h) : {}
  } catch {
    return {}
  }
}

/** Thresholds: offline, slow link, low battery, flapping, script errors, outdated client. */
export function issues(d: DeviceRow, serverVersion?: string): Issue[] {
  const h = parse(d.health)
  const out: Issue[] = []
  if (!d.online) out.push({ text: d.last_seen ? t('Çevrimdışı · {t}', { t: fmtTime(d.last_seen) }) : t('Hiç bağlanmadı'), level: 'bad' })
  if (d.online && (d.rtt_ms ?? 0) > 300) out.push({ text: t('Yüksek gecikme {n} ms', { n: d.rtt_ms ?? 0 }), level: 'warn' })
  if (h.bat != null && h.bat < 20 && !h.chg) out.push({ text: t('Pil %{n}', { n: h.bat }), level: 'warn' })
  if (d.reconnects_24h > 10) out.push({ text: t('24 saatte {n} kopma', { n: d.reconnects_24h }), level: 'warn' })
  if (d.errors_24h > 0) out.push({ text: t('{n} hata', { n: d.errors_24h }), level: 'warn' })
  if (serverVersion && h.v && h.v !== 'dev' && h.v !== serverVersion) out.push({ text: t('Eski sürüm {v}', { v: h.v }), level: 'warn' })
  return out
}

export function HealthPage({ data, onOpen, onGo }: { data: Data; onOpen: (id: string) => void; onGo: (p: Page) => void }) {
  const [version, setVersion] = useState<string>()
  const [now, setNow] = useState(Date.now() / 1000)
  const [today, setToday] = useState<SchedEv[]>([])
  useEffect(() => {
    api('/api/info').then((i) => setVersion(i.version)).catch(() => {})
    const timer = setInterval(() => setNow(Date.now() / 1000), 30000)
    return () => clearInterval(timer)
  }, [])
  const d0 = new Date()
  const from = Math.floor(new Date(d0.getFullYear(), d0.getMonth(), d0.getDate()).getTime() / 1000)
  useEffect(() => {
    api<SchedEv[]>(`/api/schedule?from=${from}&to=${from + 86400}`).then(setToday).catch(() => {})
  }, [from, data.tick])

  const rows = data.devices
    .map((d) => ({ d, h: parse(d.health), is: issues(d, version) }))
    .sort((a, b) => b.is.length - a.is.length || a.d.name.localeCompare(b.d.name))
  const online = data.devices.filter((d) => d.online)
  const attention = rows.filter((r) => r.is.length > 0).length
  const rtts = online.map((d) => d.rtt_ms).filter((x): x is number => x != null)
  const avgRtt = rtts.length ? Math.round(rtts.reduce((a, b) => a + b, 0) / rtts.length) : null
  const drops = data.devices.reduce((n, d) => n + d.reconnects_24h, 0)

  // Room status right now, and how much of the working day (08-20) each room is booked.
  // 08-20 by default, widened to cover meetings outside those hours.
  const H0 = Math.min(8, ...today.map((e) => Math.max(0, Math.floor((e.starts_at - from) / 3600))))
  const H1 = Math.max(20, ...today.map((e) => Math.min(24, Math.ceil((e.ends_at - from) / 3600))))
  const DAY0 = from + H0 * 3600
  const DAY1 = from + H1 * 3600
  const rooms = data.rooms.map((r) => {
    const evs = today.filter((e) => e.room_id === r.id)
    const cur = evs.find((e) => e.starts_at <= now && e.ends_at > now)
    const next = evs.find((e) => e.starts_at > now)
    const booked = evs.reduce((n, e) => n + Math.max(0, Math.min(e.ends_at, DAY1) - Math.max(e.starts_at, DAY0)), 0)
    return { r, evs, cur, next, pct: Math.round((booked / (DAY1 - DAY0)) * 100) }
  })
  const busyNow = rooms.filter((x) => x.cur).length
  const hourBins = Array.from({ length: H1 - H0 }, (_, i) => today.filter((e) => e.starts_at < DAY0 + (i + 1) * 3600 && e.ends_at > DAY0 + i * 3600).length)
  const maxBin = Math.max(1, ...hourBins)
  const upcoming = today.filter((e) => e.ends_at > now).sort((a, b) => a.starts_at - b.starts_at).slice(0, 8)
  const roomName = (id: number) => data.rooms.find((r) => r.id === id)?.name ?? ''
  const avgUse = rooms.length ? Math.round(rooms.reduce((n, x) => n + x.pct, 0) / rooms.length) : 0

  // Fleet: what runs where.
  const count = (f: (x: { d: DeviceRow; h: Health }) => string | undefined) => {
    const m = new Map<string, number>()
    for (const { d, h } of rows) {
      const k = f({ d, h }) || '—'
      m.set(k, (m.get(k) ?? 0) + 1)
    }
    return [...m].sort((a, b) => b[1] - a[1])
  }
  const byOs = count(({ h }) => h.os)
  const byApp = count(({ h }) => h.app)
  const greet = d0.getHours() < 12 ? t('Günaydın') : d0.getHours() < 18 ? t('İyi günler') : t('İyi akşamlar')

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>
            {greet}, {data.me.display_name || data.me.username}
          </h1>
          <p className="muted">{d0.toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long' })}</p>
        </div>
      </header>
      <div className="content">
        <Checklist data={data} onGo={onGo} />
        <div className="tiles six">
          <Tile label={t('Şu an dolu')} value={`${busyNow}/${data.rooms.length}`} tone="neutral" />
          <Tile label={t('Bugünkü toplantı')} value={String(today.length)} tone="neutral" />
          <Tile label={t('Ortalama doluluk')} value={t('%{n}', { n: avgUse })} tone="neutral" />
          <Tile label={t('Çevrimiçi ekran')} value={`${online.length}/${data.devices.length}`} tone={online.length === data.devices.length ? 'good' : 'bad'} />
          <Tile label={t('Dikkat gerektiren')} value={String(attention)} tone={attention ? 'warn' : 'good'} />
          <Tile label={t('Ortalama gecikme')} value={avgRtt == null ? '—' : `${avgRtt} ms`} tone={avgRtt != null && avgRtt > 300 ? 'warn' : 'neutral'} />
        </div>

        {rooms.length > 0 && (
          <>
            <h2 className="group-title">{t('Odalar şimdi')}</h2>
            <div className="room-cards">
              {rooms.map(({ r, cur, next, pct }) => (
                <button key={r.id} className={`room-card ${cur ? 'busy' : 'free'}`} onClick={() => onGo('schedule')}>
                  <span className="rc-top">
                    <b>{r.name}</b>
                    <em className={`chip ${cur ? 'bad' : 'ok'}`}>{cur ? t('Dolu') : t('Müsait')}</em>
                  </span>
                  <span className="rc-line">
                    {cur ? (
                      <>
                        {cur.title} · {t('{m} dk kaldı', { m: Math.max(1, Math.round((cur.ends_at - now) / 60)) })}
                      </>
                    ) : next ? (
                      t('Sıradaki {t} {title}', { t: fmtTime(next.starts_at), title: next.title })
                    ) : (
                      t('Bugün başka toplantı yok')
                    )}
                  </span>
                  <span className="rc-bar">
                    <i style={{ width: `${pct}%` }} />
                  </span>
                  <small className="muted">
                    {t('Bugün %{n} dolu', { n: pct })}
                    {r.capacity ? ` · ${t('{n} kişilik', { n: r.capacity })}` : ''}
                    {r.floor ? ` · ${r.floor}` : ''}
                  </small>
                </button>
              ))}
            </div>

            <div className="dash-cols">
              <div>
                <h2 className="group-title">{t('Saate göre yoğunluk')}</h2>
                <div className="group pad">
                  <div className="hist">
                    {hourBins.map((n, i) => (
                      <span key={i} className={DAY0 + i * 3600 <= now && now < DAY0 + (i + 1) * 3600 ? 'now' : ''}>
                        <i style={{ height: `${(n / maxBin) * 100}%` }} title={`${H0 + i}:00 · ${n}`} />
                        <small>{H0 + i}</small>
                      </span>
                    ))}
                  </div>
                </div>
              </div>
              <div>
                <h2 className="group-title">{t('Sıradaki toplantılar')}</h2>
                <div className="group">
                  {upcoming.length === 0 && <div className="row"><span className="muted">{t('Bugün kalan toplantı yok.')}</span></div>}
                  {upcoming.map((e) => (
                    <div key={`${e.room_id}-${e.id}`} className="row">
                      <span>
                        {e.title}
                        <small className="muted"> · {roomName(e.room_id)}</small>
                      </span>
                      <span className="muted">
                        {fmtTime(e.starts_at)}–{fmtTime(e.ends_at)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </>
        )}

        <h2 className="group-title">{t('Ekran filosu')}</h2>
        {rows.length > 0 && (
          <div className="fleet">
            <div className="group pad">
              <b>{t('İşletim sistemi')}</b>
              {byOs.map(([k, n]) => (
                <span key={k} className="chip">
                  {k} · {n}
                </span>
              ))}
            </div>
            <div className="group pad">
              <b>{t('Uygulama sürümü')}</b>
              {byApp.map(([k, n]) => (
                <span key={k} className="chip">
                  {k} · {n}
                </span>
              ))}
            </div>
          </div>
        )}
        {rows.length === 0 ? (
          <p className="muted">{t('Henüz eşleştirilmiş ekran yok.')}</p>
        ) : (
          <div className="group health-table">
            <div className="row head">
              <span>{t('Ekran')}</span>
              <span>{t('Sistem')}</span>
              <span>{t('Gecikme')}</span>
              <span>{t('Açık kalma')}</span>
              <span>{t('Pil')}</span>
              <span>{t('Bellek')}</span>
              <span>{t('Çözünürlük')}</span>
              <span>{t('IP')}</span>
            </div>
            {rows.map(({ d, h, is }) => (
              <button key={d.id} className="row button" onClick={() => onOpen(d.id)}>
                <span className="health-name">
                  <i className={`status-dot${d.online ? (is.length ? ' warn' : ' on') : ''}`} />
                  <span>
                    {d.name}
                    <small className="muted">{d.room_name ?? t('Oda yok')}</small>
                    {is.length > 0 && (
                      <span className="chips">
                        {is.map((x) => (
                          <em key={x.text} className={`chip ${x.level}`}>
                            {x.text}
                          </em>
                        ))}
                      </span>
                    )}
                    {h.err && <small className="err-line" title={h.err}>{h.err}</small>}
                  </span>
                </span>
                <span>
                  {h.os ?? d.platform}
                  <small className="muted">{[h.app ?? h.v, h.model].filter(Boolean).join(' · ') || '—'}</small>
                </span>
                <span>{d.online && d.rtt_ms != null ? `${d.rtt_ms} ms` : '—'}</span>
                <span>{d.online && h.up != null ? fmtDuration(h.up) : d.online && d.connected_at ? fmtDuration(now - d.connected_at) : '—'}</span>
                <span>{h.bat != null ? `${t('%{n}', { n: h.bat })}${h.chg ? ' ⚡' : ''}` : '—'}</span>
                <span>{h.mem != null ? `${h.mem} MB` : '—'}</span>
                <span>{h.w ? `${h.w}×${h.h}` : '—'}</span>
                <span className="mono">{h.ip ?? '—'}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </main>
  )
}

function Tile({ label, value, tone }: { label: string; value: string; tone: 'good' | 'warn' | 'bad' | 'neutral' }) {
  return (
    <div className={`tile ${tone}`}>
      <span>{label}</span>
      <b>{value}</b>
    </div>
  )
}

/** First-run guide: shown until a room and a screen exist, then disappears. */
function Checklist({ data, onGo }: { data: Data; onGo: (p: Page) => void }) {
  const [company, setCompany] = useState<boolean | null>(null)
  useEffect(() => {
    api('/api/settings').then((s) => setCompany(!!s.company)).catch(() => {})
  }, [])
  const steps: [boolean, string, string, Page][] = [
    [data.rooms.length > 0, t('Bir oda ekleyin'), t('Örn. "Boğaz", 12 kişilik.'), 'rooms'],
    [data.devices.length > 0, t('Bir ekran bağlayın'), t('Tablette uygulamayı ya da adresi açın, ekran kendiliğinden belirir.'), 'devices'],
    [company === true, t('Şirket adı ve logo'), t('İsteğe bağlı. Ekranlarda ve panelde görünür.'), 'settings'],
  ]
  if (steps[0][0] && steps[1][0]) return null
  return (
    <>
      <div className="steps">
        {steps.map(([done, title, sub, page], i) => (
          <button key={i} className={`step${done ? ' done' : ''}`} onClick={() => !done && onGo(page)}>
            <span className="num">{done ? <Check size={14} strokeWidth={3} /> : i + 1}</span>
            <span className="grow">
              {title}
              <small>{sub}</small>
            </span>
          </button>
        ))}
      </div>
      {data.rooms.length > 0 && data.devices.length === 0 && <HowTo />}
    </>
  )
}
