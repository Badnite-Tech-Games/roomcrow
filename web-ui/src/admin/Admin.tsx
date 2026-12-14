import { useCallback, useEffect, useRef, useState } from 'react'
import { Activity, ArrowRight, CalendarDays, DoorOpen, Lock, LogOut, MonitorSmartphone, ScrollText, Settings2 } from 'lucide-react'
import { api, ApiError, wsUrl, type DeviceRow, type Look, type Pending, type Room } from '../api'
import { AppearanceEditor } from './Appearance'
import { getLang, setLang, t, type Lang } from '../i18n'
import { DevicesPage } from './Devices'
import { HealthPage, issues } from './Health'
import { LogsPage } from './Logs'
import { RoomsPage } from './Rooms'
import { SchedulePage } from './Schedule'

type Auth = { setup_needed: boolean; logged_in: boolean }
type Info = { version: string; tls: boolean; pin: string | null; company: string | null; logo: number | null }

// The company's own name and logo replace Roomcrow's in the panel; "About" always names the maker.
function Brand({ info, className }: { info: Info | null; className?: string }) {
  // A company logo gets a light chip: most are drawn for white paper, and the panel can be dark.
  if (info?.logo) return <img src={`/api/branding/logo?v=${info.logo}`} className={`${className ?? ''} custom-logo`} alt="" />
  return <img src="/icon.svg" className={className} alt="" />
}
const brandName = (info: Info | null) => info?.company || 'Roomcrow'

export default function Admin() {
  const [auth, setAuth] = useState<Auth | null>(null)
  const check = useCallback(() => api<Auth>('/api/auth/status').then(setAuth), [])
  const [info, setInfo] = useState<Info | null>(null)
  const loadInfo = useCallback(() => api<Info>('/api/info').then(setInfo).catch(() => {}), [])
  useEffect(() => {
    loadInfo()
  }, [loadInfo])
  useEffect(() => {
    document.title = brandName(info)
  }, [info])

  const [down, setDown] = useState(false)
  const retry = useCallback(() => {
    setDown(false)
    check().catch(() => setDown(true))
  }, [check])
  useEffect(retry, [retry])

  if (down)
    return (
      <div className="auth-bg">
        <div className="auth-card">
          <h1>{t('Sunucuya ulaşılamıyor')}</h1>
          <button className="btn primary wide" onClick={retry}>
            {t('Yeniden dene')}
          </button>
        </div>
      </div>
    )
  if (!auth) return null
  if (!auth.logged_in) return <AuthScreen setup={auth.setup_needed} onDone={check} info={info} />
  return <Shell onLogout={() => api('/api/auth/logout', { body: {} }).then(check)} onAuthLost={check} info={info} onBrand={loadInfo} />
}

