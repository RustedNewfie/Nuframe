import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { renderToStaticMarkup } from 'react-dom/server';
import { AboutModal } from './AboutModal';
import { NuframePreview } from './NuframePreview';
import { SettingsModal } from './SettingsModal';
import { getTranslations } from './i18n';
import { DEFAULT_PREFS } from './nuframeEngine';

test('NuframePreview renders default next-to-source output and ARIA tab roles', () => {
  const html = renderToStaticMarkup(<NuframePreview />);
  const en = getTranslations('en');
  assert.ok(html.includes('role="tablist"'));
  assert.ok(html.includes('role="tabpanel"'));
  assert.ok(html.includes(en.label_output_next_to_source));
  assert.ok(html.includes('Harbor_Tales_01.cbz'));
  assert.equal(html.includes('role="dialog"'), false);
});

test('SettingsModal isolates per-field aria-invalid and renders localized validation error', () => {
  const closed = renderToStaticMarkup(
    <SettingsModal open={false} prefs={DEFAULT_PREFS} onSave={() => {}} onClose={() => {}} />,
  );
  assert.equal(closed, '');

  const fr = getTranslations('fr');
  const html = renderToStaticMarkup(
    <SettingsModal
      open={true}
      prefs={{ ...DEFAULT_PREFS, language: 'fr', maxWidth: 100, maxHeight: 1280 }}
      onSave={() => {}}
      onClose={() => {}}
    />,
  );
  assert.ok(html.includes('role="dialog"'));
  assert.ok(html.includes('role="alert"'));
  assert.ok(html.includes(fr.err_width_range.replace('{min}', '240').replace('{max}', '4320')));
  assert.ok(html.includes('aria-invalid="true"'));
  assert.ok(html.includes('aria-invalid="false"'));
});

test('AboutModal renders companion apps and closes cleanly when not open', () => {
  const closed = renderToStaticMarkup(
    <AboutModal open={false} onClose={() => {}} isDark={false} lang="en" />,
  );
  assert.equal(closed, '');

  const html = renderToStaticMarkup(
    <AboutModal open={true} onClose={() => {}} isDark={false} lang="en" />,
  );
  assert.ok(html.includes('0.0.6'));
  assert.ok(html.includes('Nuflow'));
  assert.ok(html.includes('Nufolio'));
  assert.ok(html.includes('aria-label="love"'));
});

test('rustFiles manifest references valid existing source, localization, and release files', () => {
  const manifestPath = path.resolve(import.meta.dirname, 'rustFiles.ts');
  const content = fs.readFileSync(manifestPath, 'utf8');
  const rawImports = Array.from(content.matchAll(/from\s+'([^']+)\?raw'/g), (m) => m[1]);
  assert.ok(rawImports.length >= 35);
  for (const rel of rawImports) {
    const resolved = path.resolve(import.meta.dirname, rel);
    assert.ok(fs.existsSync(resolved), `missing rustFiles target: ${rel}`);
  }
  for (const expected of [
    'src/archive.rs',
    'src/i18n/locales_a.rs',
    'src/i18n/locales_b.rs',
    '.github/workflows/release.yml',
    'scripts/build-appimage.sh',
    'scripts/build-universal.sh',
    'scripts/build-windows.ps1',
  ]) {
    assert.ok(content.includes(`'${expected}'`), `missing manifest entry: ${expected}`);
  }
});

test('NuframePreview includes ARIA roles, tooltip titles, responsive header wrap, and drop-zone contrast', () => {
  const html = renderToStaticMarkup(<NuframePreview />);
  assert.ok(html.includes('role="log"'));
  assert.ok(html.includes('role="img"'));
  assert.ok(html.includes('data-testid="eink-ramp-canvas"'));
  assert.ok(html.includes('title="Harbor_Tales_01.cbz"'));
  assert.ok(html.includes('flex-wrap items-center justify-between gap-x-6'));
  assert.ok(html.includes('border-black/55'));
  assert.equal(html.includes('min-h-screen font-eink transition-colors duration-150'), false);
});

test('SettingsModal renders accessible listbox trigger attributes', () => {
  const html = renderToStaticMarkup(
    <SettingsModal open={true} prefs={DEFAULT_PREFS} onSave={() => {}} onClose={() => {}} />,
  );
  assert.ok(html.includes('aria-haspopup="listbox"'));
  assert.ok(html.includes('aria-expanded="false"'));
  assert.ok(html.includes('aria-controls="nuframe-lang-listbox"'));
  assert.ok(html.includes('max-w-full'));
});
