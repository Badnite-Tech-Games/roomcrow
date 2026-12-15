import { useState } from 'react'
import { X } from 'lucide-react'
import { getLang, t } from '../i18n'
import { allNotices, allWays, CLASS_STYLE, classDef, classesFor, ICONS, parseNotice, WAY_DIRS, type WayPoint } from '../presets'
import '../notices.css'
import { QuickCustom } from './CustomMarks'

/** One-click notice chips; timed ones (catering, break...) get a time picker once selected. */
export function NoticePicker({ value, onChange, max = 10 }: { value: string[]; onChange: (v: string[]) => void; max?: number }) {
  const lang = getLang()
  const has = (k: string) => value.find((v) => parseNotice(v).key === k)
  const toggle = (k: string, timed: boolean) => {
    const cur = has(k)
    if (cur) onChange(value.filter((v) => v !== cur))
    else if (value.length < max) onChange([...value, timed ? `${k}@12:00` : k])
  }
  return (
    <div className="np">
      <div className="np-grid">
        {allNotices().map((n) => {
          const Icon = ICONS[n.icon]
          const on = !!has(n.key)
          return (
            <button type="button" key={n.key} className={`np-chip tone-${n.tone}${on ? ' on' : ''}`} aria-pressed={on} onClick={() => toggle(n.key, !!n.param)}>
              {Icon && <Icon size={14} />} {n[lang]}
            </button>
          )
        })}
        {value.length < max && <QuickCustom kind="custom_notices" onAdded={(k) => onChange([...value, k])} />}
      </div>
      {value.some((v) => parseNotice(v).param) && (
        <div className="np-times">
          {value.map((v, i) => {
            const { key, param } = parseNotice(v)
            const d = allNotices().find((n) => n.key === key)
            if (!d?.param) return null
            return (
              <label key={key} className="np-time">
                <span>{d[lang]}</span>
                <input type="time" className="chip-input" value={param} onChange={(e) => onChange(value.map((x, j) => (j === i ? `${key}@${e.target.value || '12:00'}` : x)))} />
              </label>
            )
          })}
        </div>
      )}
    </div>
  )
}

/** Classification select: lists the current language's region plus NATO and corporate; a stored value of another region stays visible. */
export function ClassSelect({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const lang = getLang()
  const list = classesFor(lang)
  const cur = classDef(value)
  const extra = cur && !list.includes(cur) ? [cur] : []
  const st = cur && CLASS_STYLE[cur.color]
  return (
    <div className="np-class">
      <select className="popup" value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{t('Yok')}</option>
        {[...list, ...extra].map((c) => (
          <option key={c.key} value={c.key}>
            {c[lang]}
          </option>
        ))}
      </select>
      {cur && st && (
        <span className="np-badge" style={{ background: st.bg, color: st.fg, borderColor: st.border }}>
          {cur[lang]}
        </span>
      )}
    </div>
  )
}

/** Wayfinding: pick a destination kind, then an arrow; max 6 signs. */
export function WayEditor({ value, onChange }: { value: WayPoint[]; onChange: (v: WayPoint[]) => void }) {
  const lang = getLang()
  const ways = allWays()
  const [kind, setKind] = useState(ways[0].key)
  return (
    <div className="np">
      <div className="np-ways">
        {value.map((w, i) => {
          const k = ways.find((x) => x.key === w.k)
          const Icon = k && ICONS[k.icon]
          const D = WAY_DIRS.find((x) => x.key === w.a)?.icon
          return (
            <span key={i} className="np-way">
              {Icon && <Icon size={14} />} {k?.[lang]} {D && <D size={14} className={w.a === 'up' ? '' : ''} />}
              <button type="button" className="icon-btn" aria-label={t('Sil')} onClick={() => onChange(value.filter((_, j) => j !== i))}>
                <X size={12} />
              </button>
            </span>
          )
        })}
      </div>
      {value.length < 6 && (
        <div className="np-add">
          <select className="popup" value={kind} onChange={(e) => setKind(e.target.value)}>
            {ways.map((k) => (
              <option key={k.key} value={k.key}>
                {k[lang]}
              </option>
            ))}
          </select>
          {WAY_DIRS.map((d) => (
            <button type="button" key={d.key} className="btn small" title={d[lang]} aria-label={d[lang]} onClick={() => onChange([...value, { k: kind, a: d.key }])}>
              <d.icon size={15} />
            </button>
          ))}
          <QuickCustom kind="custom_ways" onAdded={setKind} />
        </div>
      )}
    </div>
  )
}
