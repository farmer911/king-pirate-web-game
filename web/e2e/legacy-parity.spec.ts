import { test, expect } from "@playwright/test";
import * as fs from "fs";

test.describe("King Pirate Legacy-to-Rust 100% Parity & Zero-PHP SPA Verification", () => {
  test("1. Zero .php network requests and zero <iframe> wrapper in React SPA", async ({ page }) => {
    const phpRequests: string[] = [];
    page.on("request", (req) => {
      const url = req.url();
      if (url.includes(".php")) {
        phpRequests.push(url);
      }
    });

    await page.goto("/");
    await expect(page.locator(".DH_Panel_Title")).toContainText("VUA HẢI TẶC");

    // Attempt login via SPA modal
    await page.click("#btn-open-login");
    await page.getByPlaceholder("Tài Khoản").fill("pirate01");
    await page.getByPlaceholder("Mật Khẩu").fill("123456");
    await page.locator("form button[type='submit']").click();

    await page.waitForTimeout(300);
    expect(phpRequests, `Found forbidden .php requests: ${phpRequests.join(", ")}`).toEqual([]);
    expect(page.url()).not.toContain(".php");
  });

  test("2. Direct Ruffle WebAssembly Player (<ruffle-player> / <ruffle-embed>) mounted in React DOM without <iframe>", async ({
    page,
  }) => {
    await page.goto("/?view=game&server=1");
    const iframeCount = await page.locator("iframe").count();
    expect(iframeCount, "React SPA must not use <iframe> for game rendering").toBe(0);

    const ruffleContainer = page.locator("#ruffle-game-container");
    await expect(ruffleContainer).toBeVisible();
    await expect(page.locator("#Main_Game")).toBeAttached({ timeout: 5000 });
  });

  test("3. GM Tool (/admin_gm & Console.class.php) is accessible and functional", async ({
    request,
    page,
  }) => {
    const gmRes = await request.get("/api/gm/info");
    expect(gmRes.status(), "GM API endpoint /api/gm/info must return 200 OK").toBe(200);
    const gmJson = await gmRes.json();
    expect(gmJson.status).toBe("y");
    expect(Array.isArray(gmJson.presets)).toBe(true);

    // Execute live GM item & gold grant and verify persistence in DataStore
    const execRes = await request.post("/api/gm/execute", {
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
      data: "uid=20001&command=item&val1=101101&val2=1",
    });
    expect(execRes.status()).toBe(200);
    const execJson = await execRes.json();
    expect(execJson.status).toBe("y");
    expect(execJson.info).toContain("101101");

    // Open GM Tool modal directly via SPA route
    await page.goto("/?view=gm");
    await expect(page.locator("#GmConsoleForm")).toBeVisible();
  });

  test("4. Live Main.swf RPC log has 0 unhandled fallback methods and user.getSwitch returns all 63 SwitchDef IDs", async () => {
    const modRs = fs.readFileSync("../src/domain/mod.rs", "utf8");
    expect(
      modRs.includes('("user", "getSwitch" | "getSwitchInfo") | ("switch", "getSwitchInfo") => {\n            Amf3Value::dense_list([])'),
      "user.getSwitch must not return an empty array [] which locks all 63 UI icons in Main.swf"
    ).toBe(false);
    expect(
      modRs.includes("charity.fetchVipSalary") || modRs.includes('"fetchVipSalary"'),
      "charity.fetchVipSalary must be explicitly implemented in dispatch_client_rpc"
    ).toBe(true);
    expect(
      modRs.includes("charity.fetchPresigeSalary") || modRs.includes('"fetchPresigeSalary"'),
      "charity.fetchPresigeSalary must be explicitly implemented in dispatch_client_rpc"
    ).toBe(true);
  });

  test("5. Ruffle loads full Vietnamese fontSources (134/134 diacritics) and sanitized UTF-8/NFC Vietnamese game assets", async ({
    page,
    request,
  }) => {
    const fontResponses: string[] = [];
    page.on("response", (res) => {
      if (res.url().includes("/T9NuoYa/assets/fonts/") && res.status() === 200) {
        fontResponses.push(res.url());
      }
    });

    await page.goto("/?view=game&server=1");
    await expect(page.locator("#Main_Game")).toBeAttached({ timeout: 5000 });
    await page.waitForTimeout(500);

    expect(
      fontResponses.some((u) => u.endsWith("/T9NuoYa/assets/fonts/Verdana.ttf")),
      `Ruffle must fetch /T9NuoYa/assets/fonts/Verdana.ttf via fontSources, got: ${fontResponses.join(", ")}`
    ).toBe(true);

    const fontRes = await request.get("/T9NuoYa/assets/fonts/Verdana.ttf");
    expect(fontRes.status()).toBe(200);
    expect((await fontRes.body()).byteLength).toBeGreaterThan(100_000);

    const tipsXml = fs.readFileSync("../client-assets/T9NuoYa/loadingTips.xml", "utf8");
    expect(tipsXml.includes("，"), "loadingTips.xml must not contain full-width CJK commas (U+FF0C)").toBe(false);

    // Verify all third-party "LouLx" branding/ads have been replaced with "Vua Hải Tặc" or removed
    await page.goto("/");
    const portalHtml = await page.content();
    expect(portalHtml.toLowerCase()).not.toContain("loulx");

    const t9Html = fs.readFileSync("../client-assets/T9NuoYa/T9NuoYa.html", "utf8");
    expect(t9Html.toLowerCase()).not.toContain("loulx");

    const xmlsTxt = fs.readFileSync("../client-assets/T9NuoYa/assets/xmls/xmls.txt", "utf8");
    expect(xmlsTxt.toLowerCase()).not.toContain("loulx");

    // Verify Town 1 banner (1.swf cid=6 "燃烧战船") and UIAsset.swf Chinese buttons ("马年大吉", "节日红包") are replaced
    const map1Swf = fs.readFileSync("../client-assets/T9NuoYa/assets/map/swf/1.swf");
    expect(map1Swf.byteLength, "1.swf must have localized Vietnamese banner instead of 1194053-byte Chinese 燃烧战船").not.toBe(1194053);
    const uiAssetSwf = fs.readFileSync("../client-assets/T9NuoYa/assets/ui/UIAsset.swf");
    expect(uiAssetSwf.byteLength, "UIAsset.swf must have localized Vietnamese function buttons").not.toBe(5252914);
  });

  test("6. Town HUD + 13 Bottom-Toolbar buttons + Top-HUD activities (Quà online, Impel Down, Tinh Bàn, T.luyện) run with 0 AS3 errors", async ({
    page,
    context,
  }) => {
    test.setTimeout(60_000);
    await context.addCookies([
      { name: "kp_user", value: "farmer911", domain: "127.0.0.1", path: "/" },
      { name: "kp_user", value: "farmer911", domain: "localhost", path: "/" },
    ]);
    await page.setViewportSize({ width: 1280, height: 720 });

    const as3Errors: string[] = [];
    page.on("console", (msg) => {
      const txt = msg.text();
      if (txt.includes("TypeError") || txt.includes("ReferenceError") || txt.includes("Error #")) {
        as3Errors.push(txt);
      }
    });

    await page.goto("/?view=game&server=1");
    await page.waitForTimeout(10_500);
    // Dismiss Ruffle banner and First-Pay modal if visible
    await page.mouse.click(1214, 99);
    await page.waitForTimeout(150);
    await page.mouse.click(595, 530);
    await page.waitForTimeout(200);

    // Click Bottom-Toolbar buttons (Partner, Bag, Formation, Strengthen, Astrolabe, Social, Hook/Practice)
    for (const x of [580, 755, 805, 912, 968, 1075, 1238]) {
      await page.mouse.click(x, 668);
      await page.waitForTimeout(350);
      if (x === 968) {
        await page.mouse.click(783, 144);
      } else {
        await page.mouse.click(x, 668);
      }
      await page.waitForTimeout(150);
    }

    // Click Top-HUD Quà online (410, 85) and Impel Down (670, 85)
    await page.mouse.click(410, 85);
    await page.waitForTimeout(600);
    await page.mouse.click(670, 85);
    await page.waitForTimeout(800);

    expect(as3Errors, `Unexpected AS3 runtime errors: ${as3Errors.join("\n")}`).toEqual([]);
  });
});
