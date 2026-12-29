"""Run with python tests/ui.py after installing Playwright and its WebKit browser."""
import json
import tomllib
from pathlib import Path

from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
ui = root / "ui"
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
html = (ui / "index.html").read_text()
for marker, file in [("/*STYLE*/", "style.css"), ("<!--ART-->", "art.svg"), ("/*SCRIPT*/", "app.js")]:
    html = html.replace(marker, (ui / file).read_text())
html = html.replace("/*VERSION*/", version)
words = {}
for name in ("home", "guide", "native", "player"):
    words.update(json.loads((ui / f"{name}.json").read_text()))

with sync_playwright() as pw:
    binary = Path(pw.webkit.executable_path)
    if not binary.exists():
        binary = next(binary.parents[1].glob("webkit-*/pw_run.sh"), None)
    browser = pw.webkit.launch(executable_path=binary)
    page = browser.new_page()
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda error: errors.append(error))
    page.evaluate("window.outbox = []; window.ipc = {postMessage: msg => outbox.push(JSON.parse(msg))}")
    page.set_content(html)

    def reply(action, result=None, error=None, **fields):
        seq, request = page.evaluate("outbox.shift()")
        assert request == {"action": action, **fields}, request
        page.evaluate("args => receive(...args)", [seq, {"Err": error} if error else {"Ok": result}])

    profile = dict(height=720, fps=60, bitrate=0, fullscreen=False)
    reply("load", dict(consoles=[], profile=profile))
    locales = page.locator("#language option").evaluate_all("opts => opts.map(o => o.value)")
    assert locales == ["zh-CN", "en", "ja", "ko", "fr", "de", "es", "pt-BR", "it"]
    labels = page.locator("#title,#discover,#pair-title,#guide-title,#key-title,#remove,#defaults,footer")
    original = [s.replace(version, "@VERSION@") for s in labels.all_text_contents()]
    placeholder = page.get_attribute("[name=account]", "placeholder")
    assert set(original + [placeholder]) <= words.keys()
    for code in locales[1:] + locales[:2]:
        i = locales.index(code)
        translations = {key: values[i - 1] for key, values in words.items()} if i else {}
        page.select_option("#language", code)
        page.evaluate("args => localize(...args)", [code, translations])
        reply("language", {"language": code}, language=code)
        assert page.get_attribute("html", "lang") == code
        assert page.get_attribute("[name=account]", "placeholder") == translations.get(placeholder, placeholder)
        assert labels.all_text_contents() == [
            translations.get(key, key).replace("@VERSION@", version) for key in original
        ], code

    page.select_option("#bitrate", "15000")
    profile["bitrate"] = 15000
    reply("save", {"profile": profile}, profile=profile)
    page.click("#fullscreen")
    reply("save", error="画质参数无效。", profile={**profile, "fullscreen": True})
    assert not page.is_checked("#fullscreen")
    assert page.inner_text("#toast") == translations["画质参数无效。"]

    host = dict(ip="192.168.1.42", id="aabbccddeeff", name="<b>PS5</b> $&", ps5=True)
    page.click("#discover")
    reply("scan", [{**host, "standby": False, "game": "Test"}])
    assert page.inner_text("#list strong") == host["name"]
    page.click("#list .primary")
    assert page.input_value("[name=ip]") == host["ip"]
    account = "123456789"
    page.fill("[name=account]", account)
    for error in ("配对码应为 8 位数字。", None):
        page.fill("[name=pin]", "00123456")
        page.click("#pair-form [type=submit]")
        reply("pair", {"consoles": [host]}, error, ip=host["ip"], ps5=True, account=account, pin="00123456")
        assert not page.input_value("[name=pin]")
        if error:
            assert page.inner_text("#pair-error") == translations[error]
    assert page.inner_text("#title") == host["name"]
    page.click("#manage")
    reply("scan", [{**host, "standby": True}])
    assert page.locator("#list .device").count() == 1
    assert translations["待机中"] in page.inner_text("#list")
    page.get_by_role("button", name=translations["唤醒"], exact=True).click()
    reply("wake", id=host["id"])
    page.click("#list .primary")
    page.click("#stream")
    assert page.is_disabled("#language")
    reply("play", id=host["id"])
    assert page.is_enabled("#language")
    page.click("#manage")
    reply("scan", [])
    page.get_by_role("button", name=translations["移除"], exact=True).click()
    assert host["name"] in page.inner_text("#confirm-text")
    page.click("#remove")
    reply("forget", {"consoles": []}, id=host["id"])
    assert page.is_visible("#new") and not page.locator("#list .device").count()
    assert not page.evaluate("outbox") and not errors, errors
    browser.close()
    print("WebKit UI passed: 9 languages, settings, discovery, pairing, wake, play, removal and errors")
