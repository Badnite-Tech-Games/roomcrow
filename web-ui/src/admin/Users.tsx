import { useCallback, useEffect, useState } from 'react'
import { Plus, ShieldCheck } from 'lucide-react'
import { api, ApiError, fmtDateTime } from '../api'
import { t } from '../i18n'
import { Sheet } from './Devices'
import { PwInput } from './PwInput'
import type { Data, Me } from './Admin'

export type UserRow = { id: number; username: string; display_name: string | null; email: string | null; role: string; active: boolean; created_at: number; last_login: number | null }

export const ROLES = ['owner', 'admin', 'operator', 'technician', 'viewer'] as const
export const roleName = (r: string) =>
  ({ owner: t('Sahip'), admin: t('Yönetici'), operator: t('Resepsiyon'), technician: t('Teknisyen'), viewer: t('İzleyici') })[r] ?? r
const roleInfo = (r: string) =>
  ({
    owner: t('Kullanıcıları ve yöneticileri yönetmek dahil her şeyi yapar.'),
    admin: t('Her şeyi yapar; yalnızca sahipleri ve yöneticileri yönetemez.'),
    operator: t('Toplantı ekler, düzenler ve siler. Ayarlara ve ekranlara erişemez.'),
    technician: t('Ekranları eşleştirir, uzaktan yönetir, kayıtları görür.'),
    viewer: t('Her şeyi görür, hiçbir şeyi değiştiremez.'),
  })[r] ?? ''

/** Roles the signed-in person may hand out: only the owner makes owners and administrators. */
const grantable = (me: Me) => ROLES.filter((r) => me.role === 'owner' || (r !== 'owner' && r !== 'admin'))

export function UsersPage({ data, me }: { data: Data; me: Me }) {
  const [users, setUsers] = useState<UserRow[]>([])
  const [edit, setEdit] = useState<UserRow | 'new' | null>(null)
  const load = useCallback(() => api<UserRow[]>('/api/users').then(setUsers).catch((e) => data.toast(e.message)), [])
  useEffect(() => {
    load()
  }, [load])

  return (
    <main className="main">
      <header className="toolbar">
        <div>
          <h1>{t('Kullanıcılar')}</h1>
          <p className="muted">{t('Herkes kendi hesabıyla girer; yetkisi rolüne göre belirlenir.')}</p>
        </div>
        <div className="toolbar-actions">
          <button className="btn primary" onClick={() => setEdit('new')}>
            <Plus size={16} strokeWidth={2.5} /> {t('Kullanıcı ekle')}
          </button>
        </div>
      </header>
      <div className="content">
        <div className="group users-table">
          <div className="row head">
            <span>{t('Kullanıcı')}</span>
            <span>{t('Rol')}</span>
            <span>{t('Son giriş')}</span>
          </div>
          {users.map((u) => (
            <button key={u.id} className="row button" onClick={() => setEdit(u)}>
              <span className="user-cell">
                <i className="avatar">{(u.display_name || u.username).slice(0, 1).toUpperCase()}</i>
                <span>
                  {u.display_name || u.username}
                  <small className="muted">
                    @{u.username}
                    {u.email ? ` · ${u.email}` : ''}
                  </small>
                </span>
              </span>
              <span>
                <em className={`chip role-${u.role}`}>{roleName(u.role)}</em>
                {!u.active && <em className="chip bad">{t('Devre dışı')}</em>}
              </span>
              <span className="muted">{u.last_login ? fmtDateTime(u.last_login) : '—'}</span>
            </button>
          ))}
        </div>

        <h2 className="group-title">{t('Roller')}</h2>
        <div className="group">
          {ROLES.map((r) => (
            <div key={r} className="row stack">
              <span>
                <ShieldCheck size={15} className="muted" /> <b>{roleName(r)}</b>
              </span>
              <span className="muted">{roleInfo(r)}</span>
            </div>
          ))}
        </div>
      </div>
      {edit && <UserSheet me={me} user={edit === 'new' ? null : edit} data={data} onClose={() => setEdit(null)} onDone={load} />}
    </main>
  )
}

