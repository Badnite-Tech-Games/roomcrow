import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { CalendarDays, Check, Copy, DoorOpen, Download, KeyRound, MonitorSmartphone, Plug, Server, Settings, ShieldAlert, Users, type LucideIcon } from 'lucide-react'
import { api, fmtDay, fmtTime, fmtDateTime } from '../api'
import { locale, t } from '../i18n'
import type { Data } from './Admin'
import '../logs.css'

type Row = { id: number; ts: number; actor: string; ip: string | null; action: string; target: string | null; detail: string | null }
type Pair = [string, number]
type Stats = {
  total: number
  people: number
  failed_logins: number
  screen_errors: number
  bucket: number
  buckets: [number, number][]
  categories: Record<string, number>
  actions: Pair[]
  actors: Pair[]
  ips: Pair[]
}
type Page = { items: Row[]; next: number | null; stats?: Stats }
type Filters = { q: string; category: string; actor: string; action: string; ip: string; level: string; range: string; from: string; to: string }

const CATS: [string, string, LucideIcon][] = [
  ['auth', 'Giriş', KeyRound],
  ['rooms', 'Odalar', DoorOpen],
  ['meetings', 'Toplantılar', CalendarDays],
  ['screens', 'Ekranlar', MonitorSmartphone],
  ['users', 'Kullanıcılar', Users],
  ['settings', 'Ayarlar', Settings],
  ['integrations', 'Entegrasyonlar', Plug],
  ['security', 'Güvenlik', ShieldAlert],
  ['system', 'Sistem', Server],
]
const CAT_OF: Record<string, string> = { auth: 'auth', room: 'rooms', event: 'meetings', device: 'screens', command: 'screens', user: 'users', settings: 'settings', integration: 'integrations', webhook: 'integrations', mail: 'integrations', ics: 'integrations', security: 'security' }
const catOf = (a: string) => CAT_OF[a.split('.')[0]] ?? 'system'
const levelOf = (a: string) => (/error$/.test(a) ? 'error' : /_failed$|rate_limited|blocked/.test(a) ? 'warn' : 'info')

const RANGES: [string, string, number][] = [['1h', '1 sa', 3600], ['24h', '24 sa', 86400], ['7d', '7 gün', 7 * 86400], ['30d', '30 gün', 30 * 86400]]
const LEVELS: [string, string][] = [['', 'Tümü'], ['info', 'Bilgi'], ['warn', 'Uyarı'], ['error', 'Hata']]

const DEFAULT: Filters = { q: '', category: '', actor: '', action: '', ip: '', level: '', range: '7d', from: '', to: '' }

function span(f: Filters): { from?: number; to?: number } {
  if (f.range === 'custom') {
    const from = f.from ? new Date(`${f.from}T00:00:00`).getTime() / 1000 : undefined
    const to = f.to ? new Date(`${f.to}T23:59:59`).getTime() / 1000 : undefined
    return { from, to }
  }
  const r = RANGES.find((x) => x[0] === f.range)
  return { from: Math.floor(Date.now() / 1000) - (r?.[2] ?? 7 * 86400) }
}

function params(f: Filters, extra: Record<string, string | number | undefined> = {}) {
  const { from, to } = span(f)
  const p = new URLSearchParams()
  const all: Record<string, string | number | undefined> = { q: f.q.trim(), category: f.category, actor: f.actor, action: f.action, ip: f.ip, level: f.level, from, to, ...extra }
  for (const k in all) if (all[k] !== undefined && all[k] !== '') p.set(k, String(all[k]))
  return p.toString()
}

const parse = (d: string | null): Record<string, any> | null => {
  if (!d) return null
  try {
    const v = JSON.parse(d)
    return v && typeof v === 'object' ? v : { value: v }
  } catch {
    return { value: d }
  }
}

