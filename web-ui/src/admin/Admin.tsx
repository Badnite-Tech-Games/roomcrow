import { useCallback, useEffect, useRef, useState } from 'react'
import { Activity, ArrowRight, Plug, CalendarDays, KeyRound, Users, DoorOpen, Lock, LogOut, MonitorSmartphone, ScrollText, Settings2 } from 'lucide-react'
import { api, ApiError, wsUrl, type DeviceRow, type Look, type Pending, type Room } from '../api'
import { AppearanceEditor } from './Appearance'
import { getLang, setLang, t, type Lang } from '../i18n'
import { DevicesPage } from './Devices'
import { HealthPage, issues } from './Health'
import { IntegrationsPage } from './Integrations'
import { LogsPage } from './Logs'
import { RoomsPage } from './Rooms'
import { SettingsPage } from './SettingsPage'
import { SchedulePage } from './Schedule'
import { PwInput } from './PwInput'
import { PasswordSheet, roleName, UsersPage } from './Users'
import { setCustom } from '../presets'

type Auth = { setup_needed: boolean; logged_in: boolean }
export type Me = { id: number; username: string; display_name: string | null; role: string; perms: string[] }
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
  const check = useCallback(
    () =>
      api<Auth>('/api/auth/status').then(async (a) => {
        setMe(a.logged_in ? await api<Me>('/api/auth/me').catch(() => null) : null)
        setAuth(a)
      }),
    [],
  )
  const [info, setInfo] = useState<Info | null>(null)
  const [me, setMe] = useState<Me | null>(null)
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
      <div className="auth-lang"><LangSwitch /></div>
        <div className="auth-card">
          <h1>{t('Sunucuya ulaşılamıyor')}</h1>
          <button className="btn primary wide" onClick={retry}>
            {t('Yeniden dene')}
          </button>
        </div>
      </div>
    )
  if (!auth) return null
  if (auth.logged_in && !me) return null
  if (!auth.logged_in) return <AuthScreen setup={auth.setup_needed} onDone={check} info={info} />
  return <Shell me={me!} onLogout={() => api('/api/auth/logout', { body: {} }).then(check)} onAuthLost={check} info={info} onBrand={loadInfo} />
}

/** TR/EN switch shown on every screen; reloads so every string re-renders. */
export function LangSwitch() {
  return (
    <div className="lang-switch" role="group" aria-label="Language">
      {(['tr', 'en'] as Lang[]).map((l) => (
        <button
          key={l}
          className={getLang() === l ? 'on' : ''}
          onClick={() => {
            if (getLang() === l) return
            setLang(l, true)
            location.reload()
          }}
        >
          {l.toUpperCase()}
        </button>
      ))}
    </div>
  )
}

function AuthScreen({ setup, onDone, info }: { setup: boolean; onDone: () => void; info: Info | null }) {
  // The Windows installer opens the panel as /#setup=CODE; the fragment never leaves the browser.
  const [prefilled] = useState(() => (/^#setup=([A-Za-z0-9]{8})$/.exec(location.hash) ?? [])[1] ?? '')
  const [code, setCode] = useState(prefilled)
  const [user, setUser] = useState(() => localStorage.getItem('rc_user') ?? '')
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
      await api(setup ? '/api/auth/setup' : '/api/auth/login', { body: setup ? { code, password: pw, username: user || undefined } : { password: pw, username: user || undefined } })
      if (user) localStorage.setItem('rc_user', user)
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
      <div className="auth-lang"><LangSwitch /></div>
      <form className={`auth-card${shake ? ' shake' : ''}`} onSubmit={submit} onAnimationEnd={() => setShake(false)}>
        <Brand info={info} className="auth-icon" />
        <h1>{setup ? t('Hoş geldiniz') : brandName(info)}</h1>
        <p className="muted">
          {setup ? (codeNeeded ? t('Sunucu konsolundaki kurulum kodunu girin ve bir yönetici şifresi belirleyin.') : t('Başlamak için bir yönetici şifresi belirleyin.')) : t('Devam etmek için kullanıcı adınızı ve şifrenizi girin.')}
        </p>
        {setup && codeNeeded && (
          <input className="field mono" placeholder={t('Kurulum kodu')} value={code} onChange={(e) => setCode(e.target.value)} autoFocus maxLength={8} />
        )}
        <input
          className="field"
          placeholder={setup ? t('Kullanıcı adı (boş bırakılırsa: admin)') : t('Kullanıcı adı')}
          value={user}
          onChange={(e) => setUser(e.target.value)}
          autoCapitalize="none"
          autoComplete="username"
          autoFocus={!setup && !user}
        />
        <div className="field-wrap">
          <PwInput
            className="field"
            placeholder={setup ? t('Yeni şifre (en az 8 karakter)') : t('Şifre')}
            value={pw}
            onChange={(e) => setPw(e.target.value)}
            autoFocus={(!setup && !!user) || (setup && !codeNeeded)}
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
            <PwInput className="field" placeholder={t('Şifre tekrar')} value={pw2} onChange={(e) => setPw2(e.target.value)} autoComplete="new-password" />
            <button className="btn primary wide" disabled={busy || !code || pw.length < 8}>
              {t('Devam')}
            </button>
          </>
        )}
        <div className="auth-err" role="alert">
          {err}
        </div>
        {!setup && (
          <details className="forgot">
            <summary>{t('Şifremi unuttum')}</summary>
            <p>{t('Sunucunun kurulu olduğu bilgisayarda şu komutu çalıştırın; sahip hesabına yeni bir şifre verir ve tüm oturumları kapatır:')}</p>
            <code>roomcrow --reset-password</code>
            <p className="muted">{t('Belirli bir kullanıcı için: roomcrow --reset-password kullanıcıadı. Windows\'ta komutu yönetici olarak açılan PowerShell\'de, kurulum klasöründe çalıştırın.')}</p>
          </details>
        )}
      </form>
    </div>
  )
}