function UserSheet({ me, user, data, onClose, onDone }: { me: Me; user: UserRow | null; data: Data; onClose: () => void; onDone: () => void }) {
  const [f, setF] = useState({
    username: user?.username ?? '',
    display_name: user?.display_name ?? '',
    email: user?.email ?? '',
    role: user?.role ?? 'operator',
    active: user?.active ?? true,
    password: '',
  })
  const [err, setErr] = useState('')
  const [busy, setBusy] = useState(false)
  const [confirmDel, setConfirmDel] = useState(false)
  const self = user?.id === me.id
  // An administrator cannot touch an owner or another administrator.
  const locked = !!user && me.role !== 'owner' && (user.role === 'owner' || user.role === 'admin')
  const roles = grantable(me)

  const save = async (e: React.FormEvent) => {
    e.preventDefault()
    setBusy(true)
    setErr('')
    try {
      if (user) {
        await api(`/api/users/${user.id}`, {
          method: 'PATCH',
          body: { display_name: f.display_name, email: f.email, role: f.role, active: f.active, password: f.password || undefined },
        })
      } else {
        await api('/api/users', { body: { username: f.username, display_name: f.display_name || undefined, email: f.email || undefined, role: f.role, password: f.password } })
      }
      data.toast(t('Kaydedildi'))
      onDone()
      onClose()
    } catch (e) {
      setErr(e instanceof ApiError ? e.message : t('Kaydedilemedi'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Sheet title={t('Kullanıcı')} onClose={onClose}>
      <form onSubmit={save}>
        <h2 className="sheet-title">{user ? user.display_name || user.username : t('Yeni kullanıcı')}</h2>
        <div className="group">
          {!user && (
            <label className="row">
              <span>{t('Kullanıcı adı')}</span>
              <input className="inline-input" value={f.username} onChange={(e) => setF({ ...f, username: e.target.value })} autoFocus required autoCapitalize="none" />
            </label>
          )}
          <label className="row">
            <span>{t('Ad soyad')}</span>
            <input className="inline-input" placeholder={t('İsteğe bağlı')} value={f.display_name} onChange={(e) => setF({ ...f, display_name: e.target.value })} disabled={locked} />
          </label>
          <label className="row">
            <span>{t('E-posta')}</span>
            <input className="inline-input" type="email" placeholder={t('İsteğe bağlı')} value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} disabled={locked} />
          </label>
          <label className="row">
            <span>{t('Rol')}</span>
            <select className="popup" value={f.role} onChange={(e) => setF({ ...f, role: e.target.value })} disabled={locked || self}>
              {(roles.includes(f.role as never) ? roles : [...roles, f.role as never]).map((r) => (
                <option key={r} value={r}>
                  {roleName(r)}
                </option>
              ))}
            </select>
          </label>
          <label className="row">
            <span>{user ? t('Yeni şifre') : t('Şifre')}</span>
            <PwInput
              className="inline-input"
              autoComplete="new-password"
              placeholder={user ? t('Değiştirmek için yazın') : t('En az 8 karakter')}
              value={f.password}
              onChange={(e) => setF({ ...f, password: e.target.value })}
              required={!user}
              disabled={locked}
            />
          </label>
          {user && (
            <label className="row">
              <span>{t('Hesap etkin')}</span>
              <input type="checkbox" className="switch" checked={f.active} onChange={(e) => setF({ ...f, active: e.target.checked })} disabled={locked || self} />
            </label>
          )}
        </div>
        <p className="group-foot">{roleInfo(f.role)}</p>
        <div className="auth-err center">{err || (locked ? t('Bu hesabı yalnızca sahip değiştirebilir.') : '')}</div>
        <div className="sheet-actions">
          {user && !self && !locked && (
            <button
              type="button"
              className={`btn${confirmDel ? ' destructive-fill' : ''}`}
              onClick={async () => {
                if (!confirmDel) return setConfirmDel(true)
                try {
                  await api(`/api/users/${user.id}`, { method: 'DELETE' })
                  onDone()
                  onClose()
                } catch (e) {
                  setErr(e instanceof Error ? e.message : '')
                }
              }}
            >
              {confirmDel ? t('Emin misiniz? Sil') : t('Sil')}
            </button>
          )}
          <button type="button" className="btn" onClick={onClose}>
            {t('Vazgeç')}
          </button>
          <button className="btn primary" disabled={busy || locked || (!user && (f.username.length < 3 || f.password.length < 8))}>
            {t('Kaydet')}
          </button>
        </div>
      </form>
    </Sheet>
  )
}

/** Own password. Other sessions end, so the panel asks to sign in again afterwards. */
export function PasswordSheet({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [cur, setCur] = useState('')
  const [pw, setPw] = useState('')
  const [pw2, setPw2] = useState('')
  const [err, setErr] = useState('')
  const submit = async (e: React.FormEvent) => {
    e.preventDefault()
    if (pw !== pw2) return setErr(t('Şifreler eşleşmiyor'))
    try {
      await api('/api/auth/password', { body: { current: cur, new: pw } })
      onDone()
    } catch (e) {
      setErr(e instanceof Error ? e.message : '')
    }
  }
  return (
    <Sheet title={t('Şifremi değiştir')} onClose={onClose}>
      <form onSubmit={submit}>
        <h2 className="sheet-title">{t('Şifremi değiştir')}</h2>
        <div className="group">
          <label className="row">
            <span>{t('Mevcut şifre')}</span>
            <PwInput className="inline-input" autoComplete="current-password" value={cur} onChange={(e) => setCur(e.target.value)} autoFocus required />
          </label>
          <label className="row">
            <span>{t('Yeni şifre')}</span>
            <PwInput className="inline-input" autoComplete="new-password" placeholder={t('En az 8 karakter')} value={pw} onChange={(e) => setPw(e.target.value)} required />
          </label>
          <label className="row">
            <span>{t('Şifre tekrar')}</span>
            <PwInput className="inline-input" autoComplete="new-password" value={pw2} onChange={(e) => setPw2(e.target.value)} required />
          </label>
        </div>
        <div className="auth-err center">{err}</div>
        <div className="sheet-actions">
          <button type="button" className="btn" onClick={onClose}>
            {t('Vazgeç')}
          </button>
          <button className="btn primary" disabled={!cur || pw.length < 8}>
            {t('Kaydet')}
          </button>
        </div>
      </form>
    </Sheet>
  )
}