const rel = (ts: number) => {
  const s = Math.round(Date.now() / 1000 - ts)
  const f = new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' })
  if (s < 45) return f.format(0, 'second')
  if (s < 3600) return f.format(-Math.round(s / 60), 'minute')
  if (s < 86400) return f.format(-Math.round(s / 3600), 'hour')
  return f.format(-Math.round(s / 86400), 'day')
}

const dayKey = (ts: number) => new Date(ts * 1000).toDateString()
function dayLabel(ts: number) {
  const d = new Date(ts * 1000)
  const today = new Date()
  const y = new Date(Date.now() - 86400000)
  return d.toDateString() === today.toDateString() ? t('Bugün') : d.toDateString() === y.toDateString() ? t('Dün') : fmtDay(ts)
}

const initials = (s: string) =>
  s
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0].toUpperCase())
    .join('') || '?'
const hue = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7)

function who(actor: string) {
  if (actor === 'anon') return t('Bilinmeyen kullanıcı')
  if (actor === 'sistem') return t('Sistem')
  return actor.startsWith('ekran:') ? actor.slice(6) : actor
}

/** Plain-language sentence from action + detail + target. Unknown actions fall back to "who · action". */
function sentence(r: Row, d: Record<string, any> | null, roomName: (id: unknown) => string, devName: (id: string) => string): string {
  const w = who(r.actor)
  const o = d ?? {}
  const room = roomName(o.room ?? o.room_id ?? (r.action.startsWith('room.') || r.action.startsWith('integration.') ? r.target : null))
  const time = typeof o.starts_at === 'number' && typeof o.ends_at === 'number' ? `${fmtTime(o.starts_at)}–${fmtTime(o.ends_at)}` : ''
  // Screen actions carry the device id as target: show its current name, else a short id.
  const name = String(o.name ?? o.title ?? (r.target && r.action.startsWith('device.') ? devName(r.target) : r.target) ?? '')
  const p = { who: w, room, time, name, title: String(o.title ?? ''), target: r.target ?? '' }
  switch (r.action) {
    case 'auth.login': return t('{who} giriş yaptı', p)
    case 'auth.login_failed': return t('Hatalı şifreyle giriş denendi', p)
    case 'auth.logout': return t('{who} çıkış yaptı', p)
    case 'auth.setup': return t('{who} ilk kurulumu tamamladı', p)
    case 'auth.setup_failed': return t('Hatalı kurulum kodu girildi', p)
    case 'security.blocked': return t('İzinsiz ağdan erişim engellendi: {path}', { path: String(o.path ?? '') })
    case 'security.rate_limited': return t('Çok fazla deneme, hız sınırı aşıldı: {endpoint}', { endpoint: String(o.endpoint ?? '') })
    case 'security.device_auth_failed': return t('Geçersiz ekran kimliğiyle bağlanılmaya çalışıldı', p)
    case 'device.register': return t('Yeni ekran kaydoldu ({platform})', { platform: String(o.platform ?? '') })
    case 'device.pair': return t('{who} {name} ekranını {room} odasıyla eşleştirdi', p)
    case 'device.pair_failed': return t('Hatalı eşleştirme kodu girildi', p)
    case 'device.update': return t('{who} {name} ekranının ayarını değiştirdi', p)
    case 'device.unpair': return t('{who} {name} ekranının eşleştirmesini kaldırdı', p)
    case 'device.connect': return t('{who} ekranı çevrimiçi oldu', p)
    case 'device.disconnect': return t('{who} ekranı çevrimdışı oldu', p)
    case 'device.error': return t('{who} ekranında hata: {error}', { who: w, error: String(o.error ?? '') })
    case 'device.password_failed': return t('{who} ekranında yönetici şifresi yanlış girildi', p)
    case 'command.send': return t('{who} ekranlara "{cmd}" komutu gönderdi ({delivered}/{targets})', { who: w, cmd: String(o.cmd ?? ''), delivered: String(o.delivered ?? 0), targets: String(o.targets ?? 0) })
    case 'event.create': return t('{who} {room} için "{title}" toplantısı ekledi {time}', p)
    case 'event.update': return t('{who} "{title}" toplantısını güncelledi {time}', p)
    case 'event.delete': return t('{who} "{title}" toplantısını sildi', p)
    case 'event.book': return t('{who} {room} odasını {minutes} dakika ayırdı', { ...p, minutes: String(o.minutes ?? '') })
    case 'event.end_early': return t('{who} {room} toplantısını erken bitirdi', p)
    case 'room.create': return t('{who} {name} odasını ekledi', p)
    case 'room.update': return t('{who} {name} odasını güncelledi', p)
    case 'room.delete': return t('{who} {name} odasını sildi', p)
    case 'settings.update': return t('{who} ayarları değiştirdi', p)
    case 'settings.logo_update': return t('{who} logoyu yükledi', p)
    case 'settings.logo_delete': return t('{who} logoyu kaldırdı', p)
    case 'settings.look': return t('{who} görünümü değiştirdi', p)
    case 'settings.image': return t('{who} bir görsel yükledi', p)
    case 'user.create': return t('{who} {target} kullanıcısını ekledi', p)
    case 'user.update': return t('{who} {target} kullanıcısını güncelledi', p)
    case 'user.delete': return t('{who} {target} kullanıcısını sildi', p)
    case 'user.password': return t('{who} şifresini değiştirdi', p)
    case 'integration.feed_sync': return o.ok === false ? t('{room} takvim akışı eşitlenemedi', p) : t('{who} {room} takvim akışını eşitledi', p)
    case 'integration.feed_set': return t('{who} {room} için takvim bağlantısı ekledi', p)
    case 'integration.feed_remove': return t('{who} {room} takvim bağlantısını kaldırdı', p)
    case 'integration.room_email': return t('{who} {room} için e-posta adresini ayarladı', p)
    case 'server.start': return t('Sunucu başladı', p)
    case 'server.stop': return t('Sunucu durdu', p)
  }
  return `${w} · ${r.action}`
}

