"""Live HTTP acceptance checks. Exit 2 means a publisher's live evidence was incomplete."""

import json
import math
import sys
import unicodedata
import uuid
from datetime import date, datetime
from urllib.error import URLError
from urllib.parse import parse_qs, urlsplit
from urllib.request import Request, urlopen


LEAD_TIME_EDITIONS = {
    "IEA": ("https://iea.blob.core.windows.net/assets/744ff0bb-905a-4f9f-83e3-2d04ce99e09c/"
            "BuildingtheFutureTransmissionGrid.pdf",
            "857489f872e85c0a7cdd46ef7d7aed81346b52a3379d26f07c19ffbbb0d9384f"),
    "ENTSO-E": ("https://eepublicdownloads.blob.core.windows.net/public-cdn-container/clean-documents/"
                "Publications/Position%20papers%20and%20reports/2026/"
                "entso-e_report_investment_supply_chain_assessment_2026_261030.pdf",
                "df1d44a3e67e7707889dfeeab95045ac5828a7ca10b1e42dea0b84f129722ba7"),
}


class Incomplete(Exception):
    """The service disclosed missing or unusable evidence for this check."""


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def request(url, payload=None):
    data = json.dumps(payload).encode() if payload is not None else None
    headers = {"Content-Type": "application/json", "User-Agent": "Neth-Public-Source-Smoke/1"}
    with urlopen(Request(url, data=data, headers=headers), timeout=100) as response:
        body = response.read(2_000_001)
        require(len(body) < 2_000_001, "response exceeded size limit")
        return response.headers.get_content_type(), body


def official(raw, hostname):
    url = urlsplit(raw)
    require(url.scheme == "https" and url.hostname == hostname and url.username is None
            and url.password is None and url.port in (None, 443), "untrusted citation URL")
    return url


def check_follow_ups(presentation):
    require(isinstance(presentation, dict) and set(presentation) == {"kind", "questions"}
            and presentation["kind"] == "follow_up", "invalid follow-up presentation")
    questions = presentation["questions"]
    require(isinstance(questions, list) and 1 <= len(questions) <= 3, "expected one to three follow-ups")
    for question in questions:
        require(isinstance(question, str) and 1 <= len(question) <= 180 and question == question.strip(),
                "invalid follow-up question length or whitespace")
        require(not any(unicodedata.category(c) in {"Cc", "Cs"} or c in "\u061c\u200e\u200f"
                        or "\u2028" <= c <= "\u202e" or "\u2066" <= c <= "\u2069" for c in question),
                "follow-up question contains a control character or line break")
    require(len(set(questions)) == len(questions), "repeated follow-up question")


def analyze(base, locale, prompt, *, country=None, history=None, expect_web_search=False):
    run = str(uuid.uuid4())
    payload = {"request_id": run, "locale": locale, "prompt": prompt}
    if history is not None:
        payload["history"] = history
    if country is not None:
        payload["country"] = country
    mime, raw = request(base + "/v1/analyze", payload)
    require(mime == "application/x-ndjson", "response must use NDJSON")
    events = [json.loads(line) for line in raw.splitlines()]
    require(events and all(e["request_id"] == run for e in events), "mixed or missing request IDs")
    answer = events[-1]
    active, finished = set(), {}
    for event in events[:-1]:
        tool, status = event["tool"], event["status"]
        require(event["type"] == "trace" and event["id"] == tool and event["detail"], "invalid tool trace")
        if status == "started":
            require(tool not in active, "overlapping traces for one tool")
            active.add(tool)
        else:
            require(tool in active and status in {"completed", "failed"}, "unmatched tool status")
            require(type(event["duration_ms"]) is int and event["duration_ms"] >= 0, "missing measured tool duration")
            active.remove(tool)
            finished[tool] = status
    require(not active and finished.get("model_intent") == "completed", "open or absent tool traces")
    if finished.get("web_search") == "failed":
        require(answer["type"] == "error" and answer.get("code") == "model_failed"
                and not {"text", "cards", "sources", "data", "presentation"} & answer.keys(),
                "failed lookup did not terminate with a model error")
        require(expect_web_search, "unexpected failed web lookup for this topic")
        return answer, finished
    require(answer["type"] == "answer" and answer["data"]["request_locale"] == locale, "missing localized final answer")
    require(isinstance(answer["cards"], list) and answer["text"] and answer["approval_required"] == answer["requires_review"], "incomplete answer")
    intent_model = answer["data"].get("intent_model")
    require(isinstance(intent_model, str) and intent_model.strip(), "missing intent model receipt")
    answer_tool = "web_search" if answer["data"]["status"] == "web_research" else "model_answer"
    require(finished.get(answer_tool) == "completed" and answer["data"].get("answer_model") == intent_model,
            "missing completed answer model receipt")
    if "presentation" in answer:
        check_follow_ups(answer["presentation"])
    return answer, finished


