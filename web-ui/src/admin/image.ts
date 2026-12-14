import { ApiError } from '../api'
import { t } from '../i18n'

/** Scales a photo down in the browser so uploads stay small; SVG goes up untouched. */
async function shrink(f: File, maxSide: number, photo: boolean): Promise<Blob> {
  const url = URL.createObjectURL(f)
  try {
    const img = await new Promise<HTMLImageElement>((ok, fail) => {
      const i = new Image()
      i.onload = () => ok(i)
      i.onerror = () => fail(new Error(t('Görsel okunamadı')))
      i.src = url
    })
    const k = Math.min(1, maxSide / Math.max(img.naturalWidth, img.naturalHeight))
    if (k === 1 && f.size < 600 * 1024) return f
    const c = document.createElement('canvas')
    c.width = Math.round(img.naturalWidth * k)
    c.height = Math.round(img.naturalHeight * k)
    c.getContext('2d')!.drawImage(img, 0, 0, c.width, c.height)
    // WebP keeps transparency for logos; browsers that cannot write it fall back to PNG (logo) or JPEG (photo).
    const blob = await new Promise<Blob | null>((ok) => c.toBlob(ok, 'image/webp', 0.86))
    if (blob && blob.type === 'image/webp') return blob
    const type = photo ? 'image/jpeg' : 'image/png'
    return await new Promise<Blob>((ok, fail) => c.toBlob((b) => (b ? ok(b) : fail(new Error(t('Görsel okunamadı')))), type, 0.86))
  } finally {
    URL.revokeObjectURL(url)
  }
}

/** Uploads an image for the door screens and returns its id: a background photo or a logo. */
export async function uploadImage(f: File, kind: 'photo' | 'logo'): Promise<number> {
  const body = f.type === 'image/svg+xml' ? f : await shrink(f, kind === 'photo' ? 1920 : 800, kind === 'photo')
  const r = await fetch('/api/assets', { method: 'POST', headers: { 'Content-Type': body.type }, body, credentials: 'same-origin' })
  const d = await r.json().catch(() => ({}))
  if (!r.ok) throw new ApiError(r.status, d.error ?? t('Yüklenemedi'))
  return d.id
}

export const IMAGE_TYPES = 'image/png,image/jpeg,image/webp,image/svg+xml'

export const VIDEO_TYPES = 'video/mp4,video/webm'

/** Background video goes up as it is (the server enforces 25 MB and the container type). */
export async function uploadVideo(f: File): Promise<number> {
  const r = await fetch('/api/assets', { method: 'POST', headers: { 'Content-Type': f.type }, body: f, credentials: 'same-origin' })
  const d = await r.json().catch(() => ({}))
  if (!r.ok) throw new ApiError(r.status, d.error ?? t('Yüklenemedi'))
  return d.id
}
