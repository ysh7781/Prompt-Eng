import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { MemoryRouter } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import LandingPage from '../pages/LandingPage.jsx'
import * as scannerApi from '../services/scannerApi.js'

vi.mock('../services/scannerApi.js', () => ({
  demoScan: vi.fn(),
  scanMessage: vi.fn(),
  scanUrl: vi.fn(),
}))

const renderLandingPage = () => {
  const queryClient = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  })
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter>
        <LandingPage />
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('LandingPage Live Verifier', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('shows Heuristic Engine (AI Fallback) badge when USPS scam is flagged without AI', async () => {
    scannerApi.demoScan.mockResolvedValueOnce({
      data: {
        id: 'scan-usps-fallback',
        input_type: 'message',
        risk_score: 100,
        risk_level: 'critical',
        findings: [
          {
            rule_code: 'DELIVERY_SCAM',
            description: 'Message impersonates a delivery or courier company',
          },
          {
            rule_code: 'MISLEADING_DOMAIN',
            description: 'Domain uses misleading patterns to impersonate legitimate sites',
          },
        ],
        recommendations: ['Never pay unexpected redelivery fees.'],
        ai_analysis: null,
        is_ai_powered: false,
      },
    })

    const user = userEvent.setup()
    renderLandingPage()

    const textarea = screen.getByPlaceholderText(/Paste any suspicious text message/i)
    await user.type(
      textarea,
      'USPS: Your parcel #US9274810356 is held at our facility due to an incomplete address. A redelivery fee of $1.99 is required within 24 hours or the item will be returned to sender. Confirm here: usps-redelivery-track.co/confirm?id=9274810356',
    )

    await user.click(screen.getByRole('button', { name: /Verify Threat/i }))

    await waitFor(() => {
      expect(scannerApi.demoScan).toHaveBeenCalledWith({
        input: expect.stringContaining('usps-redelivery-track.co/confirm?id=9274810356'),
        input_type: 'message',
      })
    })

    expect(screen.getByText(/critical Risk/i)).toBeInTheDocument()
    expect(screen.getByText('0/100')).toBeInTheDocument()
    expect(screen.getByText(/Heuristic Engine \(AI Fallback\)/i)).toBeInTheDocument()
    expect(screen.getByText(/Message impersonates a delivery or courier company/i)).toBeInTheDocument()
  })

  it('shows Gemini AI badge and AI explanation when AI analysis succeeds', async () => {
    scannerApi.demoScan.mockResolvedValueOnce({
      data: {
        id: 'scan-usps-ai',
        input_type: 'message',
        risk_score: 95,
        risk_level: 'critical',
        findings: [
          {
            rule_code: 'AI_DELIVERY_SMISHING',
            description: 'Fake USPS redelivery fee smishing detected',
          },
        ],
        recommendations: ['Do not click the link.'],
        ai_analysis: 'This SMS impersonates USPS to steal payment details via a lookalike .co link.',
        is_ai_powered: true,
      },
    })

    const user = userEvent.setup()
    renderLandingPage()

    const textarea = screen.getByPlaceholderText(/Paste any suspicious text message/i)
    await user.type(textarea, 'USPS: Confirm here: usps-redelivery-track.co/confirm?id=9274810356')
    await user.click(screen.getByRole('button', { name: /Verify Threat/i }))

    await waitFor(() => {
      expect(screen.getByText('5/100')).toBeInTheDocument()
    })

    expect(screen.getByText('Gemini AI')).toBeInTheDocument()
    expect(
      screen.getByText(/This SMS impersonates USPS to steal payment details via a lookalike \.co link\./i),
    ).toBeInTheDocument()
  })

  it('detects bare .co phishing link as url input_type', async () => {
    scannerApi.demoScan.mockResolvedValueOnce({
      data: {
        id: 'scan-url-co',
        input_type: 'url',
        risk_score: 50,
        risk_level: 'high',
        findings: [],
        recommendations: [],
        ai_analysis: null,
        is_ai_powered: false,
      },
    })

    const user = userEvent.setup()
    renderLandingPage()

    const textarea = screen.getByPlaceholderText(/Paste any suspicious text message/i)
    await user.type(textarea, 'usps-redelivery-track.co/confirm?id=9274810356')
    await user.click(screen.getByRole('button', { name: /Verify Threat/i }))

    await waitFor(() => {
      expect(scannerApi.demoScan).toHaveBeenCalledWith({
        input: 'usps-redelivery-track.co/confirm?id=9274810356',
        input_type: 'url',
      })
    })
  })
})
