/**
 * Account form rules, mirroring the API (crates/domain/src/validation.rs) so
 * readers see the problem in Portuguese before sending the form.
 */

export const PASSWORD_MIN = 10
export const PASSWORD_MAX = 128

export interface PasswordChecks {
  /** 10 to 128 characters */
  length: boolean
  /** letters mixed with digits or symbols */
  mix: boolean
}

export function passwordChecks(password: string): PasswordChecks {
  const n = [...password].length
  return {
    length: n >= PASSWORD_MIN && n <= PASSWORD_MAX,
    mix: /\p{L}/u.test(password) && /\P{L}/u.test(password),
  }
}

export function passwordProblem(password: string): string | null {
  if (!password) return 'Informe a senha.'
  const n = [...password].length
  if (n > PASSWORD_MAX) return `A senha pode ter no máximo ${PASSWORD_MAX} caracteres.`
  const c = passwordChecks(password)
  if (!c.length) return `A senha precisa ter ao menos ${PASSWORD_MIN} caracteres.`
  if (!c.mix) return 'Misture letras com números ou símbolos.'
  return null
}

export type StrengthScore = 0 | 1 | 2 | 3 | 4
export const STRENGTH_LABEL: Record<StrengthScore, string> = {
  0: '',
  1: 'Fraca',
  2: 'Razoável',
  3: 'Boa',
  4: 'Forte',
}

const COMMON = ['senha', 'password', '123456', 'qwerty', 'abcdef', 'mangytoons', '111111']

/**
 * A simple strength estimate. Anything that fails the policy is "Fraca";
 * length and variety raise the score; predictable passwords stay at "Razoável".
 */
export function passwordStrength(password: string): StrengthScore {
  if (!password) return 0
  if (passwordProblem(password)) return 1
  const chars = [...password]
  const n = chars.length
  const classes = [/\p{Ll}/u, /\p{Lu}/u, /\p{N}/u, /[^\p{L}\p{N}]/u].filter(r => r.test(password)).length
  let score: StrengthScore = 2
  if ((n >= 14 && classes >= 3) || n >= 18) score = 3
  if ((n >= 16 && classes >= 4) || (n >= 22 && classes >= 3)) score = 4
  const lower = password.toLowerCase()
  const predictable = COMMON.some(w => lower.includes(w)) || new Set(chars).size < n / 3
  return predictable ? (Math.min(score, 2) as StrengthScore) : score
}

export function usernameProblem(username: string): string | null {
  if (!username) return 'Informe um nome de usuário.'
  if (username.length < 3 || username.length > 32) return 'Use de 3 a 32 caracteres.'
  if (!/^[A-Za-z0-9_.-]+$/.test(username)) return 'Use só letras sem acento, números, _, . ou -.'
  return null
}

export function emailProblem(email: string): string | null {
  if (!email) return 'Informe o e-mail.'
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) return 'Confira o e-mail: ele parece incompleto.'
  return null
}

/** Up to two initials for an avatar ("Ana Maria Souza" -> "AS"). */
export function initials(name: string | null | undefined): string {
  const words = (name ?? '').trim().split(/\s+/).filter(Boolean)
  const first = words[0]?.[0] ?? ''
  const last = words.length > 1 ? words[words.length - 1]![0]! : ''
  return (first + last).toUpperCase() || '?'
}

/** A short device description from a user agent ("Chrome · Windows"). */
export function deviceName(ua: string | null | undefined): string {
  if (!ua) return 'Dispositivo desconhecido'
  const browser = /Edg\//.test(ua)
    ? 'Edge'
    : /Firefox\//.test(ua) ? 'Firefox' : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'Navegador'
  const os = /Windows/.test(ua)
    ? 'Windows'
    : /Android/.test(ua) ? 'Android' : /iPhone|iPad/.test(ua) ? 'iOS' : /Mac OS/.test(ua) ? 'macOS' : /Linux/.test(ua) ? 'Linux' : ''
  return os ? `${browser} · ${os}` : browser
}

/** Phones and tablets get a different icon in the session list. */
export function isMobileDevice(ua: string | null | undefined): boolean {
  return !!ua && /Android|iPhone|iPad|Mobile/.test(ua)
}
