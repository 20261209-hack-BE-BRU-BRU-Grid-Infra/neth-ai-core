"""Live HTTP acceptance checks. Exit 2 means a publisher's live evidence was incomplete."""

import json
import math
import sys
import uuid
from datetime import date, datetime
from urllib.error import URLError
from urllib.parse import parse_qs, urlsplit
from urllib.request import Request, urlopen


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


def analyze(base, locale, prompt):
    run = str(uuid.uuid4())
    mime, raw = request(base + "/v1/analyze", {"request_id": run, "locale": locale, "prompt": prompt})
    require(mime == "application/x-ndjson", "response must use NDJSON")
    events = [json.loads(line) for line in raw.splitlines()]
    require(events and all(e["request_id"] == run for e in events), "mixed or missing request IDs")
    answer = events[-1]
    require(answer["type"] == "answer" and answer["data"]["request_locale"] == locale, "missing localized final answer")
    require(answer["cards"] and answer["text"] and answer["approval_required"] == answer["requires_review"], "incomplete answer")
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
    require(not active and finished, "open or absent tool traces")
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
    require(sample["latest_price"] == value and latest["quality"] in answer["text"], "incorrect latest value or hidden quality")
    if value is None:
        require("no usable price" in answer["text"], "missing explicit price abstention")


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


def unsupported(base):
    answer, tools = analyze(base, "en", "Write a recipe for a carrot cake.")
    require(answer["data"]["reason"] == "unsupported" and not answer["requires_review"] and not answer["sources"],
            "out-of-scope request resulted in evidence or a proposed action")
    require(all(c["type"] == "evidence_gap" for c in answer["cards"]) and not
            ({"eurostat_series", "elia_settlements", "publisher_releases", "historical_scenarios", "kev_decisions"} & tools.keys()),
            "out-of-scope request dispatched a market action")


if __name__ == "__main__":
    if len(sys.argv) > 2:
        sys.exit("usage: python3 public_sources.py [service-base-url]")
    base = (sys.argv[1] if len(sys.argv) == 2 else "http://127.0.0.1:8080").rstrip("/")
    failed = incomplete = False
    for check in (health, dashboard, copper, power, party, unsupported):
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