const hint = (d: Record<string, any> | null) =>
  d ? Object.entries(d).filter(([, v]) => v != null && v !== '' && typeof v !== 'object').map(([k, v]) => `${k}: ${typeof v === 'string' ? t(v) : v}`).join(' · ') : ''

function Chart({ s, from, to }: { s: Stats; from?: number; to: number }) {
  const b = s.bucket
  const map = new Map(s.buckets)
  const first = s.buckets[0]?.[0] ?? to
  const start = Math.floor((from ?? first) / b) * b
  const bars: [number, number][] = []
  for (let x = start; x <= to && bars.length < 800; x += b) bars.push([x, map.get(x) ?? 0])
  const max = Math.max(1, ...bars.map((x) => x[1]))
  const w = 100 / Math.max(bars.length, 1)
  const fmt = (x: number) => (b === 3600 ? fmtDateTime(x).slice(0, -3) : fmtDay(x))
  return (
    <svg className="lg-chart" viewBox="0 0 100 40" preserveAspectRatio="none" role="img" aria-label={t('Zaman içinde etkinlik')}>
      {bars.map(([x, n], i) => {
        const h = n ? Math.max((n / max) * 38, 1) : 0.6
        return (
          <rect key={x} x={i * w + w * 0.12} y={40 - h} width={w * 0.76} height={h} rx={0.3} className={n ? '' : 'zero'}>
            <title>{`${fmt(x)}: ${n}`}</title>
          </rect>
        )
      })}
    </svg>
  )
}

