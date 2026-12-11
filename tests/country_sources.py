"""Compare selected-market signals and briefings with fresh publisher observations.

Run against the core's HTTP origin. Exit 2 means the live data needed for at
least one comparison could not be verified. This test never creates a price
or assumes that a country still publishes the observations seen on a prior run.
"""

import json
import sys
from functools import lru_cache
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qsl, urlencode, urlsplit

from public_sources import Incomplete, analyze, official, request, require


DATASET = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m"
MATERIALS = {"cable": "C2444", "line": "C2442", "substation": "C2711"}
SECTORS = {**MATERIALS, "manufacturing": "C"}
GEO = {"EU": "EU27_2020", "GR": "EL"}


def filters(country, material, language):
    return {"freq": "M", "indic_bt": "PRC_PRR", "nace_r2": SECTORS[material],
            "s_adj": "NSA", "unit": "I21", "geo": GEO.get(country, country),
            "lang": language, "lastTimePeriod": "60"}


@lru_cache(maxsize=40)
def published(country, material, language):
    expected = filters(country, material, language)
    try:
        dataset = json.loads(request(DATASET + "?" + urlencode(expected))[1])
    except (URLError, TimeoutError) as exc:
        raise Incomplete(f"{country} {material}: independent Eurostat query unavailable") from exc
    require(dataset["source"] == "ESTAT" and dataset["class"] == "dataset", "invalid official response")
    for axis in ("freq", "indic_bt", "nace_r2", "s_adj", "unit", "geo"):
        require(dataset["dimension"][axis]["category"]["index"] == {expected[axis]: 0},
                f"publisher dimensions differ at {axis}")
    require(dataset["extension"]["lang"].lower() == language, "publisher language changed")
    periods = dataset["dimension"]["time"]["category"]["index"]
    require(0 < len(periods) <= 60, "publisher range changed")
    values, flags = dataset["value"], dataset.get("status", {})
    history = []
    for month, index in sorted(periods.items()):
        value = values[index] if isinstance(values, list) else values.get(str(index))
        if value is not None:
            flag = flags[index] if isinstance(flags, list) else flags.get(str(index))
            history.append((month + "-01", value, flag or None))
    return history


def check_url(raw, country, material, language):
    url = official(raw, "ec.europa.eu")
    expected = filters(country, material, language)
    require(url.path == "/eurostat/api/dissemination/statistics/1.0/data/sts_inpp_m"
            and sorted(parse_qsl(url.query, keep_blank_values=True)) == sorted(expected.items()),
            f"{country} {material}: citation filters differ")


def metric(country, material, history):
    latest = history[-1] if history else (None, None, None)
    return {"country": country, "material": material, "official_observations": len(history),
            "latest_month": latest[0], "index": latest[1], "flag": latest[2]}


def eurostat_signal(country, material, state, signal):
    require(state["country"] == country and state["source"] == "Eurostat"
            and state["geo"] == GEO.get(country, country), "wrong signal status scope")
    check_url(state["url"], country, material, "en")
    history = published(country, material, "en")
    if state["status"] == "unavailable" and signal is None:
        raise Incomplete(f"{country} {material}: service could not retrieve the publisher dataset")
    if not history:
        require(state["status"] == "ok" and state["value_available"] is False and signal is None,
                f"{country} {material}: publisher with no numeric observations did not produce an explicit gap")
    else:
        require(state["status"] == "ok" and state["value_available"] is True and signal,
                f"{country} {material}: missing dashboard value")
        require(signal["source"] == "Eurostat" and signal["unit"] == "Index (2021 = 100)"
                and signal["country"] == country and signal["geo"] == GEO.get(country, country),
                "wrong national measurement/source")
        check_url(signal["url"], country, material, "en")
        require(signal["history"] == [{"date": day, "value": value} for day, value, _ in history],
                f"{country} {material}: dashboard history differs from published periods or values")
        require((signal["observed_at"], signal["value"], signal.get("quality")) == history[-1],
                f"{country} {material}: latest dashboard value or quality differs")
    return metric(country, material, history)


def dashboard(base, country, *, legacy=False):
    url = base + "/v1/signals" + ("" if legacy else "?" + urlencode({"country": country}))
    snapshot = json.loads(request(url)[1])
    require(snapshot["country"] == country, "dashboard country differs")
    states = {row["material"]: row for row in snapshot["source_status"]}
    signals = {row["material"]: row for row in snapshot["signals"]}
    sectors = MATERIALS if country == "EU" else SECTORS
    require(set(states) == {*sectors, "power_market"} and len(snapshot["source_status"]) == len(states)
            and len(signals) == len(snapshot["signals"]) and signals.keys() <= states.keys(),
            "duplicate or unrecognized dashboard material")
    compared = [eurostat_signal(country, material, states[material], signals.get(material))
                for material in sectors]
    power = states["power_market"]
    require(power["country"] == "BE", "Elia geography changed")
    if country in {"EU", "BE"}:
        require(power["status"] in {"ok", "unavailable"}, "Belgian coverage was hidden")
        if "power_market" in signals:
            require(signals["power_market"]["country"] == "BE" and
                    signals["power_market"]["unit"] == "EUR/MWh" and "history" not in signals["power_market"],
                    "Elia market, unit or scope changed")
    else:
        require(power["status"] == "out_of_scope" and "power_market" not in signals,
                "a Belgian balancing signal leaked into a different national market")
    return {"country": country, "legacy": legacy, "series": compared, "elia_status": power["status"]}


