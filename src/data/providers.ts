import type { MediaType } from '../api'

export type ProviderKind = 'studio' | 'network'

export interface DiscoverCompany {
  id: number
  kind: ProviderKind
  name: string
  logoUrl?: string
  mediaType?: MediaType
  genre?: string
  language?: string
}

const TMDB_LOGO_BASE = 'https://image.tmdb.org/t/p/w780_filter(duotone,ffffff,bababa)'

export const STUDIOS: DiscoverCompany[] = [
  { id: 2, kind: 'studio', name: 'Disney', logoUrl: `${TMDB_LOGO_BASE}/wdrCwmRnLFJhEoH8GSfymY85KHT.png` },
  { id: 127928, kind: 'studio', name: '20th Century Studios', logoUrl: `${TMDB_LOGO_BASE}/h0rjX5vjW5r8yEnUBStFarjcLT4.png` },
  { id: 34, kind: 'studio', name: 'Sony Pictures', logoUrl: `${TMDB_LOGO_BASE}/GagSvqWlyPdkFHMfQ3pNq6ix9P.png` },
  { id: 174, kind: 'studio', name: 'Warner Bros. Pictures', logoUrl: `${TMDB_LOGO_BASE}/ky0xOc5OrhzkZ1N6KyUxacfQsCk.png` },
  { id: 33, kind: 'studio', name: 'Universal', logoUrl: `${TMDB_LOGO_BASE}/8lvHyhjr8oUKOOy2dKXoALWKdp0.png` },
  { id: 4, kind: 'studio', name: 'Paramount', logoUrl: `${TMDB_LOGO_BASE}/fycMZt242LVjagMByZOLUGbCvv3.png` },
  { id: 3, kind: 'studio', name: 'Pixar', logoUrl: `${TMDB_LOGO_BASE}/1TjvGVDMYsj6JBxOAkUHpPEwLf7.png` },
  { id: 521, kind: 'studio', name: 'DreamWorks', logoUrl: `${TMDB_LOGO_BASE}/kP7t6RwGz2AvvTkvnI1uteEwHet.png` },
  { id: 420, kind: 'studio', name: 'Marvel Studios', logoUrl: `${TMDB_LOGO_BASE}/hUzeosd33nzE5MCNsZxCGEKTXaQ.png` },
  { id: 9993, kind: 'studio', name: 'DC', logoUrl: `${TMDB_LOGO_BASE}/2Tc1P3Ac8M479naPp1kYT3izLS5.png` },
  { id: 41077, kind: 'studio', name: 'A24', logoUrl: `${TMDB_LOGO_BASE}/1ZXsGaFPgrgS6ZZGS37AqD5uU12.png` },
]

export const NETWORKS: DiscoverCompany[] = [
  { id: 213, kind: 'network', name: 'Netflix', logoUrl: `${TMDB_LOGO_BASE}/wwemzKWzjKYJFfCeiB57q3r4Bcm.png` },
  { id: 2739, kind: 'network', name: 'Disney+', logoUrl: `${TMDB_LOGO_BASE}/gJ8VX6JSu3ciXHuC2dDGAo2lvwM.png` },
  { id: 1024, kind: 'network', name: 'Prime Video', logoUrl: `${TMDB_LOGO_BASE}/ifhbNuuVnlwYy5oXA5VIb2YR8AZ.png` },
  { id: 2552, kind: 'network', name: 'Apple TV+', logoUrl: `${TMDB_LOGO_BASE}/4KAy34EHvRM25Ih8wb82AuGU7zJ.png` },
  { id: 453, kind: 'network', name: 'Hulu', logoUrl: `${TMDB_LOGO_BASE}/pqUTCleNUiTLAVlelGxUgWn1ELh.png` },
  { id: 49, kind: 'network', name: 'HBO', logoUrl: `${TMDB_LOGO_BASE}/tuomPhY2UtuPTqqFnKMVHvSb724.png` },
  { id: 4353, kind: 'network', name: 'Discovery+', logoUrl: `${TMDB_LOGO_BASE}/1D1bS3Dyw4ScYnFWTlBOvJXC3nb.png` },
  { id: 2, kind: 'network', name: 'ABC', logoUrl: `${TMDB_LOGO_BASE}/ndAvF4JLsliGreX87jAc9GdjmJY.png` },
  { id: 19, kind: 'network', name: 'FOX', logoUrl: `${TMDB_LOGO_BASE}/1DSpHrWyOORkL9N2QHX7Adt31mQ.png` },
  { id: 359, kind: 'network', name: 'Cinemax', logoUrl: `${TMDB_LOGO_BASE}/6mSHSquNpfLgDdv6VnOOvC5Uz2h.png` },
  { id: 174, kind: 'network', name: 'AMC', logoUrl: `${TMDB_LOGO_BASE}/pmvRmATOCaDykE6JrVoeYxlFHw3.png` },
  { id: 67, kind: 'network', name: 'Showtime', logoUrl: `${TMDB_LOGO_BASE}/Allse9kbjiP6ExaQrnSpIhkurEi.png` },
]

export const ANIME_STUDIOS: DiscoverCompany[] = [
  { id: 10342, kind: 'studio', name: 'Studio Ghibli', logoUrl: `${TMDB_LOGO_BASE}/uFuxPEZRUcBTEiYIxjHJq62Vr77.png`, mediaType: 'movie', genre: '16', language: 'ja' },
  { id: 21444, kind: 'studio', name: 'MAPPA', logoUrl: `${TMDB_LOGO_BASE}/wSejGn3lAZdQ5muByxvzigwyDY6.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 5887, kind: 'studio', name: 'ufotable', logoUrl: `${TMDB_LOGO_BASE}/m6FEqz8rQECnmfjEwjNhNAlmhCJ.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 3464, kind: 'studio', name: 'Madhouse', logoUrl: `${TMDB_LOGO_BASE}/9k0nr75nwnNeT2MHerf1OXJN0hj.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 2849, kind: 'studio', name: 'Bones', logoUrl: `${TMDB_LOGO_BASE}/cN3JNIKawjOMtfk0GBVIbsx69bg.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 5438, kind: 'studio', name: 'Kyoto Animation', logoUrl: `${TMDB_LOGO_BASE}/leZ8GPCL0GneHHayPVnXtB3p0We.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 31058, kind: 'studio', name: 'Wit Studio', logoUrl: `${TMDB_LOGO_BASE}/1vwZPG0zMVRvThCY8Lljh0ppxQo.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 13113, kind: 'studio', name: 'A-1 Pictures', logoUrl: `${TMDB_LOGO_BASE}/xV5tPYKZhP2Ko9dOh5A3FahuKsx.png`, mediaType: 'series', genre: '16', language: 'ja' },
  { id: 5542, kind: 'studio', name: 'Toei Animation', logoUrl: `${TMDB_LOGO_BASE}/ayE4LIqoAWotavo7xdvYngwqGML.png`, mediaType: 'series', genre: '16', language: 'ja' },
]

/** Looks up a configured studio, network, or anime studio by kind and TMDB ID. */
export function findCompany(kind: ProviderKind, id: number): DiscoverCompany | undefined {
  return [...ANIME_STUDIOS, ...STUDIOS, ...NETWORKS].find(
    (entry) => entry.kind === kind && entry.id === id,
  )
}
