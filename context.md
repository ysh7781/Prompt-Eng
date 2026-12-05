# ScamLens (ScamShield) — Project & AI Handoff Context

Last Updated: 2026-12-05

This document captures the full codebase context, folder structure, architecture, recent bug fixes, environment configuration, API surface, database schema, and verification status for future AI sessions working in `/home/ysh7781/Desktop/Prompt ENG`.

---

## 1. Project Overview & Tech Stack

**ScamLens** (package name `scamshield-backend` / `scamlens-frontend`) is a full-stack cybersecurity platform for detecting phishing messages, smishing (SMS scams), credential harvesting, and deceptive URLs.

- **Backend**: Rust (2021 edition), Axum `0.7`, Tokio `1`, SQLx `0.8` (PostgreSQL), `reqwest` `0.12` (with `rustls-tls`), `regex`, `url`, `argon2`, `jsonwebtoken`.
- **AI Engine**: Google Gemini REST API (`v1beta/models/...:generateContent`) with multi-model Flash fallback and dynamic `/v1beta/models` discovery, paired with a deterministic heuristic fallback/floor engine.
- **Database**: PostgreSQL 16 (managed via SQLx migrations).
- **Frontend**: React `18.3`, Vite `5.4`, Tailwind CSS `3.4`, React Router `6.26`, TanStack React Query `5.56`, Axios `1.7`, Recharts `2.12`, Vitest `2.1` + Testing Library.
- **Deployment**: Docker Compose (`scamshield/docker-compose.yml`), Nginx (`scamshield/frontend/nginx.conf`), Vercel SPA rewrites (`vercel.json` and `scamshield/frontend/vercel.json`).

---

## 2. Folder Structure

Excludes generated/dependency directories (`target/`, `node_modules/`, `dist/`, `.git/`).

