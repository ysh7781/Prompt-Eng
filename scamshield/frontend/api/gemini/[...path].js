const GEMINI_UPSTREAM = 'https://generativelanguage.googleapis.com'

export default async function handler(req, res) {
  if (req.method !== 'GET' && req.method !== 'POST') {
    return res.status(405).json({ error: 'Method not allowed' })
  }

  const parsedUrl = new URL(req.url, 'https://localhost')
  const v1betaIndex = parsedUrl.pathname.indexOf('/v1beta/')
  if (v1betaIndex === -1) {
    return res.status(400).json({ error: 'Missing /v1beta/ path prefix' })
  }

  const upstreamPath = parsedUrl.pathname.slice(v1betaIndex)
  const isAllowedPath =
    (upstreamPath === '/v1beta/models' || upstreamPath.startsWith('/v1beta/models/')) &&
    !upstreamPath.includes('..')

  if (!isAllowedPath) {
    return res.status(403).json({ error: 'Disallowed Gemini API path' })
  }

  const apiKey = (req.headers['x-goog-api-key'] || process.env.GEMINI_API_KEY || '').toString().trim()
  if (!apiKey) {
    return res.status(401).json({ error: 'Missing x-goog-api-key header' })
  }

  try {
    const fetchOptions = {
      method: req.method,
      headers: {
        'x-goog-api-key': apiKey,
      },
    }

    if (req.method === 'POST') {
      fetchOptions.headers['Content-Type'] = 'application/json'
      fetchOptions.body = typeof req.body === 'string' ? req.body : JSON.stringify(req.body ?? {})
    }

    const upstreamRes = await fetch(`${GEMINI_UPSTREAM}${upstreamPath}`, fetchOptions)
    const contentType = upstreamRes.headers.get('content-type') || 'application/json'
    const text = await upstreamRes.text()

    res.status(upstreamRes.status)
    res.setHeader('Content-Type', contentType)
    return res.send(text)
  } catch (err) {
    return res.status(502).json({
      error: 'Failed to reach upstream Gemini API',
      details: err?.message || 'Unknown error',
    })
  }
}
