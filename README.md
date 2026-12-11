# Neth market analysis service

This private Rust service streams evidence for grid procurement, Belgian balancing-market questions, and ENGIE meeting preparation. User sessions, access control, approvals and stored conversations belong to the backend. The service never places an order.

## Running the service

Use the service directory as the container build context. Copy the non-secret settings from `.env.example` to a local, ignored `.env`. For the project’s Apple container runtime:

```sh
container build -t neth-ai-core:local .
container run --rm --env-file .env -p 127.0.0.1:8080:8080 neth-ai-core:local
```

Azure Container Registry runs the locked Cargo tests and release build in the Dockerfile. The final Ubuntu 24.04 image runs as UID 65532. Terraform provides private ingress and the model connection required for chat. The evidence store and classifier connections are optional. Configure Git hooks with `git config core.hooksPath .githooks` and install Gitleaks for local commits. The verification profile scans the complete Git history with `docker compose --profile verification run --rm --no-deps secret-scan`. The same check runs weekly in GitHub Actions.

Run `python3 tests/public_sources.py [service-base-url]` against a sandbox service to exercise the live dashboard and analysis routes. Exit code 1 reports a service or contract failure. Exit code 2 identifies a publisher evidence gap that prevented verification.

## Integration

- `GET /health` and `GET /healthz` report process health.
- `GET /v1/signals` accepts an optional uppercase EU member country code in the `country` query parameter. The default `EU` view has four source statuses. Country views add a separately labeled manufacturing index. Each status distinguishes a published value, an empty series, an unavailable source or an out-of-scope source.
- `POST /v1/analyze` returns newline-delimited JSON. Every line carries the caller’s request ID. Started and terminal trace records represent measured work. The stream terminates with a model-generated answer or a typed model error. Market answers retain localized cards, source citations, provenance and the recommendation’s human-review flag. Conversational replies have empty evidence and citation lists. Disconnecting aborts outstanding analysis.

```sh
curl --no-buffer http://127.0.0.1:8080/v1/analyze \
  -H 'Content-Type: application/json' \
  -d '{"request_id":"example-1","locale":"en","prompt":"What if copper prices rise 5% next quarter?"}'
```

Supported locales are en, es, de, fr and it. The request also accepts prior turns with `role` and `text`, an optional `country` (the same codes as the dashboard), a material (`cable`, `line` or `substation`), `horizon_months` from 1 to 6 and `shock_pct` above −100 and at most 10,000. Dates in citations identify a publication or a measurement as specified by `published_at` and `observed_at`.

## Sources and limits

Eurostat monthly industrial producer-price indices cover copper, aluminium and electrical equipment in the selected geography. The service verifies the publisher’s returned geography before using values. National series can be empty. Belgian settlement data and ENGIE Belgium releases are scoped to Belgium within the Belgian and EU views. German and French requests retrieve the publisher’s German and French dataset and sector labels. Other requests and dashboard snapshots use its English edition. The analysis checks the publisher’s declared language before displaying a citation. A current observation and historical scenarios help a buyer frame a supplier enquiry. Availability, delivered costs, delivery dates and quantities require supplier evidence. The historical comparison uses observed changes over the same elapsed number of calendar months, including publication lag. Unsupported, stale and insufficient-history cases are shown explicitly.

Equipment lead-time questions use published procurement research. The IEA reports worldwide observations from its 2024 transmission-equipment industry survey. ENTSO-E’s 2026 assessment provides a European benchmark for transformers rated 245–420 kV. Each answer retains the report date, equipment class, original unit and range or inequality. The service withholds vendor-specific delivery dates and stock levels unless supplier evidence is available. There is no verified overhead-conductor lead-time benchmark in these reports.

Each benchmark includes its reader citation in `url`, the exact publisher PDF in `verification_url`, the complete edition’s SHA-256 in `evidence_sha256`, and the latest successful check in `verified_at`. The first successful check hashes the complete official PDF. Subsequent checks can revalidate that edition using its publisher-issued ETag. If an edition changes, the service withholds its figures until the new document is reviewed. The IEA’s published figures appear on page 8 and the ENTSO-E transformer benchmark on page 16.

Elia dataset ods162 supplies Belgian quarter-hour imbalance prices in EUR/MWh. Data issues are preserved for inspection and invalid prices are excluded from the summary. The ENGIE Belgium adapter rechecks two dated Vilvoorde releases in French and Dutch, groups translations by event, and verifies the reviewed passages before attributing claims.

A configured model reads the recent conversation to route the question, then writes the reply using the results of the tools that ran. Its traces are named `model_intent` and `model_answer`. The stream reports `model_unavailable` when a model credential is unavailable and `model_failed` when a model call fails. See the workspace interaction reference in [English](https://github.com/20261209-hack-BE-BRU-BRU-Grid-Infra/project-knowledge-graph/blob/main/workspace/interaction-reference/interaction-reference-en.md) or [Spanish](https://github.com/20261209-hack-BE-BRU-BRU-Grid-Infra/project-knowledge-graph/blob/main/workspace/interaction-reference/interaction-reference-es.md). Service identities, commercial recommendations and price observations remain distinct. The optional shared evidence archive yields dated comparisons and the KEV service classifies dated publisher statements. Configure only a scoped archive-reader token. All external request destinations are fixed by service configuration and source allowlists.