def publisher(answer, tools, name):
    require(name in tools, f"request did not dispatch {name}")
    if tools[name] == "failed":
        require(answer["data"]["reason"] == "no_source" and not answer["requires_review"], "publisher failure lacks abstention")
        require(not answer["sources"] and any(c["type"] == "evidence_gap" for c in answer["cards"]), "unsourced publisher claim")
        raise Incomplete(f"{name} retrieval failed; verified explicit abstention")


def health(base):
    require(json.loads(request(base + "/health")[1]) == {"service": "neth-ai-core", "status": "ok"}, "service is unhealthy")


def dashboard(base):
    snapshot = json.loads(request(base + "/v1/signals")[1])
    datetime.fromisoformat(snapshot["retrieved_at"].replace("Z", "+00:00"))
    states = {item["material"]: item for item in snapshot["source_status"]}
    signals = {item["material"]: item for item in snapshot["signals"]}
    require(len(snapshot["source_status"]) == 4 and set(states) == {"cable", "line", "substation", "power_market"}, "missing dashboard feeds")
    require(len(signals) == len(snapshot["signals"]) and signals.keys() <= states.keys(), "duplicate or unknown signal")
    missing = []
    for material, state in states.items():
        is_power = material == "power_market"
        if state["status"] == "unavailable":
            require(material not in signals, "failed feed has a displayed measurement")
            missing.append(material)
            continue
        require(state["status"] == "ok" and state["freshness"] in {"stale", "current"}, "invalid feed state")
        if is_power and not state["value_available"]:
            require(material not in signals, "withheld Elia price appears in the dashboard")
            continue
        signal = signals[material]
        official(signal["url"], "opendata.elia.be" if is_power else "ec.europa.eu")
        require(signal["observed_at"] and math.isfinite(signal["value"]), "undated or non-finite signal")
        require(signal["unit"] == ("EUR/MWh" if is_power else "Index (2021 = 100)"), "incorrect dashboard units")
    if missing:
        raise Incomplete("unavailable dashboard feeds: " + ", ".join(missing))


