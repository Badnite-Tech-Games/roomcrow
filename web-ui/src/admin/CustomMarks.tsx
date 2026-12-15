import { useState } from 'react'
import { Plus, X } from 'lucide-react'
import { getLang, t } from '../i18n'
import { api, ApiError } from '../api'
import { ICON_LIB } from '../iconlib'
import { customLists, extraWifis, setCustom, type CustomDef, type Tone } from '../presets'

const TONES: [Tone, string][] = [
  ['info', 'Bilgi'],
  ['ok', 'Olumlu'],
  ['warn', 'Uyarı'],
  ['danger', 'Yasak'],
  ['neutral', 'Nötr'],
]
const newKey = () => `x_${Math.random().toString(36).slice(2, 10).padEnd(8, '0')}`

/** Icon grid with a search box; picks one name from the library. */
export function IconPicker({ value, onPick, onClose }: { value: string; onPick: (n: string) => void; onClose: () => void }) {
  const [q, setQ] = useState('')
  const names = Object.keys(ICON_LIB).filter((n) => n.toLowerCase().includes(q.trim().toLowerCase()))
  return (
    <div className="ip-pop" role="dialog" aria-label={t('İkon seç')}>
      <div className="ip-head">
        <input className="field" autoFocus placeholder={t('İkon ara (İngilizce: phone, car, coffee…)')} value={q} onChange={(e) => setQ(e.target.value)} />
        <button type="button" className="icon-btn" aria-label={t('Kapat')} onClick={onClose}>
          <X size={14} />
        </button>
      </div>
      <div className="ip-grid">
        {names.map((n) => {
          const I = ICON_LIB[n]
          return (
            <button type="button" key={n} title={n} aria-label={n} className={`ip-cell${n === value ? ' on' : ''}`} onClick={() => (onPick(n), onClose())}>
              <I size={20} />
            </button>
          )
        })}
        {!names.length && <span className="muted">{t('Sonuç yok')}</span>}
      </div>
    </div>
  )
}

/** Editable list of custom notices (with tone) or custom wayfinding signs. Max 30 each; saved on blur / pick. */
export function CustomMarks({ value, onChange, tones }: { value: CustomDef[]; onChange: (v: CustomDef[]) => void; tones?: boolean }) {
  const [list, setList] = useState(value)
  const [pick, setPick] = useState<number | null>(null)
  const commit = (v: CustomDef[]) => {
    setList(v)
    onChange(v.filter((d) => d.tr.trim() || d.en.trim()))
  }
  const edit = (i: number, patch: Partial<CustomDef>) => setList((l) => l.map((d, j) => (j === i ? { ...d, ...patch } : d)))
  return (
    <div className="cm">
      {list.map((d, i) => {
        const I = ICON_LIB[d.icon] ?? ICON_LIB.Info
        return (
          <div key={d.key} className="cm-row">
            <span className="cm-icon">
              <button type="button" className={`btn small tone-${d.tone ?? 'info'}`} aria-label={t('İkon seç')} onClick={() => setPick(pick === i ? null : i)}>
                <I size={16} />
              </button>
              {pick === i && <IconPicker value={d.icon} onPick={(n) => commit(list.map((x, j) => (j === i ? { ...x, icon: n } : x)))} onClose={() => setPick(null)} />}
            </span>
            <input className="field" maxLength={60} placeholder={t('Türkçe metin')} value={d.tr} onChange={(e) => edit(i, { tr: e.target.value })} onBlur={() => commit(list)} />
            <input className="field" maxLength={60} placeholder={t('İngilizce metin')} value={d.en} onChange={(e) => edit(i, { en: e.target.value })} onBlur={() => commit(list)} />
            {tones && (
              <select className="popup" value={d.tone ?? 'info'} onChange={(e) => commit(list.map((x, j) => (j === i ? { ...x, tone: e.target.value as Tone } : x)))}>
                {TONES.map(([k, l]) => (
                  <option key={k} value={k}>
                    {t(l)}
                  </option>
                ))}
              </select>
            )}
            <button type="button" className="icon-btn" aria-label={t('Sil')} onClick={() => commit(list.filter((_, j) => j !== i))}>
              <X size={14} />
            </button>
          </div>
        )
      })}
      {list.length < 30 && (
        <button type="button" className="btn small" onClick={() => (setList([...list, { key: newKey(), icon: tones ? 'Info' : 'MapPin', tone: tones ? 'info' : undefined, tr: '', en: '' }]), setPick(list.length))}>
          <Plus size={14} /> {t('Ekle')}
        </button>
      )}
    </div>
  )
}

/** "+ New" inside a picker: makes a custom notice or sign on the spot (saved to Settings) and hands its key back. */
export function QuickCustom({ kind, onAdded }: { kind: 'custom_notices' | 'custom_ways'; onAdded: (key: string) => void }) {
  const tones = kind === 'custom_notices'
  const [open, setOpen] = useState(false)
  const [d, setD] = useState<CustomDef>({ key: '', icon: tones ? 'Info' : 'MapPin', tone: tones ? 'info' : undefined, tr: '', en: '' })
  const [pick, setPick] = useState(false)
  const [err, setErr] = useState('')
  const I = ICON_LIB[d.icon] ?? ICON_LIB.Info
  const add = async () => {
    const text = (getLang() === 'tr' ? d.tr : d.en).trim()
    if (!text) return
    const def = { ...d, key: newKey(), tr: getLang() === 'tr' ? text : '', en: getLang() === 'tr' ? '' : text }
    const lists = customLists()
    const next = [...lists[kind], def]
    try {
      await api('/api/settings', { method: 'PUT', body: { [kind]: next } })
      setCustom({ ...lists, [kind]: next, wifi_extra: extraWifis() })
      onAdded(def.key)
      setOpen(false)
      setD({ ...d, tr: '', en: '' })
      setErr('')
    } catch (e) {
      setErr(e instanceof ApiError ? e.message : t('Kaydedilemedi'))
    }
  }
  if (!open)
    return (
      <button type="button" className="np-chip" onClick={() => setOpen(true)}>
        <Plus size={14} /> {tones ? t('Yeni duyuru') : t('Yeni işaret')}
      </button>
    )
  return (
    <div className="cm-row np-quick">
      <span className="cm-icon">
        <button type="button" className={`btn small tone-${d.tone ?? 'info'}`} aria-label={t('İkon seç')} onClick={() => setPick(!pick)}>
          <I size={16} />
        </button>
        {pick && <IconPicker value={d.icon} onPick={(n) => setD({ ...d, icon: n })} onClose={() => setPick(false)} />}
      </span>
      <input
        className="field"
        autoFocus
        maxLength={60}
        placeholder={tones ? t('Örn. Telefonlar sessize') : t('Örn. B salonu')}
        value={getLang() === 'tr' ? d.tr : d.en}
        onChange={(e) => setD(getLang() === 'tr' ? { ...d, tr: e.target.value } : { ...d, en: e.target.value })}
        onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), add())}
      />
      {tones && (
        <select className="popup" value={d.tone ?? 'info'} onChange={(e) => setD({ ...d, tone: e.target.value as Tone })}>
          {TONES.map(([k, l]) => (
            <option key={k} value={k}>
              {t(l)}
            </option>
          ))}
        </select>
      )}
      <button type="button" className="btn small primary" onClick={add}>
        {t('Ekle')}
      </button>
      <button type="button" className="icon-btn" aria-label={t('Vazgeç')} onClick={() => setOpen(false)}>
        <X size={14} />
      </button>
      {err && <span className="auth-err">{err}</span>}
    </div>
  )
}
