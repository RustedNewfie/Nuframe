import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {
  APP_VERSION,
  DEFAULT_PREFS,
  DEMO_COMICS,
  classifyIncomingComicFiles,
  filterNewComicFiles,
  formatBatchSummaryLine,
  formatCompactLogLine,
  formatDimensionError,
  formatDropNotice,
  isComicInfoEntry,
  isConvertibleImage,
  isOsJunkEntry,
  isSupportedComic,
  naturalCmp,
  nonDestructiveOutputName,
  quantizeEInkGrayscale,
  sanitizePrefs,
  simulateArchiveConversion,
  summarizeQueueRow,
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

test('simulateArchiveConversion flattens, scrubs junk, preserves ComicInfo.xml, and formats summary', () => {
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
  assert.equal(res.stats.nonImagesRemoved, 0);
  assert.equal(res.stats.flattened, 8);
  assert.equal(res.stats.resized, 7);
  assert.ok(res.newBytes < item.origBytes);
  assert.equal(res.flattenedPreview.includes('01_1.jpg'), true);
  assert.equal(res.flattenedPreview.includes('ComicInfo.xml'), true);
  assert.ok(
    res.stats.details.some(([k, v]) => k === 'ComicInfo.xml' && v === 'preserved'),
  );

  const line = formatCompactLogLine(item.name, item.origBytes, res.newBytes, res.stats, 'jpeg');
  assert.equal(line.kind, 'success');
  assert.ok(line.text.includes('Harbor_Tales_01.cbz'));
  assert.ok(line.text.includes('junk scrubbed'));

  const summary = formatBatchSummaryLine(2, 2, 20_000_000, 8_000_000);
  assert.equal(summary.text, '2 out of 2 successfully converted - Saved 12.00 MB (60.0%)');
});

test('isSupportedComic matches .cbz/.cbr/.cb7/.cbt case-insensitively and requires a stem', () => {
  assert.equal(isSupportedComic('issue.CBZ'), true);
  assert.equal(isSupportedComic('issue.cbr'), true);
  assert.equal(isSupportedComic('issue.cb7'), true);
  assert.equal(isSupportedComic('issue.CBT'), true);
  assert.equal(isSupportedComic('.cbz'), false);
  assert.equal(isSupportedComic('/path/.cbr'), false);
  assert.equal(isSupportedComic('book.epub'), false);
  assert.equal(isSupportedComic('archive.7z'), false);
  assert.equal(isSupportedComic('archive.tar'), false);
});

test('naturalCmp orders numeric page segments naturally', () => {
  const pages = ['10.jpg', '2.jpg', '1.jpg', '02.jpg', 'ComicInfo.xml'];
  pages.sort(naturalCmp);
  assert.deepEqual(pages, ['1.jpg', '2.jpg', '02.jpg', '10.jpg', 'ComicInfo.xml']);
});

test('cb7/cbt container details and warning summary styling match Rust', () => {
  const item = {
    id: 'empty',
    name: 'empty.cb7',
    sourcePath: '~/Comics/empty.cb7',
    origBytes: 1000,
    format: 'cb7' as const,
    entries: [{ path: 'notes.txt', bytes: 500 }],
  };
  const cb7Res = simulateArchiveConversion(
    item,
    {
      format: 'jpeg',
      archiveFormat: 'cb7',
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
  assert.equal(cb7Res.stats.issues, 1);
  assert.ok(cb7Res.stats.details.some(([k, v]) => k === 'container' && v.includes('sevenz-rust2')));
  const warnLine = formatCompactLogLine(item.name, item.origBytes, cb7Res.newBytes, cb7Res.stats, 'jpeg');
  assert.equal(warnLine.kind, 'warning');
  assert.ok(warnLine.text.startsWith('⚠ '));

  const cbtRes = simulateArchiveConversion(
    { ...item, name: 'empty.cbt', format: 'cbt' },
    {
      format: 'jpeg',
      archiveFormat: 'cbt',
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
  assert.ok(cbtRes.stats.details.some(([k, v]) => k === 'container' && v.includes('GNU header')));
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

test('sanitizePrefs rejects out-of-range dimensions and unknown enums/languages', () => {
  assert.deepEqual(sanitizePrefs(null, ['en', 'fr']), DEFAULT_PREFS);
  assert.deepEqual(
    sanitizePrefs(
      {
        maxWidth: 99999,
        maxHeight: 120.5,
        theme: 'sepia',
        language: 'xx',
        defaultArchiveFormat: 'rar',
        defaultImageFormat: 'avif',
      },
      ['en', 'fr'],
    ),
    DEFAULT_PREFS,
  );
  assert.deepEqual(
    sanitizePrefs(
      {
        maxWidth: 1024,
        maxHeight: 1440,
        theme: 'dark',
        language: 'fr',
        defaultArchiveFormat: 'cb7',
        defaultImageFormat: 'webp',
      },
      ['en', 'fr'],
    ),
    {
      maxWidth: 1024,
      maxHeight: 1440,
      theme: 'dark',
      language: 'fr',
      defaultArchiveFormat: 'cb7',
      defaultImageFormat: 'webp',
    },
  );
});

test('queue page classification excludes OS junk and preserves ComicInfo.xml classification', () => {
  const entries = DEMO_COMICS[0].entries;
  const pages = entries.filter((e) => !isOsJunkEntry(e.path) && isConvertibleImage(e.path));
  const junk = entries.filter(
    (e) => isOsJunkEntry(e.path) || (!isConvertibleImage(e.path) && !isComicInfoEntry(e.path)),
  );
  assert.equal(pages.length, 7);
  assert.equal(junk.length, 2);
});

test('isConvertibleImage requires a basename dot and non-empty stem', () => {
  assert.equal(isConvertibleImage('page.png'), true);
  assert.equal(isConvertibleImage('ch1/001.WEBP'), true);
  assert.equal(isConvertibleImage('png'), false);
  assert.equal(isConvertibleImage('.png'), false);
  assert.equal(isConvertibleImage('dir/jpg'), false);
  assert.equal(isConvertibleImage('dir/.jpg'), false);
  assert.equal(isConvertibleImage('page.'), false);
});

test('filterNewComicFiles deduplicates within the same batch and against existing queue', () => {
  const accepted = filterNewComicFiles(
    ['Existing.cbz'],
    [
      { name: 'existing.CBZ', size: 100 },
      { name: 'new.cbz', size: 0 },
      { name: 'NEW.cbz', size: 500 },
      { name: 'readme.txt', size: 10 },
      { name: 'issue.cb7', size: 2048 },
    ],
  );
  assert.deepEqual(
    accepted.map((f) => [f.name, f.size]),
    [
      ['new.cbz', 0],
      ['issue.cb7', 2048],
    ],
  );
});

test('stored/tar formats do not apply DEFLATE-9 container gain in preview estimator', () => {
  const item = {
    id: 'size-check',
    name: 'size-check.cbz',
    sourcePath: '~/Comics/size-check.cbz',
    origBytes: 1_000_000,
    format: 'cbz' as const,
    entries: [{ path: '001.jpg', bytes: 1_000_000, width: 800, height: 1200 }],
  };
  const baseOpts = {
    format: 'jpeg' as const,
    quality: 80,
    lossless: false,
    maxWidth: 800,
    maxHeight: 1280,
    removeOsJunk: true,
    flattenToRoot: true,
    grayscale: false,
  };
  const cbz = simulateArchiveConversion(item, { ...baseOpts, archiveFormat: 'cbz' }, new Set());
  const cbr = simulateArchiveConversion(item, { ...baseOpts, archiveFormat: 'cbr' }, new Set());
  const cbt = simulateArchiveConversion(item, { ...baseOpts, archiveFormat: 'cbt' }, new Set());
  const cb7 = simulateArchiveConversion(item, { ...baseOpts, archiveFormat: 'cb7' }, new Set());
  assert.equal(cbz.newBytes, cbr.newBytes);
  assert.equal(cbz.newBytes, cbt.newBytes);
  assert.ok(cb7.newBytes < cbz.newBytes);
});

test('validateDimensions isolates invalid width vs height flags and formats localized errors', () => {
  const badW = validateDimensions('100', '1280');
  assert.equal(badW.ok, false);
  assert.equal(badW.errorCode, 'width_range');
  assert.equal(badW.widthInvalid, true);
  assert.equal(badW.heightInvalid, false);

  const badH = validateDimensions('800', 'abc');
  assert.equal(badH.ok, false);
  assert.equal(badH.errorCode, 'height_number');
  assert.equal(badH.widthInvalid, false);
  assert.equal(badH.heightInvalid, true);

  const formatted = formatDimensionError(badW, {
    err_width_number: 'WNUM {min}-{max}',
    err_height_number: 'HNUM {min}-{max}',
    err_width_range: 'WRNG {min}-{max}',
    err_height_range: 'HRNG {min}-{max}',
  });
  assert.equal(formatted, 'WRNG 240-4320');
});

test('classifyIncomingComicFiles distinguishes accepted, duplicate, and unsupported files', () => {
  const classified = classifyIncomingComicFiles(
    ['Existing.cbz'],
    [
      { name: 'existing.cbz', size: 10 },
      { name: 'fresh.cb7', size: 20 },
      { name: 'FRESH.cb7', size: 30 },
      { name: 'readme.pdf', size: 40 },
    ],
  );
  assert.deepEqual(
    classified.accepted.map((f) => f.name),
    ['fresh.cb7'],
  );
  assert.equal(classified.skippedDuplicate, 2);
  assert.equal(classified.skippedUnsupported, 1);
});

test('localized log/summary formatting uses provided templates and produces unique IDs', () => {
  const stats = {
    images: 3,
    resized: 2,
    flattened: 1,
    osJunkRemoved: 1,
    nonImagesRemoved: 1,
    grayscale: 1,
    issues: 0,
    cbrZipFallback: false,
    details: [],
  };
  const a = formatCompactLogLine('a.cbz', 2_000_000, 1_000_000, stats, 'jpeg', {
    log_images: 'images',
    log_resized: 'redimensionnées',
    log_flattened: 'aplaties',
    log_junk_removed: 'supprimés',
    log_grayscale: 'niveaux de gris',
    log_issues: 'problèmes',
  });
  const b = formatCompactLogLine('a.cbz', 2_000_000, 1_000_000, stats, 'jpeg');
  assert.notEqual(a.id, b.id);
  assert.ok(a.text.includes('redimensionnées'));
  assert.ok(a.text.includes('aplaties'));
  assert.ok(a.text.includes('niveaux de gris'));

  const sum = formatBatchSummaryLine(2, 2, 10_000_000, 4_000_000, {
    summary_mid: ' sur ',
    summary_tail: ' converties avec succès - ',
    summary_saved: 'Économisé',
  });
  assert.equal(sum.text, '2 sur 2 converties avec succès - Économisé 6.00 MB (60.0%)');
});

test('formatDropNotice accurately distinguishes duplicate-only, unsupported-only, and mixed drops', () => {
  const labels = {
    notice_added_files: 'Added {count} comic archive(s) to queue.',
    notice_unsupported_files: 'Only .cbz, .cbr, .cb7, and .cbt comic book archives are accepted.',
  };
  assert.equal(
    formatDropNotice({ added: 0, skippedDuplicate: 0, skippedUnsupported: 0 }, labels),
    null,
  );
  assert.equal(
    formatDropNotice({ added: 2, skippedDuplicate: 0, skippedUnsupported: 0 }, labels),
    'Added 2 comic archive(s) to queue.',
  );
  assert.equal(
    formatDropNotice({ added: 0, skippedDuplicate: 2, skippedUnsupported: 0 }, labels),
    'Skipped 2 duplicate(s) already in queue.',
  );
  assert.equal(
    formatDropNotice({ added: 0, skippedDuplicate: 0, skippedUnsupported: 1 }, labels),
    labels.notice_unsupported_files,
  );
  assert.equal(
    formatDropNotice({ added: 1, skippedDuplicate: 2, skippedUnsupported: 3 }, labels),
    'Added 1 comic archive(s) to queue. Skipped 2 duplicate(s) already in queue. 3 unsupported file(s) skipped.',
  );
  assert.equal(
    formatDropNotice(
      { added: 1, skippedDuplicate: 2, skippedUnsupported: 3 },
      {
        ...labels,
        notice_added_files: '{count} ajouté(s).',
        notice_duplicate_files: '{count} doublon(s).',
        notice_unsupported_count: '{count} ignoré(s).',
      },
    ),
    '1 ajouté(s). 2 doublon(s). 3 ignoré(s).',
  );
});

test('summarizeQueueRow and APP_VERSION match workspace manifests', () => {
  const meta = summarizeQueueRow(DEMO_COMICS[0]);
  assert.equal(meta.pageCount, 7);
  assert.equal(meta.junkCount, 2);
  assert.equal(meta.hasNested, true);

  const root = path.resolve(import.meta.dirname, '..', '..');
  const pkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8')) as {
    version: string;
  };
  const cargo = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
  const cargoVer = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  assert.equal(APP_VERSION, pkg.version);
  assert.equal(APP_VERSION, cargoVer);
});

test('simulateArchiveConversion lists kept non-images when removeOsJunk is false', () => {
  const item = {
    id: 'keep-notes',
    name: 'keep-notes.cbz',
    sourcePath: '~/Comics/keep-notes.cbz',
    origBytes: 100_000,
    format: 'cbz' as const,
    entries: [
      { path: 'ch1/001.png', bytes: 50_000, width: 800, height: 1200 },
      { path: 'ch1/notes.txt', bytes: 1_000 },
      { path: 'ch1/ComicInfo.xml', bytes: 500 },
    ],
  };
  const res = simulateArchiveConversion(
    item,
    {
      format: 'jpeg',
      archiveFormat: 'cbz',
      quality: 80,
      lossless: false,
      maxWidth: 800,
      maxHeight: 1280,
      removeOsJunk: false,
      flattenToRoot: true,
      grayscale: false,
    },
    new Set(),
  );
  assert.equal(res.stats.nonImagesRemoved, 0);
  assert.equal(res.stats.flattened, 3);
  assert.deepEqual(res.flattenedPreview, ['001.jpg', 'ComicInfo.xml', 'notes.txt']);
});

test('simulateArchiveConversion covers webp lossy/lossless, png, grayscale, and kept OS junk', () => {
  const item = {
    id: 'modes',
    name: 'modes.cbz',
    sourcePath: '~/Comics/modes.cbz',
    origBytes: 1_000_000,
    format: 'cbz' as const,
    entries: [
      { path: '001.jpg', bytes: 800_000, width: 800, height: 1200 },
      { path: 'notes.txt', bytes: 50_000 },
      { path: '.DS_Store', bytes: 10_000 },
    ],
  };
  const base = {
    archiveFormat: 'cbz' as const,
    quality: 80,
    lossless: false,
    maxWidth: 800,
    maxHeight: 1280,
    removeOsJunk: true,
    flattenToRoot: true,
    grayscale: false,
  };
  const webpLossy = simulateArchiveConversion(item, { ...base, format: 'webp', lossless: false }, new Set());
  const webpLossless = simulateArchiveConversion(item, { ...base, format: 'webp', lossless: true }, new Set());
  const png = simulateArchiveConversion(item, { ...base, format: 'png' }, new Set());
  const gray = simulateArchiveConversion(item, { ...base, format: 'jpeg', grayscale: true }, new Set());
  const color = simulateArchiveConversion(item, { ...base, format: 'jpeg', grayscale: false }, new Set());
  const keepJunk = simulateArchiveConversion(item, { ...base, format: 'jpeg', removeOsJunk: false }, new Set());

  assert.deepEqual(webpLossy.flattenedPreview, ['001.webp']);
  assert.ok(webpLossless.newBytes > webpLossy.newBytes);
  assert.deepEqual(png.flattenedPreview, ['001.png']);
  assert.equal(gray.stats.grayscale, 1);
  assert.ok(gray.newBytes < color.newBytes);
  assert.equal(color.stats.nonImagesRemoved, 1);
  assert.equal(color.stats.osJunkRemoved, 1);
  assert.equal(keepJunk.stats.osJunkRemoved, 0);
  assert.ok(keepJunk.newBytes > color.newBytes);
});

test('formatCompactLogLine and formatBatchSummaryLine handle zero and negative savings', () => {
  const stats = {
    images: 1,
    resized: 0,
    flattened: 0,
    osJunkRemoved: 0,
    nonImagesRemoved: 0,
    grayscale: 0,
    issues: 0,
    cbrZipFallback: false,
    details: [],
  };
  const zeroLine = formatCompactLogLine('zero.cbz', 0, 500, stats, 'jpeg');
  assert.ok(!zeroLine.text.includes('NaN'));
  assert.ok(zeroLine.text.includes('+0.0%'));

  const negLine = formatCompactLogLine('grow.cbz', 1_000_000, 1_500_000, stats, 'png');
  assert.ok(negLine.text.includes('-50.0%'));

  const zeroSum = formatBatchSummaryLine(0, 1, 0, 0);
  assert.equal(zeroSum.kind, 'error');
  assert.ok(zeroSum.text.includes('Saved 0.00 MB (0.0%)'));

  const negSum = formatBatchSummaryLine(1, 1, 1_000_000, 1_250_000);
  assert.equal(negSum.kind, 'success');
  assert.ok(negSum.text.includes('+0.25 MB (-25.0%)'));
});

test('edge cases for output names, naturalCmp, sanitizePrefs, dimension errors, luminance, and OS junk', () => {
  assert.equal(nonDestructiveOutputName('NoExtension', 'cbz', new Set()), 'NoExtension.cbz');
  assert.equal(nonDestructiveOutputName('My.Comic.v1.cbz', 'cb7', new Set()), 'My.Comic.v1.cb7');

  assert.ok(naturalCmp('02.jpg', '002.jpg') < 0);
  assert.ok(naturalCmp('page', 'page1') < 0);

  const partial = sanitizePrefs({ maxWidth: 1024, maxHeight: 50, language: 'pl' });
  assert.equal(partial.maxWidth, 1024);
  assert.equal(partial.maxHeight, DEFAULT_PREFS.maxHeight);
  assert.equal(partial.language, 'pl');

  assert.equal(
    formatDimensionError(validateDimensions('800', '1280'), {
      err_width_number: 'WN',
      err_height_number: 'HN',
      err_width_range: 'WR',
      err_height_range: 'HR',
    }),
    undefined,
  );
  const badBoth = validateDimensions('abc', '100');
  assert.equal(badBoth.errorCode, 'width_number');
  assert.equal(badBoth.widthInvalid, true);
  assert.equal(badBoth.heightInvalid, true);
  const badHRange = validateDimensions('800', '100');
  assert.equal(badHRange.errorCode, 'height_range');
  assert.equal(badHRange.widthInvalid, false);
  assert.equal(badHRange.heightInvalid, true);

  // Rec.709 luminance weighting: green >> blue
  assert.equal(quantizeEInkGrayscale(0, 255, 0), 170);
  assert.equal(quantizeEInkGrayscale(0, 0, 255), 0);

  assert.equal(isOsJunkEntry('ehthumbs.db'), true);
  assert.equal(isOsJunkEntry('ehthumbs_vista.db'), true);
  assert.equal(isOsJunkEntry('.localized'), true);
  assert.equal(isOsJunkEntry('__MACOSX\\._01.jpg'), true);
  assert.equal(isOsJunkEntry('sub/__MACOSX/file.jpg'), true);
});