def copper(base):
    answer, tools = analyze(base, "de", "Wenn der Preis für Kupfer in 2 Monaten um 5 Prozent sinkt?")
    publisher(answer, tools, "eurostat_series")
    data = answer["data"]
    source = next(s for s in answer["sources"] if s["publisher"] == "Eurostat")
    url = official(source["url"], "ec.europa.eu")
    params = parse_qs(url.query)
    require(url.path.endswith("/sts_inpp_m") and all(params.get(k) == [v] for k, v in
            {"geo": "EU27_2020", "nace_r2": "C2444", "lang": "de", "unit": "I21"}.items()), "incorrect Eurostat series")
    require(source["language"] == "de" and data["source_metadata"]["language"] == "de"
            and data["unit"] == "Index (2021 = 100)" and data["material"] == "cable", "incorrect material, unit or language")
    analysis = data["analysis"]
    last = analysis["latest"]
    require(analysis["horizon_months"] == 2 and source["observed_at"] == last["date"], "scenario horizon or evidence date differs")
    try:
        published = json.loads(request(source["url"])[1])
    except (URLError, TimeoutError) as exc:
        raise Incomplete("independent Eurostat retrieval unavailable") from exc
    position = published["dimension"]["time"]["category"]["index"][last["date"][:7]]
    values = published["value"]
    observed = values[position] if isinstance(values, list) else values[str(position)]
    require(published["extension"]["lang"].lower() == "de" and math.isclose(last["value"], observed), "Eurostat observation differs")
    if analysis["forecast"] is None:
        require(data["status"] in {"stale_source", "insufficient_history"} and not answer["requires_review"], "unexplained scenario refusal")
        raise Incomplete("Eurostat data insufficient for a live scenario: " + data["status"])
    f = analysis["forecast"]
    require(tools["historical_scenarios"] == "completed" and f["shock_pct"] == -5 and
            math.isclose(f["what_if_value"], last["value"] * 0.95) and answer["requires_review"], "incorrect signed scenario or review gate")
    require(any(c["type"] == "scenario" and "-5,00%" in c["body"] for c in answer["cards"]), "missing German scenario card")


def power(base):
    answer, tools = analyze(base, "en", "What is the latest Belgian imbalance settlement price?")
    publisher(answer, tools, "elia_settlements")
    sample = answer["data"]["power_market"]
    require(sample["price_unit"] == "EUR/MWh" and sample["resolution"] == "PT15M", "wrong Elia unit or resolution")
    latest = sample["observations"][-1]
    require(sample["as_of"] == latest["interval_start"] and sample["latest_quality"] == latest["quality"], "incorrect latest interval")
    require(official(sample["source_url"], "opendata.elia.be").path.endswith("/ods162/records")
            and official(sample["archive_url"], "opendata.elia.be").path.endswith("/ods134/records"), "incorrect Elia dataset")
    require(answer["sources"][0]["observed_at"] == sample["as_of"] and not answer["requires_review"], "incorrect Elia provenance or review")
    prices = [r["published_price"] for r in sample["observations"] if r["quality"] in {"Validated", "NotValidated"} and r["published_price"] is not None]
    r = sample["price_range"]
    require((r["included_count"], r["minimum"], r["maximum"]) ==
            (len(prices), min(prices, default=None), max(prices, default=None)), "flagged or missing price entered aggregate")
    value = latest["published_price"] if latest["quality"] in {"Validated", "NotValidated"} else None
    visible = " ".join([answer["text"], *(card["body"] for card in answer["cards"])])
    require(sample["latest_price"] == value and latest["quality"] in visible, "incorrect latest value or hidden quality")
    if value is None:
        require("no usable price" in visible, "missing explicit price abstention")


def party(base):
    answer, tools = analyze(base, "fr", "Préparer un rendez-vous avec ENGIE sur sa batterie à Vilvorde.")
    publisher(answer, tools, "publisher_releases")
    info = answer["data"]["partner"]
    visible = " ".join([answer["text"], *(c["body"] for c in answer["cards"])]).lower()
    require("disponibilité actuelle" in visible and "préqualification" in visible, "historical publisher limitations hidden")
    classified = answer["data"].get("decision_model")
    require(answer["requires_review"] is bool(classified), "classifier review flag does not match the available evidence")
    if classified:
        cards = [card for card in answer["cards"] if card["type"] == "decision_model"]
        require(classified["review_required"] and len(cards) == len(classified["decisions"]),
                "classifier outputs lack visible review cards")
        for card in cards:
            require(len(card["sources"]) == 1 and card["sources"][0].get("published_at"),
                    "classifier card lacks a dated source")
    citations = set()
    rows = []
    for claim in info["claims"]:
        when = claim["published_at"]
        date.fromisoformat(when)
        for s in claim["evidence"]:
            link = official(s["url"], "corporate.press.engie.be")
            require(s["published_at"] == when == s["date"] and link.path != "/" and len(s["passage_sha256"]) == 64, "unverified claim")
            citations.add(s["url"])
            rows.append((when, s["language"]))
    require(citations == {s["url"] for s in answer["sources"]}, "answer citations differ from claim evidence")
    if info["unverified_editions"]:
        raise Incomplete("ENGIE publisher evidence unavailable or changed for one or more editions")
    require(len(citations) == len(rows) == 4 and set(rows) == {(d, lang) for d in ("2025-11-14", "2026-01-26")
            for lang in ("fr", "nl")}, "missing or duplicated ENGIE dates or language editions")


