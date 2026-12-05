use std::collections::HashSet;

use super::{
    ai_analyzer::AiAnalyzer,
    keyword_rules,
    message_rules,
    scoring::{self, ScoreResult},
    url_rules,
};

#[derive(Clone)]
pub struct Analyzer {
    ai_analyzer: Option<AiAnalyzer>,
}

impl Analyzer {
    pub fn new() -> Self {
        Self { ai_analyzer: None }
    }

    pub fn with_gemini_key(api_key: Option<String>) -> Self {
        let ai_analyzer = api_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .map(|k| AiAnalyzer::new(Some(k)));
        Self { ai_analyzer }
    }

    pub fn with_ai_analyzer(ai_analyzer: AiAnalyzer) -> Self {
        Self {
            ai_analyzer: Some(ai_analyzer),
        }
    }

    /// Performs async hybrid scanning: combines Google Gemini AI semantic analysis
    /// with deterministic heuristic checks so known threats are never missed.
    pub async fn analyze_message_hybrid(&self, text: &str) -> ScoreResult {
        let heuristic = self.analyze_message(text);
        if let Some(ai) = &self.ai_analyzer {
            if let Some(ai_result) = ai.analyze_content(text, "message").await {
                return merge_ai_and_heuristic(ai_result, heuristic);
            }
        }
        heuristic
    }

    /// Performs async hybrid URL scanning: combines Google Gemini AI semantic analysis
    /// with deterministic structural/heuristic URL checks.
    pub async fn analyze_url_hybrid(&self, url: &str) -> ScoreResult {
        let heuristic = self.analyze_url(url);
        if let Some(ai) = &self.ai_analyzer {
            if let Some(ai_result) = ai.analyze_content(url, "url").await {
                return merge_ai_and_heuristic(ai_result, heuristic);
            }
        }
        heuristic
    }

    /// Performs full multi-layered threat analysis on a message body using deterministic heuristics.
    pub fn analyze_message(&self, text: &str) -> ScoreResult {
        let mut findings = vec![];

        // 1. Keyword rules (credentials, urgency, prize, impersonation, delivery, payment, fees)
        findings.extend(keyword_rules::check_keywords(text));

        // 2. Message structural heuristics (minimal text with links, etc.)
        findings.extend(message_rules::analyze_message_structure(text));

        // 3. URL extraction and recursive URL rule analysis
        let urls = message_rules::extract_urls(text);
        for url in &urls {
            let url_findings = url_rules::analyze_url(url);
            findings.extend(url_findings);
        }

        // 4. Complete deduplication by rule_code across all detectors
        let mut seen = HashSet::new();
        findings.retain(|f| seen.insert(f.rule_code.clone()));

        scoring::build_score_result(findings)
    }

    /// Performs deep structural and heuristic analysis on a target URL.
    pub fn analyze_url(&self, url: &str) -> ScoreResult {
        let mut findings = url_rules::analyze_url(url);

        // Also evaluate keywords within the URL path, query, and hostname
        findings.extend(keyword_rules::check_keywords(url));

        let mut seen = HashSet::new();
        findings.retain(|f| seen.insert(f.rule_code.clone()));

        scoring::build_score_result(findings)
    }
}

fn merge_ai_and_heuristic(mut ai: ScoreResult, heuristic: ScoreResult) -> ScoreResult {
    ai.is_ai_powered = true;

    if heuristic.score > ai.score {
        ai.score = heuristic.score.clamp(0, 100);
        ai.risk_level = scoring::classify_risk(ai.score).to_string();
    }

    let mut seen: HashSet<String> = ai.findings.iter().map(|f| f.rule_code.clone()).collect();
    for f in heuristic.findings {
        if seen.insert(f.rule_code.clone()) {
            ai.findings.push(f);
        }
    }

    if ai.recommendations.is_empty() {
        ai.recommendations = heuristic.recommendations;
    }

    ai
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}
