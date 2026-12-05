use std::time::Duration;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::scoring::{classify_risk, Finding, ScoreResult};

const DEFAULT_GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com";
const DEFAULT_GEMINI_MODELS: &[&str] = &[
    "gemini-3.5-flash-lite",
    "gemini-3.8-flash",
    "gemini-2.5-flash",
    "gemini-flash-latest",
];

#[derive(Debug, Clone)]
pub struct AiAnalyzer {
    api_key: Option<String>,
    client: reqwest::Client,
    api_base: String,
    model_override: Option<String>,
}

#[derive(Serialize)]
struct GeminiRequest {
    #[serde(rename = "systemInstruction")]
    system_instruction: GeminiContent,
    contents: Vec<GeminiContent>,
    #[serde(rename = "generationConfig")]
    generation_config: GeminiGenerationConfig,
}

#[derive(Serialize, Deserialize)]
struct GeminiContent {
    parts: Vec<GeminiPart>,
}

#[derive(Serialize, Deserialize)]
struct GeminiPart {
    #[serde(default)]
    text: String,
    #[serde(default, skip_serializing)]
    thought: bool,
}

#[derive(Serialize)]
struct GeminiGenerationConfig {
    #[serde(rename = "responseMimeType")]
    response_mime_type: String,
    temperature: f32,
}

#[derive(Deserialize)]
struct GeminiResponse {
    candidates: Option<Vec<GeminiCandidate>>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
}

#[derive(Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    models: Vec<GeminiModelInfo>,
}

#[derive(Deserialize)]
struct GeminiModelInfo {
    name: String,
    #[serde(default, rename = "supportedGenerationMethods")]
    supported_generation_methods: Vec<String>,
}

#[derive(Deserialize)]
struct AiAnalysisJson {
    #[serde(deserialize_with = "deserialize_flexible_i32")]
    risk_score: i32,
    risk_level: String,
    ai_analysis: String,
    #[serde(default)]
    findings: Vec<AiFindingJson>,
    #[serde(default)]
    recommendations: Vec<String>,
}

#[derive(Deserialize)]
struct AiFindingJson {
    rule_code: String,
    category: String,
    description: String,
    severity: String,
    #[serde(default = "default_score_contribution", deserialize_with = "deserialize_flexible_i32")]
    score_contribution: i32,
    evidence: Option<String>,
}

fn default_score_contribution() -> i32 {
    15
}

fn deserialize_flexible_i32<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i as i32)
            } else if let Some(f) = n.as_f64() {
                Ok(f.round() as i32)
            } else {
                Err(serde::de::Error::custom("invalid numeric value"))
            }
        }
        serde_json::Value::String(s) => s
            .trim()
            .parse::<f64>()
            .map(|f| f.round() as i32)
            .map_err(serde::de::Error::custom),
        _ => Err(serde::de::Error::custom("expected integer or float value")),
    }
}

fn extract_json_payload(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let without_lang = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest)
            .trim_start_matches(['\r', '\n']);
        if let Some(idx) = without_lang.rfind("```") {
            return without_lang[..idx].trim();
        }
    }

    if !trimmed.starts_with('{') {
        if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
            if end > start {
                return &trimmed[start..=end];
            }
        }
    }

    trimmed
}

fn normalize_model_name(model: &str) -> &str {
    model.trim().strip_prefix("models/").unwrap_or(model.trim())
}

impl AiAnalyzer {
    pub fn new(api_key: Option<String>) -> Self {
        let model_override = std::env::var("GEMINI_MODEL")
            .ok()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty());