def conversation(base):
    token = "Juniper-" + uuid.uuid4().hex[:8]
    prompt = f"Hi, my project nickname is {token}. Greet me briefly."
    greeting, first_tools = analyze(base, "en", prompt)
    require("presentation" in greeting, "greeting lacks model-generated follow-up questions")
    history = [{"role":"user","text":prompt}, {"role":"assistant","text":greeting["text"]}]
    recalled, next_tools = analyze(base, "en", "What project nickname did I give you? Reply with just the name.", history=history)
    for answer, tools in [(greeting, first_tools), (recalled, next_tools)]:
        require(answer["data"]["status"] == "conversation" and answer["cards"] == [] and answer["sources"] == []
                and not answer["requires_review"], "chat turn included unsupported evidence or review")
        require(set(tools) == {"model_intent", "model_answer"}, "greeting or recall invoked a market tool")
    require(token in recalled["text"] and greeting["text"] != recalled["text"], "reply ignored the conversation history")


def unsupported(base):
    answer, tools = analyze(base, "en", "Write a recipe for a carrot cake.")
    require(answer["data"]["reason"] == "unsupported" and not answer["requires_review"] and not answer["sources"],
            "out-of-scope request resulted in evidence or a proposed action")
    require(all(c["type"] == "evidence_gap" for c in answer["cards"]) and not
            ({"eurostat_series", "elia_settlements", "publisher_releases", "historical_scenarios", "kev_decisions"} & tools.keys()),
            "out-of-scope request dispatched a market action")


def lead_time_evidence(base, locale, prompt, material):
    answer, tools = analyze(base, locale, prompt)
    require(not {"eurostat_series", "historical_scenarios"} & tools.keys(), "a price tool answered a delivery question")
    require("equipment_lead_times" in tools, "missing lead-time retrieval")
    data = answer["data"]
    if tools["equipment_lead_times"] == "failed":
        require(data["status"] == "insufficient_evidence" and not answer["requires_review"]
                and not answer["sources"], "publisher failure produced a delivery estimate")
        raise Incomplete("lead-time publisher unavailable; verified abstention")
    require(data["status"] == "historical_benchmark" and data["material"] == material,
            "missing scoped historical lead-time answer")
    availability = data["availability"]
    require(availability["supplier_stock"] is None and availability["supplier_lead_time"] is None,
            "a public benchmark became a supplier commitment")
    cards = answer["cards"]
    require(answer["requires_review"] and any(c["type"] == "recommendation" for c in cards), "supplier review missing")
    citations = {(s["url"], s["published_at"]) for s in answer["sources"]}
    observations = [c for c in cards if c["type"] == "observation"]
    records = availability["benchmarks"]
    require(records and len(observations) == len(records), "lead-time scopes missing from visible cards")
    for record in records:
        citation = (record["url"], record["published_at"])
        require(citation in citations and any(citation in {(s["url"], s["published_at"]) for s in c["sources"]}
                for c in observations), "benchmark lacks dated card attribution")
        date.fromisoformat(record["published_at"])
        retrieved = datetime.fromisoformat(record["verified_at"].replace("Z", "+00:00"))
        require(retrieved.utcoffset() is not None, "benchmark lacks a verification timestamp")
        expected = LEAD_TIME_EDITIONS.get(record["publisher"])
        require((record["verification_url"], record["evidence_sha256"]) == expected,
                "benchmark receipt does not identify the reviewed publisher PDF and its digest")
    return records, " ".join(c["body"] for c in cards).lower()