export function LogsPage({ data }: { data: Data }) {
  const [f, setF] = useState<Filters>(DEFAULT)
  const [qIn, setQIn] = useState('')
  const [rows, setRows] = useState<Row[]>([])
  const [next, setNext] = useState<number | null>(null)
  const [stats, setStats] = useState<Stats | null>(null)
  const [fresh, setFresh] = useState<Row[]>([])
  const [busy, setBusy] = useState(true)
  const [open, setOpen] = useState<number | null>(null)
  const [copied, setCopied] = useState(false)
  const [, setClock] = useState(0)
  const gen = useRef(0)
  const rowsRef = useRef<Row[]>([])
  rowsRef.current = rows

  const roomName = useCallback((id: unknown) => (id == null || id === '' ? '' : data.rooms.find((r) => String(r.id) === String(id))?.name ?? `#${id}`), [data.rooms])
  const devName = useCallback((id: string) => data.devices.find((x) => x.id === id)?.name ?? id.slice(0, 8), [data.devices])

  // Search box: wait for a pause in typing before querying.
  useEffect(() => {
    const h = setTimeout(() => setF((o) => (o.q === qIn ? o : { ...o, q: qIn })), 300)
    return () => clearTimeout(h)
  }, [qIn])
  useEffect(() => {
    const h = setInterval(() => setClock((c) => c + 1), 30000)
    return () => clearInterval(h)
  }, [])

  const bucketFor = (f: Filters) => {
    const { from, to } = span(f)
    return (to ?? Date.now() / 1000) - (from ?? 0) <= 2 * 86400 && from ? 3600 : 86400
  }

  const fetchPage = (before?: number) => api<Page>(`/api/audit?${params(f, { limit: 50, before, bucket: bucketFor(f) })}`)

  // Filter change: replace everything.
  useEffect(() => {
    const mine = ++gen.current
    setBusy(true)
    setFresh([])
    fetchPage()
      .then((p) => {
        if (mine !== gen.current) return
        setRows(p.items)
        setNext(p.next)
        setStats(p.stats ?? null)
        setOpen(null)
      })
      .catch((e) => data.toast(e.message))
      .finally(() => mine === gen.current && setBusy(false))
  }, [f]) // eslint-disable-line react-hooks/exhaustive-deps

  // Live: new rows wait behind a pill so the list does not jump under the reader.
  const first = useRef(true)
  useEffect(() => {
    if (first.current) {
      first.current = false
      return
    }
    const mine = gen.current
    fetchPage()
      .then((p) => {
        if (mine !== gen.current) return
        if (p.stats) setStats(p.stats)
        const top = rowsRef.current[0]?.id ?? 0
        setFresh(p.items.filter((x) => x.id > top))
      })
      .catch(() => {})
  }, [data.tick]) // eslint-disable-line react-hooks/exhaustive-deps

  const more = () => {
    if (next == null || busy) return
    const mine = ++gen.current
    setBusy(true)
    fetchPage(next)
      .then((p) => {
        if (mine !== gen.current) return
        setRows((old) => [...old, ...p.items.filter((x) => !old.some((o) => o.id === x.id))])
        setNext(p.next)
      })
      .catch((e) => data.toast(e.message))
      .finally(() => mine === gen.current && setBusy(false))
  }

  const showFresh = () => {
    setRows((old) => [...fresh, ...old])
    setFresh([])
  }

  const set = (p: Partial<Filters>) => setF((o) => ({ ...o, ...p }))
  const copy = (r: Row) => {
    navigator.clipboard?.writeText(JSON.stringify({ ...r, detail: parse(r.detail) }, null, 2)).then(() => {
      setCopied(true)
      setTimeout(() => setCopied(false), 1500)
    })
  }

  const days = useMemo(() => {
    const g: { key: string; ts: number; rows: Row[] }[] = []
    for (const r of rows) {
      const k = dayKey(r.ts)
      if (g[g.length - 1]?.key !== k) g.push({ key: k, ts: r.ts, rows: [] })
      g[g.length - 1].rows.push(r)
    }
    return g
  }, [rows])

  const { from } = span(f)
  const nowS = Math.floor(Date.now() / 1000)
  const opts = (list: Pair[] | undefined, cur: string, label?: (v: string) => string) => {
    const l = list ?? []
    return (l.some((x) => x[0] === cur) || !cur ? l : [[cur, 0] as Pair, ...l]).map(([v, n]) => (
      <option key={v} value={v}>{`${label ? label(v) : v} (${n})`}</option>
    ))
  }
  const filtered = f.category || f.actor || f.action || f.ip || f.level || f.q

  return (
    <main className="main lg">
      <header className="toolbar">
        <div>
          <h1>{t('Kayıtlar')}</h1>
          <p className="muted">{t('Kim, ne zaman, nereden, ne yaptı. 90 gün saklanır.')}</p>
        </div>
        <div className="toolbar-actions">
          <a className="btn" href={`/api/audit/export?${params(f, { format: 'csv' })}`} download>
            <Download size={14} /> {t('CSV indir')}
          </a>
        </div>
      </header>
      <div className="content">
        <div className="lg-tiles">
          {([
            [t('Olay'), stats?.total, '', 'info'],
            [t('Kişi'), stats?.people, '', 'info'],
            [t('Başarısız giriş'), stats?.failed_logins, 'auth.login_failed', 'warn'],
            [t('Ekran hatası'), stats?.screen_errors, 'device.error', 'error'],
          ] as [string, number | undefined, string, string][]).map(([label, n, act, lv]) => (
            <button key={label} className={`lg-tile ${n && act ? lv : ''}`} disabled={!act} onClick={() => set({ action: f.action === act ? '' : act })}>
              <b>{n ?? '–'}</b>
              <span>{label}</span>
            </button>
          ))}
          <div className="lg-tile chart">{stats ? <Chart s={stats} from={from} to={nowS} /> : <div className="lg-skel" style={{ height: 40 }} />}</div>
        </div>

        <div className="lg-bar">
          <div className="segmented">
            {RANGES.map(([k, label]) => (
              <button key={k} className={f.range === k ? 'on' : ''} onClick={() => set({ range: k })}>{t(label)}</button>
            ))}
            <button className={f.range === 'custom' ? 'on' : ''} onClick={() => set({ range: 'custom' })}>{t('Özel')}</button>
          </div>
          {f.range === 'custom' && (
            <span className="lg-dates">
              <input type="date" value={f.from} max={f.to || undefined} onChange={(e) => set({ from: e.target.value })} aria-label={t('Başlangıç')} />
              –
              <input type="date" value={f.to} min={f.from || undefined} onChange={(e) => set({ to: e.target.value })} aria-label={t('Bitiş')} />
            </span>
          )}
          <div className="segmented">
            {LEVELS.map(([k, label]) => (
              <button key={k} className={f.level === k ? 'on' : ''} onClick={() => set({ level: k })}>{t(label)}</button>
            ))}
          </div>
          <input className="lg-search" type="search" placeholder={t('Ara: kişi, işlem, oda, ayrıntı…')} value={qIn} onChange={(e) => setQIn(e.target.value)} />
        </div>

        <div className="lg-cats">
          <button className={`lg-cat ${f.category === '' ? 'on' : ''}`} onClick={() => set({ category: '' })}>{t('Tümü')}</button>
          {CATS.map(([k, label, Icon]) => (
            <button key={k} className={`lg-cat c-${k} ${f.category === k ? 'on' : ''}`} onClick={() => set({ category: f.category === k ? '' : k })}>
              <Icon size={13} /> {t(label)} <em>{stats?.categories[k] ?? 0}</em>
            </button>
          ))}
        </div>

        <div className="lg-bar">
          <select value={f.actor} onChange={(e) => set({ actor: e.target.value })} aria-label={t('Kişi')}>
            <option value="">{t('Tüm kişiler')}</option>
            {opts(stats?.actors, f.actor, who)}
          </select>
          <select value={f.action} onChange={(e) => set({ action: e.target.value })} aria-label={t('İşlem')}>
            <option value="">{t('Tüm işlemler')}</option>
            {opts(stats?.actions, f.action)}
          </select>
          <select value={f.ip} onChange={(e) => set({ ip: e.target.value })} aria-label="IP">
            <option value="">{t('Tüm IP adresleri')}</option>
            {opts(stats?.ips, f.ip)}
          </select>
          {filtered ? (
            <button className="btn small" onClick={() => { setQIn(''); setF({ ...DEFAULT, range: f.range, from: f.from, to: f.to }) }}>{t('Filtreleri temizle')}</button>
          ) : null}
        </div>

        {fresh.length > 0 && (
          <button className="lg-new" onClick={showFresh}>{t('{n} yeni kayıt', { n: fresh.length })}</button>
        )}

        {busy && rows.length === 0 ? (
          <div className="group lg-list">
            {[0, 1, 2, 3, 4, 5].map((i) => (
              <div key={i} className="lg-row">
                <i className="lg-skel round" />
                <span className="lg-skel" style={{ height: 14, width: `${70 - i * 6}%` }} />
              </div>
            ))}
          </div>
        ) : rows.length === 0 ? (
          <div className="group lg-empty">
            <ShieldAlert size={28} />
            <b>{t('Kayıt yok.')}</b>
            <span className="muted">{filtered ? t('Bu filtrelere uyan kayıt bulunamadı.') : t('Seçilen dönemde kayıt yok.')}</span>
          </div>
        ) : (
          days.map((g) => (
            <section key={g.key} className="lg-day">
              <h3>{dayLabel(g.ts)} <small>{g.rows.length}</small></h3>
              <div className="group lg-list">
                {g.rows.map((r) => {
                  const d = parse(r.detail)
                  const cat = catOf(r.action)
                  const Icon = CATS.find((c) => c[0] === cat)![2]
                  const lv = levelOf(r.action)
                  const isOpen = open === r.id
                  return (
                    <div key={r.id} className={`lg-item ${lv}`}>
                      <button className="lg-row" aria-expanded={isOpen} onClick={() => setOpen(isOpen ? null : r.id)}>
                        <i className={`lg-ico c-${cat} ${lv}`}><Icon size={15} /></i>
                        <span className="lg-main">
                          <b>{sentence(r, d, roomName, devName)}</b>
                          <small className="muted">{hint(d)}</small>
                        </span>
                        <span className="lg-meta">
                          <span className="lg-who" title={r.actor}>
                            <i style={{ background: `hsl(${hue(r.actor)} 55% 45%)` }}>{initials(who(r.actor))}</i>
                            {who(r.actor)}
                          </span>
                          {r.ip && <code className="lg-ip">{r.ip}</code>}
                          <time title={fmtDateTime(r.ts)}>{rel(r.ts)}</time>
                        </span>
                      </button>
                      {isOpen && (
                        <div className="lg-detail">
                          <dl>
                            <dt>{t('İşlem')}</dt><dd><code>{r.action}</code></dd>
                            <dt>{t('Zaman')}</dt><dd>{fmtDateTime(r.ts)}</dd>
                            <dt>{t('Kullanıcı')}</dt><dd>{r.actor}</dd>
                            {r.ip && (<><dt>IP</dt><dd>{r.ip}</dd></>)}
                            {r.target && (<><dt>{t('Hedef')}</dt><dd>{r.target}</dd></>)}
                          </dl>
                          {d && <pre>{JSON.stringify(d, null, 2)}</pre>}
                          <button className="btn small" onClick={() => copy(r)}>
                            {copied ? <Check size={13} /> : <Copy size={13} />} {copied ? t('Kopyalandı') : t('Kopyala')}
                          </button>
                        </div>
                      )}
                    </div>
                  )
                })}
              </div>
            </section>
          ))
        )}
        {next != null && rows.length > 0 && (
          <button className="btn lg-more" disabled={busy} onClick={more}>{t('Daha fazla')}</button>
        )}
      </div>
    </main>
  )
}