        let api_base = std::env::var("GEMINI_API_BASE_URL")
            .ok()
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| DEFAULT_GEMINI_API_BASE.to_string());

        Self::with_api_base(api_key, api_base, model_override)
    }

    pub fn with_api_base(
        api_key: Option<String>,
        api_base: impl Into<String>,
        model_override: Option<String>,
    ) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();

        Self {
            api_key,
            client,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            model_override: model_override
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty()),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key
            .as_ref()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false)
    }

    fn build_candidate_models(&self) -> Vec<String> {
        let mut models = Vec::new();
        if let Some(override_model) = &self.model_override {
            let norm = normalize_model_name(override_model).to_string();
            if !norm.is_empty() {
                models.push(norm);
            }
        }
        for m in DEFAULT_GEMINI_MODELS {
            if !models.iter().any(|existing| existing == *m) {
                models.push((*m).to_string());
            }
        }
        models
    }

    async fn try_model_generate(
        &self,
        model: &str,
        api_key: &str,
        request_payload: &GeminiRequest,
    ) -> Result<ScoreResult, ModelAttemptError> {
        let endpoint = format!(
            "{}/v1beta/models/{}:generateContent",
            self.api_base,
            normalize_model_name(model)
        );

        let response = self
            .client
            .post(&endpoint)
            .header("x-goog-api-key", api_key)
            .json(request_payload)
            .send()
            .await
            .map_err(|e| {
                warn!("HTTP request to {} failed: {}", endpoint, e);
                ModelAttemptError::Retryable
            })?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            let err_body = response.text().await.unwrap_or_default();
            warn!(
                "Gemini API authentication/permission error (HTTP {}): {}",
                status, err_body
            );
            return Err(ModelAttemptError::AuthDenied);
        }

        if status == reqwest::StatusCode::NOT_FOUND {
            warn!("Gemini model '{}' returned HTTP 404 on {}", model, endpoint);
            return Err(ModelAttemptError::NotFound);
        }

        if !status.is_success() {
            let err_body = response.text().await.unwrap_or_default();
            warn!(
                "Gemini model '{}' returned HTTP {}: {}",
                model, status, err_body
            );
            let lower_err = err_body.to_lowercase();
            if lower_err.contains("location is not supported")
                || (lower_err.contains("failed_precondition") && lower_err.contains("location"))
            {
                return Err(ModelAttemptError::AuthDenied);
            }
            return Err(ModelAttemptError::Retryable);
        }

        let gemini_resp: GeminiResponse = response.json().await.map_err(|e| {
            warn!("Failed to parse Gemini API JSON response: {}", e);
            ModelAttemptError::Retryable
        })?;

        let candidate_texts: Vec<&str> = gemini_resp
            .candidates
            .as_ref()
            .and_then(|c| c.first())
            .and_then(|cand| cand.content.as_ref())
            .map(|cont| {
                let mut non_thought: Vec<&str> = cont
                    .parts
                    .iter()
                    .filter(|p| !p.thought && !p.text.trim().is_empty())
                    .map(|p| p.text.as_str())
                    .collect();
                if non_thought.is_empty() {
                    non_thought = cont
                        .parts
                        .iter()
                        .filter(|p| !p.text.trim().is_empty())
                        .map(|p| p.text.as_str())
                        .collect();
                }
                non_thought
            })
            .unwrap_or_default();

        if candidate_texts.is_empty() {
            warn!("Gemini response for '{}' had no candidate text parts.", model);
            return Err(ModelAttemptError::Retryable);
        }

        for raw_text in candidate_texts {
            let clean_json = extract_json_payload(raw_text);
            match serde_json::from_str::<AiAnalysisJson>(clean_json) {
                Ok(parsed) => {
                    let normalized_findings: Vec<Finding> = parsed
                        .findings
                        .into_iter()
                        .map(|f| {
                            let norm_severity = match f.severity.to_lowercase().as_str() {
                                "critical" => "critical",
                                "high" => "high",
                                "moderate" | "medium" => "medium",
                                _ => "low",
                            };

                            Finding {
                                rule_code: f.rule_code,
                                category: f.category,
                                description: f.description,
                                severity: norm_severity.to_string(),
                                score_contribution: f.score_contribution.clamp(1, 100),
                                evidence: f.evidence,
                            }
                        })
                        .collect();

                    let clamped_score = parsed.risk_score.clamp(0, 100);
                    let risk_level = match parsed.risk_level.to_lowercase().as_str() {
                        "critical" => "critical".to_string(),
                        "high" => "high".to_string(),
                        "moderate" | "medium" => "moderate".to_string(),
                        "low" => "low".to_string(),
                        _ => classify_risk(clamped_score).to_string(),
                    };

                    info!(
                        "AI threat scan succeeded using {}: score={}, risk_level={}, findings={}",
                        model,
                        clamped_score,
                        risk_level,
                        normalized_findings.len()
                    );

                    return Ok(ScoreResult {
                        score: clamped_score,
                        risk_level,
                        findings: normalized_findings,
                        recommendations: parsed.recommendations,
                        ai_analysis: Some(parsed.ai_analysis),
                        is_ai_powered: true,
                    });
                }
                Err(e) => {
                    warn!(
                        "Failed to deserialize AI output from '{}' into schema: {}. Raw text: {}",
                        model, e, raw_text
                    );
                }
            }
        }

        Err(ModelAttemptError::Retryable)
    }

    async fn discover_fallback_models(&self, api_key: &str, already_tried: &[String]) -> Vec<String> {
        let list_url = format!("{}/v1beta/models", self.api_base);
        let response = match self
            .client
            .get(&list_url)
            .header("x-goog-api-key", api_key)
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => resp,
            Ok(resp) => {
                warn!("Gemini model discovery returned HTTP {}", resp.status());
                return vec![];
            }
            Err(e) => {
                warn!("Gemini model discovery request failed: {}", e);
                return vec![];
            }
        };

        let listed: ModelsListResponse = match response.json().await {
            Ok(data) => data,
            Err(e) => {
                warn!("Failed to parse Gemini models list: {}", e);
                return vec![];
            }
        };

        let mut candidates: Vec<String> = listed
            .models
            .into_iter()
            .filter(|m| {
                m.supported_generation_methods
                    .iter()
                    .any(|method| method == "generateContent")
            })
            .map(|m| normalize_model_name(&m.name).to_string())
            .filter(|name| {
                let lower = name.to_lowercase();
                lower.contains("gemini")
                    && !lower.contains("embedding")
                    && !lower.contains("imagen")
                    && !lower.contains("veo")
                    && !lower.contains("tts")
                    && !already_tried.iter().any(|tried| tried == name)
            })
            .collect();

        // Prefer fast Flash variants first
        candidates.sort_by_key(|name| {
            let lower = name.to_lowercase();
            if lower.contains("flash-lite") {
                0
            } else if lower.contains("flash") {
                1
            } else {
                2
            }
        });
        candidates.truncate(2);
        candidates
    }

    pub async fn analyze_content(&self, input: &str, input_type: &str) -> Option<ScoreResult> {
        let api_key = match &self.api_key {
            Some(key) if !key.trim().is_empty() => key.trim(),
            _ => {
                info!("GEMINI_API_KEY is not set. Using deterministic heuristic detection engine.");
                return None;
            }
        };

        let system_prompt = r#"You are ScamLens AI, an elite cybersecurity fraud intelligence and social engineering detection engine.
Your purpose is to protect people from digital scams, phishing, smishing, social engineering, credential theft, and online fraud.
Analyze the SEMANTIC INTENT, context, conversational pressure, impersonated organizations, URL domain legitimacy, and manipulation tactics of the input, NOT just static word matching.

Identify techniques such as:
- Credential harvesting: Asking for OTPs, PINs, passwords, authentication codes, or login tokens under any pretext.
- Delivery & Courier Smishing: Fake parcel holds, incomplete/invalid address notices, and small redelivery/customs fees (e.g. $1.99) impersonating USPS, UPS, DHL, FedEx, Royal Mail, Pos Laju, etc., especially with lookalike domains (such as usps-redelivery-track.co or unofficial .co/.xyz/.top links).
- Impersonation: Pretending to be an e-commerce platform, courier/delivery service, financial institution/bank, IT support, or government entity.
- Pretexting & Social Engineering: Fabricating false scenarios to exploit urgency (e.g. "within 24 hours", "returned to sender"), fear, helpfulness, or greed.
- Financial fraud: Unsolicited lotteries, investment/crypto doubling schemes, fake invoices, advance fee traps, overpayment traps.
- Deceptive links: Phishing URLs, brand-impersonating lookalike domains, fake login/confirmation portals, suspicious domains.

Output strictly valid JSON (no markdown code fences) with this exact structure:
{
  "risk_score": <integer from 0 (completely safe) to 100 (extreme danger)>,
  "risk_level": "<low | moderate | high | critical>",
  "ai_analysis": "<2-3 clear, professional sentences explaining the detected intent, psychological manipulation, domain spoofing, and why this is safe or dangerous>",
  "findings": [
    {
      "rule_code": "<UPPERCASE_SNAKE_CASE_CODE, e.g. AI_DELIVERY_SMISHING, AI_BRAND_IMPERSONATION, AI_ADVANCE_FEE, AI_URGENCY>",
      "category": "<credential_theft | urgency | impersonation | financial_fraud | malicious_link | social_engineering>",
      "description": "<Clear human-friendly description of what was detected>",
      "severity": "<low | medium | high | critical>",
      "score_contribution": <integer between 5 and 50 representing threat weight>,
      "evidence": "<exact quote or specific element from the input demonstrating the threat>"
    }
  ],
  "recommendations": [
    "<actionable safety advice 1>",
    "<actionable safety advice 2>"
  ]
}"#;

        let user_prompt = format!(
            "Input Type: {}\nInput Content to Analyze:\n\"\"\"\n{}\n\"\"\"\n\nPerform full AI cybersecurity threat and fraud analysis now.",
            input_type, input
        );

        let request_payload = GeminiRequest {
            system_instruction: GeminiContent {
                parts: vec![GeminiPart {
                    text: system_prompt.to_string(),
                    thought: false,
                }],
            },
            contents: vec![GeminiContent {
                parts: vec![GeminiPart {
                    text: user_prompt,
                    thought: false,
                }],
            }],
            generation_config: GeminiGenerationConfig {
                response_mime_type: "application/json".to_string(),
                temperature: 0.1,
            },
        };

        let candidates = self.build_candidate_models();
        let mut saw_not_found = false;

        for model in &candidates {
            match self.try_model_generate(model, api_key, &request_payload).await {
                Ok(result) => return Some(result),
                Err(ModelAttemptError::AuthDenied) => return None,
                Err(ModelAttemptError::NotFound) => {
                    saw_not_found = true;
                }
                Err(ModelAttemptError::Retryable) => {}
            }
        }

        if saw_not_found {
            let discovered = self.discover_fallback_models(api_key, &candidates).await;
            for model in discovered {
                match self.try_model_generate(&model, api_key, &request_payload).await {
                    Ok(result) => return Some(result),
                    Err(ModelAttemptError::AuthDenied) => return None,
                    Err(_) => {}
                }
            }
        }

        warn!("All Gemini model candidates failed. Falling back to heuristic analysis.");
        None
    }
}