```text
/home/ysh7781/Desktop/Prompt ENG/
├── context.md                          # This AI handoff context file
├── README.md                           # Root project README
├── vercel.json                         # Root Vercel SPA rewrite rules
└── scamshield/
    ├── README.md                       # ScamLens technical README
    ├── docker-compose.yml              # Postgres 16 + Rust backend + Vite frontend
    ├── backend/
    │   ├── Cargo.toml
    │   ├── Cargo.lock
    │   ├── Dockerfile
    │   ├── .env                        # Local env (gitignored; currently lacks GEMINI_API_KEY)
    │   ├── .env.example                # Env template (includes GEMINI_API_KEY & GEMINI_MODEL)
    │   ├── migrations/
    │   │   ├── 20240101000001_create_users.sql
    │   │   ├── 20240101000002_create_scans.sql
    │   │   ├── 20240101000003_create_detection_rules.sql
    │   │   ├── 20240101000004_create_refresh_tokens.sql
    │   │   └── 20240101000005_create_tryhackme_schema.sql
    │   └── src/
    │       ├── main.rs                 # Binary entrypoint, CORS, /health, migrations
    │       ├── lib.rs                  # Library root exporting modules & AppState
    │       ├── config.rs               # Env loader (Config::from_env)
    │       ├── state.rs                # Shared AppState { db, config }
    │       ├── error.rs                # AppError -> HTTP status mapping
    │       ├── detection/
    │       │   ├── mod.rs              # Detection exports & 24+ detection unit/hybrid tests
    │       │   ├── ai_analyzer.rs      # Google Gemini v1beta client, model discovery, mock HTTP tests
    │       │   ├── analyzer.rs         # Hybrid & deterministic orchestrator + score floor merger
    │       │   ├── keyword_rules.rs    # Urgency, credential, delivery, prize, bank, gov, fee regexes
    │       │   ├── url_rules.rs        # Brand impersonation, misleading domain, IP, TLD, punycode, shortener
    │       │   ├── message_rules.rs    # URL extraction (scheme + bare domains) & structure rules
    │       │   └── scoring.rs          # ScoreResult, Finding, risk bands, recommendations
    │       ├── dto/
    │       │   ├── mod.rs
    │       │   ├── auth_dto.rs
    │       │   ├── dashboard_dto.rs
    │       │   └── scanner_dto.rs      # ScanRequest, ScanResponse (incl. ai_analysis, is_ai_powered)
    │       ├── handlers/
    │       │   ├── mod.rs
    │       │   ├── auth_handler.rs
    │       │   ├── dashboard_handler.rs
    │       │   ├── history_handler.rs
    │       │   └── scanner_handler.rs  # Authenticated scans + public demo_scan
    │       ├── middleware/
    │       │   ├── mod.rs
    │       │   └── auth_middleware.rs  # auth_required + admin_required
    │       ├── models/
    │       │   ├── mod.rs
    │       │   ├── detection_rule.rs
    │       │   ├── scan.rs
    │       │   └── user.rs
    │       ├── repositories/
    │       │   ├── mod.rs
    │       │   ├── rule_repository.rs
    │       │   ├── scan_repository.rs
    │       │   └── user_repository.rs
    │       ├── routes/
    │       │   ├── mod.rs              # /api/v1 router + /api/v1/health (with ai_configured)
    │       │   ├── admin.rs
    │       │   ├── auth.rs
    │       │   ├── dashboard.rs
    │       │   ├── history.rs
    │       │   └── scanner.rs          # /analyze, /message, /url, /demo + tests
    │       ├── services/
    │       │   ├── mod.rs
    │       │   ├── auth_service.rs
    │       │   ├── dashboard_service.rs
    │       │   └── scanner_service.rs
    │       └── utils/
    │           ├── mod.rs
    │           ├── jwt.rs
    │           └── password.rs
    └── frontend/
        ├── package.json
        ├── package-lock.json
        ├── vite.config.js              # Dev server (:5173), /api proxy -> :8080, Vitest config
        ├── tailwind.config.js
        ├── postcss.config.js
        ├── vercel.json
        ├── nginx.conf
        ├── Dockerfile
        ├── index.html
        ├── .env                        # VITE_API_URL=/api/v1
        ├── .env.example
        ├── public/                     # Static logos, icons, backgrounds
        └── src/
            ├── main.jsx
            ├── App.jsx                 # React Router + ProtectedRoute / AdminRoute / PublicOnlyRoute
            ├── styles/globals.css
            ├── context/AuthContext.jsx
            ├── hooks/
            │   ├── useAuth.js
            │   ├── useDashboard.js
            │   ├── useHistory.js
            │   └── useScanner.js
            ├── layouts/
            │   ├── AppLayout.jsx
            │   ├── AuthLayout.jsx
            │   └── PublicLayout.jsx
            ├── services/
            │   ├── api.js              # Axios instance, bearer token, refresh queue (skips /scanner/demo)
            │   ├── adminApi.js
            │   ├── authApi.js
            │   ├── dashboardApi.js
            │   ├── historyApi.js
            │   └── scannerApi.js       # scanMessage, scanUrl, demoScan
            ├── utils/
            │   ├── cn.js
            │   └── riskColors.js
            ├── components/
            │   ├── common/ErrorBoundary.jsx
            │   ├── dashboard/          # RecentScans, RiskChart, StatsCard
            │   ├── layout/             # Footer, Navbar, Sidebar, TopNav
            │   ├── scanner/            # FindingCard, RiskBadge, RiskMeter, ScanResult
            │   └── ui/                 # Alert, Badge, Button, Card, Dialog, Input, Label, Spinner, Textarea, Toast
            ├── pages/
            │   ├── LandingPage.jsx     # Public page + Live Scanner Demo (/scanner/demo)
            │   ├── LoginPage.jsx
            │   ├── RegisterPage.jsx
            │   ├── DashboardPage.jsx
            │   ├── MessageScannerPage.jsx
            │   ├── UrlScannerPage.jsx
            │   ├── HistoryPage.jsx
            │   ├── ProfilePage.jsx
            │   └── AdminPage.jsx
            └── test/
                ├── setup.js
                ├── AdminPage.test.jsx
                ├── DashboardPage.test.jsx
                ├── HistoryPage.test.jsx
                ├── LandingPage.test.jsx
                ├── LoginPage.test.jsx
                ├── MessageScannerPage.test.jsx
                ├── RegisterPage.test.jsx
                ├── RiskBadge.test.jsx
                ├── ScanResult.test.jsx
                └── UrlScannerPage.test.jsx
```

