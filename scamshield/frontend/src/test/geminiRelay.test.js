import { describe, it, expect, vi, beforeEach } from 'vitest'
import handler from '../../api/gemini/[...path].js'

function createMockRes() {
  const res = {
    statusCode: 200,
    headers: {},
    body: null,
    status(code) {
      this.statusCode = code
      return this
    },
    setHeader(k, v) {
      this.headers[k] = v
      return this
    },
    json(data) {
      this.body = data
      return this
    },
    send(data) {
      this.body = data
      return this
    },
  }
  return res
}

describe('Vercel Gemini US Relay', () => {
  beforeEach(() => {
    vi.restoreAllMocks()
  })

  it('rejects disallowed paths outside /v1beta/models', async () => {
    const req = {
      method: 'POST',
      url: '/api/gemini/v1beta/files/secret',
      headers: { 'x-goog-api-key': 'test-key' },
      body: {},
    }
    const res = createMockRes()
    await handler(req, res)
    expect(res.statusCode).toBe(403)
  })

  it('returns 401 when API key header is missing', async () => {
    const req = {
      method: 'POST',
      url: '/api/gemini/v1beta/models/gemini-3.5-flash-lite:generateContent',
      headers: {},
      body: {},
    }
    const res = createMockRes()
    await handler(req, res)
    expect(res.statusCode).toBe(401)
  })

  it('forwards /v1beta/models generateContent calls with x-goog-api-key', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      status: 200,
      headers: new Headers({ 'content-type': 'application/json' }),
      text: async () => JSON.stringify({ candidates: [] }),
    })
    vi.stubGlobal('fetch', fetchMock)

    const req = {
      method: 'POST',
      url: '/api/gemini/v1beta/models/gemini-3.5-flash-lite:generateContent',
      headers: { 'x-goog-api-key': 'AQ.test-key' },
      body: { contents: [{ parts: [{ text: 'hello' }] }] },
    }
    const res = createMockRes()
    await handler(req, res)

    expect(res.statusCode).toBe(200)
    expect(fetchMock).toHaveBeenCalledWith(
      'https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:generateContent',
      expect.objectContaining({
        method: 'POST',
        headers: expect.objectContaining({ 'x-goog-api-key': 'AQ.test-key' }),
      }),
    )
  })
})