enum ModelAttemptError {
    NotFound,
    AuthDenied,
    Retryable,
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        extract::State as AxumState,
        http::{HeaderMap, StatusCode},
        routing::{get, post},
        Json, Router,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn test_ai_analyzer_unconfigured() {
        let analyzer = AiAnalyzer::new(None);
        assert!(!analyzer.is_configured());
    }

    #[tokio::test]
    async fn test_ai_analyzer_returns_none_without_key() {
        let analyzer = AiAnalyzer::new(None);
        let result = analyzer
            .analyze_content(
                "USPS: Your parcel #US9274810356 is held at our facility.",
                "message",
            )
            .await;
        assert!(result.is_none());
    }

    #[test]
    fn test_ai_output_deserialization_and_normalization() {
        let sample_json = r#"{
            "risk_score": 85,
            "risk_level": "high",
            "ai_analysis": "The message attempts social engineering via unauthorized OTP harvesting.",
            "findings": [
                {
                    "rule_code": "AI_OTP_HARVESTING",
                    "category": "credential_theft",
                    "description": "Suspected extraction of authentication codes",
                    "severity": "critical",
                    "score_contribution": 45,
                    "evidence": "send me the otp"
                }
            ],
            "recommendations": [
                "Never share OTPs with third parties."
            ]
        }"#;

