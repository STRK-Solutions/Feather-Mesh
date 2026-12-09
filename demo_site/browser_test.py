"""Exercise the authenticated gateway fixture in headless Chromium."""
import os
import sys
from playwright.sync_api import sync_playwright

base = sys.argv[1]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get("FEAM_DOCS_CHROME"))
    for width in (1280, 390):
        page = browser.new_page(viewport={"width": width, "height": 800})
        page.set_default_timeout(8000)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda msg: errors.append((msg.text, msg.location)) if msg.type == "error" and msg.location.get("url") != base + "/favicon.ico" else None)
        page.goto(base)
        errors.clear()
        page.get_by_role("link", name="Documentation", exact=True).click()
        page.locator("h1#feather-mesh").wait_for()
        if width < 600:
            page.locator('header label[for="__drawer"]').first.click()
            page.get_by_role("navigation", name="Navigation").first.wait_for()
            page.keyboard.press("Escape")
        page.goto(base + "/docs/demo/ottawa/#ottawa-climate-walkthrough")
        assert page.locator("#ottawa-climate-walkthrough").count() == 1
        page.goto(base + "/docs/python/?q=Polars")
        if not page.locator('[data-md-component="search-query"]').is_visible():
            page.locator('header label[for="__search"]').first.click()
        page.locator('[data-md-component="search-query"]').fill("Polars")
        page.locator(".md-search-result__link").first.wait_for()
        assert any("/docs/python/" in str(link) or "python/" in str(link) for link in
                   page.locator(".md-search-result__link").evaluate_all("(items) => items.map(i => i.href)"))
        pdf = page.request.get(base + "/docs/downloads/product-definition.pdf")
        assert pdf.ok and pdf.body().startswith(b"%PDF")
        assert not errors, errors
        page.close()
    browser.close()
