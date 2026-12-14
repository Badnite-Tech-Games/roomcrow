import { useCallback, useEffect, useRef, useState } from 'react'
import { api, fmtDateTime } from '../api'
import { t } from '../i18n'
import type { Data } from './Admin'

type Row = { id: number; ts: number; actor: string; ip: string | null; action: string; target: string | null; detail: string | null }

const LABELS: Record<string, string> = {
  'auth.login': 'Giriş yapıldı',
  'auth.login_failed': 'Hatalı şifre',
  'auth.logout': 'Çıkış yapıldı',
  'auth.setup': 'İlk kurulum tamamlandı',
  'auth.setup_failed': 'Hatalı kurulum kodu',
  'security.blocked': 'İzinsiz ağdan erişim engellendi',
  'security.rate_limited': 'Hız sınırı aşıldı',
  'security.device_auth_failed': 'Geçersiz ekran kimliği',
  'device.register': 'Yeni ekran kaydoldu',
  'device.pair': 'Ekran eşleştirildi',
  'device.pair_failed': 'Hatalı eşleştirme kodu',
  'device.update': 'Ekran ayarı değişti',
  'device.unpair': 'Eşleştirme kaldırıldı',
  'device.connect': 'Ekran bağlandı',
  'device.disconnect': 'Ekran ayrıldı',
  'device.error': 'Ekranda hata',
  'command.send': 'Komut gönderildi',
  'event.create': 'Toplantı eklendi',
  'event.update': 'Toplantı güncellendi',
  'event.delete': 'Toplantı silindi',
  'event.book': 'Kapıdan rezervasyon',
  'event.end_early': 'Toplantı erken bitirildi',
  'room.create': 'Oda eklendi',
  'room.update': 'Oda güncellendi',
  'room.delete': 'Oda silindi',
  'settings.update': 'Ayarlar değişti',
  'settings.logo_update': 'Logo yüklendi',
  'settings.logo_delete': 'Logo kaldırıldı',
  'settings.look': 'Görünüm değişti',
  'settings.image': 'Görsel yüklendi',
  'server.start': 'Sunucu başladı',
  'server.stop': 'Sunucu durdu',
}

const FILTERS: [string, string][] = [
  ['', 'Tümü'],
  ['security.', 'Güvenlik'],
  ['auth.', 'Oturum'],
  ['device.', 'Ekranlar'],
  ['command.', 'Komutlar'],
  ['event.', 'Takvim'],
  ['settings.', 'Ayarlar'],
]

const KEYS: Record<string, string> = {
  name: 'ad', room: 'oda', room_id: 'oda', title: 'başlık', capacity: 'kapasite', minutes: 'dakika',
  starts_at: 'başlangıç', ends_at: 'bitiş', reason: 'neden', seconds: 'süre (sn)', cmd: 'komut', arg: 'değer',
  targets: 'hedef', delivered: 'ulaşan', platform: 'platform', error: 'hata', company: 'şirket', city: 'şehir',
  logo_mono: 'beyaz logo', display_lang: 'ekran dili', own: 'kendi', type: 'tür', bytes: 'bayt', endpoint: 'uç nokta', version: 'sürüm', tls: 'TLS', allow: 'izinli ağlar',
}
const value = (k: string, v: unknown) =>
  (k === 'starts_at' || k === 'ends_at') && typeof v === 'number' ? fmtDateTime(v) : typeof v === 'boolean' ? (v ? t('evet') : t('hayır')) : typeof v === 'object' ? JSON.stringify(v) : String(v)

const level = (a: string) => (/failed|blocked|rate_limited|error/.test(a) ? 'bad' : /disconnect|unpair|delete|stop/.test(a) ? 'warn' : 'ok')

function summary(r: Row) {
  if (!r.detail) return ''
  try {
    const d = JSON.parse(r.detail)
    return Object.entries(d)
      .filter(([, v]) => v != null && v !== '')
      .map(([k, v]) => `${KEYS[k] ? t(KEYS[k]) : k}: ${k === 'reason' && typeof v === 'string' ? t(v) : value(k, v)}`)
      .join(' · ')
  } catch {
    return r.detail
  }
}

export function LogsPage({ data }: { data: Data }) {
  const [kind, setKind] = useState('')
  const [rows, setRows] = useState<Row[]>([])
  const [more, setMore] = useState(false)
  const [busy, setBusy] = useState(false)
  // Answers for an old filter or an older refresh are dropped.
  const gen = useRef(0)

  const load = useCallback(
    (before?: number) => {
      const mine = ++gen.current
      setBusy(true)
      api<Row[]>(`/api/audit?kind=${encodeURIComponent(kind)}${before ? `&before=${before}` : ''}`)
        .then((r) => {
          if (mine !== gen.current) return
          setRows((old) => (before ? [...old, ...r.filter((x) => !old.some((o) => o.id === x.id))] : r))
          setMore(r.length === 100)
        })
        .catch((e) => data.toast(e.message))
        .finally(() => mine === gen.current && setBusy(false))
    },
    [kind, data],
  )
  useEffect(() => {
    setRows([])
    load()
  }, [kind]) // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    // Live refresh only on the first page; paging through history is not reset under the reader.
    if (rows.length <= 100) load()
  }, [data.tick]) // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>{t('Kayıtlar')}</h1>
          <p className="muted">{t('Kim, ne zaman, nereden, ne yaptı. 90 gün saklanır.')}</p>
        </div>
        <div className="segmented" role="tablist">
          {FILTERS.map(([k, label]) => (
            <button key={k} role="tab" aria-selected={kind === k} className={kind === k ? 'on' : ''} onClick={() => setKind(k)}>
              {t(label)}
            </button>
          ))}
        </div>
      </header>
      <div className="content">
        <div className="group log-list">
          {rows.length === 0 && <div className="row muted">{t('Kayıt yok.')}</div>}
          {rows.map((r) => (
            <div key={r.id} className="row log-row">
              <i className={`log-dot ${level(r.action)}`} />
              <span className="log-time">{fmtDateTime(r.ts)}</span>
              <span className="log-main">
                <b>{LABELS[r.action] ? t(LABELS[r.action]) : r.action}</b>
                <small className="muted">{summary(r)}</small>
              </span>
              <span className="log-who">
                {r.actor.startsWith('ekran:') ? `${t('Ekran')}: ${r.actor.slice(6)}` : t(r.actor)}
                <small className="muted mono">{r.ip ?? ''}</small>
              </span>
            </div>
          ))}
        </div>
        {more && (
          <button className="btn" disabled={busy} onClick={() => load(rows[rows.length - 1]?.id)}>
            {t('Daha fazla')}
          </button>
        )}
      </div>
    </main>
  )
}