export type Page = 'health' | 'schedule' | 'devices' | 'rooms' | 'logs' | 'integrations' | 'users' | 'settings'

export type Data = {
  rooms: Room[]
  devices: DeviceRow[]
  pending: Pending[]
  me: Me
  can: (perm: string) => boolean
  tick: number
  reload: () => void
  toast: (msg: string) => void
}

function Shell({ onLogout, onAuthLost, info, onBrand, me }: { onLogout: () => void; onAuthLost: () => void; info: Info | null; onBrand: () => void; me: Me }) {
  const [pwSheet, setPwSheet] = useState(false)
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
    // Custom notices and signs feed every notice picker.
    api<{ cfg: Parameters<typeof setCustom>[0] }>('/api/settings').then((s) => setCustom(s.cfg)).catch(() => {})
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

  const can = (p: string) => me.perms.includes(p)
  const data: Data = { rooms, devices, pending, me, can, tick, reload, toast }
  const online = devices.filter((d) => d.online).length
  const attention = devices.filter((d) => issues(d).length > 0).length
  const nav: [Page, string, React.ReactNode, string?][] = [
    ['health', t('Genel bakış'), <Activity size={16} />, attention ? String(attention) : undefined],
    ['schedule', t('Program'), <CalendarDays size={16} />],
    ['devices', t('Ekranlar'), <MonitorSmartphone size={16} />, pending.length ? `${online}/${devices.length} +${pending.length}` : `${online}/${devices.length}`],
    ['rooms', t('Odalar'), <DoorOpen size={16} />, String(rooms.length)],
    ['logs', t('Kayıtlar'), <ScrollText size={16} />],
    ['integrations', t('Entegrasyonlar'), <Plug size={16} />],
    ['users', t('Kullanıcılar'), <Users size={16} />],
    ['settings', t('Ayarlar'), <Settings2 size={16} />],
  ]
  const allowed: Record<Page, string> = { health: 'read', schedule: 'read', devices: 'read', rooms: 'read', logs: 'logs', integrations: 'integrations', users: 'users', settings: 'settings' }

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <Brand info={info} />
          <span>{brandName(info)}</span>
        </div>
        <nav>
          {nav.filter(([id]) => can(allowed[id])).map(([id, label, icon, badge]) => (
            <button key={id} className={`nav-item${page === id ? ' active' : ''}`} onClick={() => setPage(id)}>
              {icon}
              <span>{label}</span>
              {badge && <em>{badge}</em>}
            </button>
          ))}
        </nav>
        <LangSwitch />
        <div className="who">
          <i className="avatar">{(me.display_name || me.username).slice(0, 1).toUpperCase()}</i>
          <span>
            {me.display_name || me.username}
            <small className="muted">{roleName(me.role)}</small>
          </span>
          <button className="icon-btn" aria-label={t('Şifremi değiştir')} title={t('Şifremi değiştir')} onClick={() => setPwSheet(true)}>
            <KeyRound size={15} />
          </button>
          <button className="icon-btn" aria-label={t('Oturumu kapat')} title={t('Oturumu kapat')} onClick={onLogout}>
            <LogOut size={15} />
          </button>
        </div>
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
      {page === 'integrations' && <IntegrationsPage data={data} />}
      {page === 'users' && <UsersPage data={data} me={me} />}
      {page === 'rooms' && <RoomsPage data={data} />}
      {page === 'settings' && <SettingsPage onLogout={onLogout} toast={toast} info={info} onBrand={onBrand} />}

      {pwSheet && <PasswordSheet onClose={() => setPwSheet(false)} onDone={() => (setPwSheet(false), onAuthLost())} />}
      {toastMsg && <div className="toast">{toastMsg}</div>}
    </div>
  )
}