---

## 3. Architecture & Detection Engine Behavior

### Request Flow
1. **Public demo scan**: `LandingPage.jsx` -> `demoScan()` (`POST /api/v1/scanner/demo`) -> `scanner_handler::demo_scan` -> `Analyzer::analyze_message_hybrid` or `analyze_url_hybrid` -> returns `ScanResponse` without persisting to PostgreSQL.
2. **Authenticated scans**: `MessageScannerPage.jsx` / `UrlScannerPage.jsx` -> `POST /api/v1/scanner/message` or `/url` -> `auth_required` middleware -> `ScannerService::analyze` -> runs hybrid analyzer -> persists `scans` and `scan_findings` -> returns `ScanResponse`.
3. **Trust Score calculation (Frontend Landing Page)**:
   - Backend returns `risk_score` (`0` = safe, `100` = extreme danger) and `risk_level`:
     - `0..=24` -> `"low"`
     - `25..=49` -> `"moderate"`
     - `50..=74` -> `"high"`
     - `75..=100` -> `"critical"`
   - `LandingPage.jsx` converts this to **Trust Score** as `Math.max(0, 100 - data.risk_score)` (`100` = safe, `0` = critical danger).

### Hybrid Engine (`scamshield/backend/src/detection/`)
1. **`AiAnalyzer` (`ai_analyzer.rs`)**:
   - Checks `GEMINI_API_KEY`; returns `None` immediately if unset/blank.
   - Calls `POST {api_base}/v1beta/models/{model}:generateContent` with `x-goog-api-key` header and `systemInstruction` + `generationConfig.responseMimeType = "application/json"`.
   - Candidate order: optional `GEMINI_MODEL` env var -> `gemini-3.5-flash-lite` -> `gemini-3.8-flash` -> `gemini-2.5-flash` -> `gemini-flash-latest`.
   - Exits early on `401`/`403` auth errors. If static candidates return `404`, calls `GET {api_base}/v1beta/models` and selects the top Flash model supporting `"generateContent"`.
   - Filters out `thought: true` response parts, strips Markdown ```` ```json ```` fences, and parses float or integer scores safely.
2. **Deterministic Heuristic Rules**:
   - `keyword_rules.rs`: `CREDENTIAL_REQUEST` (+30), `URGENT_ACCOUNT_THREAT` (+20), `PRIZE_SCAM_LANGUAGE` (+15), `FINANCIAL_IMPERSONATION` (+20), `GOVERNMENT_IMPERSONATION` (+25), `DELIVERY_SCAM` (+15), `PAYMENT_FAILURE_SCAM` (+15), `ADVANCE_FEE_SCAM` (+20, with negation guard for `"no "/"zero "/"without "/"free "/"waived "`).
   - `url_rules.rs`: `PUNYCODE_DOMAIN` (+25), `MISLEADING_DOMAIN` (+25), `BRAND_IMPERSONATION` (+25), `IP_ADDRESS_URL` (+20), `UNUSUAL_ENCODING` (+20), `SUSPICIOUS_URL_SHORTENER` (+15), `EXCESSIVE_SUBDOMAINS` (+15), `SUSPICIOUS_TLD` (+10), `HTTP_ONLY_URL` (+10), `INVALID_URL` (+10).
   - `message_rules.rs`: Extracts `http(s)://` URLs and bare domains (including `.co`, `.xyz`, `.icu`, `.sbs`, `.vip`, etc.) and flags `MINIMAL_TEXT_WITH_URL` (+5).
