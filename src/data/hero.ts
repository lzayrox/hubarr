import type { UnifiedMediaItem } from '../api'

/** Returns a shallow copy of `items` in randomized Fisher-Yates order. */
export function shuffleItems<T>(items: T[]): T[] {
  const copy = [...items]
  for (let i = copy.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1))
    ;[copy[i], copy[j]] = [copy[j], copy[i]]
  }
  return copy
}

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

/** Builds a shuffled hero carousel mixing available library titles with recommended picks. */
export function buildMixedHeroSlides(
  available: UnifiedMediaItem[],
  recommended: UnifiedMediaItem[],
  maxSlides = 8,
  targetAvailable = 4,
): UnifiedMediaItem[] {
  const withArt = (items: UnifiedMediaItem[]) =>
    items.filter((item) => Boolean(item.catalog.backdrop_url || item.catalog.poster_url))

  const availPool = shuffleItems(withArt(available))
  const recPool = shuffleItems(
    withArt(recommended).filter((item) => item.availability !== 'available'),
  )

  const seen = new Set<string>()
  const pickedAvail: UnifiedMediaItem[] = []
  const pickedRec: UnifiedMediaItem[] = []

  for (const item of availPool) {
    if (pickedAvail.length >= targetAvailable) break
    const key = itemKey(item)
    if (!seen.has(key)) {
      seen.add(key)
      pickedAvail.push(item)
    }
  }

  const remaining = maxSlides - pickedAvail.length
  for (const item of recPool) {
    if (pickedRec.length >= remaining) break
    const key = itemKey(item)
    if (!seen.has(key)) {
      seen.add(key)
      pickedRec.push(item)
    }
  }

  if (pickedAvail.length + pickedRec.length < maxSlides) {
    for (const item of [...availPool, ...withArt(recommended)]) {
      if (pickedAvail.length + pickedRec.length >= maxSlides) break
      const key = itemKey(item)
      if (!seen.has(key)) {
        seen.add(key)
        pickedRec.push(item)
      }
    }
  }

  const mixed: UnifiedMediaItem[] = []
  const maxLen = Math.max(pickedAvail.length, pickedRec.length)
  for (let i = 0; i < maxLen; i += 1) {
    if (pickedAvail[i]) mixed.push(pickedAvail[i])
    if (pickedRec[i]) mixed.push(pickedRec[i])
  }
  return mixed.slice(0, maxSlides)
}
