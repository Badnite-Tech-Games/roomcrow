import { EN } from './en'

export type Lang = 'tr' | 'en'

const saved = (): Lang | null => {
  try {
    const v = localStorage.getItem('rc_lang')
    return v === 'tr' || v === 'en' ? v : null
  } catch {
    return null
  }
}
let lang: Lang = saved() ?? (/^tr\b/i.test(navigator.language) ? 'tr' : 'en')
document.documentElement.lang = lang

export const getLang = () => lang
export const locale = () => (lang === 'tr' ? 'tr-TR' : 'en-GB')

/** Sets the language for this page; `remember` keeps it for the next visit (the panel's choice). */
export function setLang(l: Lang, remember = false) {
  lang = l
  document.documentElement.lang = l
  if (remember)
    try {
      localStorage.setItem('rc_lang', l)
    } catch {}
}

/** Turkish source text is the key; English comes from the table, unknown text stays as is. */
export function t(s: string, p?: Record<string, string | number>) {
  let r = lang === 'en' ? EN[s] ?? s : s
  if (p) for (const k in p) r = r.split(`{${k}}`).join(String(p[k]))
  return r
}
