import { useEffect, useState } from 'react'
import { api, fmtDuration, fmtTime, type DeviceRow, type Health } from '../api'
import { t } from '../i18n'
import type { Data } from './Admin'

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

export function HealthPage({ data, onOpen }: { data: Data; onOpen: (id: string) => void }) {
  const [version, setVersion] = useState<string>()
  const [now, setNow] = useState(Date.now() / 1000)
  useEffect(() => {
    api('/api/info').then((i) => setVersion(i.version)).catch(() => {})
    const timer = setInterval(() => setNow(Date.now() / 1000), 30000)
    return () => clearInterval(timer)
  }, [])

  const rows = data.devices
    .map((d) => ({ d, h: parse(d.health), is: issues(d, version) }))
    .sort((a, b) => b.is.length - a.is.length || a.d.name.localeCompare(b.d.name))
  const online = data.devices.filter((d) => d.online)
  const attention = rows.filter((r) => r.is.length > 0).length
  const rtts = online.map((d) => d.rtt_ms).filter((x): x is number => x != null)
  const avgRtt = rtts.length ? Math.round(rtts.reduce((a, b) => a + b, 0) / rtts.length) : null
  const drops = data.devices.reduce((n, d) => n + d.reconnects_24h, 0)

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>{t('Durum')}</h1>
          <p className="muted">{t('Ekranların anlık sağlığı. Her 20 saniyede güncellenir.')}</p>
        </div>
      </header>
      <div className="content">
        <div className="tiles">
          <Tile label={t('Çevrimiçi')} value={`${online.length}/${data.devices.length}`} tone={online.length === data.devices.length ? 'good' : 'bad'} />
          <Tile label={t('Dikkat gerektiren')} value={String(attention)} tone={attention ? 'warn' : 'good'} />
          <Tile label={t('Ortalama gecikme')} value={avgRtt == null ? '—' : `${avgRtt} ms`} tone={avgRtt != null && avgRtt > 300 ? 'warn' : 'neutral'} />
          <Tile label={t('24 saatte kopma')} value={String(drops)} tone={drops > 20 ? 'warn' : 'neutral'} />
        </div>

        {rows.length === 0 ? (
          <p className="muted">{t('Henüz eşleştirilmiş ekran yok.')}</p>
        ) : (
          <div className="group health-table">
            <div className="row head">
              <span>{t('Ekran')}</span>
              <span>{t('Gecikme')}</span>
              <span>{t('Açık kalma')}</span>
              <span>{t('Pil')}</span>
              <span>{t('Bellek')}</span>
              <span>{t('Çözünürlük')}</span>
              <span>{t('Sürüm')}</span>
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
                <span>{d.online && d.rtt_ms != null ? `${d.rtt_ms} ms` : '—'}</span>
                <span>{d.online && h.up != null ? fmtDuration(h.up) : d.online && d.connected_at ? fmtDuration(now - d.connected_at) : '—'}</span>
                <span>{h.bat != null ? `${t('%{n}', { n: h.bat })}${h.chg ? ' ⚡' : ''}` : '—'}</span>
                <span>{h.mem != null ? `${h.mem} MB` : '—'}</span>
                <span>{h.w ? `${h.w}×${h.h}` : '—'}</span>
                <span>{h.v ?? '—'}</span>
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
