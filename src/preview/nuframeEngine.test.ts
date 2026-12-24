import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEMO_COMICS,
  formatBatchSummaryLine,
  formatCompactLogLine,
  isOsJunkEntry,
  isSupportedComic,
  nonDestructiveOutputName,
  quantizeEInkGrayscale,
  simulateArchiveConversion,
  uniqueRootName,
  validateDimensions,
} from './nuframeEngine';

test('validateDimensions enforces 240-4320 width and 320-7680 height', () => {
  assert.deepEqual(validateDimensions('800', '1280'), { ok: true, width: 800, height: 1280 });
  assert.deepEqual(validateDimensions('240', '320'), { ok: true, width: 240, height: 320 });
  assert.deepEqual(validateDimensions('4320', '7680'), { ok: true, width: 4320, height: 7680 });
  assert.equal(validateDimensions('239', '1280').ok, false);
  assert.equal(validateDimensions('4321', '1280').ok, false);
  assert.equal(validateDimensions('800', '319').ok, false);
  assert.equal(validateDimensions('800', '7681').ok, false);
  assert.equal(validateDimensions('800.5', '1280').ok, false);
});

test('OS junk detection and root flattening collision handling', () => {
  assert.equal(isOsJunkEntry('__MACOSX/._cover.png'), true);
  assert.equal(isOsJunkEntry('Issue_01/.DS_Store'), true);
  assert.equal(isOsJunkEntry('pages/Thumbs.db'), true);
  assert.equal(isOsJunkEntry('desktop.ini'), true);
  assert.equal(isOsJunkEntry('pages/001.jpg'), false);

  const used = new Set<string>();
  assert.equal(uniqueRootName('01.jpg', used), '01.jpg');
  assert.equal(uniqueRootName('01.JPG', used), '01_1.JPG');
});

test('non-destructive output name prevents overwriting', () => {
  const existing = new Set(['harbor_tales_01.cbz']);
  assert.equal(nonDestructiveOutputName('Harbor_Tales_01.cbz', 'cbz', existing), 'Harbor_Tales_01-1.cbz');
  assert.equal(nonDestructiveOutputName('Harbor_Tales_01.cbz', 'cbr', existing), 'Harbor_Tales_01.cbr');
});

test('4-level E-Ink grayscale quantizes to 0, 85, 170, 255', () => {
  assert.equal(quantizeEInkGrayscale(10, 10, 10), 0);
  assert.equal(quantizeEInkGrayscale(90, 90, 90), 85);
  assert.equal(quantizeEInkGrayscale(175, 175, 175), 170);
  assert.equal(quantizeEInkGrayscale(250, 250, 250), 255);
});

test('simulateArchiveConversion flattens, scrubs junk, and formats summary', () => {
  const item = DEMO_COMICS[0];
  const res = simulateArchiveConversion(
    item,
    {
      format: 'jpeg',
      archiveFormat: 'cbz',
      quality: 80,
      lossless: false,
      maxWidth: 800,
      maxHeight: 1280,
      removeOsJunk: true,
      flattenToRoot: true,
      grayscale: false,
    },
    new Set(),
  );
  assert.equal(res.stats.images, 7);
  assert.equal(res.stats.osJunkRemoved, 2);
  assert.equal(res.stats.nonImagesRemoved, 1);
  assert.equal(res.stats.flattened, 7);
  assert.equal(res.stats.resized, 7);
  assert.ok(res.newBytes < item.origBytes);
  assert.equal(res.flattenedPreview.includes('01_1.jpg'), true);

  const line = formatCompactLogLine(item.name, item.origBytes, res.newBytes, res.stats, 'jpeg');
  assert.ok(line.text.includes('Harbor_Tales_01.cbz'));
  assert.ok(line.text.includes('junk scrubbed'));

  const summary = formatBatchSummaryLine(2, 2, 20_000_000, 8_000_000);
  assert.equal(summary.text, '2 out of 2 successfully converted - Saved 12.00 MB (60.0%)');
});

test('isSupportedComic matches .cbz/.cbr/.cb7/.cbt case-insensitively', () => {
  assert.equal(isSupportedComic('issue.CBZ'), true);
  assert.equal(isSupportedComic('issue.cbr'), true);
  assert.equal(isSupportedComic('issue.cb7'), true);
  assert.equal(isSupportedComic('issue.CBT'), true);
  assert.equal(isSupportedComic('book.epub'), false);
  assert.equal(isSupportedComic('archive.7z'), false);
  assert.equal(isSupportedComic('archive.tar'), false);
});

test('cross-extension filename collisions stay unique after format conversion', () => {
  const item = {
    id: 'collide',
    name: 'collide.cbz',
    sourcePath: '~/Comics/collide.cbz',
    origBytes: 1_000_000,
    format: 'cbz' as const,
    entries: [
      { path: 'ch1/001.png', bytes: 400_000, width: 800, height: 1200 },
      { path: 'ch2/001.jpg', bytes: 400_000, width: 800, height: 1200 },
    ],
  };
  const flatRes = simulateArchiveConversion(
    item,
    {
      format: 'jpeg',
      archiveFormat: 'cbz',
      quality: 80,
      lossless: false,
      maxWidth: 800,
      maxHeight: 1280,
      removeOsJunk: true,
      flattenToRoot: true,
      grayscale: false,
    },
    new Set(),
  );
  assert.deepEqual(flatRes.flattenedPreview, ['001.jpg', '001_1.jpg']);

  const nestedItem = {
    ...item,
    entries: [
      { path: 'ch1/001.png', bytes: 400_000, width: 800, height: 1200 },
      { path: 'ch1/001.jpg', bytes: 400_000, width: 800, height: 1200 },
    ],
  };
  const nestedRes = simulateArchiveConversion(
    nestedItem,
    {
      format: 'jpeg',
      archiveFormat: 'cbz',
      quality: 80,
      lossless: false,
      maxWidth: 800,
      maxHeight: 1280,
      removeOsJunk: true,
      flattenToRoot: false,
      grayscale: false,
    },
    new Set(),
  );
  assert.deepEqual(nestedRes.flattenedPreview, ['ch1/001.jpg', 'ch1/001_1.jpg']);
});