3. **Hybrid Merge (`analyzer.rs` -> `merge_ai_and_heuristic`)**:
   - Always computes `heuristic` alongside AI.
   - When AI succeeds: preserves `ai_analysis` and `is_ai_powered = true`, enforces score floor `ai.score.max(heuristic.score)` (recomputing `risk_level` if bumped), and appends any non-duplicate heuristic `findings`.
   - When AI is unconfigured or fails: returns `heuristic` (`is_ai_powered = false`, `ai_analysis = None`).

---

## 4. Summary of Recent Fixes (2026-12-05)

**Issue Investigated**: Submitting the USPS smishing message:
`USPS: Your parcel #US9274810356 is held at our facility due to an incomplete address. A redelivery fee of $1.99 is required within 24 hours or the item will be returned to sender. Confirm here: usps-redelivery-track.co/confirm?id=9274810356`
previously returned `LOW RISK`, `100/100 Trust Score`, and `"No suspicious threat indicators detected..."` without indicating that AI did not run.

**Root Causes Fixed**:
1. **AI was not running / silently failing**:
   - Local `scamshield/backend/.env` did not define `GEMINI_API_KEY`.
   - `ai_analyzer.rs` used `/v1/` endpoints (incompatible with `systemInstruction` and `responseMimeType`) and retired models (`gemini-1.5-flash`, `gemini-2.0-flash`, `gemini-1.5-flash-latest`, `gemini-1.5-pro`). Fixed by switching to `/v1beta/` active models, adding `GEMINI_MODEL` support, `/v1beta/models` discovery, `thought`-part filtering, and fence stripping.
2. **Heuristic fallback missed all signals in the USPS smishing message**:
   - `URGENT_PATTERN` failed on `"within 24 hours"` because `(hour|hr|minute|min)\b` lacked plural `s?`. Fixed to `(hours?|hrs?|minutes?|mins?|days?)` and added phrases like `returned to sender` and `held at our facility`.
   - Added courier brands (`USPS`, `Royal Mail`, `Canada Post`, `AusPost`, `SingPost`, `DPD`, etc.) and `ADVANCE_FEE_SCAM` (+20) for redelivery/customs/processing fee demands with a negation guard.
   - Added courier/bank official domains to `LEGITIMATE_BRANDS` and delimiter-safe `BRAND_IMPERSONATION` + `MISLEADING_DOMAIN` detection in `url_rules.rs`, avoiding false positives on words like `backups.com` or official `tools.usps.com`.
3. **UI & API lacked AI/Fallback visibility**:
   - `/api/v1/health` now returns `ai_configured: bool`.
   - `LandingPage.jsx` and `ScanResult.jsx` now render an explicit `Heuristic Engine (AI Fallback)` badge when `is_ai_powered` is `false` (and `Gemini AI` / `Google Gemini AI` when `true`).
   - `LandingPage.jsx` URL classifier regex now detects bare `.co` links like `usps-redelivery-track.co/confirm?id=9274810356` as `input_type: 'url'`.

---

## 5. Environment Variables & Important Notes

### Backend (`scamshield/backend/.env` and `.env.example`)
- `DATABASE_URL` — PostgreSQL connection string (required).
- `JWT_SECRET` — Signing secret for access tokens (required).
- `JWT_ACCESS_TOKEN_EXPIRY` — Default `900` seconds.
- `JWT_REFRESH_TOKEN_EXPIRY` — Default `604800` seconds.
- `FRONTEND_ORIGIN` — CORS origin (default `http://localhost:5173`; backend also allows `localhost:5173`, `localhost:3000`, and `https://*.vercel.app`).
- `HOST` / `PORT` — Defaults `0.0.0.0` / `8080`.
- `GEMINI_API_KEY` — Optional; required for live Google Gemini analysis. **Currently unset in local `scamshield/backend/.env`.**
- `GEMINI_MODEL` — Optional model override (e.g., `gemini-3.5-flash-lite`).

### Frontend (`scamshield/frontend/.env`)
- `VITE_API_URL` — Currently `/api/v1` locally (proxied by Vite dev server `/api` -> `http://localhost:8080`). `api.js` auto-appends `/api/v1` if omitted.