def cable_lead_time(base):
    records, visible = lead_time_evidence(base, "en", "What lead time should I allow for high-voltage cables?", "cable")
    expected = {"global_transmission_cable": {"kind": "range", "lower": 24, "upper": 36},
                "global_direct_current_cable": {"kind": "more_than", "lower": 60}}
    require(len(records) == 2 and {r["scope"]: r["months"] for r in records} == expected,
            "general cable range versus specialist DC threshold changed")
    for record in records:
        link = official(record["url"], "www.iea.org")
        require(link.path == "/reports/building-the-future-transmission-grid/executive-summary"
                and record["published_at"] == "2025-02-25" and record["study_year"] == 2024,
                "incorrect IEA survey provenance")
    require(all(term in visible for term in ("2–3 years", "more than 5 years", "2024", "supplier")),
            "cable range, threshold, survey year or supplier qualification hidden")


def transformer_lead_time(base):
    records, visible = lead_time_evidence(base, "de", "Welche Lieferzeit gilt für große Transformatoren?", "substation")
    by_scope = {r["scope"]: r for r in records}
    expected = {"global_large_power_transformer": {"kind": "up_to", "upper": 48},
                "european_transformer_245_to_420_kv": {"kind": "at_least", "lower": 36}}
    for scope, record in by_scope.items():
        require(record["months"] == expected[scope], "incorrect transformer duration or inequality")
    if expected.keys() != by_scope.keys():
        raise Incomplete("transformer benchmark missing from a publisher; full two-source comparison unverified")
    international = by_scope["global_large_power_transformer"]
    regional = by_scope["european_transformer_245_to_420_kv"]
    official(international["url"], "www.iea.org")
    pdf = official(regional["url"], "eepublicdownloads.blob.core.windows.net")
    require(regional["published_at"] == "2026-11-03" and pdf.fragment == "page=16"
            and pdf.path.endswith("entso-e_report_investment_supply_chain_assessment_2026_261030.pdf"),
            "incorrect ENTSO-E report or page attribution")
    require(all(term in visible for term in ("bis zu 4 jahre", "mindestens 36 monate", "anbieter", "2024")),
            "German transformer bounds or supplier qualification hidden")


def overhead_lead_time(base):
    answer, tools = analyze(base, "en", "What lead time should I allow for an overhead transmission line?")
    require(answer["data"]["status"] == "insufficient_evidence" and not answer["sources"]
            and not answer["requires_review"], "unsupported conductor lead time produced a transaction or claim")
    require(any(c["type"] == "evidence_gap" for c in answer["cards"])
            and not {"eurostat_series", "historical_scenarios"} & tools.keys(), "missing lead-time evidence gap")


if __name__ == "__main__":
    if len(sys.argv) > 2:
        sys.exit("usage: python3 public_sources.py [service-base-url]")
    base = (sys.argv[1] if len(sys.argv) == 2 else "http://127.0.0.1:8080").rstrip("/")
    failed = incomplete = False
    for check in (health, dashboard, conversation, copper, power, party, unsupported,
                  cable_lead_time, transformer_lead_time, overhead_lead_time):
        try:
            check(base)
            print("PASS", check.__name__, flush=True)
        except Incomplete as exc:
            print("INCOMPLETE", check.__name__, str(exc), flush=True)
            incomplete = True
        except Exception as exc:
            detail = str(exc) if isinstance(exc, (AssertionError, KeyError)) else type(exc).__name__
            print("FAIL", check.__name__, detail, flush=True)
            failed = True
    sys.exit(1 if failed else 2 if incomplete else 0)
