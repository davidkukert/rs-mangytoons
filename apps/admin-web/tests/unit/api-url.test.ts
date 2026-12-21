import { describe, expect, it } from 'vitest'
import { apiBaseUrl } from '../../app/utils/api-url'

describe('apiBaseUrl', () => {
  it('strips the graphql suffix', () => {
    expect(apiBaseUrl('http://localhost:8787/graphql')).toBe('http://localhost:8787')
    expect(apiBaseUrl('https://api.example.com/graphql/')).toBe('https://api.example.com')
  })
})
