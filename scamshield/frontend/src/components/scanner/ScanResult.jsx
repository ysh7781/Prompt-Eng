import React from 'react'
import { CheckCircle2, AlertTriangle, ShieldCheck, Clock, ShieldAlert, ArrowRight, Sparkles } from 'lucide-react'
import { Card, CardContent, CardHeader, CardTitle, CardDescription } from '../ui/Card.jsx'
import RiskBadge from './RiskBadge.jsx'
import RiskMeter from './RiskMeter.jsx'
import FindingCard from './FindingCard.jsx'
import { format } from 'date-fns'

function ScanResult({ result }) {
  if (!result) return null

  const {
    id,
    input_type,
    risk_score,
    risk_level,
    findings = [],
    recommendations = [],
    analyzed_at,
    ai_analysis,
    is_ai_powered,
  } = result

  const hasFindings = findings.length > 0

  return (
    <div className="space-y-6 animate-in fade-in-0 slide-in-from-bottom-3 duration-300">
      {/* 1. Header Summary Card */}
      <Card className="rounded-2xl border-[#E8EFF6] bg-white shadow-[0_2px_12px_rgba(23,43,77,0.04)]">
        <CardHeader className="pb-4">
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
            <div className="flex items-center gap-3.5">
              <div
                className={`h-11 w-11 rounded-xl flex items-center justify-center shrink-0 border ${
                  risk_level === 'low'
                    ? 'bg-emerald-50 border-emerald-200 text-emerald-600'
                    : risk_level === 'moderate'
                    ? 'bg-amber-50 border-amber-200 text-amber-600'
                    : 'bg-rose-50 border-rose-200 text-rose-600'
                }`}
              >
                {risk_level === 'low' ? (
                  <ShieldCheck className="h-6 w-6" />
                ) : (
                  <ShieldAlert className="h-6 w-6" />
                )}
              </div>
              <div>
                <CardTitle className="text-lg">Analysis Complete</CardTitle>
                <CardDescription className="text-xs mt-0.5">
                  {input_type === 'url' ? 'URL Link Analysis' : 'Communication Text Analysis'} •{' '}
                  {analyzed_at ? format(new Date(analyzed_at), 'MMM d, yyyy · HH:mm') : 'Just now'}
                </CardDescription>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {is_ai_powered ? (
                <span className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-bold bg-blue-50 text-blue-700 border border-blue-200">
                  <Sparkles className="h-3 w-3 text-blue-600" /> Google Gemini AI
                </span>
              ) : (
                <span className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-semibold bg-amber-50 text-amber-800 border border-amber-200">
                  Heuristic Engine (AI Fallback)
                </span>
              )}
              <RiskBadge level={risk_level} />
            </div>
          </div>
        </CardHeader>
        <CardContent>
          <RiskMeter score={risk_score} level={risk_level} />
        </CardContent>
      </Card>

      {/* 2. AI Threat Intelligence Summary (when available) */}
      {ai_analysis && (
        <Card className="rounded-2xl border-blue-200 bg-gradient-to-r from-blue-50/80 via-white to-indigo-50/80 p-5 sm:p-6 shadow-[0_2px_12px_rgba(37,99,235,0.06)] animate-in fade-in duration-300">
          <div className="flex items-start gap-3.5">
            <div className="h-9 w-9 rounded-xl bg-blue-600 text-white flex items-center justify-center shrink-0 shadow-sm shadow-blue-500/20">
              <Sparkles className="h-5 w-5" />
            </div>
            <div className="space-y-1.5 flex-1">
              <div className="flex items-center gap-2">
                <h3 className="text-sm font-bold text-[#172B4D]">AI Threat Intelligence</h3>
                <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-blue-100 text-blue-700 border border-blue-200/80 flex items-center gap-1">
                  <Sparkles className="h-2.5 w-2.5" /> Google Gemini
                </span>
              </div>
              <p className="text-xs sm:text-sm text-[#475569] leading-relaxed">
                {ai_analysis}
              </p>
            </div>
          </div>
        </Card>
      )}

      {/* 3. Security Findings */}
      <Card className="rounded-2xl border-[#E8EFF6] bg-white shadow-[0_2px_12px_rgba(23,43,77,0.04)]">
        <CardHeader className="border-b border-[#E8EFF6] pb-4">
          <div className="flex items-center justify-between">
            <div>
              <CardTitle>Triggered Security Findings ({findings.length})</CardTitle>
              <CardDescription>Explains specifically why this content was flagged</CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="pt-6">
          {hasFindings ? (
            <div className="space-y-3">
              {findings.map((finding, idx) => (
                <FindingCard key={idx} finding={finding} />
              ))}
            </div>
          ) : (
            <div className="p-6 text-center rounded-xl bg-emerald-50/60 border border-emerald-200/60">
              <CheckCircle2 className="h-8 w-8 text-emerald-600 mx-auto mb-2" />
              <p className="text-sm font-semibold text-emerald-950">No threats detected</p>
              <p className="text-xs text-emerald-800/80 mt-1 max-w-md mx-auto">
                While this message did not trigger our heuristic fraud rules, always remain vigilant before entering passwords or sharing personal details.
              </p>
            </div>
          )}
        </CardContent>
      </Card>

      {/* 3. Recommended Safety Actions */}
      {recommendations.length > 0 && (
        <Card className="rounded-2xl border-[#E8EFF6] bg-white shadow-[0_2px_12px_rgba(23,43,77,0.04)]">
          <CardHeader className="pb-3">
            <CardTitle>Recommended Actions</CardTitle>
            <CardDescription>Follow these precautions to protect your account and data</CardDescription>
          </CardHeader>
          <CardContent>
            <ul className="space-y-2.5">
              {recommendations.map((rec, index) => (
                <li key={index} className="flex items-start gap-2.5 text-xs text-[#172B4D]">
                  <span className="h-5 w-5 rounded-full bg-[#EFF6FF] border border-blue-200 text-[#2563EB] flex items-center justify-center text-[10px] font-bold shrink-0 mt-0.5">
                    {index + 1}
                  </span>
                  <span className="leading-relaxed font-medium">{rec}</span>
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      )}
    </div>
  )
}

export default ScanResult