function AuthScreen({ setup, onDone, info }: { setup: boolean; onDone: () => void; info: Info | null }) {
  // The Windows installer opens the panel as /#setup=CODE; the fragment never leaves the browser.
  const [prefilled] = useState(() => (/^#setup=([A-Za-z0-9]{8})$/.exec(location.hash) ?? [])[1] ?? '')
  const [code, setCode] = useState(prefilled)
  const codeNeeded = !prefilled
  const [pw, setPw] = useState('')
  const [pw2, setPw2] = useState('')
  const [err, setErr] = useState('')
  const [shake, setShake] = useState(false)
  const [busy, setBusy] = useState(false)

  const submit = async (e: React.FormEvent) => {
    e.preventDefault()
    if (setup && pw !== pw2) return setErr(t('Şifreler eşleşmiyor'))
    setBusy(true)
    setErr('')
    try {
      await api(setup ? '/api/auth/setup' : '/api/auth/login', { body: setup ? { code, password: pw } : { password: pw } })
      if (prefilled) history.replaceState(null, '', location.pathname)
      onDone()
    } catch (e) {
      setErr(e instanceof ApiError ? e.message : t('Sunucuya ulaşılamadı'))
      setShake(true)
      setPw('')
      setPw2('')
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="auth-bg">
      <form className={`auth-card${shake ? ' shake' : ''}`} onSubmit={submit} onAnimationEnd={() => setShake(false)}>
        <Brand info={info} className="auth-icon" />
        <h1>{setup ? t('Hoş geldiniz') : brandName(info)}</h1>
        <p className="muted">
          {setup ? (codeNeeded ? t('Sunucu konsolundaki kurulum kodunu girin ve bir yönetici şifresi belirleyin.') : t('Yönetici şifresi belirleyin. Başka bir şey gerekmez.')) : t('Devam etmek için yönetici şifresini girin.')}
        </p>
        {setup && codeNeeded && (
          <input className="field mono" placeholder={t('Kurulum kodu')} value={code} onChange={(e) => setCode(e.target.value)} autoFocus maxLength={8} />
        )}
        <div className="field-wrap">
          <input
            className="field"
            type="password"
            placeholder={setup ? t('Yeni şifre (en az 8 karakter)') : t('Şifre')}
            value={pw}
            onChange={(e) => setPw(e.target.value)}
            autoFocus={!setup || !codeNeeded}
            autoComplete={setup ? 'new-password' : 'current-password'}
          />
          {!setup && (
            <button className="field-go" disabled={!pw || busy} aria-label={t('Giriş yap')}>
              <ArrowRight size={16} strokeWidth={2.5} />
            </button>
          )}
        </div>
        {setup && (
          <>
            <input className="field" type="password" placeholder={t('Şifre tekrar')} value={pw2} onChange={(e) => setPw2(e.target.value)} autoComplete="new-password" />
            <button className="btn primary wide" disabled={busy || !code || pw.length < 8}>
              {t('Devam')}
            </button>
          </>
        )}
        <div className="auth-err" role="alert">
          {err}
        </div>
      </form>
    </div>
  )
}

export type Page = 'health' | 'schedule' | 'devices' | 'rooms' | 'logs' | 'settings'

export type Data = {
  rooms: Room[]
  devices: DeviceRow[]
  pending: Pending[]
  tick: number
  reload: () => void
  toast: (msg: string) => void
}

function Shell({ onLogout, onAuthLost, info, onBrand }: { onLogout: () => void; onAuthLost: () => void; info: Info | null; onBrand: () => void }) {
  const [page, setPage] = useState<Page>(() => (location.pathname === '/pair' ? 'devices' : 'health'))
  const [focus, setFocus] = useState<string | null>(null)
  const [rooms, setRooms] = useState<Room[]>([])
  const [devices, setDevices] = useState<DeviceRow[]>([])
  const [pending, setPending] = useState<Pending[]>([])
  const [tick, setTick] = useState(0)
  const [toastMsg, setToastMsg] = useState<string | null>(null)
  const [live, setLive] = useState(false)
  // /pair?code=123456 arrives from a phone scanning the door QR.
  const [pairCode] = useState(() => (location.pathname === '/pair' ? new URLSearchParams(location.search).get('code') ?? '' : null))

  const reload = useCallback(() => {
    // Expired session: fall back to the login screen instead of a frozen panel.
    const lost = (e: unknown) => e instanceof ApiError && e.status === 401 && onAuthLost()
    api<Room[]>('/api/rooms').then(setRooms).catch(lost)
    api<DeviceRow[]>('/api/devices').then(setDevices).catch(lost)
    api<Pending[]>('/api/pending').then(setPending).catch(lost)
    setTick((t) => t + 1)
  }, [onAuthLost])

  const toastTimer = useRef<number | undefined>(undefined)
  const toast = useCallback((m: string) => {
    setToastMsg(m)
    clearTimeout(toastTimer.current)
    toastTimer.current = window.setTimeout(() => setToastMsg(null), 3000)
  }, [])

  useEffect(() => {
    reload()
    if (pairCode !== null) history.replaceState(null, '', '/')
    let ws: WebSocket
    let closed = false
    let debounce: number
    let retry: number
    const connect = () => {
      ws = new WebSocket(wsUrl('/ws/admin'))
      ws.onopen = () => {
        setLive(true)
        reload() // catch up on anything missed while disconnected
      }
      ws.onmessage = () => {
        clearTimeout(debounce)
        debounce = window.setTimeout(reload, 150)
      }
      ws.onclose = () => {
        setLive(false)
        if (!closed) retry = window.setTimeout(connect, 3000)
      }
    }
    connect()
    return () => {
      closed = true
      clearTimeout(retry)
      clearTimeout(debounce)
      ws.close()
    }
  }, [reload, pairCode])

  const data: Data = { rooms, devices, pending, tick, reload, toast }
  const online = devices.filter((d) => d.online).length
  const attention = devices.filter((d) => issues(d).length > 0).length
  const nav: [Page, string, React.ReactNode, string?][] = [
    ['health', t('Durum'), <Activity size={16} />, attention ? String(attention) : undefined],
    ['schedule', t('Program'), <CalendarDays size={16} />],
    ['devices', t('Ekranlar'), <MonitorSmartphone size={16} />, pending.length ? `${online}/${devices.length} +${pending.length}` : `${online}/${devices.length}`],
    ['rooms', t('Odalar'), <DoorOpen size={16} />, String(rooms.length)],
    ['logs', t('Kayıtlar'), <ScrollText size={16} />],
    ['settings', t('Ayarlar'), <Settings2 size={16} />],
  ]

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <Brand info={info} />
          <span>{brandName(info)}</span>
        </div>
        <nav>
          {nav.map(([id, label, icon, badge]) => (
            <button key={id} className={`nav-item${page === id ? ' active' : ''}`} onClick={() => setPage(id)}>
              {icon}
              <span>{label}</span>
              {badge && <em>{badge}</em>}
            </button>
          ))}
        </nav>
        <div className={`live-dot${live ? ' on' : ''}`}>{live ? t('Canlı bağlantı') : t('Yeniden bağlanıyor…')}</div>
      </aside>

      {page === 'health' && (
        <HealthPage
          data={data}
          onOpen={(id) => {
            setFocus(id)
            setPage('devices')
          }}
          onGo={setPage}
        />
      )}
      {page === 'schedule' && <SchedulePage data={data} />}
      {page === 'devices' && <DevicesPage key={focus ?? ''} data={data} initialPairCode={pairCode} initialSelected={focus} />}
      {page === 'logs' && <LogsPage data={data} />}
      {page === 'rooms' && <RoomsPage data={data} />}
      {page === 'settings' && <SettingsPage onLogout={onLogout} toast={toast} info={info} onBrand={onBrand} />}

      {toastMsg && <div className="toast">{toastMsg}</div>}
    </div>
  )
}

type Settings = { company: string | null; city: string | null; logo: number | null; logo_mono: boolean; display_lang: Lang; weather: { temp: number } | null }

function SettingsPage({ onLogout, toast, info, onBrand }: { onLogout: () => void; toast: (m: string) => void; info: Info | null; onBrand: () => void }) {
  const [cfg, setCfg] = useState<Settings | null>(null)
  const [look, setLook] = useState<Look | null>(null)
  const [company, setCompany] = useState('')
  const [city, setCity] = useState('')
  const fileRef = useRef<HTMLInputElement>(null)

  const apply = (c: Settings) => {
    if (cfg && (c.company !== cfg.company || c.logo !== cfg.logo)) onBrand()
    setCfg(c)
    setCompany(c.company ?? '')
    setCity(c.city ?? '')
  }
  useEffect(() => {
    api<Settings>('/api/settings').then(apply).catch((e) => toast(e.message))
    api<Look>('/api/look').then(setLook).catch((e) => toast(e.message))
  }, [])

  // shortcut: sends every field, so two changes within one round trip can undo each other; fine for one admin.
  const save = (patch: Partial<{ company: string; city: string; logo_mono: boolean; display_lang: Lang }>) =>
    api<Settings>('/api/settings', {
      method: 'PUT',
      body: { company, city, logo_mono: cfg?.logo_mono ?? true, display_lang: cfg?.display_lang ?? 'tr', ...patch },
    })
      .then(apply)
      .catch((e) => {
        toast(e.message)
        if (cfg) apply(cfg)
      })

  const upload = async (f: File) => {
    const r = await fetch('/api/branding/logo', { method: 'PUT', headers: { 'Content-Type': f.type }, body: f })
    const d = await r.json().catch(() => ({}))
    if (!r.ok) return toast(t(d.error ?? 'Yüklenemedi'))
    setCfg((c) => c && { ...c, logo: d.logo })
    onBrand()
  }

  const blurSave = (value: string, saved: string | null | undefined, key: 'company' | 'city') => {
    if (value.trim() !== (saved ?? '')) save({ [key]: value })
  }

  return (
    <main className="main">
      <header className="toolbar">
        <h1>{t('Ayarlar')}</h1>
      </header>
      <div className="content narrow">
        <h2 className="group-title">{t('Dil')}</h2>
        <div className="group">
          <label className="row">
            <span>{t('Panel')}</span>
            <select
              className="popup"
              value={getLang()}
              onChange={(e) => {
                setLang(e.target.value as Lang, true)
                location.reload()
              }}
            >
              <option value="tr">Türkçe</option>
              <option value="en">English</option>
            </select>
          </label>
          <label className="row">
            <span>{t('Kapı ekranları')}</span>
            <select className="popup" value={cfg?.display_lang ?? 'tr'} disabled={!cfg} onChange={(e) => save({ display_lang: e.target.value as Lang })}>
              <option value="tr">Türkçe</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
        <p className="group-foot">{t('Panel dili bu tarayıcıda saklanır. Kapı ekranları dili hemen alır.')}</p>

        <h2 className="group-title">{t('Görünüm')}</h2>
        <div className="group">
          <label className="row">
            <span>{t('Şirket adı')}</span>
            <input
              className="inline-input"
              placeholder={t('İsteğe bağlı')}
              value={company}
              onChange={(e) => setCompany(e.target.value)}
              onBlur={() => blurSave(company, cfg?.company, 'company')}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
            />
          </label>
          <div className="row">
            <span>Logo</span>
            {cfg?.logo && (
              <span className="logo-preview">
                <img className={cfg.logo_mono ? 'mono' : ''} src={`/api/branding/logo?v=${cfg.logo}`} alt="" />
              </span>
            )}
            <input
              ref={fileRef}
              type="file"
              hidden
              accept="image/png,image/jpeg,image/webp,image/svg+xml"
              onChange={(e) => {
                const f = e.target.files?.[0]
                if (f) upload(f).catch(() => toast(t('Yüklenemedi')))
                e.target.value = ''
              }}
            />
            {cfg?.logo && (
              <button
                className="btn small"
                onClick={() =>
                  api('/api/branding/logo', { method: 'DELETE' })
                    .then(() => {
                      setCfg((c) => c && { ...c, logo: null })
                      onBrand()
                    })
                    .catch((e) => toast(e.message))
                }
              >
                {t('Kaldır')}
              </button>
            )}
            <button className="btn small" onClick={() => fileRef.current?.click()}>
              {cfg?.logo ? t('Değiştir') : t('Yükle')}
            </button>
          </div>
          <label className="row">
            <span>{t('Logoyu beyaz göster')}</span>
            <input type="checkbox" className="switch" checked={cfg?.logo_mono ?? true} onChange={(e) => save({ logo_mono: e.target.checked })} />
          </label>
        </div>
        <p className="group-foot">{t('Şirket adı ve logo, ekranların üst şeridinde ve yönetim panelinde Roomcrow yerine görünür. Beyaz gösterim yalnız ekranlarda uygulanır, renkli zeminde en iyi sonucu verir.')}</p>

        <h2 className="group-title">{t('Kapı ekranı görünümü')}</h2>
        {look && cfg && (
          <AppearanceEditor
            value={look}
            toast={toast}
            branding={{ company: cfg.company, logo: cfg.logo, logo_mono: cfg.logo_mono, weather: null }}
            onSave={(l) => api<Look>('/api/look', { method: 'PUT', body: l }).catch((e) => toast(e.message))}
          />
        )}
        <p className="group-foot">{t('Tüm odalar için geçerlidir. Bir odaya kendi görünümünü Odalar sayfasından verebilirsiniz.')}</p>

        <h2 className="group-title">{t('Hava durumu')}</h2>
        <div className="group">
          <label className="row">
            <span>{t('Şehir')}</span>
            <input
              className="inline-input"
              placeholder={t('Kapalı')}
              value={city}
              onChange={(e) => setCity(e.target.value)}
              onBlur={() => blurSave(city, cfg?.city, 'city')}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
            />
          </label>
          {cfg?.city && (
            <div className="row">
              <span>{t('Şu an')}</span>
              <span className="muted">{cfg.weather ? `${cfg.weather.temp}°` : t('Veri bekleniyor…')}</span>
            </div>
          )}
        </div>
        <p className="group-foot">{t("Veri Open-Meteo'dan 15 dakikada bir alınır. Sunucunun internete çıkışı yoksa ekranda gösterilmez.")}</p>

        <h2 className="group-title">{t('Bağlantı güvenliği')}</h2>
        <div className="group">
          <div className="row">
            <span>
              <Lock size={15} /> {t('Şifreleme')}
            </span>
            <span className={info?.tls ? 'ok-text' : 'danger-text'}>
              {info ? (info.tls ? (info.pin ? t('TLS · kendinden imzalı sertifika') : t('TLS · kurum sertifikası')) : t('KAPALI')) : '—'}
            </span>
          </div>
          {info?.pin && (
            <div className="row stack">
              <span>{t('Sertifika parmak izi (SPKI)')}</span>
              <code className="pin" onClick={() => navigator.clipboard?.writeText(info.pin!).then(() => toast(t('Kopyalandı')))}>
                {info.pin}
              </code>
            </div>
          )}
        </div>
        <p className="group-foot">
          {t(
            "Ekranlar bu parmak izini mDNS üzerinden alıp sabitler; Linux kiosk Chromium'u --ignore-certificate-errors-spki-list ile açar. Tarayıcıların uyarı göstermemesi için kurum sertifikanızı --tls-cert ve --tls-key ile verebilirsiniz.",
          )}
        </p>

        <h2 className="group-title">{t('Sunucu')}</h2>
        <div className="group">
          <div className="row">
            <span>{t('Sürüm')}</span>
            <span className="muted">{info?.version ?? '—'}</span>
          </div>
          <div className="row">
            <span>{t('Adres')}</span>
            <span className="muted mono">{location.host}</span>
          </div>
          <div className="row">
            <span>{t('Ekran adresi')}</span>
            <span className="muted mono">{location.origin}/display</span>
          </div>
        </div>
        <p className="group-foot">{t('Ekranlar sunucuyu yerel ağda _roomcrow._tcp ile kendiliğinden bulur.')}</p>

        <h2 className="group-title">{t('Hakkında')}</h2>
        <div className="group about">
          <div className="row stack">
            <span>
              <img src="/icon.svg" alt="" /> <b>Roomcrow</b> {info?.version ?? ''}
            </span>
            <span className="muted">{t('Toplantı odası kapı ekranları. Ücretsiz ve açık kaynak, MIT lisansı.')}</span>
          </div>
          <a className="row button" href="https://badnite.tech" target="_blank" rel="noopener noreferrer">
            <span>{t('Geliştiren')}</span>
            <img className="maker" src="/badnite-tech.svg" alt="Badnite Tech" />
          </a>
          <a className="row button" href="https://github.com/Badnite-Tech-Games/roomcrow" target="_blank" rel="noopener noreferrer">
            <span>{t('Kaynak kodu ve sürümler')}</span>
            <span className="muted">GitHub</span>
          </a>
        </div>

        <div className="group">
          <button className="row button danger" onClick={onLogout}>
            <LogOut size={16} /> {t('Oturumu kapat')}
          </button>
        </div>
      </div>
    </main>
  )
}