### Architecture Gotchas for Next AI
- `Config` struct literals are constructed directly inside unit tests in `routes/{admin,auth,dashboard,history,scanner}.rs` and `middleware/auth_middleware.rs`. Adding fields to `Config` requires updating those test initializers.
- `detection_rules` table (`RuleRepository`) is managed in Admin UI and counted in `DashboardService`, while runtime scanning evaluates `keyword_rules`, `url_rules`, `message_rules`, and `AiAnalyzer` directly. Note that `ADVANCE_FEE_SCAM` and `BRAND_IMPERSONATION` are not yet in migration `20240101000003_create_detection_rules.sql`.
- `history_handler` / `ScannerService::get_scan_detail` loads persisted scans without storing `ai_analysis`, so historical scan detail responses return `ai_analysis: None, is_ai_powered: false`.

---

## 6. Database Schema & API Endpoints

### Migrations (`scamshield/backend/migrations/`)
1. `users`: `id`, `name`, `email`, `password_hash` (Argon2id), `role` (`user`|`admin`), timestamps.
2. `scans` & `scan_findings`: `scans` (`user_id`, `input_type`, `input_content`, `risk_score`, `risk_level`, `analyzed_at`); `scan_findings` (`scan_id`, `rule_code`, `category`, `description`, `severity`, `score_contribution`, `evidence`).
3. `detection_rules`: Seeded with 15 default rule metadata rows.
4. `refresh_tokens`: `user_id`, `token_hash` (SHA-256), `expires_at`, `revoked_at`.
5. `tryhackme_schema`: `learning_paths`, `rooms`, `room_tasks` (extra schema tables).

### Backend Routes (`main.rs` + `/api/v1`)
- `GET /health` & `GET /api/v1/health` (public; `/api/v1/health` returns `ai_configured`)
- `POST /api/v1/auth/{register,login,refresh}`, `GET /api/v1/auth/me`, `POST /api/v1/auth/logout`
- `POST /api/v1/scanner/demo` (public)
- `POST /api/v1/scanner/{analyze,message,url}` (Bearer auth)
- `GET /api/v1/history/`, `GET|DELETE /api/v1/history/:id` (Bearer auth)
- `GET /api/v1/dashboard/{,stats,recent-scans,risk-distribution}` (Bearer auth)
- `GET /api/v1/admin/{dashboard,stats}`, `GET|POST /api/v1/admin/rules`, `PATCH|DELETE /api/v1/admin/rules/:id` (Admin Bearer auth)

### Frontend Routes (`App.jsx`)
- Public: `/` (`LandingPage`)
- Public-only: `/login`, `/register`
- Protected: `/dashboard`, `/scanner/message`, `/scanner/url`, `/history`, `/profile`
- Admin-only: `/admin`

---

## 7. Verification Commands & Latest Test Status

Verified after the latest edits (2026-12-05):

- **Backend unit & route tests**:
  ```bash
  cd scamshield/backend && cargo test --lib -q
  ```
  Result: **77 passed, 0 failed** (covers heuristics, USPS smishing positive/negative cases, hybrid floor merge, mocked Gemini `404` fallback & model discovery, `/api/v1/health`, `/api/v1/scanner/demo`, auth/JWT/Argon2id/middleware).
- **Backend target check**:
  ```bash
  cd scamshield/backend && cargo check --all-targets
  ```
  Result: **Passed with 0 warnings/errors**.
- **Frontend unit & component tests**:
  ```bash
  cd scamshield/frontend && npm test
  ```
  Result: **10 test files, 26 tests passed** (includes `LandingPage.test.jsx` and `ScanResult.test.jsx`).
- **Frontend production build**:
  ```bash
  cd scamshield/frontend && npm run build
  ```
  Result: **Succeeded** (outputs gitignored bundle in `scamshield/frontend/dist/`).

Note: Live PostgreSQL integration and live Google Gemini API calls with a real API key were not executed in this environment because Postgres is not running locally and `GEMINI_API_KEY` is unset.