def copper_brief(base, country, locale, prompt="Eurostat copper producer prices"):
    answer, tools = analyze(base, locale, prompt, country=country)
    data = answer["data"]
    language = locale if locale in {"de", "fr"} else "en"
    history = published(country, "cable", language)
    require(data["country"] == country and "eurostat_series" in tools, "brief country or tool differs")
    metadata = data["source_metadata"]
    require(metadata["geo"] == GEO.get(country, country) and metadata["country"] == country
            and metadata["language"] == language, "brief geography or source language differs")
    check_url(metadata["url"], country, "cable", language)
    failed_retrieval = tools["eurostat_series"] == "failed"
    if failed_retrieval or not history:
        require(not answer["requires_review"] and not answer["sources"]
                and not data.get("analysis") and all(card["type"] == "evidence_gap" for card in answer["cards"]),
                "empty national series produced a price or purchase recommendation")
        if failed_retrieval:
            raise Incomplete(f"{country}: the service could not retrieve the national copper series")
    else:
        require(data["unit"] == "Index (2021 = 100)", "brief measurement differs")
        source = next(s for s in answer["sources"] if s["publisher"] == "Eurostat")
        check_url(source["url"], country, "cable", language)
        require(source["country"] == country and source["geo"] == GEO.get(country, country)
                and source["observed_at"] == history[-1][0] and data.get("quality") == history[-1][2],
                "brief reference month or quality differs")
        require(data["history"] == [{"date": day, "value": value} for day, value, _ in history],
                "brief history differs from official months or values")
        require(tools["historical_scenarios"] == "completed" and
                data["analysis"]["latest"] == data["history"][-1],
                "procurement analysis used a different observation")
    return {**metric(country, "cable", history), "locale": locale, "tool": tools["eurostat_series"]}


def foreign_research(base, prompt, tool):
    answer, tools = analyze(base, "en", prompt, country="DE", expect_web_search=True)
    require(tool not in tools, "Belgian-only evidence was used for a German answer")
    if answer["type"] == "error":
        raise Incomplete("No cited German market answer available on this run")
    require(answer["data"]["country"] == "DE", "wrong country for German market research")
    sources = answer["sources"]
    require(tools.get("web_search") == "completed" and answer["data"]["status"] == "web_research"
            and sources and "[1]" in answer["text"] and answer["cards"][0]["sources"] == sources,
            "missing completed, cited German market research")
    require(all(urlsplit(s["url"]).scheme == "https" and urlsplit(s["url"]).hostname == s["publisher"]
                and s["retrieved_at"] for s in sources), "missing public web source receipts")
    return {"country": "DE", "excluded_tool": tool, "sources": len(sources)}


def invalid_scope(base):
    for route, payload in [
        ("/v1/signals?country=US", None),
        ("/v1/analyze", {"request_id": "invalid-scope", "prompt": "Copper", "locale": "en", "country": "US"}),
    ]:
        try:
            request(base + route, payload)
        except HTTPError as exc:
            require(exc.code in {400, 422}, "unexpected validation HTTP status")
        else:
            raise AssertionError("unsupported country was accepted")
    return {"country": "US", "routes_rejected": 2}


def main(base):
    checks = [(f"dashboard_{country}", dashboard, (base, country))
              for country in ("EU", "BE", "DE", "FR", "IT", "ES", "GR", "MT")]
    checks.extend((f"brief_{country}_{locale}", copper_brief, (base, country, locale))
                  for country, locale in (("DE", "de"), ("FR", "fr"), ("IT", "it"), ("GR", "en")))
    checks.extend([
        ("legacy_dashboard", lambda: dashboard(base, "EU", legacy=True), ()),
        ("german_copper_for_buyers", copper_brief, (
            base, "DE", "en", "Show the recent copper price index for Germany. What does it mean for cable buyers?"
        )),
        ("foreign_power", foreign_research, (base, "What are the imbalance settlement prices?", "elia_settlements")),
        ("foreign_partner", foreign_research, (base, "What is ENGIE doing in the German power market?", "publisher_releases")),
        ("validate_country", invalid_scope, (base,)),
    ])
    outcomes = set()
    for name, check, args in checks:
        try:
            evidence = check(*args)
            result = {"status": "passed", "check": name, "evidence": evidence}
        except HTTPError as exc:
            result = {"status": "incomplete" if exc.code in {429, 503} else "failed",
                      "check": name, "reason": f"service returned HTTP {exc.code}"}
        except (Incomplete, URLError, TimeoutError) as exc:
            result = {"status": "incomplete", "check": name, "reason": str(exc)}
        except (AssertionError, KeyError, TypeError, ValueError, StopIteration) as exc:
            result = {"status": "failed", "check": name, "reason": str(exc)}
        print("COUNTRY_CHECK", json.dumps(result, ensure_ascii=False), flush=True)
        outcomes.add(result["status"])
    return 1 if "failed" in outcomes else 2 if "incomplete" in outcomes else 0


if __name__ == "__main__":
    if len(sys.argv) > 2:
        sys.exit("usage: python3 country_sources.py [service-base-url]")
    sys.exit(main((sys.argv[1] if len(sys.argv) == 2 else "http://127.0.0.1:8080").rstrip("/")))