        let parsed: AiAnalysisJson = serde_json::from_str(sample_json).expect("JSON must parse");
        assert_eq!(parsed.risk_score, 85);
        assert_eq!(parsed.findings.len(), 1);
        assert_eq!(parsed.findings[0].severity, "critical");
    }

    #[test]
    fn test_extract_json_payload_strips_markdown_fences_and_handles_float_score() {
        let fenced = "```json\n{\n  \"risk_score\": 94.6,\n  \"risk_level\": \"critical\",\n  \"ai_analysis\": \"USPS delivery smishing detected.\"\n}\n```";
        let extracted = extract_json_payload(fenced);
        let parsed: AiAnalysisJson = serde_json::from_str(extracted).expect("Fenced JSON must parse");
        assert_eq!(parsed.risk_score, 95);
        assert_eq!(parsed.risk_level, "critical");
        assert!(parsed.findings.is_empty());
    }

    #[tokio::test]
    async fn test_ai_analyzer_handles_404_fallback_thought_part_and_usps_scam() {
        let call_count = Arc::new(AtomicUsize::new(0));
        let counter_clone = call_count.clone();

        let app = Router::new()
            .route(
                "/v1beta/models/gemini-3.5-flash-lite:generateContent",
                post(|| async { (StatusCode::NOT_FOUND, "model retired") }),
            )
            .route(
                "/v1beta/models/gemini-3.8-flash:generateContent",
                post(
                    |AxumState(counter): AxumState<Arc<AtomicUsize>>,
                     headers: HeaderMap,
                     Json(body): Json<serde_json::Value>| async move {
                        counter.fetch_add(1, Ordering::SeqCst);
                        assert_eq!(
                            headers.get("x-goog-api-key").and_then(|v| v.to_str().ok()),
                            Some("test-gemini-key")
                        );
                        assert!(body.get("systemInstruction").is_some());
                        assert_eq!(
                            body["generationConfig"]["responseMimeType"].as_str(),
                            Some("application/json")
                        );

                        Json(serde_json::json!({
                            "candidates": [{
                                "content": {
                                    "parts": [
                                        { "thought": true, "text": "internal reasoning..." },
                                        {
                                            "text": "```json\n{\"risk_score\":95,\"risk_level\":\"critical\",\"ai_analysis\":\"Classic USPS parcel redelivery smishing requesting a $1.99 fee on an unofficial .co lookalike domain.\",\"findings\":[{\"rule_code\":\"AI_DELIVERY_SMISHING\",\"category\":\"impersonation\",\"description\":\"Impersonates USPS with fake redelivery fee and urgency deadline\",\"severity\":\"critical\",\"score_contribution\":45,\"evidence\":\"usps-redelivery-track.co/confirm?id=9274810356\"}],\"recommendations\":[\"Do not click the link or pay the fee.\"]}\n```"
                                        }
                                    ]
                                }
                            }]
                        }))
                    },
                ),
            )
            .with_state(counter_clone);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let analyzer = AiAnalyzer::with_api_base(
            Some("test-gemini-key".to_string()),
            format!("http://{}", addr),
            None,
        );

        let msg = "USPS: Your parcel #US9274810356 is held at our facility due to an incomplete address. A redelivery fee of $1.99 is required within 24 hours or the item will be returned to sender. Confirm here: usps-redelivery-track.co/confirm?id=9274810356";
        let result = analyzer
            .analyze_content(msg, "message")
            .await
            .expect("AI analyzer should succeed via fallback model");

        assert_eq!(call_count.load(Ordering::SeqCst), 1);
        assert!(result.is_ai_powered);
        assert_eq!(result.score, 95);
        assert_eq!(result.risk_level, "critical");
        assert!(result.ai_analysis.as_deref().unwrap().contains("USPS"));
        assert_eq!(result.findings[0].rule_code, "AI_DELIVERY_SMISHING");
    }

    #[tokio::test]
    async fn test_ai_analyzer_discovers_model_when_all_static_models_404() {
        let app = Router::new()
            .route(
                "/v1beta/models",
                get(|| async {
                    Json(serde_json::json!({
                        "models": [
                            {
                                "name": "models/text-embedding-004",
                                "supportedGenerationMethods": ["embedContent"]
                            },
                            {
                                "name": "models/gemini-4.0-flash",
                                "supportedGenerationMethods": ["generateContent"]
                            }
                        ]
                    }))
                }),
            )
            .route(
                "/v1beta/models/gemini-4.0-flash:generateContent",
                post(|| async {
                    Json(serde_json::json!({
                        "candidates": [{
                            "content": {
                                "parts": [{
                                    "text": "{\"risk_score\":90,\"risk_level\":\"critical\",\"ai_analysis\":\"Fake USPS delivery fee phishing link detected.\",\"findings\":[],\"recommendations\":[\"Ignore and delete the SMS.\"]}"
                                }]
                            }
                        }]
                    }))
                }),
            );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let analyzer = AiAnalyzer::with_api_base(
            Some("test-gemini-key".to_string()),
            format!("http://{}", addr),
            None,
        );

        let result = analyzer
            .analyze_content("USPS parcel fee scam", "message")
            .await
            .expect("Dynamic model discovery should recover when static models 404");

        assert!(result.is_ai_powered);
        assert_eq!(result.score, 90);
        assert_eq!(result.risk_level, "critical");
    }

    #[tokio::test]
    async fn test_ai_analyzer_fast_fails_on_geo_block_precondition() {
        let call_count = Arc::new(AtomicUsize::new(0));
        let counter_clone = call_count.clone();

        let app = Router::new()
            .route(
                "/v1beta/models/gemini-3.5-flash-lite:generateContent",
                post(|AxumState(counter): AxumState<Arc<AtomicUsize>>| async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "error": {
                                "code": 400,
                                "message": "User location is not supported for the API use.",
                                "status": "FAILED_PRECONDITION"
                            }
                        })),
                    )
                }),
            )
            .with_state(counter_clone);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let analyzer = AiAnalyzer::with_api_base(
            Some("test-gemini-key".to_string()),
            format!("http://{}", addr),
            None,
        );

        let result = analyzer
            .analyze_content("USPS parcel fee scam", "message")
            .await;

        assert!(result.is_none());
        assert_eq!(call_count.load(Ordering::SeqCst), 1);
    }
}
