pub mod keyword_rules;
pub mod url_rules;
pub mod message_rules;
pub mod scoring;
pub mod analyzer;
pub mod ai_analyzer;

pub use analyzer::Analyzer;
pub use ai_analyzer::AiAnalyzer;
pub use scoring::{ScoreResult, Finding};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_risk_classification() {
        assert_eq!(scoring::classify_risk(0), "low");
        assert_eq!(scoring::classify_risk(24), "low");
        assert_eq!(scoring::classify_risk(25), "moderate");
        assert_eq!(scoring::classify_risk(49), "moderate");
        assert_eq!(scoring::classify_risk(50), "high");
        assert_eq!(scoring::classify_risk(74), "high");
        assert_eq!(scoring::classify_risk(75), "critical");
        assert_eq!(scoring::classify_risk(100), "critical");
    }

    #[test]
    fn test_credential_keyword_detection() {
        let findings = keyword_rules::check_keywords("Please share your OTP and password immediately");
        assert!(findings.iter().any(|f| f.rule_code == "CREDENTIAL_REQUEST"));
        assert_eq!(findings.iter().find(|f| f.rule_code == "CREDENTIAL_REQUEST").unwrap().severity, "critical");
    }

    #[test]
    fn test_urgency_detection() {
        let findings = keyword_rules::check_keywords("Your account is suspended immediately, act now!");
        assert!(findings.iter().any(|f| f.rule_code == "URGENT_ACCOUNT_THREAT"));
        assert_eq!(findings.iter().find(|f| f.rule_code == "URGENT_ACCOUNT_THREAT").unwrap().score_contribution, 20);
    }

    #[test]
    fn test_financial_scam_detection() {
        let findings = keyword_rules::check_keywords("Congratulations you won a lottery prize reward!");
        assert!(findings.iter().any(|f| f.rule_code == "PRIZE_SCAM_LANGUAGE"));
    }

    #[test]
    fn test_financial_impersonation() {
        let findings = keyword_rules::check_keywords("Your Maybank bank account is blocked, verify immediately");
        assert!(findings.iter().any(|f| f.rule_code == "FINANCIAL_IMPERSONATION"));
    }

    #[test]
    fn test_government_impersonation() {
        let findings = keyword_rules::check_keywords("PDRM police notice: summons issued for immediate settlement");
        assert!(findings.iter().any(|f| f.rule_code == "GOVERNMENT_IMPERSONATION"));
        assert_eq!(findings.iter().find(|f| f.rule_code == "GOVERNMENT_IMPERSONATION").unwrap().severity, "critical");
    }

    #[test]
    fn test_delivery_scam() {
        let findings = keyword_rules::check_keywords("Pos Laju: Your parcel delivery is suspended. Pay customs fee immediately.");
        assert!(findings.iter().any(|f| f.rule_code == "DELIVERY_SCAM"));
    }

    #[test]
    fn test_payment_failure_scam() {
        let findings = keyword_rules::check_keywords("Billing issue: your monthly subscription payment failed. Update payment method.");
        assert!(findings.iter().any(|f| f.rule_code == "PAYMENT_FAILURE_SCAM"));
    }

    #[test]
    fn test_url_ip_detection() {
        let findings = url_rules::analyze_url("http://192.168.1.1/phish");
        assert!(findings.iter().any(|f| f.rule_code == "IP_ADDRESS_URL"));
    }

    #[test]
    fn test_url_shortener_detection() {
        let findings = url_rules::analyze_url("https://bit.ly/3xSample");
        assert!(findings.iter().any(|f| f.rule_code == "SUSPICIOUS_URL_SHORTENER"));
    }

    #[test]
    fn test_url_suspicious_tld() {
        let findings = url_rules::analyze_url("http://update-secure-login.tk");
        assert!(findings.iter().any(|f| f.rule_code == "SUSPICIOUS_TLD"));
    }

    #[test]
    fn test_url_misleading_domain() {
        let findings = url_rules::analyze_url("https://paypal-verify.account-update.com");
        assert!(findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));
    }

    #[test]
    fn test_url_legitimate_domain_not_misleading() {
        let findings = url_rules::analyze_url("https://www.paypal.com/signin");
        assert!(!findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));
    }

    #[test]
    fn test_url_punycode_detection() {
        let findings = url_rules::analyze_url("https://xn--apple-43a.com/verify");
        assert!(findings.iter().any(|f| f.rule_code == "PUNYCODE_DOMAIN"));
    }

    #[test]
    fn test_url_unusual_encoding() {
        let findings = url_rules::analyze_url("http://google.com%252f%252f@attacker.com/evil");
        assert!(findings.iter().any(|f| f.rule_code == "UNUSUAL_ENCODING"));
    }

    #[test]
    fn test_url_excessive_subdomains() {
        let findings = url_rules::analyze_url("https://a.b.c.d.e.malicious-server.com/login");
        assert!(findings.iter().any(|f| f.rule_code == "EXCESSIVE_SUBDOMAINS"));
    }

    #[test]
    fn test_url_http_only() {
        let findings = url_rules::analyze_url("http://legitimate-looking.org/data");
        assert!(findings.iter().any(|f| f.rule_code == "HTTP_ONLY_URL"));
    }

    #[test]
    fn test_url_parsing_invalid() {
        let findings = url_rules::analyze_url("not a valid url");
        assert!(findings.iter().any(|f| f.rule_code == "INVALID_URL"));
    }

    #[test]
    fn test_message_extract_urls() {
        let text = "Check out https://example.com/login. Also visit http://malicious.tk/test, and bit.ly/short.";
        let urls = message_rules::extract_urls(text);
        assert_eq!(urls.len(), 3);
        assert!(urls.contains(&"https://example.com/login".to_string()));
        assert!(urls.contains(&"http://malicious.tk/test".to_string()));
        assert!(urls.contains(&"bit.ly/short".to_string()));
    }

    #[test]
    fn test_message_minimal_text_with_url() {
        let findings = message_rules::analyze_message_structure("Click https://tinyurl.com/xyz");
        assert!(findings.iter().any(|f| f.rule_code == "MINIMAL_TEXT_WITH_URL"));
    }

    #[test]
    fn test_risk_score_calculation_capping() {
        let findings = vec![
            Finding {
                rule_code: "RULE_1".to_string(),
                category: "test".to_string(),
                description: "Test".to_string(),
                severity: "high".to_string(),
                score_contribution: 60,
                evidence: None,
            },
            Finding {
                rule_code: "RULE_2".to_string(),
                category: "test".to_string(),
                description: "Test".to_string(),
                severity: "critical".to_string(),
                score_contribution: 70,
                evidence: None,
            },
        ];
        let score = scoring::calculate_score(&findings);
        assert_eq!(score, 100); // 60 + 70 = 130, capped at 100
    }

    #[test]
    fn test_duplicate_rule_handling() {
        let findings = vec![
            Finding {
                rule_code: "CREDENTIAL_REQUEST".to_string(),
                category: "credential_theft".to_string(),
                description: "OTP request".to_string(),
                severity: "critical".to_string(),
                score_contribution: 30,
                evidence: Some("otp".to_string()),
            },
            Finding {
                rule_code: "CREDENTIAL_REQUEST".to_string(),
                category: "credential_theft".to_string(),
                description: "PIN request".to_string(),
                severity: "critical".to_string(),
                score_contribution: 30,
                evidence: Some("pin".to_string()),
            },
        ];
        // Duplicate rule triggers should only count once towards score
        let score = scoring::calculate_score(&findings);
        assert_eq!(score, 30);
    }

    #[test]
    fn test_analyzer_full_phishing_message() {
        let analyzer = Analyzer::new();
        let text = "URGENT: Your Maybank bank account has been suspended! Verify your OTP and login password now at http://maybank-verify.account-update.tk/login";
        let result = analyzer.analyze_message(text);

        assert!(result.score >= 75);
        assert_eq!(result.risk_level, "critical");
        assert!(result.findings.iter().any(|f| f.rule_code == "URGENT_ACCOUNT_THREAT"));
        assert!(result.findings.iter().any(|f| f.rule_code == "CREDENTIAL_REQUEST"));
        assert!(result.findings.iter().any(|f| f.rule_code == "FINANCIAL_IMPERSONATION"));
        assert!(result.findings.iter().any(|f| f.rule_code == "SUSPICIOUS_TLD"));
        assert!(result.findings.iter().any(|f| f.rule_code == "HTTP_ONLY_URL"));
        assert!(!result.recommendations.is_empty());
    }

    #[test]
    fn test_analyzer_safe_message() {
        let analyzer = Analyzer::new();
        let text = "Hey, are we still meeting for lunch at 1pm tomorrow?";
        let result = analyzer.analyze_message(text);

        assert_eq!(result.score, 0);
        assert_eq!(result.risk_level, "low");
        assert!(result.findings.is_empty());
        assert!(!result.recommendations.is_empty());
    }

    #[test]
    fn test_analyzer_url_phishing() {
        let analyzer = Analyzer::new();
        let url = "http://192.168.1.1/paypal-verify/update-password.php";
        let result = analyzer.analyze_url(url);

        assert!(result.findings.iter().any(|f| f.rule_code == "IP_ADDRESS_URL"));
        assert!(result.findings.iter().any(|f| f.rule_code == "HTTP_ONLY_URL"));
        assert!(result.score >= 30);
    }

    #[test]
    fn test_usps_redelivery_smishing_message_detected() {
        let analyzer = Analyzer::new();
        let text = "USPS: Your parcel #US9274810356 is held at our facility due to an incomplete address. A redelivery fee of $1.99 is required within 24 hours or the item will be returned to sender. Confirm here: usps-redelivery-track.co/confirm?id=9274810356";
        let result = analyzer.analyze_message(text);

        assert!(result.score >= 75, "Expected critical risk score >= 75, got {}", result.score);
        assert_eq!(result.risk_level, "critical");
        assert!(!result.is_ai_powered);
        assert!(result.findings.iter().any(|f| f.rule_code == "URGENT_ACCOUNT_THREAT"));
        assert!(result.findings.iter().any(|f| f.rule_code == "DELIVERY_SCAM"));
        assert!(result.findings.iter().any(|f| f.rule_code == "ADVANCE_FEE_SCAM"));
        assert!(result.findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));
        assert!(result.findings.iter().any(|f| f.rule_code == "BRAND_IMPERSONATION"));
    }

    #[test]
    fn test_usps_lookalike_url_only_detected() {
        let analyzer = Analyzer::new();
        let result = analyzer.analyze_url("usps-redelivery-track.co/confirm?id=9274810356");

        assert!(result.score >= 50, "Expected high risk score >= 50, got {}", result.score);
        assert!(result.risk_level == "high" || result.risk_level == "critical");
        assert!(result.findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));
        assert!(result.findings.iter().any(|f| f.rule_code == "BRAND_IMPERSONATION"));
    }

    #[test]
    fn test_official_usps_and_benign_domains_not_flagged_as_impersonation() {
        let analyzer = Analyzer::new();

        let official = analyzer.analyze_message(
            "USPS: Your parcel #9400111899223344556677 has been delivered. Track at https://tools.usps.com/go/TrackConfirmAction",
        );
        assert_eq!(official.score, 0, "Official USPS tracking alert should not trigger scam rules: {:?}", official.findings);
        assert_eq!(official.risk_level, "low");

        let backups = analyzer.analyze_url("https://backups.com/pricing");
        assert!(!backups.findings.iter().any(|f| f.rule_code == "BRAND_IMPERSONATION"));
        assert!(!backups.findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));

        let negated_fee = keyword_rules::check_keywords("There is no redelivery fee for this delivery.");
        assert!(!negated_fee.iter().any(|f| f.rule_code == "ADVANCE_FEE_SCAM"));
    }

    #[tokio::test]
    async fn test_hybrid_analyzer_reports_ai_vs_fallback_and_keeps_heuristic_floor() {
        let msg = "USPS: Your parcel #US9274810356 is held at our facility due to an incomplete address. A redelivery fee of $1.99 is required within 24 hours or the item will be returned to sender. Confirm here: usps-redelivery-track.co/confirm?id=9274810356";

        // 1. Without AI key -> is_ai_powered == false, heuristic catches scam
        let fallback_analyzer = Analyzer::with_gemini_key(None);
        let fallback_res = fallback_analyzer.analyze_message_hybrid(msg).await;
        assert!(!fallback_res.is_ai_powered);
        assert!(fallback_res.ai_analysis.is_none());
        assert_eq!(fallback_res.risk_level, "critical");
        assert!(fallback_res.score >= 75);

        // 2. With mock AI that under-scores -> hybrid keeps heuristic floor & preserves is_ai_powered == true
        let app = axum::Router::new().route(
            "/v1beta/models/gemini-3.5-flash-lite:generateContent",
            axum::routing::post(|| async {
                axum::Json(serde_json::json!({
                    "candidates": [{
                        "content": {
                            "parts": [{
                                "text": "{\"risk_score\":40,\"risk_level\":\"moderate\",\"ai_analysis\":\"Suspicious delivery link detected.\",\"findings\":[{\"rule_code\":\"AI_SUSPICIOUS_LINK\",\"category\":\"malicious_link\",\"description\":\"Unofficial tracking URL\",\"severity\":\"medium\",\"score_contribution\":20,\"evidence\":\"usps-redelivery-track.co\"}],\"recommendations\":[\"Use official usps.com\"]}"
                            }]
                        }
                    }]
                }))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });

        let ai = AiAnalyzer::with_api_base(
            Some("test-key".to_string()),
            format!("http://{}", addr),
            None,
        );
        let hybrid_analyzer = Analyzer::with_ai_analyzer(ai);
        let hybrid_res = hybrid_analyzer.analyze_message_hybrid(msg).await;
        assert!(hybrid_res.is_ai_powered);
        assert!(hybrid_res.ai_analysis.is_some());
        assert_eq!(hybrid_res.risk_level, "critical");
        assert!(hybrid_res.score >= 75);
        assert!(hybrid_res.findings.iter().any(|f| f.rule_code == "AI_SUSPICIOUS_LINK"));
        assert!(hybrid_res.findings.iter().any(|f| f.rule_code == "MISLEADING_DOMAIN"));
    }
}
