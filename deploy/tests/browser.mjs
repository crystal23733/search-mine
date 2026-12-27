import { chromium, expect } from '@playwright/test';
import { LOCALES } from '../../apps/web/src/services/locale.ts';
import { PUBLIC_DOCUMENTS } from '../../apps/web/src/services/seo/document.ts';
const base = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(base ?? '')) throw Error('Only the owned loopback fixture is accepted');
const browser = await chromium.launch();
try {
  const noScript = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 360, height: 780 } });
  const page = await noScript.newPage();
  for (const locale of LOCALES) for (const path of PUBLIC_DOCUMENTS) {
    const response = await page.goto(`${base}/${locale}${path}`);
    expect(response.status()).toBe(200);
    await expect(page.locator('html')).toHaveAttribute('lang', locale);
    await expect(page.locator('h1')).toBeVisible();
    if(['/privacy','/terms','/consent'].includes(path)) {
      expect(await page.locator('link[rel=canonical]').count()).toBe(0);
      await expect(page.locator('meta[name=robots]')).toHaveAttribute('content',/noindex/);
    } else {
      expect(await page.locator('link[rel=canonical]').getAttribute('href')).toBe(`https://sweeper.example.test/${locale}${path}`);
      expect(await page.locator('link[rel=alternate]').count()).toBe(9);
    }
  }
  await noScript.close();
  const context = await browser.newContext({ viewport: { width: 360, height: 780 } });
  const active = await context.newPage();
  const errors = [];
  active.on('pageerror', error => errors.push(error.name));
  await active.goto(`${base}/ko/learn`);
  await active.getByRole('link', { name: '튜토리얼 시작', exact: true }).click();
  await expect(active.getByRole('gridcell')).toHaveCount(9);
  await expect.poll(()=>active.evaluate(async()=>(await navigator.serviceWorker.getRegistration())?.active?.state)).toBe('activated');
  expect(errors).toEqual([]);
  const privateResponse = await active.goto(`${base}/ko/me/account?private=fixture`);
  expect(privateResponse.headers()['cache-control']).toBe('no-store');
  await expect(active.locator('meta[name=robots]')).toHaveAttribute('content', /noindex/);
  expect(await active.locator('link[rel=canonical]').count()).toBe(0);
  await context.close();
  // ADR0115: a window another site opens keeps no handle on ours, and device features are refused.
  const other = await browser.newContext();
  await other.route('https://opener.example.test/', route => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Other site</title>' }));
  const opener = await other.newPage();
  await opener.goto('https://opener.example.test/');
  const [game] = await Promise.all([other.waitForEvent('page'), opener.evaluate(url => { window.game = window.open(url); }, `${base}/ko/learn`)]);
  await game.waitForLoadState();
  expect(await game.evaluate(() => window.opener)).toBeNull();
  await expect.poll(() => opener.evaluate(() => window.game.closed)).toBe(true);
  for (const name of ['geolocation', 'camera', 'microphone'])
    expect(await game.evaluate(async name => (await navigator.permissions.query({ name })).state, name)).toBe('denied');
  await other.close();
  console.log('Docker nginx: 56 mobile JavaScript-off documents, real WASM tutorial, private head, opener isolation and blocked device features PASS');
} finally {
  await browser.close();
}
