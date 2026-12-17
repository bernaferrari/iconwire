"""Check keyboard interaction and layout in the real webview markup with Playwright."""
from pathlib import Path
import sys
import os
import re

from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1] / "vscode"
template = (root / "src/symbolPanel.ts").read_text()
body = template.split("<body>", 1)[1].split("<script", 1)[0]

fonts = Path(os.environ.get("ICONWIRE_TEST_FONTS", "/nonexistent"))
names = re.findall(r'"([a-z_]+)"', (root / "src/config.ts").read_text().split("];", 1)[0])
points = dict(line.split() for line in (fonts / "codepoints.txt").read_text().splitlines()) if fonts.is_dir() else {}
icons = [dict(name=name, displayName=name.replace("_", " ").capitalize(), glyph=chr(int(points[name], 16)) if name in points else "◆") for name in names]

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=os.getenv("CHROMIUM_BIN"))
    for width, dark in [(260, True), (344, True), (420, False)]:
        page = browser.new_page(viewport={"width": width, "height": 660})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content("<!doctype html><html><body>" + body + "</body></html>")
        page.add_style_tag(path=root / "media/symbolBrowser.css")
        page.add_style_tag(content=""":root { --vscode-font-family: sans-serif;
            --vscode-button-background: #0067b8; --vscode-button-foreground: white;
            --vscode-focusBorder: #4493cf; --vscode-descriptionForeground: var(--fg);
            --vscode-foreground: %s; --vscode-editor-background: %s; }""" %
            (("#eee", "#181818") if dark else ("#181818", "#fff")))
        page.evaluate("""() => {
            window.events = [];
            window.acquireVsCodeApi = () => ({postMessage: event => events.push(event)});
        }""")
        page.add_style_tag(content=""":root {
            --vscode-editor-font-family: Menlo, monospace;
            --vscode-descriptionForeground: %s;
            --vscode-textLink-foreground: %s;
            --vscode-input-background: %s;
            --vscode-input-foreground: var(--fg);
        }""" % (("#ababab", "#74b7ff", "#303030") if dark else ("#666", "#075db2", "#fff")))
        if points:
            font = next(fonts.glob("MaterialSymbolsOutlined*.ttf"))
            page.route("https://preview.test/font", lambda route: route.fulfill(
                path=font, headers={"Access-Control-Allow-Origin": "*"}))
            page.evaluate("window.ICONWIRE_FONTS = {outlined:'https://preview.test/font'}")
        page.add_script_tag(path=root / "media/symbolBrowser.js")
        page.evaluate("""icons => {
            postMessage({type:'defaults', style:'outlined', size:24, filled:false});
            postMessage({type:'icons', query:'', popularCount:icons.length, total:4304, icons});
        }""", icons)
        page.locator('[data-name="home"]').wait_for()
        page.evaluate("document.fonts.ready")
        for name in ["home", "calendar_today"]:
            tile = page.locator(f'[data-name="{name}"]')
            padding = tile.evaluate("""el => {
                const tile = el.getBoundingClientRect();
                const icon = el.querySelector('.g').getBoundingClientRect();
                const label = el.querySelector('.card-name').getBoundingClientRect();
                return [icon.top - tile.top, tile.bottom - label.bottom];
            }""")
            assert abs(padding[0] - padding[1]) <= 1, (width, name, padding)
        page.locator("#search").press("ArrowDown")
        page.keyboard.press("Enter")
        assert page.evaluate("events.at(-1).name") == "home"
        page.evaluate("""() => postMessage({type:'preview', target:'flutter', name:'home', checking:true})""")
        page.get_by_role("button", name="Checking…").wait_for()
        assert page.locator("#insert").is_disabled()
        assert page.locator("#addMultiple").is_disabled()
        assert page.locator("#copy").is_hidden()
        page.evaluate("""() => postMessage({type:'preview', name:'home', retry:true, hint:'Check the CLI.'})""")
        page.get_by_role("button", name="Retry preview").click()
        assert page.evaluate("events.at(-1).type") == "retryPreview"
        assert page.locator("#insert").is_hidden()
        page.evaluate("""glyph => postMessage({type:'preview', target:'kotlin', name:'home',
            glyph, codepoint:'e9b2', code:'OutlinedHome', backend:'vector', destination:'app/src/main/kotlin/ui/icons/OutlinedHome.kt'})""", icons[0]['glyph'])
        page.locator("#favorite").click()
        assert page.evaluate("events.at(-1).type") == "favorite"
        assert "Installed" in page.locator("#code").get_attribute("title")
        for selector in ["#insert", "#favorite", "#deselect", "#code", "#search", "#view", "#filled"]:
            box = page.locator(selector).bounding_box()
            assert box and box["x"] >= 0 and box["x"] + box["width"] <= width + 1, (selector, box)
            assert box["y"] + box["height"] <= 660, (selector, box)
        page.mouse.move(1, 1)
        page.evaluate("document.fonts.ready")
        if len(sys.argv) > 1:
            page.screenshot(path=Path(sys.argv[1]) / f"browser-{width}.png")
        assert page.locator("#favorite").bounding_box()["y"] == page.locator("#deselect").bounding_box()["y"]
        page.locator("#search").fill("arrow")
        page.locator("#search").press("Enter")
        assert page.evaluate("document.activeElement.id") == "search"
        page.evaluate("""() => window.dispatchEvent(new MessageEvent("message", {data:{
            type:"defaults", query:"", style:"outlined", size:24, filled:false
        }}))""")
        assert page.locator("#search").input_value() == "arrow"
        page.wait_for_function("events.at(-1).query === 'arrow'")
        page.evaluate("""() => window.dispatchEvent(new MessageEvent("message", {data:{
            type:"icons", query:"arr", icons:[{name:"stale", displayName:"Stale", glyph:"X"}]
        }}))""")
        assert page.locator('[data-name="stale"]').count() == 0
        page.evaluate("""() => postMessage({type:'icons', query:'arrow', icons:[{
            name:'arrow_forward', displayName:'Arrow forward', matches:[[0,5]], glyph:'→'
        }]})""")
        mark = page.locator(".card-name mark")
        assert mark.text_content() == "Arrow", mark.inner_html()
        assert page.evaluate("events.at(-1).name") == "arrow_forward"
        page.evaluate("""() => postMessage({type:'preview', name:'arrow_forward',
            target:'kotlin', code:'RoundedArrowForwardWithAnUnusuallyLongName',
            needsImport:true, backend:'vector', destination:'ui/icons/ArrowForward.kt'})""")
        page.get_by_role("button", name="Add & insert").wait_for()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        assert page.locator("#deselect").bounding_box()["x"] + page.locator("#deselect").bounding_box()["width"] <= width
        page.locator("#search").press("Escape")
        assert page.evaluate("events.at(-1).query") == ""
        page.locator("#style").select_option("rounded")
        assert page.evaluate("events.at(-1).style") == "rounded"
        page.locator("#filled").click()
        assert page.evaluate("events.at(-1).filled")
        page.locator("#view").click()
        assert page.locator(".card-name").count() == 0
        page.keyboard.press("Escape")
        assert page.evaluate("events.at(-1).type") == "deselect"
        page.evaluate("""() => postMessage({type:"icons", query:"", icons:Array.from({length:500},
            (_,i) => ({name:"result_"+i, displayName:"Result "+i, glyph:"◆"}))})""")
        page.locator('[data-name="result_0"]').wait_for()
        assert page.locator(".card").count() < 500
        page.locator('[data-name="result_0"]').press("End")
        assert page.evaluate("document.activeElement.dataset.name") == "result_499"
        page.locator("#search").fill("home")
        page.locator("#search").press("ArrowDown")
        page.wait_for_function("events.at(-1).query === 'home'")
        page.evaluate("""() => postMessage({type:"icons", query:"home",
            icons:[{name:"home", displayName:"Home", glyph:"H"}]})""")
        page.wait_for_function("document.activeElement.dataset.name === 'home'")
        assert page.evaluate("events.at(-1).type") == "search"
        assert not errors, errors
        page.close()
    browser.close()
