import { describe, expect, it } from 'vitest'
import {
  deviceName, emailProblem, initials, isMobileDevice, passwordChecks, passwordProblem, passwordStrength, usernameProblem,
} from '../../app/utils/account'

describe('password policy (same as the API)', () => {
  it('needs 10 to 128 characters mixing letters with digits or symbols', () => {
    expect(passwordChecks('curta1')).toEqual({ length: false, mix: true })
    expect(passwordChecks('somenteletras')).toEqual({ length: true, mix: false })
    expect(passwordChecks('1234567890')).toEqual({ length: true, mix: false })
    expect(passwordChecks('lua-cheia-2026')).toEqual({ length: true, mix: true })
    expect(passwordChecks('ação com espaço')).toEqual({ length: true, mix: true })
    expect(passwordProblem('')).toBe('Informe a senha.')
    expect(passwordProblem('curta1')).toMatch(/ao menos 10/)
    expect(passwordProblem('somenteletras')).toMatch(/Misture/)
    expect(passwordProblem(`a1${'x'.repeat(127)}`)).toMatch(/no máximo 128/)
    expect(passwordProblem('lua-cheia-2026')).toBeNull()
  })

  it('estimates strength', () => {
    expect(passwordStrength('')).toBe(0)
    expect(passwordStrength('curta1')).toBe(1)
    expect(passwordStrength('lua-cheia1')).toBe(2)
    expect(passwordStrength('lua-cheia-2026')).toBe(3)
    expect(passwordStrength('Lua-Cheia-2026!x')).toBe(4)
    // predictable passwords never go past "Razoável"
    expect(passwordStrength('MinhaSenha-2026!!')).toBe(2)
    expect(passwordStrength('aaaaaaaaaaaaaaaaaaaa1')).toBe(2)
  })
})

describe('account fields', () => {
  it('validates usernames like the API', () => {
    expect(usernameProblem('')).toMatch(/Informe/)
    expect(usernameProblem('ab')).toMatch(/3 a 32/)
    expect(usernameProblem('joão')).toMatch(/sem acento/)
    expect(usernameProblem('leitora_01.e-2')).toBeNull()
  })

  it('checks e-mails', () => {
    expect(emailProblem('')).toMatch(/Informe/)
    expect(emailProblem('ana@')).toMatch(/incompleto/)
    expect(emailProblem('ana@example.com')).toBeNull()
  })

  it('makes initials and device names', () => {
    expect(initials('Ana Maria Souza')).toBe('AS')
    expect(initials('  leitora ')).toBe('L')
    expect(initials('')).toBe('?')
    expect(deviceName('Mozilla/5.0 (Windows NT 10.0) Chrome/140 Edg/140')).toBe('Edge · Windows')
    expect(deviceName(null)).toBe('Dispositivo desconhecido')
    expect(isMobileDevice('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)')).toBe(true)
    expect(isMobileDevice('Mozilla/5.0 (Windows NT 10.0)')).toBe(false)
  })
})
